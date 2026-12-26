mod comun;

use asentamiento::catalogo::Tipo;
use asentamiento::Recurso::*;
use base::{Instante, Punto, MS_POR_MINUTO};
use comun::sesion::*;
use contrato::v1::{self as pb, mensaje_de_servidor as ms, orden, DecisionReanudacion as D, TipoCliente};
use militar::catalogo::Tropa;
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use mundo::Mundo;
use nucleo::proyeccion::{ids, interior};
use nucleo::{Ajustes, Arranque, Comando, Nucleo, Peticion, Reglas, Resultado};
use prost_types::{value::Kind, Struct, Value};
use rutas::Rutas;
use servidor::prueba::{hola, ClientePrueba};
use std::sync::Arc;

const MIN: i64 = MS_POR_MINUTO;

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

fn sitio_rico(n: &Nucleo, m: &Mundo, faccion: u32) -> Punto {
    let p0 = m.campamentos()[0].posicion.unwrap();
    for r in (0..8).map(|k| 50_000 + k * 10_000) {
        for g in 0..360 {
            let p = comun::real::hacia(Punto::new(p0.x, p0.y), r as i64, g);
            if n.viabilidad(p, faccion).is_some_and(|v| v.motivo.is_none() && v.color == territorio::Viabilidad::Verde && v.parcelas_en_techo >= 3) {
                return p;
            }
        }
    }
    panic!("sin sitio rico cerca del campamento 0");
}

struct Aldea {
    n: Nucleo,
    plaza: u64,
    ana: u64,
    dora: u64,
    beto: u64,
    gus: u64,
    pueblo: u64,
    peticiones: u64,
}

impl Aldea {
    fn ok(&mut self, actor: &str, c: Comando) -> nucleo::Respuesta {
        self.peticiones += 1;
        let p = Peticion::nueva(actor, &format!("prep{}", self.peticiones), c);
        let t = self.n.ahora();
        let r = self.n.aplicar_en(t, if actor == "admin" || comun::mandaba(&self.n, actor, &p.comando) { p.de_admin() } else { p });
        assert!(r.aceptada() || r.resultado == Resultado::SinCambios, "{r:?}");
        r
    }

    fn heroe(&mut self, cuenta: &str, faccion: u32, residencia: Option<Residencia>, dentro: Option<Ubicacion>) -> u64 {
        let h = self.ok(cuenta, Comando::CrearHeroe { cuenta: cuenta.into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
        self.ok("admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(faccion) });
        if let Some(r) = residencia {
            self.ok("admin", Comando::FijarResidencia { heroe: h, residencia: Some(r) });
        }
        if let Some(u) = dentro {
            self.ok("admin", Comando::ColocarHeroe { heroe: h, ubicacion: u });
            if let (Some(Residencia::Asentamiento(a)), Ubicacion::Asentamiento(b)) = (residencia, u) {
                if a == b && comun::sin_gobernador_dentro(&self.n, u64::from(a)) {
                    comun::gobierna(&mut self.n, u64::from(a), h);
                } else if a == b {
                    self.ok("admin", Comando::AsignarCargoLocal { heroe: h, asentamiento: u64::from(a), cargo: asentamiento::Cargo::MaestroObras, designado: h });
                }
            }
        }
        h
    }
}

fn fertil(m: &Mundo, p: Punto) -> bool {
    (0..40).map(|i: i32| comun::real::hacia(p, 1_200 * i64::from(i % 5), i * 9)).any(|q| m.fertilidad_en(q.x, q.y).is_some_and(|f| f >= 77))
}

fn sitio_junto_a(n: &Nucleo, m: &Mundo, c: Punto, r: i64) -> Option<Punto> {
    (0..36).map(|g| comun::real::hacia(c, r, g * 10)).find(|&p| {
        n.viabilidad(p, 1).is_some_and(|v| v.motivo.is_none() && v.color == territorio::Viabilidad::Verde && v.parcelas_en_techo >= 3 && !v.condenada) && fertil(m, p)
    })
}

#[derive(Default)]
struct Opc<'a> {
    dir: Option<&'a std::path::Path>,
    pueblo: bool,
    sin_tropa: bool,
}

fn aldea(m: &M) -> Aldea {
    aldea_con(m, Opc::default())
}

fn aldea_con(m: &M, Opc { dir, pueblo, sin_tropa }: Opc) -> Aldea {
    let mut reglas = Reglas::default();
    let b = &mut Arc::make_mut(&mut reglas.economia.combate).bandidos;
    (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    let ajustes = Ajustes { foto_cada: 0, latido_ms: 0, ..Ajustes::default() };
    let arranque = Arranque { reglas: comun::sin_aparicion(reglas), ajustes, semilla: 7, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) };
    let n = match dir {
        Some(d) => Nucleo::con_persistencia(arranque, d, Default::default()).expect("el almacén se abre"),
        None => Nucleo::nuevo(arranque),
    };
    let mut x = Aldea { n, plaza: 0, ana: 0, dora: 0, beto: 0, gus: 0, pueblo: 0, peticiones: 0 };
    let mut nodo_cobre = 0;
    let sitio = if pueblo {
        let mapa = nucleo::economia::Mapa::de(&m.0);
        let (cobre, sitio) = (0..mapa.nodos.len())
            .filter(|&i| mapa.nodos[i].tipo == Tipo::MinaCobre)
            .find_map(|i| sitio_junto_a(&x.n, &m.0, mapa.nodos[i].pos, 13_000).map(|p| (i as u32, p)))
            .expect("hay un nodo de cobre junto a un sitio rico");
        nodo_cobre = cobre;
        sitio
    } else {
        sitio_rico(&x.n, &m.0, 1)
    };
    let columna = x.n.crear_ejercito(0, "fundador", 1, sitio, 500, 100_000).unwrap();
    x.ok("admin", Comando::DarCaravanaFundacion { ejercito: columna });
    x.plaza = x.ok("fundador", Comando::Fundar { ejercito: columna, calle: None }).creadas[0];
    let plaza = x.plaza;
    comun::fundador_sale(&mut x.n, plaza);
    x.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: plaza, pausada: true });
    x.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: plaza, nivel: 2 });
    for _ in 0..14 {
        x.ok("admin", Comando::AgrandarZona { asentamiento: plaza });
    }
    for r in [Madera, Piedra, Oro, Trigo] {
        x.ok("admin", Comando::DarRecursos { asentamiento: plaza, recurso: r, cantidad: 300_000 });
    }
    let (en_la_plaza, en_el_campamento) = (Some(Residencia::Asentamiento(plaza as u32)), Some(Residencia::Campamento(0)));
    x.ana = x.heroe("ana", 1, en_la_plaza, Some(Ubicacion::Asentamiento(plaza as u32)));
    x.dora = x.heroe("dora", 1, en_la_plaza, Some(Ubicacion::Asentamiento(plaza as u32)));
    x.beto = x.heroe("beto", 1, en_el_campamento, None);
    x.gus = x.heroe("gus", 2, None, None);
    let ana = x.ana;
    if !sin_tropa {
        x.ok("admin", Comando::DarEscuadra { heroe: ana, tropa: Tropa::Lenadores, cantidad: militar::Reglas::cargar().tropas.tropa(Tropa::Lenadores).unidades });
    }
    let tecnologias: Vec<String> = militar::Reglas::cargar().tropas.iter().map(|d| d.tecnologia.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    for faccion in [1, 2] {
        x.ok("admin", Comando::FijarTecnologias { faccion, tecnologias: tecnologias.clone() });
    }
    for h in [x.beto, x.gus] {
        for (r, c) in [(Oro, 50_000_000), (Madera, 200_000), (Piedra, 200_000)] {
            x.ok("admin", Comando::DarAlmacenPersonal { heroe: h, recurso: r, cantidad: c });
        }
    }
    if pueblo {
        x.pueblo = x.ok("fundador", Comando::MarcarPueblo { asentamiento: plaza, nodo: nodo_cobre }).creadas[0];
        let puerta = x.n.posicion_de_pueblo(x.pueblo).unwrap();
        let t = x.n.ahora();
        let obrera = x.n.crear_ejercito(t, "fundador", 1, puerta, 500, 100_000).unwrap();
        x.ok("admin", Comando::DarSuministro { ejercito: obrera, recurso: Madera, cantidad: 100_000 });
        x.ok("admin", Comando::DarSuministro { ejercito: obrera, recurso: Oro, cantidad: 12_000 });
        let pueblo = x.pueblo;
        x.ok("fundador", Comando::EntregarMateriales { ejercito: obrera, pueblo });
        let asentamiento::pueblos::EstadoPueblo::EnObra { completa_en } = x.n.pueblo(pueblo).unwrap().1.estado else { panic!("debía estar en obra") };
        x.n.avanzar_hasta(completa_en + MIN);
        assert!(x.n.pueblo(pueblo).unwrap().1.activo());
    }
    let ahora = x.n.ahora();
    x.n.avanzar_hasta((ahora / MIN + 1) * MIN + 1_000);
    x.n.foto_ahora();
    x
}

fn ambito(a: &Option<pb::Ambito>) -> String {
    let a = a.as_ref().expect("un ámbito");
    format!("{}:{}", pb::AmbitoTipo::try_from(a.tipo).unwrap().as_str_name().trim_start_matches("AMBITO_"), a.id)
}

fn hola_con(cliente: &str, tipo: TipoCliente, conocidas: &[(&str, u64)]) -> pb::Hola {
    let mut h = hola(&format!("ok:{cliente}"), tipo);
    h.versiones_conocidas.extend(conocidas.iter().map(|(k, v)| ((*k).to_owned(), *v)));
    h
}

fn texto(x: &str) -> Value {
    Value { kind: Some(Kind::StringValue(x.into())) }
}

fn admin(codigo: &str, parametros: &[(&str, &str)]) -> orden::Cuerpo {
    orden::Cuerpo::Administracion(pb::OrdenDeAdministracion { codigo: codigo.into(), parametros: Some(Struct { fields: parametros.iter().map(|(k, v)| ((*k).to_owned(), texto(v))).collect() }) })
}

fn colocar(heroe: u64, sitio: &str) -> orden::Cuerpo {
    admin("colocar_heroe", &[("heroe_id", &ids::heroe(heroe)), ("ubicacion", sitio)])
}

fn s(x: &str) -> String {
    x.into()
}

fn aceptada(r: &pb::ResultadoOrden) {
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32, "{r:?}");
}

async fn pendiente(c: &mut ClientePrueba) -> Vec<ms::Cuerpo> {
    let (previos, r) = dar_todo(c, "barrera", orden::Cuerpo::EstacionarEjercito(pb::OrdenEstacionarEjercito { ejercito_id: "ej-999999".into() })).await;
    assert_eq!(rechazo(&r), "ejercito.desconocido");
    previos
}

fn es_de(d: &pb::Delta, tipo: pb::AmbitoTipo) -> bool {
    d.ambito.as_ref().is_some_and(|a| a.tipo == tipo as i32)
}

fn plaza_de_foto(f: &pb::Foto) -> pb::Asentamiento {
    let plazas: Vec<_> = f.entidades.iter().filter_map(|e| if let Some(pb::entidad::Cuerpo::Asentamiento(a)) = &e.cuerpo { Some(a.clone()) } else { None }).collect();
    assert_eq!(plazas.len(), 1, "una sola plaza en la foto de su ámbito");
    plazas.into_iter().next().unwrap()
}

struct Dentro {
    c: ClientePrueba,
    plaza: pb::Asentamiento,
    pueblos: std::collections::BTreeMap<String, pb::Pueblo>,
    version: u64,
}

struct Recuerdo {
    plaza: pb::Asentamiento,
    pueblos: std::collections::BTreeMap<String, pb::Pueblo>,
    version: u64,
}

impl Dentro {
    async fn entrar(w: &Servicio, cuenta: &str, anterior: Option<&Recuerdo>) -> (Dentro, pb::Bienvenida) {
        let conocidas: Vec<(String, u64)> = anterior.iter().map(|a| (format!("ASENTAMIENTO:{}", a.plaza.id), a.version)).collect();
        let conocidas: Vec<(&str, u64)> = conocidas.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        let mut hola = hola_con(cuenta, TipoCliente::ClienteUnity, &conocidas);
        hola.versiones_interiores_conocidas.extend(anterior.iter().map(|a| (format!("ASENTAMIENTO:{}", a.plaza.id), a.plaza.version_interior)));
        let (c, b, mensajes) = w.conectar(hola).await;
        let mut d = Dentro { c, plaza: anterior.map(|a| a.plaza.clone()).unwrap_or_default(), pueblos: anterior.map(|a| a.pueblos.clone()).unwrap_or_default(), version: anterior.map_or(0, |a| a.version) };
        for m in mensajes {
            match m {
                ms::Cuerpo::Foto(f) if f.ambito.as_ref().is_some_and(|a| a.tipo == pb::AmbitoTipo::AmbitoAsentamiento as i32) => {
                    d.plaza = plaza_de_foto(&f);
                    d.version = f.version;
                    for e in f.entidades {
                        if let Some(pb::entidad::Cuerpo::Pueblo(p)) = e.cuerpo {
                            d.pueblos.insert(p.id.clone(), p);
                        }
                    }
                }
                ms::Cuerpo::Delta(delta) if es_de(&delta, pb::AmbitoTipo::AmbitoAsentamiento) => d.aplicar(&delta),
                _ => {}
            }
        }
        (d, b)
    }

    async fn cerrar(self) -> Recuerdo {
        self.c.cerrar().await;
        Recuerdo { plaza: self.plaza, pueblos: self.pueblos, version: self.version }
    }

    fn aplicar(&mut self, d: &pb::Delta) {
        assert_eq!(d.desde, self.version, "la cadena de versiones del ámbito es contigua: {d:?}");
        for c in &d.cambios {
            let Some(pb::Entidad { cuerpo }) = &c.datos else {
                if c.entidad == pb::TipoEntidad::Pueblo as i32 {
                    self.pueblos.remove(&c.id);
                }
                continue;
            };
            match cuerpo {
                Some(pb::entidad::Cuerpo::Asentamiento(a)) if c.reemplaza => self.plaza = a.clone(),
                Some(pb::entidad::Cuerpo::Asentamiento(a)) => interior::aplicar(&mut self.plaza, a, &c.campos),
                Some(pb::entidad::Cuerpo::Pueblo(p)) => {
                    self.pueblos.insert(p.id.clone(), p.clone());
                }
                otro => panic!("el ámbito de la plaza no lleva {otro:?}"),
            }
        }
        self.version = d.hasta;
    }

    async fn dar(&mut self, peticion: &str, cuerpo: orden::Cuerpo) -> (Vec<pb::Delta>, pb::ResultadoOrden) {
        let (previos, r) = dar_todo(&mut self.c, peticion, cuerpo).await;
        let deltas: Vec<pb::Delta> = previos.into_iter().filter_map(|m| if let ms::Cuerpo::Delta(d) = m { Some(d) } else { None }).filter(|d| es_de(d, pb::AmbitoTipo::AmbitoAsentamiento)).collect();
        deltas.iter().for_each(|d| self.aplicar(d));
        (deltas, r)
    }

    async fn al_dia(&mut self) -> Vec<pb::Delta> {
        let mut deltas = Vec::new();
        for m in pendiente(&mut self.c).await {
            match m {
                ms::Cuerpo::Delta(d) if es_de(&d, pb::AmbitoTipo::AmbitoAsentamiento) => {
                    self.aplicar(&d);
                    deltas.push(d);
                }
                ms::Cuerpo::Delta(_) | ms::Cuerpo::Foto(_) | ms::Cuerpo::Revocado(_) => {}
                otro => panic!("llegó {otro:?}"),
            }
        }
        deltas
    }
}

async fn pausar(admin_c: &mut ClientePrueba) {
    let (_, r) = dar(admin_c, "pausa", orden::Cuerpo::ControlarReloj(pb::OrdenControlarReloj { accion: "pausar".into(), factor_milesimas: None, hasta_ms: None })).await;
    aceptada(&r);
}

async fn avanzar_hasta(admin_c: &mut ClientePrueba, peticion: &str, t: Instante) {
    let (_, r) = dar(admin_c, peticion, orden::Cuerpo::ControlarReloj(pb::OrdenControlarReloj { accion: "avanzar_hasta".into(), factor_milesimas: None, hasta_ms: Some(t) })).await;
    aceptada(&r);
}

fn proximo_paso(n: &Nucleo, plaza: u64) -> Instante {
    let fundado = n.estado().asentamientos[&plaza].fundado_en;
    fundado + ((n.ahora() - fundado) / MIN + 1) * MIN
}

fn existencia<'a>(a: &'a pb::Asentamiento, recurso: &str) -> &'a pb::Ritmo {
    a.almacen[recurso].cantidad.as_ref().unwrap_or_else(|| panic!("sin cantidad de {recurso}"))
}

fn edificio<'a>(a: &'a pb::Asentamiento, id: &str) -> &'a pb::Edificio {
    a.edificios.iter().find(|e| e.id == id).unwrap_or_else(|| panic!("la plaza no tiene {id}"))
}

fn iguales(esperada: &pb::Asentamiento, recibida: &pb::Asentamiento, que: &str) {
    let diferencias = interior::mascara(recibida, esperada).map(|(campos, _)| campos);
    assert!(diferencias.is_none(), "{que}: la plaza difiere en {diferencias:?}");
}

fn proyeccion(n: &Nucleo, plaza: u64) -> pb::Asentamiento {
    interior::asentamiento(n, plaza).expect("la plaza existe")
}

#[tokio::test]
async fn la_foto_de_la_plaza_trae_su_interior_entero_y_es_la_proyeccion_del_nucleo() {
    let m = con_mundo!();
    let x = aldea(m);
    let (plaza, as_) = (x.plaza, ids::asentamiento(x.plaza));
    let (h_ana, h_dora) = (ids::heroe(x.ana), ids::heroe(x.dora));
    let h_fundador = ids::heroe(x.n.estado().militar.residentes_de(plaza).next().expect("el fundador reside").heroe.id);
    let w = arrancar_con(x.n).await;
    let (ana, b) = Dentro::entrar(&w, "ana", None).await;
    assert_eq!(ana.plaza.id, as_);
    let p = &ana.plaza;

    assert_eq!(p.almacen.len(), asentamiento::recurso::N);
    assert!(p.almacen.values().all(|e| e.cantidad.as_ref().is_some_and(|c| c.en_escalones) && e.capacidad > 0));
    assert_eq!(existencia(p, "madera").maximo, Some(p.almacen["madera"].capacidad), "el contador no pasa de la capacidad");
    let pob = p.poblacion.as_ref().unwrap();
    for r in [&pob.pesants, &pob.artesanos, &pob.nobleza] {
        let r = r.as_ref().unwrap();
        assert!(r.en_escalones && r.valor_en_t0 % 1_000 == 0, "la población es entera: {r:?}");
    }
    assert!(pob.pesants.as_ref().unwrap().valor_en_t0 > 0);
    assert!(!pob.en_recuperacion);
    assert!(p.nutricion.as_ref().unwrap().en_escalones && p.medidor_mantenimiento.as_ref().unwrap().en_escalones);

    assert!(p.edificios.len() >= 5, "el Centro Urbano, las viviendas y la granja de la fundación");
    assert!(p.edificios.iter().all(|e| e.id.starts_with(&format!("ed-{plaza}-")) && e.posicion.is_some() && e.ancho > 0 && e.alto > 0));
    assert!(p.edificios.iter().any(|e| e.tipo == "centroUrbano" && e.estado == pb::EstadoEdificio::EdificioActivo as i32));
    let t = p.trazado.as_ref().unwrap();
    assert_eq!((t.layout_version, t.unidades_por_celda), (trazado::LAYOUT_VERSION, trazado::CELDA_UL as u32));
    assert!(t.radio_ul > 0 && !t.calles.is_empty());
    assert!(p.recintos.is_empty() && p.ascenso.is_none() && p.decisiones.is_empty() && !p.via_rapida);
    assert_eq!(p.decisiones_elegibles.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), ["compacta", "plazas_mayores", "gremial", "caminera", "cosecha", "recaudacion"]);

    assert_eq!(p.casas_compradas, [h_fundador, h_ana.clone(), h_dora.clone()]);
    assert_eq!(p.presentes_ids, [h_ana.clone(), h_dora.clone()]);
    assert_eq!(p.puerta_cerrada_a, [pb::GrupoPuerta::GrupoNeutrales as i32, pb::GrupoPuerta::GrupoEnemigos as i32]);
    let cargos = p.cargos.as_ref().expect("los cargos viajan en el interior");
    assert_eq!((cargos.gobernador_id.as_ref(), cargos.tesorero_id.as_ref(), cargos.maestro_obras_id.as_ref(), cargos.general_id.as_ref()), (Some(&h_ana), Some(&h_ana), Some(&h_dora), None));
    assert!(p.guarnicion_ids.is_empty() && p.caravanas_aparcadas_ids.is_empty() && p.flota_ids.is_empty() && p.batalla_id.is_none());
    assert!(b.ambitos.iter().any(|a| ambito(&a.ambito) == format!("ASENTAMIENTO:{as_}") && a.decision == D::ReanudaConFoto as i32));

    let n = w.parar().await;
    iguales(&proyeccion(&n, plaza), &ana.plaza, "la foto");
    assert_eq!(ana.plaza.cupo_guarnicion, u32::try_from(n.cupo_de_guarnicion(plaza).unwrap()).unwrap(), "el cupo de guarnición del nivel");
}

#[tokio::test]
async fn el_paso_de_minuto_manda_solo_lo_que_cambia_con_su_mascara_y_la_tendencia_es_el_neto_del_paso() {
    let m = con_mundo!();
    let x = aldea(m);
    let (plaza, as_) = (x.plaza, ids::asentamiento(x.plaza));
    let paso = proximo_paso(&x.n, plaza);
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    pausar(&mut admin_c).await;
    let (mut ana, _) = Dentro::entrar(&w, "ana", None).await;
    let antes = ana.plaza.clone();

    avanzar_hasta(&mut admin_c, "m1", paso).await;
    let deltas = ana.al_dia().await;
    assert_eq!(deltas.len(), 1, "una delta por paso");
    let cambio = &deltas[0].cambios[0];
    assert_eq!((cambio.id.as_str(), cambio.reemplaza), (as_.as_str(), false));
    assert_eq!(cambio.campos[..2], ["version", "version_interior"]);
    assert_eq!(ana.plaza.version_interior, antes.version_interior + 1);
    assert_eq!(ana.plaza.version, antes.version, "la ficha de la plaza no cambió: la versión de la plaza es la del mundo en que cambió por última vez");
    let permitidos = ["version", "version_interior", "almacen", "poblacion", "nutricion", "medidor_mantenimiento", "racha_mantenimiento_sano", "insolvencia_ascenso", "comida_poblacion", "comida_guarnicion", "necesidad_poblacion", "necesidad_guarnicion", "saciedad", "orden_publico"];
    assert!(cambio.campos.iter().all(|c| permitidos.contains(&c.as_str())), "solo el almacén y la población, no la ciudad: {:?}", cambio.campos);
    assert!(cambio.campos.iter().any(|c| c == "almacen"));
    let datos = match cambio.datos.as_ref().unwrap().cuerpo.as_ref().unwrap() {
        pb::entidad::Cuerpo::Asentamiento(a) => a,
        otro => panic!("{otro:?}"),
    };
    assert!(datos.edificios.is_empty() && datos.trazado.is_none() && datos.zona.is_empty() && datos.recintos.is_empty(), "lo que no cambia no viaja");

    let mut algo_cambio = false;
    for (r, e) in &ana.plaza.almacen {
        let (antes_r, ahora_r) = (antes.almacen[r].cantidad.as_ref().unwrap(), e.cantidad.as_ref().unwrap());
        assert!(ahora_r.en_escalones);
        assert_eq!(ahora_r.valor_en_t0 % 1_000, 0, "el almacén se ve en unidades enteras: {r}");
        assert!((ahora_r.valor_en_t0 - antes_r.valor_en_t0 - ahora_r.por_minuto).abs() < 1_000, "tendencia de {r}: {} contra {}", ahora_r.por_minuto, ahora_r.valor_en_t0 - antes_r.valor_en_t0);
        algo_cambio |= ahora_r.por_minuto != 0;
    }
    assert!(algo_cambio, "la granja produce y la población come");
    let (pa, pn) = (antes.poblacion.as_ref().unwrap(), ana.plaza.poblacion.as_ref().unwrap());
    for (a, n) in [(&pa.pesants, &pn.pesants), (&pa.artesanos, &pn.artesanos), (&pa.nobleza, &pn.nobleza)] {
        let (a, n) = (a.as_ref().unwrap(), n.as_ref().unwrap());
        assert_eq!(n.valor_en_t0 - a.valor_en_t0, n.por_minuto, "tendencia de la población");
        assert_eq!(n.valor_en_t0 % 1_000, 0);
    }

    let antes = ana.plaza.clone();
    avanzar_hasta(&mut admin_c, "m2", paso + MIN).await;
    assert_eq!(ana.al_dia().await.len(), 1);
    for (r, e) in &ana.plaza.almacen {
        let (a, n) = (antes.almacen[r].cantidad.as_ref().unwrap(), e.cantidad.as_ref().unwrap());
        assert!((n.valor_en_t0 - a.valor_en_t0 - n.por_minuto).abs() < 1_000, "tendencia de {r} en el segundo paso: lo exacto contra el salto de las unidades enteras");
    }
    assert_eq!(ana.plaza.version_interior, antes.version_interior + 1);
    let n = w.parar().await;
    iguales(&proyeccion(&n, plaza), &ana.plaza, "plaza");
    assert_eq!(ana.plaza.version_interior, n.version_interior(plaza).unwrap());
    assert_eq!(n.estado().asentamientos[&plaza].economia.tendencia.almacen[Trigo.indice()], existencia(&ana.plaza, "trigo").por_minuto, "la tendencia que viaja es la guardada");
}


#[test]
fn la_cesta_del_ultimo_minuto_viaja_con_la_poblacion() {
    let m = con_mundo!();
    let x = aldea(m);
    let (n, _dir) = comun::mercenarios::retocado(m, &x.n, |s| s.asentamientos.get_mut(&x.plaza).unwrap().economia.poblacion.cesta = vec![(Carne, 1_000, 600_000), (Pan, 2_000, 1_000_000)]);
    let cesta = proyeccion(&n, x.plaza).poblacion.unwrap().cesta;
    assert_eq!(cesta, [("carne".to_owned(), 600_000), ("pan".to_owned(), 1_000_000)].into());
}

#[tokio::test]
async fn el_almacen_local_del_pueblo_se_refresca_en_el_paso_de_minuto_por_el_interior_de_la_plaza() {
    let m = con_mundo!();
    let x = aldea_con(m, Opc { pueblo: true, sin_tropa: true, ..Default::default() });
    let (plaza, pueblo) = (x.plaza, x.pueblo);
    let (as_, pueblo_id, paso) = (ids::asentamiento(plaza), ids::pueblo(pueblo), proximo_paso(&x.n, plaza));
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    pausar(&mut admin_c).await;
    let (mut ana, _) = Dentro::entrar(&w, "ana", None).await;
    assert_eq!(ana.pueblos.len(), 1, "el pueblo viene en la foto de la plaza: {:?}", ana.pueblos.keys());
    assert_eq!(ana.pueblos[&pueblo_id].asentamiento_madre_id, as_);
    assert_eq!(ana.pueblos[&pueblo_id].version_interior, ana.plaza.version_interior);
    let almacen = |c: &Dentro| c.pueblos[&pueblo_id].almacen_local.as_ref().unwrap().cantidad.as_ref().unwrap().valor_en_t0;
    let (inicial, version_inicial) = (almacen(&ana), ana.plaza.version_interior);

    for (i, k) in [paso, paso + MIN, paso + 2 * MIN].into_iter().enumerate() {
        avanzar_hasta(&mut admin_c, &format!("m{i}"), k).await;
        let mut de_plaza = 0;
        for m in pendiente(&mut ana.c).await {
            let ms::Cuerpo::Delta(d) = m else { continue };
            if es_de(&d, pb::AmbitoTipo::AmbitoAsentamiento) {
                assert!(d.cambios.iter().any(|c| c.entidad == pb::TipoEntidad::Pueblo as i32 && c.id == pueblo_id), "el pueblo viaja con el interior: {:?}", d.cambios.iter().map(|c| (c.entidad, &c.id)).collect::<Vec<_>>());
                ana.aplicar(&d);
                de_plaza += 1;
            } else if es_de(&d, pb::AmbitoTipo::AmbitoFaccion) {
                assert!(d.cambios.iter().all(|c| c.entidad != pb::TipoEntidad::Pueblo as i32), "a la Facción no le llega el almacén local por minuto");
            }
        }
        assert_eq!(de_plaza, 1, "una delta de la plaza por paso");
        assert_eq!(ana.pueblos[&pueblo_id].version_interior, version_inicial + i as u64 + 1, "el pueblo lleva la secuencia de su plaza en el paso {i}");
    }
    assert!(almacen(&ana) > inicial, "el pueblo extrae: {inicial} -> {}", almacen(&ana));
    let n = w.parar().await;
    let (_, real) = n.pueblo(pueblo).unwrap();
    assert_eq!(ana.pueblos[&pueblo_id], nucleo::proyeccion::propios::pueblo(&n, plaza, real), "foto + deltas = el pueblo del núcleo");
}

#[tokio::test]
async fn quien_esta_dentro_del_pueblo_y_es_de_su_faccion_recibe_el_almacen_local_por_minuto() {
    let m = con_mundo!();
    let mut x = aldea_con(m, Opc { pueblo: true, sin_tropa: true, ..Default::default() });
    let (plaza, pueblo) = (x.plaza, x.pueblo);
    let pueblo_id = ids::pueblo(pueblo);
    x.ok("admin", comun::acceso(plaza, true, true, false));
    let puerta = x.n.posicion_de_pueblo(pueblo).unwrap();
    for (cuenta, f) in [("lia", 1), ("eno", 3)] {
        let t = x.n.ahora();
        let col = x.n.crear_ejercito(t, cuenta, f, puerta, 500, 100_000).unwrap();
        let heroe = x.n.ejercito(col).unwrap().columna.lider;
        x.ok(cuenta, Comando::EntrarEnPueblo { pueblo, heroe });
    }
    let paso = proximo_paso(&x.n, plaza);
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    pausar(&mut admin_c).await;
    let (mut lia_c, _, _) = w.conectar(hola_con("lia", TipoCliente::ClienteUnity, &[])).await;
    let (mut eno_c, _, _) = w.conectar(hola_con("eno", TipoCliente::ClienteUnity, &[])).await;
    let pueblos = |ms: &[ms::Cuerpo]| -> Vec<pb::Pueblo> {
        ms.iter()
            .filter_map(|m| if let ms::Cuerpo::Delta(d) = m { Some(d) } else { None })
            .filter(|d| es_de(d, pb::AmbitoTipo::AmbitoFaccion))
            .flat_map(|d| d.cambios.iter())
            .filter(|c| c.entidad == pb::TipoEntidad::Pueblo as i32 && c.id == pueblo_id)
            .filter_map(|c| if let Some(pb::entidad::Cuerpo::Pueblo(p)) = c.datos.as_ref().and_then(|e| e.cuerpo.clone()) { Some(p) } else { None })
            .collect()
    };
    pendiente(&mut lia_c).await;
    pendiente(&mut eno_c).await;
    let mut antes = 0;
    for (i, k) in [paso, paso + MIN, paso + 2 * MIN].into_iter().enumerate() {
        avanzar_hasta(&mut admin_c, &format!("m{i}"), k).await;
        let de_lia = pueblos(&pendiente(&mut lia_c).await);
        assert_eq!(de_lia.len(), 1, "un pueblo por paso en su FACCION (paso {i})");
        assert!(de_lia[0].version_interior > antes, "con la secuencia de la madre de ese paso");
        antes = de_lia[0].version_interior;
        assert!(pueblos(&pendiente(&mut eno_c).await).is_empty(), "a quien no es de la Facción no le llega");
    }
    let n = w.parar().await;
    let (_, real) = n.pueblo(pueblo).unwrap();
    assert_eq!(antes, nucleo::proyeccion::propios::pueblo(&n, plaza, real).version_interior);
}

#[tokio::test]
async fn desde_fuera_quien_es_de_su_faccion_ve_el_almacen_y_lo_de_dentro_de_su_plaza_y_se_le_renueva_por_minuto() {
    let m = con_mundo!();
    let mut x = aldea_con(m, Opc { pueblo: true, sin_tropa: true, ..Default::default() });
    let plaza = x.plaza;
    let as_ = ids::asentamiento(plaza);
    let puerta = x.n.posicion_de_pueblo(x.pueblo).unwrap();
    for (cuenta, f) in [("lia", 1), ("eno", 3)] {
        let t = x.n.ahora();
        x.n.crear_ejercito(t, cuenta, f, puerta, 500, 100_000).unwrap();
    }
    assert_eq!(x.n.estado().asentamientos[&plaza].faccion, 1);
    x.ok("admin", Comando::ElegirDecision { asentamiento: plaza, decision: "compacta".into() });
    let paso = proximo_paso(&x.n, plaza);
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    pausar(&mut admin_c).await;
    let (mut lia_c, _, fotos) = w.conectar(hola_con("lia", TipoCliente::ClienteUnity, &[])).await;
    let (mut eno_c, _, _) = w.conectar(hola_con("eno", TipoCliente::ClienteUnity, &[])).await;
    let de_la_plaza = |ms: &[ms::Cuerpo]| -> Vec<(pb::Asentamiento, Vec<String>)> {
        ms.iter()
            .filter_map(|m| if let ms::Cuerpo::Delta(d) = m { Some(d) } else { None })
            .filter(|d| es_de(d, pb::AmbitoTipo::AmbitoFaccion))
            .flat_map(|d| d.cambios.iter())
            .filter(|c| c.entidad == pb::TipoEntidad::Asentamiento as i32 && c.id == as_)
            .filter_map(|c| if let Some(pb::entidad::Cuerpo::Asentamiento(p)) = c.datos.as_ref().and_then(|e| e.cuerpo.clone()) { Some((p, c.campos.clone())) } else { None })
            .collect()
    };
    let foto = fotos
        .iter()
        .filter_map(|m| if let ms::Cuerpo::Foto(f) = m { Some(f) } else { None })
        .find(|f| f.ambito.as_ref().is_some_and(|a| a.tipo == pb::AmbitoTipo::AmbitoFaccion as i32))
        .expect("la foto de su FACCION");
    let en_la_foto = foto.entidades.iter().find_map(|e| if let Some(pb::entidad::Cuerpo::Asentamiento(p)) = &e.cuerpo { (p.id == as_).then(|| p.clone()) } else { None }).expect("su plaza en la foto");
    assert!(!en_la_foto.almacen.is_empty() && en_la_foto.poblacion.is_some() && !en_la_foto.edificios.is_empty(), "la foto lleva el almacén, la población y los edificios");
    assert!(en_la_foto.trazado.is_none() && en_la_foto.presentes_ids.is_empty(), "y no el trazado ni quién está dentro");
    pendiente(&mut lia_c).await;
    pendiente(&mut eno_c).await;
    let mascara: Vec<String> = ["version"].into_iter().chain(nucleo::proyeccion::propios::CAMPOS_DE_PLAZA_PROPIA).map(str::to_owned).collect();
    let mut antes = en_la_foto.version_interior;
    for (i, k) in [paso, paso + MIN].into_iter().enumerate() {
        avanzar_hasta(&mut admin_c, &format!("m{i}"), k).await;
        let de_lia = de_la_plaza(&pendiente(&mut lia_c).await);
        if i == 0 {
            let (p, campos) = de_lia.iter().find(|(_, c)| *c == mascara).unwrap_or_else(|| panic!("el primer paso le llega con la máscara de la plaza propia: {:?}", de_lia.iter().map(|x| &x.1).collect::<Vec<_>>()));
            assert!(p.version_interior > antes, "con la secuencia interior de ese paso");
            assert!(!p.almacen.is_empty() && campos.contains(&"almacen".to_owned()));
            antes = p.version_interior;
        }
        for (p, campos) in &de_lia[(i == 0) as usize..] {
            assert!(campos[..2] == ["version", "version_interior"] && campos.iter().all(|c| mascara.contains(c)), "solo campos de la plaza propia: {campos:?}");
            assert!(p.version_interior > antes);
            antes = p.version_interior;
        }
        assert!(de_la_plaza(&pendiente(&mut eno_c).await).is_empty(), "a quien no es de la Facción no le llega");
    }
    let n = w.parar().await;
    let dentro = interior::asentamiento(&n, plaza).unwrap();
    assert!(antes <= dentro.version_interior);
    let propia = nucleo::proyeccion::propios::plaza_propia(&n, plaza, pb::Asentamiento::default());
    assert!(!dentro.decisiones.is_empty());
    assert_eq!(
        (propia.almacen, propia.edificios, propia.guarnicion, propia.decisiones, propia.ultima_caravana_creada_en_ms),
        (dentro.almacen, dentro.edificios, dentro.guarnicion, dentro.decisiones, dentro.ultima_caravana_creada_en_ms),
        "lo que se ve desde fuera es lo de dentro"
    );
}

#[tokio::test]
async fn una_obra_termina_en_su_instante_con_la_cola_y_la_mejora_y_el_recinto_viajan_con_su_mascara() {
    let m = con_mundo!();
    let mut x = aldea(m);
    let plaza = x.plaza;
    let granero = x.ok("admin", Comando::AnadirEdificio { asentamiento: plaza, tipo: Tipo::Granero }).creadas[0] as u32;
    let listo = x.n.economia(plaza).unwrap().edificio(granero).unwrap().completa_en.expect("en obra");
    x.n.avanzar_hasta((listo / MIN + 1) * MIN + 1_000);
    assert!(x.n.economia(plaza).unwrap().edificio(granero).unwrap().activo());
    x.n.foto_ahora();
    let (plaza, as_) = (x.plaza, ids::asentamiento(x.plaza));
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    pausar(&mut admin_c).await;
    let (mut ana, _) = Dentro::entrar(&w, "ana", None).await;
    let (mut dora, _) = Dentro::entrar(&w, "dora", None).await;

    let granja = ana.plaza.edificios.iter().find(|e| e.tipo == "granero").expect("el granero").clone();
    assert!(granja.mejora.is_none(), "con la auto-construcción apagada el granero no se mejora solo");
    let (_, r) = ana.dar("o0", orden::Cuerpo::MejorarEdificioAhora(pb::OrdenMejorarEdificioAhora { asentamiento_id: as_.clone(), cargo: s("gobernador"), edificio_id: granja.id.clone() })).await;
    aceptada(&r);
    let granja = edificio(&ana.plaza, &granja.id).clone();
    let mejora = granja.mejora.expect("el granero se mejora a mano");
    dora.al_dia().await;
    assert_eq!(mejora.nivel_objetivo, granja.nivel_interno.unwrap() + 1);
    let (deltas, r) = ana.dar("o1", orden::Cuerpo::AnadirEdificioManualmente(pb::OrdenAnadirEdificioManualmente { asentamiento_id: as_.clone(), cargo: s("gobernador"), tipo: s("vivienda") })).await;
    aceptada(&r);
    let id = r.creadas[0].id.clone();
    assert!(!deltas.is_empty());
    let nueva = edificio(&ana.plaza, &id).clone();
    assert_eq!(nueva.estado, pb::EstadoEdificio::EdificioEnConstruccion as i32);
    let fin_vivienda = nueva.completa_en_ms.expect("una obra en marcha lleva su fin exacto");
    let campos: Vec<&String> = deltas.iter().flat_map(|d| d.cambios.iter().flat_map(|c| &c.campos)).collect();
    assert!(campos.iter().any(|c| *c == "edificios"));
    assert_eq!(dora.al_dia().await.len(), deltas.len(), "el otro de dentro recibe lo mismo");
    iguales(&ana.plaza, &dora.plaza, "la plaza de dora");

    let mut citas = [("vivienda", fin_vivienda), ("mejora", mejora.completa_en_ms)];
    citas.sort_by_key(|c| c.1);
    for (que, t) in citas {
        avanzar_hasta(&mut admin_c, &format!("{que}-antes"), t - 1).await;
        ana.al_dia().await;
        let en_curso = if que == "vivienda" { edificio(&ana.plaza, &id).completa_en_ms.is_some() } else { edificio(&ana.plaza, &granja.id).mejora.is_some() };
        assert!(en_curso, "un milisegundo antes de {que} sigue en curso");
        avanzar_hasta(&mut admin_c, &format!("{que}-fin"), t).await;
        ana.al_dia().await;
        if que == "vivienda" {
            assert_eq!(edificio(&ana.plaza, &id).estado, pb::EstadoEdificio::EdificioActivo as i32);
            assert!(edificio(&ana.plaza, &id).completa_en_ms.is_none());
                } else {
            let g = edificio(&ana.plaza, &granja.id);
            assert_eq!(g.nivel_interno, Some(mejora.nivel_objetivo));
            assert!(g.mejora.is_none(), "{:?}", g.mejora);
        }
    }

    let (deltas, r) = ana.dar("o3", orden::Cuerpo::ComprometerRecinto(pb::OrdenComprometerRecinto { asentamiento_id: as_.clone(), cargo: s("gobernador"), nivel: s("1") })).await;
    aceptada(&r);
    assert!(deltas.iter().flat_map(|d| d.cambios.iter().flat_map(|c| &c.campos)).any(|c| c == "recintos"));
    let r1 = ana.plaza.recintos[0].clone();
    assert_eq!((r1.id.as_str(), r1.nivel), (format!("recinto-{plaza}-1").as_str(), 1));
    assert!(!r1.celdas.is_empty() && r1.avance < r1.celdas.len() as u32);
    let siguiente = r1.siguiente_celda_en_ms.expect("la primera celda tiene su cita");
    avanzar_hasta(&mut admin_c, "f3", siguiente).await;
    ana.al_dia().await;
    assert!(ana.plaza.recintos[0].avance > r1.avance, "la celda se levantó en su instante");

    dora.al_dia().await;
    let n = w.parar().await;
    assert_eq!((ana.plaza.clone(), dora.plaza), (proyeccion(&n, plaza), proyeccion(&n, plaza)));
}


#[test]
fn con_las_mismas_ordenes_la_version_y_el_hash_son_los_mismos_con_sesiones_y_sin_ellas() {
    let m = con_mundo!();
    let sin_tropa = || aldea_con(m, Opc { sin_tropa: true, ..Default::default() });
    let (mut sin, mut con) = (sin_tropa(), sin_tropa());
    con.n.seguir_pertenencias();
    assert_eq!((sin.n.version(), sin.n.hash_estado()), (con.n.version(), con.n.hash_estado()), "partida igual");
    let (plaza, ana) = (sin.plaza, sin.ana);
    for paso in 1..=12 {
        for x in [&mut sin, &mut con] {
            let t = x.n.ahora() + 20_000;
            x.n.avanzar_hasta(t);
            match paso {
                2 => drop(x.ok("admin", Comando::ColocarHeroe { heroe: ana, ubicacion: Ubicacion::Mercenarios(0) })),
                3 => drop(x.ok("admin", Comando::ColocarHeroe { heroe: ana, ubicacion: Ubicacion::Asentamiento(plaza as u32) })),
                5 => drop(x.ok("admin", Comando::DarRecursos { asentamiento: plaza, recurso: Trigo, cantidad: 50_000 })),
                7 => drop(x.ok("ana", Comando::AnadirEdificio { asentamiento: plaza, tipo: Tipo::Vivienda })),
                _ => {}
            }
            x.n.avanzar_hasta(x.n.ahora() + MIN);
        }
        assert_eq!((sin.n.version(), sin.n.hash_estado()), (con.n.version(), con.n.hash_estado()), "tras el paso {paso}");
        assert_eq!(sin.n.version_interior(plaza), con.n.version_interior(plaza));
    }
    assert!(sin.n.version_interior(plaza).unwrap() >= 12 && sin.n.version() < 12 + 60, "versión {}", sin.n.version());
}

#[tokio::test]
async fn la_decision_la_guarnicion_el_visitante_y_el_acceso_que_expulsa_viajan_a_quien_esta_dentro_y_a_nadie_mas() {
    let m = con_mundo!();
    let x = aldea(m);
    let (plaza, as_) = (x.plaza, ids::asentamiento(x.plaza));
    let (h_ana, h_dora, h_gus) = (ids::heroe(x.ana), ids::heroe(x.dora), ids::heroe(x.gus));
    let (ana_id, gus_id) = (x.ana, x.gus);
    let escuadra = ids::escuadra(x.n.heroe(ana_id).unwrap().heroe.escuadras[0].id);
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    pausar(&mut admin_c).await;
    let (mut ana, _) = Dentro::entrar(&w, "ana", None).await;
    let (mut gus, _, _) = w.conectar(hola_con("gus", TipoCliente::ClienteUnity, &[])).await;
    let (mut beto, _, _) = w.conectar(hola_con("beto", TipoCliente::ClienteUnity, &[])).await;

    let (_, r) = ana.dar("p1", orden::Cuerpo::ElegirDecision(pb::OrdenElegirDecision { asentamiento_id: as_.clone(), decision_id: s("caminera") })).await;
    aceptada(&r);
    ana.al_dia().await;
    let tomada = ana.plaza.decisiones[0].clone();
    assert_eq!((tomada.id.as_str(), tomada.nivel), ("caminera", 1));
    assert_eq!(tomada.gana.iter().map(|(k, v)| (k.as_str(), *v)).collect::<Vec<_>>(), [("factorEspacioComercio", 250_000)]);
    assert_eq!(tomada.paga.iter().map(|(k, v)| (k.as_str(), *v)).collect::<Vec<_>>(), [("factorCosteMuralla", 300_000), ("factorTiempoMuralla", 300_000)]);
    assert!(ana.plaza.decisiones_elegibles.iter().all(|d| d.nivel > 1), "la del nivel 1 ya está tomada");

    assert_eq!(ana.plaza.cupo_guarnicion, 0);
    let (_, r) = ana.dar("b1", orden::Cuerpo::AnadirEdificioManualmente(pb::OrdenAnadirEdificioManualmente { asentamiento_id: as_.clone(), cargo: s("gobernador"), tipo: s("barracon") })).await;
    aceptada(&r);
    let fin = edificio(&ana.plaza, &r.creadas[0].id).completa_en_ms.expect("el Barracón se está construyendo");
    avanzar_hasta(&mut admin_c, "b2", fin).await;
    ana.al_dia().await;
    assert!(ana.plaza.cupo_guarnicion > 0, "el Barracón da cupo de guarnición");

    let (_, r) = ana.dar("g1", orden::Cuerpo::AsignarGuarnicion(pb::OrdenAsignarGuarnicion { squad_id: escuadra.clone() })).await;
    aceptada(&r);
    ana.al_dia().await;
    assert_eq!(ana.plaza.guarnicion_ids, std::slice::from_ref(&escuadra));
    let (_, r) = ana.dar("g2", orden::Cuerpo::RetirarGuarnicion(pb::OrdenRetirarGuarnicion { squad_id: escuadra.clone() })).await;
    aceptada(&r);
    ana.al_dia().await;
    assert!(ana.plaza.guarnicion_ids.is_empty());

    let (_, r) = dar(&mut admin_c, "v1", colocar(gus_id, &as_)).await;
    aceptada(&r);
    ana.al_dia().await;
    assert_eq!(ana.plaza.presentes_ids, [h_ana.clone(), h_dora, h_gus.clone()]);
    assert!(!ana.plaza.casas_compradas.contains(&h_gus), "visita, no reside");
    let (_, r) = dar(&mut gus, "v2", orden::Cuerpo::SalirDeAsentamiento(pb::OrdenSalirDeAsentamiento { asentamiento_id: as_.clone(), heroe_id: h_gus.clone() })).await;
    aceptada(&r);
    ana.al_dia().await;
    assert!(!ana.plaza.presentes_ids.contains(&h_gus), "se fue");

    let (_, r) = ana.dar("a0", orden::Cuerpo::FijarPuerta(pb::OrdenFijarPuerta { asentamiento_id: as_.clone(), heroe_id: h_ana.clone(), cerrada_a: vec![s("enemigos")] })).await;
    aceptada(&r);
    let (_, r) = dar(&mut gus, "v3", orden::Cuerpo::EntrarEnAsentamiento(pb::OrdenEntrarEnAsentamiento { asentamiento_id: as_.clone(), heroe_id: h_gus.clone() })).await;
    aceptada(&r);
    ana.al_dia().await;
    assert!(ana.plaza.presentes_ids.contains(&h_gus));
    let (deltas, r) = ana.dar("a1", orden::Cuerpo::FijarPuerta(pb::OrdenFijarPuerta { asentamiento_id: as_.clone(), heroe_id: h_ana.clone(), cerrada_a: vec![s("neutrales"), s("enemigos")] })).await;
    aceptada(&r);
    assert_eq!(ana.plaza.puerta_cerrada_a, [pb::GrupoPuerta::GrupoNeutrales as i32, pb::GrupoPuerta::GrupoEnemigos as i32]);
    assert!(!ana.plaza.presentes_ids.contains(&h_gus), "la puerta cerrada lo expulsó");
    assert!(!deltas.is_empty());

    for (c, de_la_faccion) in [(&mut gus, false), (&mut beto, true)] {
        for m in pendiente(c).await {
            match m {
                ms::Cuerpo::Delta(d) => {
                    assert!(!es_de(&d, pb::AmbitoTipo::AmbitoAsentamiento), "una delta de la plaza llegó a quien no está dentro");
                    for cambio in &d.cambios {
                        if let Some(pb::entidad::Cuerpo::Asentamiento(a)) = cambio.datos.as_ref().and_then(|e| e.cuerpo.as_ref()) {
                            assert!(a.presentes_ids.is_empty() && a.trazado.is_none() && a.puerta_cerrada_a.is_empty(), "nunca lo que es solo de dentro");
                            assert!(de_la_faccion || (a.almacen.is_empty() && a.edificios.is_empty()), "a otra Facción, solo la ficha");
                        }
                    }
                }
                ms::Cuerpo::Foto(f) => assert!(!es_de_foto(&f, pb::AmbitoTipo::AmbitoAsentamiento)),
                _ => {}
            }
        }
    }
    let n = w.parar().await;
    iguales(&proyeccion(&n, plaza), &ana.plaza, "plaza");
}

fn es_de_foto(f: &pb::Foto, tipo: pb::AmbitoTipo) -> bool {
    f.ambito.as_ref().is_some_and(|a| a.tipo == tipo as i32)
}

fn campamento_de_foto(f: &pb::Foto) -> pb::CampamentoMercenarios {
    let v: Vec<_> = f.entidades.iter().filter_map(|e| if let Some(pb::entidad::Cuerpo::CampamentoMercenarios(c)) = &e.cuerpo { Some(c.clone()) } else { None }).collect();
    assert_eq!(v.len(), 1, "un solo campamento en la foto de su ámbito");
    v.into_iter().next().unwrap()
}

fn campamento_de(mensajes: &[ms::Cuerpo], antes: Option<&pb::CampamentoMercenarios>) -> Option<pb::CampamentoMercenarios> {
    let (mut c, mut cambio) = (antes.cloned(), false);
    for m in mensajes {
        match m {
            ms::Cuerpo::Foto(f) if es_de_foto(f, pb::AmbitoTipo::AmbitoCampamento) => (c, cambio) = (Some(campamento_de_foto(f)), true),
            ms::Cuerpo::Delta(d) if es_de(d, pb::AmbitoTipo::AmbitoCampamento) => {
                for x in &d.cambios {
                    let Some(pb::entidad::Cuerpo::CampamentoMercenarios(datos)) = x.datos.as_ref().and_then(|e| e.cuerpo.as_ref()) else { continue };
                    if x.reemplaza {
                        c = Some(datos.clone());
                    } else {
                        assert!(x.campos.len() > 1 && x.campos[0] == "version", "parcial con su máscara: {:?}", x.campos);
                        contrato::campamento::aplicar(c.as_mut().expect("el parcial va sobre el campamento que tiene"), datos, &x.campos);
                    }
                    cambio = true;
                }
            }
            _ => {}
        }
    }
    c.filter(|_| cambio)
}

fn deltas_de(previos: Vec<ms::Cuerpo>) -> Vec<ms::Cuerpo> {
    previos.into_iter().filter(|m| matches!(m, ms::Cuerpo::Delta(_))).collect()
}

#[tokio::test]
async fn el_campamento_desde_dentro_trae_reclutas_stock_y_gente_y_una_compra_y_una_leva_lo_cambian() {
    let m = con_mundo!();
    let x = aldea(m);
    let (camp, h_beto, h_gus) = (ids::campamento(0), ids::heroe(x.beto), ids::heroe(x.gus));
    let t0 = x.n.ahora();
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    pausar(&mut admin_c).await;
    let (mut beto, _, inicial) = w.conectar(hola_con("beto", TipoCliente::ClienteUnity, &[])).await;
    let (mut gus, _, de_gus) = w.conectar(hola_con("gus", TipoCliente::ClienteUnity, &[])).await;
    let (mut ana, _, _) = w.conectar(hola_con("ana", TipoCliente::ClienteUnity, &[])).await;
    let mut c = campamento_de(&inicial, None).expect("la foto del campamento");

    assert_eq!((c.id.as_str(), c.origen < 10), (camp.as_str(), true));
    let reclutas = c.poblacion.unwrap();
    assert!(reclutas.valor_en_t0 > 0 && reclutas.maximo == Some(reclutas.valor_en_t0) && reclutas.por_minuto > 0 && !reclutas.en_escalones, "nace lleno y se recupera como un ritmo: {reclutas:?}");
    assert!(c.mercado.as_ref().unwrap().por_id["madera"] > 0 && c.mercado.as_ref().unwrap().por_id.len() > 3);
    assert!(c.residentes_ids.contains(&h_beto) && c.residentes_ids.contains(&h_gus));
    assert!(c.presentes_ids.is_empty(), "quién está dentro no lo ve el jugador (tanda 5 de tráfico, 2026-12-07)");
    assert!(c.edificios.len() > 1, "{:?}", c.edificios);
    assert!(!c.tropas_ofrecidas.is_empty(), "con las tecnologías adoptadas, el campamento ofrece tropa");
    assert_eq!(c.cupo_diario.as_ref().unwrap().por_id["madera"], 60_000);
    let sin_reclutar = |x: &pb::CampamentoMercenarios| pb::CampamentoMercenarios { reclutables: Vec::new(), ..x.clone() };
    let de_gus = campamento_de(&de_gus, None).expect("la foto de gus");
    assert_eq!(Some(sin_reclutar(&de_gus)), Some(sin_reclutar(&c)), "el campamento no depende de quien lo mira, salvo lo que le cuesta reclutar (su reputación)");
    assert!(c.precios_mercado["madera"] > 0 && c.precios_mercado.len() == c.mercado.as_ref().unwrap().por_id.len(), "{:?}", c.precios_mercado);
    let desbloqueadas: Vec<String> = c.reclutables.iter().filter(|t| t.desbloqueada).map(|t| t.tropa_id.clone()).collect();
    assert_eq!(desbloqueadas, c.tropas_ofrecidas, "las desbloqueadas son las que ofrece");
    assert!(c.reclutables.iter().all(|t| (t.precio_por_soldado > 0) != ["lenadores", "granjeros", "mineros"].contains(&t.tropa_id.as_str()) && t.unidades > 0 && t.precio_escuadra >= t.precio_por_soldado * i64::from(t.unidades)), "{:?}", c.reclutables);

    let antes = c.mercado.as_ref().unwrap().por_id["madera"];
    let (previos, r) = dar_todo(&mut beto, "c1", orden::Cuerpo::ComprarEnCampamento(pb::OrdenComprarEnCampamento { recurso: s("madera"), cantidad: 10_000, campamento_id: None, pagar_con: None })).await;
    aceptada(&r);
    c = campamento_de(&previos, Some(&c)).expect("la delta del campamento antes del resultado");
    let campos: Vec<&String> = previos.iter().filter_map(|m| if let ms::Cuerpo::Delta(d) = m { es_de(d, pb::AmbitoTipo::AmbitoCampamento).then_some(d) } else { None }).flat_map(|d| &d.cambios).flat_map(|x| &x.campos).collect();
    assert!(campos.iter().any(|x| *x == "mercado") && !campos.iter().any(|x| ["planta", "trazado", "tablon", "edificios"].contains(&x.as_str())), "{campos:?}");
    assert_eq!(c.mercado.as_ref().unwrap().por_id["madera"], antes - 10_000);
    let heroe = previos
        .iter()
        .find_map(|m| match m {
            ms::Cuerpo::Delta(d) if es_de(d, pb::AmbitoTipo::AmbitoHeroe) => d.cambios.iter().find_map(|c| if let Some(pb::entidad::Cuerpo::Heroe(h)) = c.datos.as_ref()?.cuerpo.as_ref() { Some(h.clone()) } else { None }),
            _ => None,
        })
        .expect("su héroe cambió");
    assert_eq!(heroe.cupo_campamento.unwrap().comprado["madera"], 10_000, "el cupo diario lo lleva su héroe");
    assert_eq!(campamento_de(&deltas_de(pendiente(&mut gus).await), Some(&de_gus)).as_ref().map(sin_reclutar), Some(sin_reclutar(&c)), "el otro de dentro lo ve igual");

    let tropa = c.tropas_ofrecidas.iter().find(|t| !["lenadores", "granjeros", "mineros"].contains(&t.as_str())).expect("una tropa del edificio militar").clone();
    let (previos, r) = dar_todo(&mut beto, "c2", orden::Cuerpo::ReclutarEnCampamento(pb::OrdenReclutarEnCampamento { tropa_id: tropa, pagar_con: Some(s("almacenPersonal")) })).await;
    aceptada(&r);
    c = campamento_de(&previos, Some(&c)).expect("la delta del campamento");
    let ahora = c.poblacion.unwrap();
    assert!(ahora.valor_en_t0 < reclutas.valor_en_t0 && ahora.t0_ms >= reclutas.t0_ms, "{ahora:?}");

    let antes = c.precios_mercado["madera"];
    let mut dar = admin("dar_recursos", &[("asentamiento_id", &ids::asentamiento(x.plaza)), ("recurso", "madera")]);
    if let orden::Cuerpo::Administracion(o) = &mut dar {
        o.parametros.as_mut().unwrap().fields.insert(s("cantidad"), Value { kind: Some(Kind::NumberValue(5_000_000.0)) });
    }
    let (_, r) = dar_todo(&mut admin_c, "a1", dar).await;
    aceptada(&r);
    avanzar_hasta(&mut admin_c, "a2", t0 + 3 * MIN).await;
    c = campamento_de(&pendiente(&mut beto).await, Some(&c)).expect("el campamento con los precios nuevos");
    assert!(c.precios_mercado["madera"] < antes, "{} → {}", antes, c.precios_mercado["madera"]);

    for m in pendiente(&mut ana).await {
        if let ms::Cuerpo::Delta(d) = m {
            assert!(!es_de(&d, pb::AmbitoTipo::AmbitoCampamento));
        }
    }
    let n = w.parar().await;
    let sin_quien = interior::campamento(&n, 0).map(|k| pb::CampamentoMercenarios { presentes_ids: Vec::new(), ..k });
    assert_eq!(sin_quien, Some(pb::CampamentoMercenarios { precios_mercado: Default::default(), reclutables: Vec::new(), facciones_que_buscan: Vec::new(), encargos: Vec::new(), ..c }), "lo que cobra solo va dentro");

    let (admin, beto) = (nucleo::proyeccion::propios::Espectador::Admin, nucleo::proyeccion::propios::Espectador::Heroe(Some(x.beto)));
    let (cambio, _) = interior::CampamentosRepartidos::default().cambio(&n, 0, interior::CampamentoVisto::de(&n, 0, admin).as_ref(), beto);
    let (campos, datos) = contrato::campamento::mascara(&interior::campamento_por_dentro(&n, 0, admin).unwrap(), &interior::campamento_por_dentro(&n, 0, beto).unwrap()).expect("cambia");
    assert!(campos.contains(&s("presentes_ids")) && campos.contains(&s("precios_mercado")), "{campos:?}");
    let cambio = cambio.expect("el cambio");
    assert_eq!((cambio.campos, cambio.datos.and_then(|d| d.cuerpo)), (campos, Some(pb::entidad::Cuerpo::CampamentoMercenarios(datos))));
}

#[tokio::test]
async fn al_reconectar_la_plaza_y_el_campamento_se_reanudan_por_deltas_aunque_el_heroe_saliera_y_foto_mas_deltas_es_la_foto_final() {
    let m = con_mundo!();
    let x = aldea(m);
    let (plaza, as_, camp) = (x.plaza, ids::asentamiento(x.plaza), ids::campamento(0));
    let (ana_id, paso) = (x.ana, proximo_paso(&x.n, x.plaza));
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    pausar(&mut admin_c).await;
    let (ana, _) = Dentro::entrar(&w, "ana", None).await;
    let (mut dora, _) = Dentro::entrar(&w, "dora", None).await;
    let (beto, _, inicial) = w.conectar(hola_con("beto", TipoCliente::ClienteUnity, &[])).await;
    let c0 = campamento_de(&inicial, None).unwrap();
    let v_camp = inicial.iter().find_map(|m| if let ms::Cuerpo::Foto(f) = m { f.ambito.as_ref().filter(|a| a.tipo == pb::AmbitoTipo::AmbitoCampamento as i32).map(|_| f.version) } else { None }).unwrap();
    let decision = |b: &pb::Bienvenida, a: &str| b.ambitos.iter().find(|x| ambito(&x.ambito) == a).map(|x| x.decision).expect("el ámbito está en la bienvenida");
    let k_plaza = format!("ASENTAMIENTO:{as_}");

    let recuerdo = ana.cerrar().await;
    let (mut ana, b) = Dentro::entrar(&w, "ana", Some(&recuerdo)).await;
    assert_eq!(decision(&b, &k_plaza), D::ReanudaSinNovedad as i32);
    assert!(pendiente(&mut ana.c).await.iter().all(|m| !matches!(m, ms::Cuerpo::Delta(d) if es_de(d, pb::AmbitoTipo::AmbitoAsentamiento))));

    let conocida = ana.version;
    let recuerdo = ana.cerrar().await;
    avanzar_hasta(&mut admin_c, "r1", paso).await;
    let (_, r) = dora.dar("r2", orden::Cuerpo::AnadirEdificioManualmente(pb::OrdenAnadirEdificioManualmente { asentamiento_id: as_.clone(), cargo: s("gobernador"), tipo: s("vivienda") })).await;
    aceptada(&r);
    dora.al_dia().await;
    let (mut ana, b) = Dentro::entrar(&w, "ana", Some(&recuerdo)).await;
    assert_eq!(decision(&b, &k_plaza), D::ReanudaConDeltas as i32);
    assert!(ana.version > conocida);
    iguales(&dora.plaza, &ana.plaza, "plaza");
    assert!(pendiente(&mut ana.c).await.iter().all(|m| !matches!(m, ms::Cuerpo::Delta(d) if es_de(d, pb::AmbitoTipo::AmbitoAsentamiento))), "y no queda nada pendiente");

    let recuerdo = ana.cerrar().await;
    let (_, r) = dar(&mut admin_c, "r3", colocar(ana_id, &camp)).await;
    aceptada(&r);
    let (_, r) = dar(&mut admin_c, "r4", colocar(ana_id, &as_)).await;
    aceptada(&r);
    avanzar_hasta(&mut admin_c, "r5", paso + MIN).await;
    dora.al_dia().await;
    let (ana, b) = Dentro::entrar(&w, "ana", Some(&recuerdo)).await;
    assert_eq!(decision(&b, &k_plaza), D::ReanudaConDeltas as i32);
    iguales(&dora.plaza, &ana.plaza, "plaza");

    dora.cerrar().await;
    let (nueva, b) = Dentro::entrar(&w, "dora", None).await;
    assert_eq!(decision(&b, &k_plaza), D::ReanudaConFoto as i32);
    assert_eq!(nueva.plaza, ana.plaza);

    beto.cerrar().await;
    let (mut gus, _, _) = w.conectar(hola_con("gus", TipoCliente::ClienteUnity, &[])).await;
    let (_, r) = dar(&mut gus, "c1", orden::Cuerpo::ComprarEnCampamento(pb::OrdenComprarEnCampamento { recurso: s("madera"), cantidad: 10_000, campamento_id: None, pagar_con: None })).await;
    aceptada(&r);
    let k_camp = format!("CAMPAMENTO:{camp}");
    let (_, b, mensajes) = w.conectar(hola_con("beto", TipoCliente::ClienteUnity, &[(&k_camp, v_camp)])).await;
    assert_eq!(decision(&b, &k_camp), D::ReanudaConDeltas as i32);
    let c1 = campamento_de(&mensajes, Some(&c0)).expect("la delta del campamento");
    assert_eq!(c1.mercado.as_ref().unwrap().por_id["madera"], c0.mercado.as_ref().unwrap().por_id["madera"] - 10_000);

    let n = w.parar().await;
    assert_eq!(nueva.plaza, proyeccion(&n, plaza));
}


#[tokio::test]
async fn al_recuperar_el_registro_la_sesion_reanuda_la_plaza_sin_verse_del_futuro() {
    let m = con_mundo!();
    let dir = tempfile::tempdir().unwrap();
    let x = aldea_con(m, Opc { dir: Some(dir.path()), sin_tropa: true, ..Default::default() });
    let (plaza, as_) = (x.plaza, ids::asentamiento(x.plaza));
    let paso = proximo_paso(&x.n, plaza);
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    pausar(&mut admin_c).await;
    let (mut ana, _) = Dentro::entrar(&w, "ana", None).await;
    let (mut dora, _) = Dentro::entrar(&w, "dora", None).await;

    avanzar_hasta(&mut admin_c, "r1", paso + 2 * MIN).await;
    let (_, r) = dora.dar("r2", orden::Cuerpo::AnadirEdificioManualmente(pb::OrdenAnadirEdificioManualmente { asentamiento_id: as_.clone(), cargo: s("gobernador"), tipo: s("vivienda") })).await;
    aceptada(&r);
    avanzar_hasta(&mut admin_c, "r3", paso + 4 * MIN).await;
    ana.al_dia().await;
    dora.cerrar().await;
    let (k, ki) = (ana.version, ana.plaza.version_interior);
    let recuerdo = ana.cerrar().await;
    let n = w.parar().await;
    let vivo = (n.version(), n.hash_estado(), n.version_interior(plaza).unwrap());
    assert!(k <= vivo.0 && ki == vivo.2, "ana tenía la secuencia de la plaza al día ({ki}) y una versión del mundo no posterior ({k} <= {})", vivo.0);
    assert!(ki >= 5, "pasaron al menos cinco pasos de minuto: {ki}");
    drop(n);

    let ajustes = Ajustes { foto_cada: 0, latido_ms: 0, ..Ajustes::default() };
    let mut reglas = Reglas::default();
    let b = &mut Arc::make_mut(&mut reglas.economia.combate).bandidos;
    (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    let arranque = Arranque { reglas, ajustes, semilla: 7, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) };
    let recuperado = Nucleo::con_persistencia(arranque, dir.path(), Default::default()).expect("se recupera");
    assert!(recuperado.recuperado());
    assert_eq!((recuperado.version(), recuperado.hash_estado(), recuperado.version_interior(plaza).unwrap()), vivo, "la versión, el hash y la secuencia interior no dependen de si había sesiones");
    let w = arrancar_con(recuperado).await;
    let decision = |b: &pb::Bienvenida| b.ambitos.iter().find(|x| ambito(&x.ambito) == format!("ASENTAMIENTO:{as_}")).map(|x| (x.decision, x.version_interior_actual)).expect("el ámbito está en la bienvenida");

    let (mut ana, b) = Dentro::entrar(&w, "ana", Some(&recuerdo)).await;
    assert_eq!(decision(&b), (D::ReanudaSinNovedad as i32, ki));
    assert!(pendiente(&mut ana.c).await.iter().all(|m| !matches!(m, ms::Cuerpo::Foto(_)) && !matches!(m, ms::Cuerpo::Delta(d) if es_de(d, pb::AmbitoTipo::AmbitoAsentamiento))));
    ana.cerrar().await;

    let vieja = Recuerdo { plaza: pb::Asentamiento { version_interior: ki - 3, ..recuerdo.plaza.clone() }, pueblos: recuerdo.pueblos.clone(), version: k };
    let (ana, b) = Dentro::entrar(&w, "ana", Some(&vieja)).await;
    assert_eq!(decision(&b), (D::ReanudaConDeltas as i32, ki));
    assert_eq!(ana.plaza.version_interior, ki);
    let entera = ana.plaza.clone();
    ana.cerrar().await;

    let futura = Recuerdo { plaza: pb::Asentamiento { version_interior: ki + 1, ..recuerdo.plaza.clone() }, pueblos: recuerdo.pueblos.clone(), version: k };
    let (ana, b) = Dentro::entrar(&w, "ana", Some(&futura)).await;
    assert_eq!(decision(&b), (D::ReanudaConFoto as i32, ki));
    assert_eq!(ana.plaza.version_interior, ki);
    ana.cerrar().await;
    let n = w.parar().await;
    iguales(&proyeccion(&n, plaza), &entera, "la plaza entera de la reanudación por deltas");
}

#[test]
#[ignore = "mide; en release"]
fn coste_de_proyectar_la_plaza_y_su_mascara() {
    let m = con_mundo!();
    let x = aldea(m);
    let (n, plaza) = (x.n, x.plaza);
    const VECES: u32 = 2_000;
    let mut antes = proyeccion(&n, plaza);
    let (inicio, mut campos) = (std::time::Instant::now(), 0);
    for _ in 0..VECES {
        let ahora = proyeccion(&n, plaza);
        campos += interior::mascara(&antes, &ahora).map_or(0, |(c, _)| c.len());
        antes = ahora;
    }
    let por_vez = inicio.elapsed().as_secs_f64() * 1e6 / f64::from(VECES);
    println!("proyectar la plaza ({} edificios, {} calles) y comparar con la anterior: {por_vez:.1} µs por versión", antes.edificios.len(), antes.trazado.as_ref().map_or(0, |t| t.calles.len()));
    assert_eq!(campos, 0, "el mismo estado no cambia nada");
}

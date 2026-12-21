//! El ámbito `VISTA` (contrato 05 §3, 4H T3d): el mundo que ve una Facción —o un héroe sin bandera— dentro del rectángulo de `CambiarVista`, filtrado por la niebla (Niebla_De_Guerra §3-§5).
//!
//! - [`Mirada::de`] reúne lo que se ve desde una perspectiva en un instante: los ojos propios y los de los aliados (alianza o vasallaje, cualquier dirección: §5.2), las dos máscaras de la
//!   niebla (`celdas`, lo explorado con lo que lleva andado cada columna propia sin grabar; `visibles`, lo que alcanzan ahora todos los ojos) y las fichas de lo que se recuerda (las de la memoria
//!   más las que dejará lo andado).
//! - [`Mirada::contenido`] dice qué entidades tiene que tener el cliente, cada una con su [`Sello`] (lo que, si cambia, obliga a mandarla otra vez) y su cuerpo, que solo se calcula si hace falta.
//!   Lo **propio** (las columnas de la Facción y en las que va la cuenta, las caravanas de sus plazas o con destino en ellas, sus plazas, pueblos, avanzadas y obras) viaja como en `FACCION` y `HEROE`;
//!   lo **ajeno** que se ve, redactado (§5.4, D15): la columna sin composición y solo con el tramo del plan al alcance de los ojos que la ven y dentro de un horizonte de 30 s (que el muestreo
//!   renueva cuando le quedan menos de 10 s, decisión 6; nunca el destino), la caravana sin cantidades, la plaza como ficha con su zona recortada y sus edificios activos, el pueblo y la avanzada sin almacén ni guarnición,
//!   el héroe solo con lo público (`HeroePublico`), el Aeda itinerante con su posición, su tramo y su plaza (6G); lo **recordado** (un sitio ajeno que se vio y ya no se ve), como `FichaConocida`. Además: los campamentos de bandidos que se ven, los de
//!   mercenarios explorados (o donde reside o está), las batallas que se ven o en que está su Facción (como las ve él: `propios::batalla`), la zona de la Facción, los caminos explorados y la
//!   intel de la taberna: las Miradas de la Facción (abiertas o enfriando su zona) y sus Informes de plaza. Una Mirada abierta, suya o de un aliado, es un ojo prestado: ve, no explora.
//!   Públicos, sin niebla: las relaciones activas (5D), los títulos (5F) y, de las demás Facciones que nombra lo que se ve, su forma pública (5H). El directorio ligero de todas (2026-10-29) no pasa por aquí: es igual para todos y lo reparte `sesiones` una vez.
//!
//! El tramo de lo ajeno se recorta a la unión de los discos de los ojos (decisión del autor, 2026-10-23: no al rectángulo de la vista, que enseñaría camino fuera del alcance); una caravana
//! grande que solo se ve por llamar la atención, a sus 60 u. La columna se retira en el muestreo siguiente a que deje de verse.

use super::propios;
use super::{ficha_de_asentamiento, ids, interior, mercenarios, plan, punto};
use crate::estado::{Clase, Ejercito};

use crate::memoria::{DatosSitio, EstadoSitio, Ficha, InformeDePlaza, Mirada as MiradaIntel, OrigenIntel, Sitio};
use crate::nucleo::Nucleo;
use asentamiento::edificio::Estado as EstadoEdificio;
use base::{Instante, Mil, Plan, Punto, Vertice};
use comercio::caravana::{Caravana, EstadoCaravana};
use comercio::encargo::Punta;
use comercio::orden_mercado::EstadoOrden;
use comercio::red_caminos::{escalon_de_peso, Arista, RutaComercial};
use contrato::v1 as pb;
pub use contrato::niebla::{aplicar_niebla, cambio_de_niebla};
use militar::escuadra::{Contenedor, Escuadra};
use militar::presencia::Ubicacion;
use pb::entidad::Cuerpo;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, OnceLock};
use vision::{radios, tramo_visible, Mascara, Rect};

/// Un ojo: su centro y su alcance.
type Ojo = (Punto, Mil);

/// Desde dónde se mira: la Facción del héroe o, sin bandera, el héroe solo (su niebla personal). Es el id del ámbito (`VISTA:f-N`, `VISTA:heroe-N`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Perspectiva {
    Faccion(u32),
    Heroe(u64),
    /// La de `heroe` (con su Facción, si la tiene) más los ojos de las columnas donde van sus compañeros de grupo (Grupos_Y_Chat §4). Una por héroe con grupo: cada uno ve por los demás, no por sí.
    Grupo { faccion: Option<u32>, heroe: u64 },
}

/// La identidad de una entidad de la vista: su clase del contrato y el número de su id (escalado, 2026-12-08: con el id en texto, buscar lo que cada sesión tiene era lo que más costaba
/// del muestreo). El id del contrato lo lleva su cuerpo (`contrato::almacen::clave`).
pub type Clave = (i32, u64);

/// Lo que decide si una entidad que el cliente ya tiene hay que mandarla otra vez: su versión y un dato propio de la vista (dónde acaba el tramo que se le mandó de una columna ajena, cuándo
/// se vio un sitio recordado...).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sello(pub u64, pub i64);

/// Una entidad de la vista: su clave, su sello y su cuerpo (que solo se calcula si hay que mandarla).
pub struct Visible<'a> {
    pub clave: Clave,
    pub sello: Sello,
    cuerpo: Box<dyn Fn() -> Option<Cuerpo> + 'a>,
}

impl Visible<'_> {
    pub fn cuerpo(&self) -> Option<Cuerpo> {
        (self.cuerpo)()
    }
}

fn visible<'a>(tipo: pb::TipoEntidad, id: u64, sello: Sello, cuerpo: impl Fn() -> Option<Cuerpo> + 'a) -> Visible<'a> {
    Visible { clave: (tipo as i32, id), sello, cuerpo: Box::new(cuerpo) }
}

/// Lo que un muestreo calcula una vez para todas las perspectivas (escalado, 2026-12-08: con cientos de perspectivas, cada una volvía a situar todas las columnas del mundo y a
/// nombrar todas las Facciones).
pub struct DeTodas<'n> {
    /// Todas las columnas con su posición en el instante del muestreo (4H T6).
    columnas: Vec<(&'n Ejercito, Punto)>,
    /// Por columna, en el orden de `columnas`: si está en el mapa.
    en_el_mapa: Vec<bool>,
    /// Las Facciones (5H), con la clave y el sello de su forma pública; cada sesión manda las que nombra lo que ve.
    publicas: Vec<(u32, Clave, Sello)>,
    /// Las columnas de cada Facción y aquellas en las que va algún héroe de cada cuenta: las propias de cada perspectiva (escalado, 2026-12-08: cada perspectiva sin bandera recorría todas las
    /// columnas del mundo buscando las suyas).
    de_faccion: BTreeMap<u32, BTreeSet<u64>>,
    de_cuenta: BTreeMap<&'n str, BTreeSet<u64>>,
    /// Por héroe, la versión de lo público suyo (la suya y la de sus escuadras), la primera vez que una sesión lo ve.
    heroes: BTreeMap<u64, OnceLock<u64>>,
    /// Los héroes que están dentro de cada plaza, la primera vez que una sesión que está en una lo pide (cada una recorría todos los héroes del mundo).
    dentro: OnceLock<BTreeMap<u32, Vec<u64>>>,
    /// Las columnas que están en el mapa, por celda de [`CELDA`] de lado: lo que ve cada ojo se busca en las celdas que toca y no entre todas las columnas del mundo.
    rejilla: HashMap<(Mil, Mil), Vec<usize>>,
}

/// El lado de una celda de la rejilla de columnas de [`DeTodas`]: del orden de lo que alcanza un ojo.
const CELDA: Mil = 64_000;

impl<'n> DeTodas<'n> {
    pub fn de(n: &'n Nucleo) -> Self {
        let (e, t) = (n.estado(), n.ahora());
        let columnas: Vec<(&Ejercito, Punto)> = e.ejercitos.values().map(|x| (x, x.posicion_en(t))).collect();
        let (mut de_faccion, mut de_cuenta) = (BTreeMap::<u32, BTreeSet<u64>>::new(), BTreeMap::<&str, BTreeSet<u64>>::new());
        let en_el_mapa: Vec<bool> = columnas.iter().map(|(x, _)| n.en_el_mapa(x.id)).collect();
        let mut rejilla = HashMap::<(Mil, Mil), Vec<usize>>::new();
        for (i, &(_, p)) in columnas.iter().enumerate().filter(|(i, _)| en_el_mapa[*i]) {
            rejilla.entry((p.x.div_euclid(CELDA), p.y.div_euclid(CELDA))).or_default().push(i);
        }
        for &(x, _) in &columnas {
            if let Some(f) = x.columna.faccion {
                de_faccion.entry(f).or_default().insert(x.id);
            }
            for h in x.columna.participantes.iter().filter_map(|p| e.militar.heroes.get(&p.heroe)) {
                de_cuenta.entry(h.cuenta.as_str()).or_default().insert(x.id);
            }
        }
        DeTodas {
            de_faccion,
            de_cuenta,
            heroes: e.militar.heroes.keys().map(|&h| (h, OnceLock::new())).collect(),
            dentro: OnceLock::new(),
            en_el_mapa,
            rejilla,
            columnas,
            publicas: e.politica.facciones.iter().map(|f| (f.id, (pb::TipoEntidad::Faccion as i32, u64::from(f.id)), Sello(n.version_de(Clase::Faccion, u64::from(f.id)), 0))).collect(),
        }
    }

    /// El sitio en `columnas` de cada columna de `ids` (van por id, como `Estado::ejercitos`).
    fn indices<'a>(&'a self, ids: impl IntoIterator<Item = &'a u64> + 'a) -> impl Iterator<Item = usize> + 'a {
        ids.into_iter().filter_map(|id| self.columnas.binary_search_by_key(id, |(x, _)| x.id).ok())
    }

    /// Las columnas en el mapa que ven los `ojos`, en el orden de `columnas`.
    fn a_la_vista(&self, ojos: &[Ojo]) -> Vec<usize> {
        let mut vistas = Vec::new();
        for &(c, r) in ojos {
            for cx in (c.x - r).div_euclid(CELDA)..=(c.x + r).div_euclid(CELDA) {
                for cy in (c.y - r).div_euclid(CELDA)..=(c.y + r).div_euclid(CELDA) {
                    vistas.extend(self.rejilla.get(&(cx, cy)).into_iter().flatten().filter(|&&i| crate::nucleo::cerca(c, self.columnas[i].1, r)));
                }
            }
        }
        vistas.sort_unstable();
        vistas.dedup();
        vistas
    }

    fn dentro_de(&self, n: &Nucleo, plaza: u32) -> &[u64] {
        let todos = self.dentro.get_or_init(|| {
            let mut m = BTreeMap::<u32, Vec<u64>>::new();
            for h in n.heroes() {
                if let Ubicacion::Asentamiento(a) = h.heroe.presencia.ubicacion {
                    m.entry(a).or_default().push(h.heroe.id);
                }
            }
            m
        });
        todos.get(&plaza).map_or(&[], Vec::as_slice)
    }

    fn version_de_heroe(&self, n: &Nucleo, h: u64) -> Option<u64> {
        let version = || n.heroe(h).map_or(0, |h| h.heroe.escuadras.iter().map(|s| n.version_de(Clase::Escuadra, s.id)).fold(n.version_de(Clase::Heroe, h.heroe.id), u64::max));
        Some(*self.heroes.get(&h)?.get_or_init(version))
    }
}

/// Lo que se ve desde una perspectiva en un instante.
pub struct Mirada<'n> {
    n: &'n Nucleo,
    faccion: Option<u32>,
    t: Instante,
    de_todas: Arc<DeTodas<'n>>,
    /// Los ojos propios y los de los aliados en `t`: centro y alcance.
    ojos: Vec<Ojo>,
    /// Las columnas propias: las de la Facción o, sin bandera, en las que va el héroe.
    propias: BTreeSet<u64>,
    /// De quién es el suelo bajo cada columna propia (`territorioPorEjercito`), una vez por perspectiva y no por sesión.
    suelo: BTreeMap<u64, Option<u32>>,
    /// Lo explorado (con lo que lleva andado cada columna propia). `None` sin rejilla de niebla.
    celdas: Option<Mascara>,
    /// Las dos máscaras que viajan: lo explorado y lo visible ahora.
    niebla: Option<pb::NieblaProyectada>,
    /// Lo que se recuerda de cada sitio ajeno (memoria más lo andado sin grabar).
    fichas: BTreeMap<Sitio, Ficha>,
    /// Los Informes de plaza que conserva la Facción (sin los de plazas que ya no existen y se han vuelto a mirar).
    informes: BTreeMap<u64, &'n InformeDePlaza>,
    /// Las plazas ajenas cuyas órdenes de mercado ve la Facción por un informe de órdenes de su taberna (tanda 69 §7) o porque comercia con su Facción (2026-12-11), una vez por
    /// perspectiva y no por plaza.
    ordenes_a_la_vista: BTreeSet<u64>,
    /// Los Aedas itinerantes que se ven ahora, con su posición (6G): una vez por perspectiva y no por sesión.
    aedas: Vec<(&'n tecnologia::itinerantes::AedaItinerante, Punto)>,
    /// Las columnas propias y las que ven los ojos (su sitio en [`DeTodas::columnas`], en orden): las que pueden salir en la vista de una sesión de la perspectiva.
    candidatas: Vec<usize>,
    /// Las columnas que ven los ojos, una vez por perspectiva (2026-11-05, escalado) y, por cada una, su tramo visible y su forma avistada si es ajena, la primera vez que una sesión los pide y
    /// compartidos por todas las de la perspectiva (las sesiones se reconcilian en paralelo: de ahí los `OnceLock`).
    vistas: Vec<usize>,
    tramo_col: Vec<OnceLock<Vec<Vertice>>>,
    avistado_col: Vec<OnceLock<pb::Ejercito>>,
    /// Lo propio de cada sitio ([`Mirada::propias_de`]), proyectado una vez por perspectiva.
    propias_hechas: Mutex<BTreeMap<(Clase, u64), Arc<Vec<(pb::TipoEntidad, String, Cuerpo)>>>>,
    /// Las aristas de la red con algún extremo explorado y la huella de las rutas vigentes, una vez por perspectiva.
    red: OnceLock<(Vec<&'n Arista>, u64)>,
}

/// Las Facciones que comparten visión con `f` (alianza o vasallaje, en cualquier dirección: §5.2).
fn aliados(n: &Nucleo, f: u32) -> Vec<u32> {
    n.estado().politica.relaciones.activas().filter(|r| r.incluye(f) && r.tipo != politica::relaciones::TipoRelacion::Guerra).map(|r| r.otra(f)).collect()
}

/// La cuenta de `viewer`, el héroe de la sesión de su cuenta (`audiencia::heroe_de_sesion`).
fn cuenta_de(n: &Nucleo, viewer: u64) -> Option<&str> {
    n.estado().militar.heroes.get(&viewer).map(|h| h.cuenta.as_str())
}

/// Anota una ficha si no hay una más reciente (en un mismo instante gana la última), como `Memoria::anotar`.
fn anotar(fichas: &mut BTreeMap<Sitio, Ficha>, faccion: u32, s: Sitio, datos: DatosSitio, en: Instante) {
    if datos.faccion != faccion && fichas.get(&s).is_none_or(|f| en >= f.conocido_en) {
        fichas.insert(s, Ficha { datos, conocido_en: en });
    }
}

impl<'n> Mirada<'n> {
    pub fn de(n: &'n Nucleo, perspectiva: Perspectiva) -> Self {
        Self::con(n, perspectiva, Arc::new(DeTodas::de(n)))
    }

    /// La de `perspectiva` con lo de todas ya calculado: en un muestreo, una vez para todas las perspectivas.
    pub fn con(n: &'n Nucleo, perspectiva: Perspectiva, de_todas: Arc<DeTodas<'n>>) -> Self {
        let (e, t) = (n.estado(), n.ahora());
        let mem = &e.memoria;
        let (perspectiva, en_grupo) = match perspectiva {
            // shortcut: una Mirada por héroe con grupo (cada una clona la de su base); una por grupo si pesa con muchos grupos.
            Perspectiva::Grupo { faccion, heroe } => (faccion.map_or(Perspectiva::Heroe(heroe), Perspectiva::Faccion), Some(heroe)),
            p => (p, None),
        };
        let faccion = match perspectiva {
            Perspectiva::Faccion(f) => Some(f),
            _ => None,
        };
        let propias: BTreeSet<u64> = match perspectiva {
            Perspectiva::Faccion(f) => de_todas.de_faccion.get(&f),
            Perspectiva::Heroe(h) => cuenta_de(n, h).and_then(|c| de_todas.de_cuenta.get(c)),
            Perspectiva::Grupo { .. } => unreachable!("ya es la de su Facción o la del héroe"),
        }
        .cloned()
        .unwrap_or_default();
        let grupo: Vec<u32> = faccion.into_iter().chain(faccion.map(|f| aliados(n, f)).unwrap_or_default()).collect();
        let columnas = &de_todas.columnas;
        let mias: Vec<usize> = de_todas.indices(&propias).collect();
        // Las columnas que miran: las propias y las de los aliados (las de la Facción ya son las propias).
        let mut miran: Vec<usize> = mias.iter().copied().chain(grupo.iter().filter(|&&f| Some(f) != faccion).filter_map(|f| de_todas.de_faccion.get(f)).flat_map(|c| de_todas.indices(c))).collect();
        miran.sort_unstable();
        miran.dedup();
        // Una columna que entró con todo en un lugar ni ve ni la ven hasta que vuelve al mapa (Niebla_De_Guerra §2.3; revisión del 2026-11-29, hallazgo 101).
        let mut ojos: Vec<Ojo> = miran.iter().filter(|&&i| de_todas.en_el_mapa[i]).map(|&i| (columnas[i].1, n.radio_de_vista(columnas[i].0))).collect();
        for a in e.asentamientos.values().filter(|a| grupo.contains(&a.faccion)) {
            ojos.push((a.posicion, a.radio));
            ojos.extend(a.economia.avanzadas.iter().filter(|v| v.funciona()).map(|v| (v.posicion, e.reglas.economia.militar.vision.avanzada)));
        }
        // Las Miradas abiertas de la Facción y de sus aliados: ven, pero lo que ven no se explora (no entran en `celdas`).
        let prestados = ojos.len();
        ojos.extend(mem.miradas.iter().filter(|m| grupo.contains(&m.faccion) && m.activa(t)).map(|m| (m.centro, m.radio)));
        // Las columnas donde van los compañeros de grupo (Grupos_Y_Chat §4): solo ven; ni su Facción ni sus plazas, ni lo que ven se explora ni deja ficha.
        if let Some(h) = en_grupo {
            let suyas: Vec<u64> = e.grupos.de_heroe(h).into_iter().flat_map(|g| &g.miembros).filter(|&&m| m != h).filter_map(|&m| e.ejercito_de_heroe(m)).collect();
            ojos.extend(de_todas.indices(&suyas).filter(|&i| de_todas.en_el_mapa[i] && miran.binary_search(&i).is_err()).map(|i| (columnas[i].1, n.radio_de_vista(columnas[i].0))));
        }

        // Lo explorado: la memoria de la Facción (o la del héroe sin bandera) más lo que lleva andado cada columna propia, que es lo que se grabará.
        let explorado = match perspectiva {
            Perspectiva::Faccion(f) => mem.exploracion.get(&f),
            Perspectiva::Heroe(h) => mem.personal.get(&h),
            Perspectiva::Grupo { .. } => unreachable!("ya es la de su Facción o la del héroe"),
        };
        let celdas = mem.vacia().map(|vacia| {
            let mut m = explorado.cloned().unwrap_or(vacia);
            for x in propias.iter().filter_map(|id| e.ejercitos.get(id)) {
                if let Some((r, radio)) = n.recorrido_pendiente(x, t) {
                    m.barrer(&r, radio);
                }
            }
            m
        });
        let visibles = mem.vacia().map(|mut m| {
            for &(p, r) in &ojos {
                m.marcar_vision(p, r);
            }
            m
        });

        // Las fichas: las de la memoria más lo que las columnas propias vieron sin grabar; lo recordado de un sitio que ya no existe se olvida si se ha vuelto a mirar su sitio (o se mira ahora).
        let mut fichas = faccion.and_then(|f| mem.fichas.get(&f)).cloned().unwrap_or_default();
        let mut informes: BTreeMap<u64, &InformeDePlaza> = faccion.and_then(|f| mem.informes.get(&f)).into_iter().flatten().map(|(&id, i)| (id, i)).collect();
        if let Some(f) = faccion {
            let olvidado = |s: Sitio, p: Punto, en: Instante, r: &[Vertice], radio: Mil| !n.existe_sitio(s) && vision::ultima_vez(r, p, radio).is_some_and(|visto| visto > en);
            for x in propias.iter().filter_map(|id| e.ejercitos.get(id)) {
                let Some((r, radio)) = n.recorrido_pendiente(x, t) else { continue };
                for (s, d, en) in n.avistados_pendientes(&r, radio) {
                    anotar(&mut fichas, f, s, d, en);
                }
                fichas.retain(|&s, x| !olvidado(s, x.datos.posicion, x.conocido_en, &r, radio));
                informes.retain(|&id, i| !olvidado(Sitio::Plaza(id), i.posicion, i.conocido_en, &r, radio));
            }
            // Mirar ahora el sitio de lo que ya no existe también lo olvida (los ojos prestados no: la visión prestada no deja ni quita memoria).
            let propios_ojos = &ojos[..prestados];
            let a_la_vista = |p: Punto| propios_ojos.iter().any(|&(c, r)| crate::nucleo::cerca(c, p, r));
            fichas.retain(|&s, x| n.existe_sitio(s) || !a_la_vista(x.datos.posicion));
            informes.retain(|&id, i| n.existe_sitio(Sitio::Plaza(id)) || !a_la_vista(i.posicion));
        }
        // Las plazas ajenas cuyas órdenes ve la Facción estén donde estén: las de un informe de órdenes vigente y las de una Facción con la que comercia (acuerdo comercial, alianza o vasallaje,
        // 2026-12-11). Una vez por perspectiva, no por plaza.
        let ordenes_a_la_vista = faccion
            .map(|f| {
                let mut s = n.plazas_con_ordenes_informadas(f, t);
                s.extend(e.asentamientos.values().filter(|a| a.faccion != f && e.comercian(f, a.faccion)).map(|a| a.id));
                s
            })
            .unwrap_or_default();
        let niebla = celdas.as_ref().zip(visibles.as_ref()).map(|(c, v)| vision::niebla_proyectada(c, v));
        let suelo = mias.iter().map(|&i| columnas[i].0.id).zip(n.faccion_del_suelo(&mias.iter().map(|&i| columnas[i].1).collect::<Vec<_>>())).collect();
        let ve = |p: Punto| ojos.iter().any(|&(c, r)| crate::nucleo::cerca(c, p, r));
        let aedas = e.aedas.iter().map(|a| (a, a.plan.as_ref().and_then(|x| x.posicion_en(t)).unwrap_or(a.posicion))).filter(|&(_, p)| ve(p)).collect();
        let vistas = de_todas.a_la_vista(&ojos);
        debug_assert!(vistas.iter().copied().eq((0..columnas.len()).filter(|&i| de_todas.en_el_mapa[i] && ve(columnas[i].1))), "la rejilla ve lo mismo que mirar todas las columnas");
        let mut candidatas: Vec<usize> = mias.iter().chain(&vistas).copied().collect();
        candidatas.sort_unstable();
        candidatas.dedup();
        let (tramo_col, avistado_col) = (vistas.iter().map(|_| OnceLock::new()).collect(), vistas.iter().map(|_| OnceLock::new()).collect());
        Mirada {
            n,
            faccion,
            t,
            ojos,
            propias,
            suelo,
            celdas,
            niebla,
            fichas,
            informes,
            ordenes_a_la_vista,
            aedas,
            candidatas,
            vistas,
            tramo_col,
            avistado_col,
            propias_hechas: Mutex::new(BTreeMap::new()),
            red: OnceLock::new(),
            de_todas,
        }
    }

    /// ¿Se ve ahora el punto? (alguno de los ojos a `≤` su alcance, no estricto).
    pub fn ve(&self, p: Punto) -> bool {
        self.ojos.iter().any(|&(c, r)| crate::nucleo::cerca(c, p, r))
    }

    /// Las dos máscaras de la niebla (`None` sin rejilla).
    pub fn niebla(&self) -> Option<&pb::NieblaProyectada> {
        self.niebla.as_ref()
    }

    /// Lo que el cliente de `viewer` (el héroe de la sesión) tiene que tener con su rectángulo. `tiene` es lo que ya tiene (con su sello): una columna ajena cuyo tramo aún le dura 10 s o más
    /// conserva el que tiene, de modo que no se le manda nada.
    pub fn contenido(&self, viewer: Option<u64>, rect: Rect, tiene: &BTreeMap<Clave, Sello>) -> Vec<Visible<'_>> {
        let (n, t) = (self.n, self.t);
        let e = n.estado();
        let mut v: Vec<Visible<'_>> = Vec::new();
        // Las Facciones que nombra lo que se ve (para su forma pública, 5H).
        let mut nombradas: Vec<u32> = Vec::new();
        // Las columnas en las que va algún héroe de la cuenta de la sesión son suyas aunque no sean de la perspectiva.
        let suyas = viewer.and_then(|h| cuenta_de(n, h)).and_then(|c| self.de_todas.de_cuenta.get(c));
        let propia = |x: &Ejercito| self.propias.contains(&x.id) || suyas.is_some_and(|s| s.contains(&x.id));

        // Columnas: las propias, enteras; las ajenas que se ven, con su tramo (sin las que una batalla aparta: la batalla las sustituye).
        let mut heroes: Vec<u64> = Vec::new();
        let mut candidatas = std::borrow::Cow::Borrowed(&self.candidatas);
        if let Some(mas) = suyas.filter(|s| !s.is_subset(&self.propias)) {
            let c = candidatas.to_mut();
            c.extend(self.de_todas.indices(mas));
            c.sort_unstable();
            c.dedup();
        }
        for &i in candidatas.iter() {
            let (x, p) = self.de_todas.columnas[i];
            if !rect.contiene(p) {
                continue;
            }
            let id = x.id;
            if propia(x) {
                // De quién es el suelo que pisa (`territorioPorEjercito`): entra en el sello, así que la columna vuelve a viajar cuando cruza una frontera.
                let suelo = self.suelo.get(&x.id).copied().unwrap_or_else(|| n.faccion_del_suelo(&[p])[0]);
                v.push(visible(pb::TipoEntidad::Ejercito, id, Sello(x.version, suelo.map_or(0, |f| i64::from(f) + 1)), move || {
                    Some(Cuerpo::Ejercito(pb::Ejercito { territorio_faccion_id: Some(suelo.map(ids::faccion).unwrap_or_default()), ..propios::ejercito(n, x) }))
                }));
            } else if let Some(k) = self.vistas.binary_search(&i).ok().filter(|_| !x.en_batalla) {
                let tramo = self.tramo_con(&x.plan, x.version, tiene.get(&(pb::TipoEntidad::Ejercito as i32, id)), || self.tramo_de_columna(k).clone());
                let sello = Sello(x.version, tramo.as_ref().map_or_else(|v| *v, |t| t.last().map_or(0, |v| v.en)));
                nombradas.extend(x.columna.faccion);
                v.push(visible(pb::TipoEntidad::Ejercito, id, sello, move || Some(Cuerpo::Ejercito(self.avistado_col[k].get_or_init(|| self.ejercito_avistado(x, self.tramo_de_columna(k))).clone()))));
            } else {
                continue;
            }
            heroes.extend(x.columna.participantes.iter().map(|q| q.heroe));
        }

        // Caravanas que no están en casa, dentro de una plaza ni en una batalla: las propias (de una plaza de la Facción o con destino en ella), enteras; las ajenas, si se ven o si una grande
        // llama la atención. Una `Esperando` está dentro de su plaza y no sale (Comercio_Caravanas §5.8.4); si es de la Facción y espera en el destino de una plaza ajena, esa plaza le lleva sus
        // órdenes de mercado (Comercio_Caravanas §5.8.8, «Qué se ve»).
        let flota = &e.reglas.economia.comercio.flota;
        let de_la_faccion = |plaza: Option<u32>| plaza.and_then(|p| e.asentamientos.get(&u64::from(p))).is_some_and(|a| Some(a.faccion) == self.faccion);
        let mut con_caravana_dentro: BTreeSet<u64> = BTreeSet::new();
        for c in e.comercio.flota.iter().filter(|c| !matches!(c.estado, EstadoCaravana::Disponible | EstadoCaravana::EnTaller)) {
            if c.estado == EstadoCaravana::Esperando {
                if let Some(destino) = c.encargo.as_ref().filter(|x| x.punta == Punta::Destino).map(|x| x.plaza_fuera()) {
                    if de_la_faccion(Some(c.origen)) && !de_la_faccion(Some(destino)) {
                        con_caravana_dentro.insert(u64::from(destino));
                    }
                }
                continue;
            }
            // En batalla, o dentro de una plaza con el plan por empezar (el carro de acarreo que descarga): no está en el mapa.
            if c.estado == EstadoCaravana::EnBatalla || (matches!(c.estado, EstadoCaravana::EnTransito | EstadoCaravana::Retornando) && !crate::Nucleo::caravana_en_el_mapa(c, t)) {
                continue;
            }
            let Some(p) = n.posicion_de_caravana(c.id, t) else { continue };
            if !rect.contiene(p) {
                continue;
            }
            let id = c.id;
            let version = n.version_de(Clase::Caravana, c.id);
            // La que vuelve a casa lleva en `destino` la plaza de la que viene: no es de la Facción de esa plaza (revisión del 2026-11-29, hallazgo 102).
            if de_la_faccion(Some(c.origen)) || (c.estado != EstadoCaravana::Retornando && de_la_faccion(c.destino)) || propias_adjunta(e, c, &self.propias) {
                v.push(visible(pb::TipoEntidad::Caravana, id, Sello(version, 0), move || Some(Cuerpo::Caravana(propios::caravana(n, c)))));
                continue;
            }
            let atencion = c.es_grande(flota) && matches!(c.estado, EstadoCaravana::Preparando | EstadoCaravana::EnTransito) && self.ojos.iter().any(|&(o, _)| crate::nucleo::cerca(o, p, radios::CARAVANA_GRANDE));
            if self.ve(p) || atencion {
                let plan = c.plan.clone().filter(|_| matches!(c.estado, EstadoCaravana::EnTransito | EstadoCaravana::Retornando)).unwrap_or_default();
                // La caravana grande llama la atención a 60 u: hasta ahí se ve su tramo.
                let grande: Option<Vec<Ojo>> = atencion.then(|| self.ojos.iter().map(|&(o, r)| (o, r.max(radios::CARAVANA_GRANDE))).collect());
                let tramo = self.tramo(&plan, version, tiene.get(&(pb::TipoEntidad::Caravana as i32, id)), grande.as_deref().unwrap_or(&self.ojos));
                let sello = Sello(version, tramo.as_ref().map_or_else(|v| *v, |t| t.last().map_or(0, |v| v.en)));
                nombradas.extend(e.asentamientos.get(&u64::from(c.origen)).map(|a| a.faccion));
                v.push(visible(pb::TipoEntidad::Caravana, id, sello, move || Some(Cuerpo::Caravana(self.caravana_avistada(c, p, &plan, grande.as_deref().unwrap_or(&self.ojos))))));
            }
        }

        // Las Caravanas de Fundación (decisión del autor 5G-b-5): la propia que va enganchada o vuelve sola, entera; la ajena que vuelve sola, si se ve, como cualquier caravana avistada.
        for k in e.fundacion.caravanas.values() {
            let (vuelve, propia) = (matches!(k.situacion, crate::estado_fundacion::Situacion::Retornando(_)), k.faccion.is_some() && k.faccion == self.faccion);
            let p = match k.situacion {
                crate::estado_fundacion::Situacion::Adjunta(x) if propia => e.ejercitos.get(&x).map_or(k.posicion, |x| x.posicion_en(t)),
                crate::estado_fundacion::Situacion::Retornando(_) => k.posicion_en(t),
                _ => continue,
            };
            if !rect.contiene(p) {
                continue;
            }
            let (id, version) = (k.id, n.version_de(Clase::Caravana, k.id));
            if propia {
                v.push(visible(pb::TipoEntidad::Caravana, id, Sello(version, 0), move || Some(Cuerpo::Caravana(propios::caravana_de_fundacion(n, k)))));
            } else if vuelve && self.ve(p) {
                let crate::estado_fundacion::Situacion::Retornando(plan) = &k.situacion else { continue };
                let tramo = self.tramo(plan, version, tiene.get(&(pb::TipoEntidad::Caravana as i32, id)), &self.ojos);
                let sello = Sello(version, tramo.as_ref().map_or_else(|v| *v, |t| t.last().map_or(0, |v| v.en)));
                nombradas.extend(k.faccion);
                v.push(visible(pb::TipoEntidad::Caravana, id, sello, move || Some(Cuerpo::Caravana(self.fundacion_avistada(k, p, plan)))));
            }
        }

        // Los sitios: lo propio como en `FACCION`; lo ajeno que se ve, redactado; lo ajeno que no se ve y se recuerda, como ficha.
        let mut vistos: BTreeSet<Sitio> = BTreeSet::new();
        // La plaza ajena donde está el héroe de la sesión (2026-10-29, pedido del autor): quien está dentro, sea de la Facción que sea, la ve con su trazado para navegarla y ve sus órdenes de
        // mercado abiertas para tomarlas. Desde fuera, nada de eso. La propia ya va entera en `ASENTAMIENTO`.
        let dentro_de = match viewer.and_then(|h| n.heroe(h)).map(|h| h.heroe.presencia.ubicacion) {
            Some(Ubicacion::Asentamiento(a)) => e.asentamientos.get(&u64::from(a)).filter(|a| Some(a.faccion) != self.faccion).map(|a| a.id),
            _ => None,
        };
        // El pueblo donde está (2026-11-02, para la vista 3D del cliente): va siempre, aunque no se vea ni caiga en el rectángulo, con su planta; sea de su Facción o ajeno.
        let en_pueblo = match viewer.and_then(|h| n.heroe(h)).map(|h| h.heroe.presencia.ubicacion) {
            Some(Ubicacion::Pueblo(p)) => Some(p),
            _ => None,
        };
        // La avanzada donde está (2026-11-16): si es ajena, va con el estilo de época de su madre para la vista 3D de dentro, como la plaza ajena desde dentro.
        let en_avanzada = match viewer.and_then(|h| n.heroe(h)).map(|h| h.heroe.presencia.ubicacion) {
            Some(Ubicacion::Avanzada(x)) => Some(x),
            _ => None,
        };
        let mut con_ordenes = BTreeSet::new();
        for a in e.asentamientos.values() {
            let duena = Some(a.faccion) == self.faccion;
            let dentro = dentro_de == Some(a.id);
            if dentro || (rect.contiene(a.posicion) && (duena || self.ve(a.posicion))) {
                vistos.insert(Sitio::Plaza(a.id));
                let id = a.id;
                if duena {
                    v.extend(self.propia_a_la_puerta(viewer, a).unwrap_or_else(|| self.propias_de(Clase::Asentamiento, a.id, a.version)));
                } else if dentro {
                    nombradas.push(a.faccion);
                    // Su sello sigue también al interior: una obra o una celda de muralla que avanza se ve desde dentro.
                    v.push(visible(pb::TipoEntidad::Asentamiento, id, Sello(n.version_de(Clase::Asentamiento, a.id), 1), move || Some(Cuerpo::Asentamiento(plaza_desde_dentro(n, a.id)))));
                } else {
                    nombradas.push(a.faccion);
                    v.push(visible(pb::TipoEntidad::Asentamiento, id, Sello(a.version, 0), move || Some(Cuerpo::Asentamiento(plaza_avistada(n, a.id)))));
                }
            }
            // Las órdenes de una plaza ajena llegan con el héroe dentro, con una caravana de la Facción esperando en ella, con un informe de órdenes de su región vigente (tanda 69 §7) o con acuerdo
            // comercial (o alianza o vasallaje) con su Facción, estén o no en el rectángulo; una sola vez aunque se den varias.
            if !duena && (dentro || con_caravana_dentro.contains(&a.id) || self.ordenes_a_la_vista.contains(&a.id)) {
                con_ordenes.insert(a.id);
            }
            for p in &a.economia.pueblos {
                let Some(pos) = n.posicion_del_pueblo(p) else { continue };
                let dentro = en_pueblo == Some(p.id) && p.activo();
                if dentro || (rect.contiene(pos) && (duena || self.ve(pos))) {
                    vistos.insert(Sitio::Pueblo(p.id));
                    let version = n.version_de(Clase::Pueblo, p.id);
                    nombradas.push(a.faccion);
                    let mut suyos = if duena { self.propias_de(Clase::Pueblo, p.id, version) } else { self.pueblo_avistado(a.id, p, pos, version) };
                    if dentro {
                        // La misma copia con la planta, con otro sello: llega al entrar y se va al salir.
                        let (madre, pid) = (a.id, p.id);
                        let clave = (pb::TipoEntidad::Pueblo as i32, pid);
                        suyos.retain(|x| x.clave != clave);
                        suyos.push(visible(pb::TipoEntidad::Pueblo, pid, Sello(version, 1), move || pueblo_desde_dentro(n, madre, pid, duena)));
                    }
                    v.extend(suyos);
                }
            }
            for x in &a.economia.avanzadas {
                let dentro = en_avanzada == Some(x.id);
                if dentro || (rect.contiene(x.posicion) && (duena || self.ve(x.posicion))) {
                    vistos.insert(Sitio::Avanzada(x.id));
                    let version = n.version_de(Clase::Avanzada, x.id);
                    nombradas.push(a.faccion);
                    let estilo = (dentro && !duena).then(|| super::estilo_epoca(a.estilo));
                    v.extend(if duena { self.propias_de(Clase::Avanzada, x.id, version) } else { self.avanzada_avistada(Some(a.id), x, version, estilo) });
                }
            }
        }
        v.extend(self.ordenes_activas(con_ordenes));
        for x in n.avanzadas_huerfanas().filter(|x| rect.contiene(x.posicion) && self.ve(x.posicion)) {
            vistos.insert(Sitio::Avanzada(x.id));
            v.extend(self.avanzada_avistada(None, x, n.version_de(Clase::Avanzada, x.id), None));
        }
        // Lo que la Facción sabe de cada sitio que no ve ahora, esté o no en el rectángulo (2026-12-07): con el mapa cerrado o mirando a otra parte, la crónica, los avisos y la taberna
        // siguen teniendo el nombre y la ficha de cada plaza conocida.
        for (&s, f) in self.fichas.iter().filter(|(s, _)| !vistos.contains(s)) {
            let d = &f.datos;
            nombradas.push(d.faccion);
            let sello = Sello(u64::from(d.faccion) << 32 | u64::from(d.nivel) << 2 | d.estado as u64, f.conocido_en ^ d.radio.rotate_left(20));
            v.push(visible(pb::TipoEntidad::FichaConocida, numero_de_sitio(s), sello, move || Some(Cuerpo::FichaConocida(ficha_conocida(s, id_de_sitio(s), f)))));
        }

        // La intel de la taberna: las Miradas de la Facción mientras enfrían su zona (las de los aliados solo prestan sus ojos) y sus Informes de plaza, con su fecha. Lo comprado va siempre,
        // esté o no en el rectángulo (2026-12-07): son pocas y la taberna las enseña con el mapa cerrado.
        if let Some(f) = self.faccion {
            for m in e.memoria.miradas.iter().filter(|m| m.faccion == f && m.libre_en > t) {
                v.push(visible(pb::TipoEntidad::MiradaIntel, m.id, Sello(m.id, m.libre_en), move || Some(Cuerpo::Mirada(mirada_intel(m)))));
            }
            for (&id, &i) in &self.informes {
                v.push(visible(pb::TipoEntidad::InformePlaza, id, Sello(0, i.conocido_en), move || Some(Cuerpo::Informe(informe_de_plaza(id, i)))));
            }
        }

        // Campamentos de bandidos que se ven ahora (sin memoria: aparecen y desaparecen).
        for b in e.combate.bandidos.values().filter(|b| rect.contiene(b.posicion) && self.ve(b.posicion)) {
            v.push(visible(pb::TipoEntidad::CampamentoBandidos, b.id, Sello(n.version_de(Clase::Bandidos, b.id), 0), move || Some(Cuerpo::CampamentoBandidos(propios::campamento_bandidos(n, b)))));
        }

        // Los Aedas itinerantes que se ven ahora (6G; Niebla §5.4), redactados como una columna ajena: dónde están, el tramo visible de su plan si van de camino (con el horizonte corto que el
        // muestreo renueva) y la plaza en que están parados; nunca adónde van, hasta cuándo se quedan ni dónde estuvieron. No son de nadie ni una clase del registro (6D, duda 7): su sello sale de su
        // plan o de su estancia.
        for &(a, p) in self.aedas.iter().filter(|(_, p)| rect.contiene(*p)) {
            let id = u64::from(a.id);
            let (plan_, huella) = (a.plan.clone().unwrap_or_default(), huella_de_aeda(a));
            let tramo = self.tramo(&plan_, huella, tiene.get(&(pb::TipoEntidad::Aeda as i32, id)), &self.ojos);
            let sello = Sello(huella, tramo.as_ref().map_or_else(|v| *v, |t| t.last().map_or(0, |v| v.en)));
            v.push(visible(pb::TipoEntidad::Aeda, id, sello, move || Some(Cuerpo::AedaItinerante(self.aeda_avistado(a, p, &plan_)))));
        }

        // Campamentos de mercenarios explorados, o donde el héroe reside o está.
        let suyo = |c: u32| viewer.and_then(|h| n.heroe(h)).is_some_and(|h| h.heroe.presencia.ubicacion == Ubicacion::Mercenarios(c) || h.heroe.residencia == Some(militar::heroe::Residencia::Campamento(c)));
        for (c, puerta) in n.puertas_de_campamentos() {
            if rect.contiene(puerta) && (suyo(c) || self.celdas.as_ref().is_some_and(|m| m.explorado_en(puerta))) {
                // Desde fuera, solo lo que se pinta en el mapa (tanda 5 de tráfico, 2026-12-07): dónde está, de qué origen son sus tiendas y sus edificios. Su mercado, su tablón, sus fondos y
                // quién está dentro son de lo de dentro (`CAMPAMENTO`), como ya lo era quién está (decisión del autor del 2026-11-29, hallazgo 104).
                let de_fuera = move || interior::campamento_de_fuera(n, c).map(Cuerpo::CampamentoMercenarios);
                v.push(visible(pb::TipoEntidad::CampamentoMercenarios, u64::from(c), Sello(n.version_de(Clase::Campamento, u64::from(c)), 0), de_fuera));
            }
        }

        // Batallas activas que se ven o en que está su Facción, como las ve él (entera si combate; si no, resumida con el lado al que podría unirse).
        for b in n.batallas_activas() {
            let suya = self.faccion.is_some_and(|f| [b.ticket.atacante.faccion, b.ticket.defensor.faccion].contains(&Some(f)));
            if rect.contiene(b.punto) && (suya || self.ve(b.punto)) {
                nombradas.extend([b.ticket.atacante.faccion, b.ticket.defensor.faccion].into_iter().flatten());
                v.push(visible(pb::TipoEntidad::Batalla, b.id, Sello(n.version_de(Clase::Batalla, b.id), 0), move || Some(Cuerpo::Batalla(propios::batalla(n, b, propios::Espectador::Heroe(viewer))))));
            }
        }

        // Héroes ajenos: los que van en una columna de la vista y los que están dentro de la plaza donde está él; solo lo público. El suyo está entero en `HEROE`.
        if let Some(Ubicacion::Asentamiento(a)) = viewer.and_then(|h| n.heroe(h)).map(|h| h.heroe.presencia.ubicacion) {
            heroes.extend(self.de_todas.dentro_de(n, a));
        }
        heroes.sort_unstable();
        heroes.dedup();
        for h in heroes.into_iter().filter(|&h| Some(h) != viewer) {
            let Some(version) = self.de_todas.version_de_heroe(n, h) else { continue };
            // El de otra Facción va recortado: si cambia de Facción, el sello lo vuelve a mandar.
            let suyo = self.faccion.is_some() && n.heroe(h).is_some_and(|x| x.faccion == self.faccion);
            v.push(visible(pb::TipoEntidad::Heroe, h, Sello(version, i64::from(suyo)), move || Some(Cuerpo::Heroe(heroe_publico(n, h, suyo)))));
        }

        // La zona de la Facción, fundida: el contorno de la unión de las zonas recortadas de sus plazas (las de la misma Facción se solapan), con los huecos que rodea sin reclamar.
        if let Some(f) = self.faccion {
            let plazas: Vec<&crate::estado::Asentamiento> = n.plazas_de(f).collect();
            if !plazas.is_empty() {
                let version = plazas.iter().map(|a| a.version).max().unwrap_or(0);
                v.push(visible(pb::TipoEntidad::ZonaFaccion, u64::from(f), Sello(version, plazas.len() as i64), move || Some(Cuerpo::ZonaFaccion(zona_faccion(n, f)))));
            }
        }

        // Los caminos de la red con algún extremo explorado y alguno dentro del rectángulo, con el escalón de cada arista, y las rutas vigentes de la Facción. Las aristas no salen nunca de la red y lo
        // explorado solo crece, así que cuántas son dice si cambiaron; los escalones y las rutas, la huella de las rutas vigentes (qué pares y, de las propias, cuándo se lanzaron).
        if let Some(m) = &self.celdas {
            // Regla (decisión del autor del 2026-10-27): solo viajan las rutas de la propia Facción (las ajenas dirían quién comercia con quién); el escalón de cada arista cuenta todas.
            let faccion = self.faccion;
            let propia = move |r: &RutaComercial| Some(r.faccion) == faccion;
            // Lo explorado y la huella son de la perspectiva: una vez para todas sus sesiones; el rectángulo, de cada una.
            let (exploradas, huella) = self.red.get_or_init(|| {
                let exploradas = e.comercio.red.aristas().filter(|a| arista_en(a, |p| m.explorado_en(p))).collect();
                let huella = n.rutas_vigentes().fold(0u64, |h, r| h.rotate_left(7) ^ (u64::from(r.origen) << 32 | u64::from(r.destino)) ^ if propia(r) { r.ultimo_lanzamiento as u64 } else { 0 });
                (exploradas, huella)
            });
            let huella = *huella;
            let aristas: Vec<&Arista> = exploradas.iter().copied().filter(|a| arista_en(a, |p| rect.contiene(p))).collect();
            if !aristas.is_empty() {
                v.push(visible(pb::TipoEntidad::RedCaminos, 0, Sello(huella, aristas.len() as i64), move || Some(Cuerpo::RedCaminos(red_caminos(n, &aristas, propia)))));
            }
        }

        // Las relaciones activas entre Facciones son públicas (5D): las ve cualquiera, sin niebla ni rectángulo, como en `FACCION`. Una que se rompe sale de la vista.
        for r in e.politica.relaciones.activas() {
            nombradas.extend([r.a, r.b]);
            v.push(visible(pb::TipoEntidad::RelacionPolitica, r.id, Sello(n.version_de(Clase::Relacion, r.id), 0), move || Some(Cuerpo::Relacion(propios::relacion(n, r)))));
        }
        // Las demás Facciones que nombra lo que se ve (sus columnas, caravanas, plazas, pueblos, avanzadas, fichas y batallas, y las relaciones y los títulos, que son públicos), en su forma pública
        // (5H): nombre, sigilo, nivel, reputación, dirigentes, ciudadanos, solicitudes y Liga, sin niebla. La propia va entera en `FACCION`. Su clave y su sello se calculan una vez por perspectiva.
        nombradas.sort_unstable();
        nombradas.dedup();
        // Sin bandera, todas (2026-10-27, pedido del autor): son las Facciones a las que puede pedir el ingreso. Quien no tiene Facción mira solo con su héroe: son pocas sesiones.
        let todas = self.faccion.is_none();
        for (f, clave, sello) in self.de_todas.publicas.iter().filter(|(f, _, _)| Some(*f) != self.faccion && (todas || nombradas.binary_search(f).is_ok())) {
            let f = *f;
            v.push(Visible { clave: *clave, sello: *sello, cuerpo: Box::new(move || Some(Cuerpo::Faccion(propios::faccion_publica(n, f)))) });
        }
        // Los títulos de prestigio son públicos (5F): los ve cualquiera, como las relaciones. Uno que desaparece sale de la vista.
        for x in &e.politica.titulos {
            nombradas.push(x.poseedor);
            v.push(visible(pb::TipoEntidad::Titulo, x.id.indice(), Sello(n.version_de(Clase::Titulo, x.id.indice()), 0), move || Some(Cuerpo::Titulo(propios::titulo(n, x)))));
        }
        v
    }

    /// Las órdenes de mercado activas de las plazas ajenas `plazas`, en una sola pasada por el libro (2026-10-29: quien está dentro; Comercio_Caravanas §5.8.8: la Facción con una caravana esperando en ella), para tomarlas.
    fn ordenes_activas(&self, plazas: BTreeSet<u64>) -> impl Iterator<Item = Visible<'_>> + '_ {
        let n = self.n;
        n.estado().comercio.libro.ordenes.iter().filter(move |o| o.estado == EstadoOrden::Activa && plazas.contains(&u64::from(o.asentamiento))).map(move |o| {
            visible(pb::TipoEntidad::OrdenMercado, o.id, Sello(n.version_de(Clase::OrdenMercado, o.id), 0), move || Some(Cuerpo::OrdenMercado(pb::OrdenMercado { apartado: 0, ..propios::orden_de_mercado(n, o) })))
        })
    }

    /// Una plaza propia a cuya puerta está la columna del héroe de la sesión: su ficha con el almacén (Niebla_De_Guerra §5.4, la parte del almacén de `detalleDeAvistados`). Su secuencia interior
    /// entra en el sello, así que el almacén se renueva con cada paso de minuto mientras la columna sigue a la puerta. `None` si no hay columna a su puerta.
    fn propia_a_la_puerta(&self, viewer: Option<u64>, a: &'n crate::estado::Asentamiento) -> Option<Vec<Visible<'_>>> {
        let (n, e) = (self.n, self.n.estado());
        let columna = e.ejercitos.get(&e.ejercito_de_heroe(viewer?)?)?;
        if !n.en_la_puerta_de_plaza(a, columna.posicion_en(self.t)) {
            return None;
        }
        let interior = n.version_interior(a.id)?;
        Some(vec![visible(pb::TipoEntidad::Asentamiento, a.id, Sello(a.version, interior as i64 + 1), move || {
            let Some((_, _, Cuerpo::Asentamiento(ficha))) = propios::proyectar(n, propios::Espectador::Heroe(None), Clase::Asentamiento, a.id).existen.into_iter().next() else { return None };
            let (eco, tendencia) = (&a.economia, &a.economia.tendencia);
            let almacen = asentamiento::recurso::TODOS.iter().map(|&r| (r.nombre().to_owned(), propios::existencia(&eco.almacen, r, Some(tendencia)))).collect();
            Some(Cuerpo::Asentamiento(pb::Asentamiento { almacen, ..ficha }))
        })])
    }

    /// El tramo de un plan ajeno que toca mandar: el que el cliente ya tiene (`Err(dónde acaba)`) si es de la misma versión y le dura aún [`radios::RENOVAR_MS`] o más, o el plan llega a su fin
    /// dentro de él; si no, el tramo nuevo al alcance de los ojos y dentro del horizonte de 30 s.
    fn tramo(&self, plan: &Plan, version: u64, tiene: Option<&Sello>, ojos: &[Ojo]) -> Result<Vec<Vertice>, i64> {
        self.tramo_con(plan, version, tiene, || tramo_visible(plan, self.t, radios::HORIZONTE_MS, ojos))
    }

    /// Como [`Mirada::tramo`], con el tramo nuevo de `calcular` (el de una columna sale de lo calculado para la perspectiva).
    fn tramo_con(&self, plan: &Plan, version: u64, tiene: Option<&Sello>, calcular: impl FnOnce() -> Vec<Vertice>) -> Result<Vec<Vertice>, i64> {
        if plan.vertices.is_empty() {
            return Ok(Vec::new());
        }
        if let Some(&Sello(v, hasta)) = tiene {
            if v == version && (hasta - self.t >= radios::RENOVAR_MS || plan.fin().is_some_and(|f| f <= hasta)) {
                return Err(hasta);
            }
        }
        Ok(calcular())
    }

    /// El tramo visible de la columna `k` de `vistas`, calculado una vez por perspectiva.
    fn tramo_de_columna(&self, k: usize) -> &Vec<Vertice> {
        self.tramo_col[k].get_or_init(|| tramo_visible(&self.de_todas.columnas[self.vistas[k]].0.plan, self.t, radios::HORIZONTE_MS, &self.ojos))
    }

    /// Lo propio de una clase (las mismas entidades que en `FACCION`: la ficha de la plaza; el pueblo, la avanzada y sus obras).
    /// Se proyecta una vez por perspectiva (2026-11-05, escalado): todas las sesiones de la Facción ven lo mismo de lo suyo.
    fn propias_de(&self, clase: Clase, id: u64, version: u64) -> Vec<Visible<'_>> {
        let n = self.n;
        let hecha = self.propias_hechas.lock().unwrap_or_else(|e| e.into_inner()).get(&(clase, id)).cloned();
        // Se proyecta fuera del cerrojo: otra sesión de la perspectiva, en otro hilo, puede proyectarla a la vez; queda la primera.
        let hecha = hecha.unwrap_or_else(|| {
            let nueva = Arc::new(propios::proyectar(n, propios::Espectador::Heroe(None), clase, id).existen);
            self.propias_hechas.lock().unwrap_or_else(|e| e.into_inner()).entry((clase, id)).or_insert(nueva).clone()
        });
        (0..hecha.len())
            .map(|k| {
                // Lo propio de un sitio lleva su número: la plaza; el pueblo o la avanzada y su obra.
                let (tipo, hecha) = (hecha[k].0, hecha.clone());
                visible(tipo, id, Sello(version, 0), move || Some(hecha[k].2.clone()))
            })
            .collect()
    }

    /// La columna ajena (`EjercitoAvistado`): quién es, de quién, de qué tipo, quiénes van (los rombos), si está en formación, dónde está y el tramo visible de su plan; `te_sigue` si persigue a una
    /// columna propia, y las caravanas que lleva adjuntas. Ni carro, ni víveres, ni Líder, ni destino; lo que lleva cada héroe (tipo de tropa y cantidad) va en su `HeroePublico`.
    fn ejercito_avistado(&self, x: &Ejercito, tramo: &[Vertice]) -> pb::Ejercito {
        let tramo = tramo.to_vec();
        pb::Ejercito {
            id: ids::ejercito(x.id),
            version: x.version,
            faccion_id: x.columna.faccion.map_or(String::new(), ids::faccion),
            participantes: x.columna.participantes.iter().map(|p| pb::Participante { heroe_id: ids::heroe(p.heroe), unido_en_ms: 0 }).collect(),
            tipo: if x.columna.tipo == militar::columna::TipoColumna::Personal { pb::TipoColumna::ColumnaPersonal } else { pb::TipoColumna::ColumnaEjercito } as i32,
            formacion_expira_en_ms: x.columna.formacion_expira_en,
            estado: if x.marchando() { pb::EstadoColumna::ColumnaMarchando } else { pb::EstadoColumna::ColumnaEstacionada } as i32,
            posicion: Some(punto(x.posicion_en(self.t))),
            plan: (!tramo.is_empty()).then(|| plan(&Plan::nuevo(x.plan.generacion, tramo))),
            te_sigue: x.persiguiendo.is_some_and(|presa| self.propias.contains(&presa)),
            // La Caravana de Fundación enganchada se ve detrás del ejército (decisión del autor del 2026-10-27).
            caravana_fundacion_id: self.n.estado().fundacion.de_columna(x.id).map(ids::caravana),
            // Las caravanas que lleva adjuntas (decisión del autor del 2026-10-31): sus ids, para dibujarlas detrás; cada una viaja aparte como caravana avistada.
            caravanas_adjuntas_ids: x.caravanas_adjuntas.iter().map(|c| ids::caravana(*c)).collect(),
            ..Default::default()
        }
    }

    /// La caravana ajena (`CaravanaAvistada`): de qué Facción (la de su plaza de origen), dónde está, el tramo visible de su plan, si va escoltada y qué recursos lleva, sin cantidades.
    fn caravana_avistada(&self, c: &Caravana, p: Punto, plan_: &Plan, ojos: &[Ojo]) -> pb::Caravana {
        let e = self.n.estado();
        let tramo = if plan_.vertices.is_empty() { Vec::new() } else { tramo_visible(plan_, self.t, radios::HORIZONTE_MS, ojos) };
        let mut recursos: Vec<String> = c.contenido.iter().filter(|(_, &q)| q > 0).map(|(r, _)| r.nombre().to_owned()).collect();
        recursos.sort();
        pb::Caravana {
            id: ids::caravana(c.id),
            version: self.n.version_de(Clase::Caravana, c.id),
            faccion_id: e.asentamientos.get(&u64::from(c.origen)).map(|a| ids::faccion(a.faccion)),
            posicion: Some(punto(p)),
            plan: (!tramo.is_empty()).then(|| plan(&Plan::nuevo(plan_.generacion, tramo))),
            escoltada: c.estado == EstadoCaravana::Adjunta || !c.escolta.is_empty() || !c.escolta_mercenarios.is_empty(),
            recursos_avistados: recursos,
            ..Default::default()
        }
    }

    /// El Aeda itinerante que se ve (6G): dónde está ahora, el tramo visible de su plan y la plaza en que está parado.
    fn aeda_avistado(&self, a: &tecnologia::itinerantes::AedaItinerante, p: Punto, plan_: &Plan) -> pb::AedaItinerante {
        let tramo = if plan_.vertices.is_empty() { Vec::new() } else { tramo_visible(plan_, self.t, radios::HORIZONTE_MS, &self.ojos) };
        pb::AedaItinerante {
            id: ids::aeda(a.id),
            posicion: Some(punto(p)),
            en_asentamiento_id: a.en.map(|x| ids::asentamiento(u64::from(x))),
            plan: (!tramo.is_empty()).then(|| plan(&Plan::nuevo(plan_.generacion, tramo))),
            ..Default::default()
        }
    }

    /// La Caravana de Fundación ajena que vuelve sola, como `caravana_avistada`: su tipo, su Facción, dónde está, el tramo visible de su plan y qué lleva, sin cantidades.
    fn fundacion_avistada(&self, k: &crate::estado_fundacion::CaravanaFundacion, p: Punto, plan_: &Plan) -> pb::Caravana {
        let tramo = tramo_visible(plan_, self.t, radios::HORIZONTE_MS, &self.ojos);
        let mut recursos: Vec<String> = k.contenido.iter().filter(|(_, &q)| q > 0).map(|(r, _)| r.nombre().to_owned()).collect();
        recursos.sort();
        pb::Caravana {
            id: ids::caravana(k.id),
            version: self.n.version_de(Clase::Caravana, k.id),
            tipo: pb::TipoCaravana::CaravanaDeFundacion as i32,
            faccion_id: k.faccion.map(ids::faccion),
            posicion: Some(punto(p)),
            plan: (!tramo.is_empty()).then(|| plan(&Plan::nuevo(plan_.generacion, tramo))),
            recursos_avistados: recursos,
            ..Default::default()
        }
    }

    /// El pueblo ajeno que se ve: de qué plaza es, dónde, qué extrae y si lo asedian; sin almacén, carro ni guarnición. Mientras es una obra, la obra sin lo pedido ni lo entregado.
    fn pueblo_avistado(&self, madre: u64, p: &asentamiento::pueblos::Pueblo, pos: Punto, version: u64) -> Vec<Visible<'_>> {
        let n = self.n;
        let (pid, madre_id) = (p.id, ids::asentamiento(madre));
        if p.activo() {
            let tipo = p.nombre_de_tipo().to_owned();
            let nodo = p.nodo().map(ids::nodo).unwrap_or_default();
            let rebano = p.rebano.as_ref().map(|r| (r.especie.clone(), r.cabezas));
            let nombre = p.nombre.clone();
            let incidente = propios::incidente(p.incidente);
            // La cría sube las cabezas sin cambiar la versión del pueblo: las cabezas enteras van en el sello, así que el rebaño vuelve a viajar cuando cambia.
            let sello = Sello(version, rebano.as_ref().map_or(0, |r| r.1 / 1_000));
            return vec![visible(pb::TipoEntidad::Pueblo, pid, sello, move || {
                Some(Cuerpo::Pueblo(pb::Pueblo {
                    id: ids::pueblo(pid),
                    version,
                    asentamiento_madre_id: madre_id.clone(),
                    nodo_id: nodo.clone(),
                    tipo_extractor: tipo.clone(),
                    posicion: Some(punto(pos)),
                    batalla_id: propios::batalla_sobre(n, Ubicacion::Pueblo(pid)),
                    // El rebaño de una aldea ganadera se ve también desde fuera (decisión del autor del 2026-11-25): Conquest pinta sus vacas.
                    rebano_especie: rebano.as_ref().map(|r| r.0.clone()),
                    rebano_cabezas: rebano.as_ref().map(|r| r.1),
                    nombre: nombre.clone(),
                    incidente: incidente.clone(),
                    ..Default::default()
                }))
            })];
        }
        let nodo = p.nodo().map(ids::nodo);
        let tipo = if p.es_aldea() { pb::TipoObra::ObraAldea } else { pb::TipoObra::ObraPueblo };
        vec![visible(pb::TipoEntidad::ObraDeMapa, pid, Sello(version, 0), move || {
            Some(Cuerpo::Obra(pb::ObraDeMapa { id: ids::obra(pid), version, asentamiento_madre_id: madre_id.clone(), tipo: tipo as i32, posicion: Some(punto(pos)), nodo_id: nodo.clone(), ..Default::default() }))
        })]
    }

    /// La avanzada ajena que se ve: de qué plaza, su etapa, si está en ruinas, su vista y si la asedian; sin almacén ni guarnición ni tropas elegidas. Con una obra en marcha, la obra sin lo pedido ni lo
    /// entregado. Con `estilo` (quien está dentro), el estilo de época de su madre, con otro sello: llega al entrar y se va al salir.
    fn avanzada_avistada(&self, madre: Option<u64>, x: &asentamiento::avanzadas::Avanzada, version: u64, estilo: Option<pb::EstiloEpoca>) -> Vec<Visible<'_>> {
        let n = self.n;
        let (vid, madre_id, pos) = (x.id, madre.map(ids::asentamiento).unwrap_or_default(), x.posicion);
        let mut v = Vec::new();
        if x.estado != asentamiento::avanzadas::Estado::EnConstruccion {
            let (etapa, ruinas) = (x.etapa.indice() as u32 + 1, x.en_ruinas());
            let invulnerable = match x.estado {
                asentamiento::avanzadas::Estado::EnRuinas { invulnerable_hasta } => invulnerable_hasta,
                _ => None,
            };
            let madre_id = madre_id.clone();
            let incidente = propios::incidente(x.incidente);
            v.push(visible(pb::TipoEntidad::Avanzada, vid, Sello(version, i64::from(estilo.is_some())), move || {
                Some(Cuerpo::Avanzada(pb::Avanzada {
                    id: ids::avanzada(vid),
                    version,
                    asentamiento_madre_id: madre_id.clone(),
                    etapa,
                    posicion: Some(punto(pos)),
                    estado: if ruinas { pb::EstadoAvanzada::AvanzadaEnRuinas } else { pb::EstadoAvanzada::AvanzadaActiva } as i32,
                    radio_vision: n.estado().reglas.economia.militar.vision.avanzada,
                    invulnerable_hasta_ms: invulnerable,
                    batalla_id: propios::batalla_sobre(n, Ubicacion::Avanzada(vid)),
                    estilo_epoca_madre: estilo,
                    incidente: incidente.clone(),
                    ..Default::default()
                }))
            }));
        }
        if let Some(o) = &x.obra {
            let tipo = match o.tipo {
                asentamiento::avanzadas::TipoObra::Construir => pb::TipoObra::ObraAvanzada,
                asentamiento::avanzadas::TipoObra::Mejorar => pb::TipoObra::ObraMejoraAvanzada,
                asentamiento::avanzadas::TipoObra::Reparar => pb::TipoObra::ObraReparacion,
            } as i32;
            let destino = (o.tipo != asentamiento::avanzadas::TipoObra::Construir).then(|| ids::avanzada(vid));
            v.push(visible(pb::TipoEntidad::ObraDeMapa, vid, Sello(version, 0), move || {
                Some(Cuerpo::Obra(pb::ObraDeMapa { id: ids::obra(vid), version, asentamiento_madre_id: madre_id.clone(), tipo, posicion: Some(punto(pos)), destino_id: destino.clone(), ..Default::default() }))
            }));
        }
        v
    }
}

/// Lo que distingue un tramo de la vida de un Aeda itinerante de otro (6G): cuándo salió o hasta cuándo se queda, dónde y en qué plaza. Hace de versión en su sello (no es una clase del registro).
fn huella_de_aeda(a: &tecnologia::itinerantes::AedaItinerante) -> u64 {
    let cuando = a.plan.as_ref().and_then(Plan::inicio).or(a.hasta).unwrap_or(0) as u64;
    cuando.rotate_left(8) ^ a.en.map_or(0, |x| u64::from(x) + 1) ^ (a.posicion.x as u64).rotate_left(21) ^ (a.posicion.y as u64).rotate_left(42)
}

/// ¿Va la caravana adjunta a una columna propia?
fn propias_adjunta(e: &crate::estado::Estado, c: &Caravana, propias: &BTreeSet<u64>) -> bool {
    c.estado == EstadoCaravana::Adjunta && propias.iter().filter_map(|id| e.ejercitos.get(id)).any(|x| x.caravanas_adjuntas.contains(&c.id))
}

/// La plaza ajena avistada desde fuera (`AsentamientoAvistado`): la ficha (id, Facción, sitio, nivel, zona, asedio, nombre, si tiene muralla y si tiene Mercado activo), **sin la lista de edificios** (decisión
/// del autor, 2026-11-07: desde fuera solo se sabe si hay Mercado y muralla); nunca su almacén, su población, sus obras, su cola, sus pueblos y avanzadas, sus políticas ni su trazado.
pub fn plaza_avistada(n: &Nucleo, id: u64) -> pb::Asentamiento {
    let a = &n.estado().asentamientos[&id];
    let mut p = ficha_de_asentamiento(a, &n.poligono_zona(id), propios::batalla_sobre(n, Ubicacion::Asentamiento(id as u32)));
    p.pueblos_ids.clear();
    p.avanzadas_ids.clear();
    p.levantamiento = propios::levantamiento(n, id, false);
    p
}

/// La plaza ajena vista desde dentro (2026-10-29; ampliada el 2026-11-02, decisión del autor: quien está dentro ve todo lo que vería con sus ojos al moverse por ella): la de fuera
/// ([`plaza_avistada`]) con su trazado urbano, sus edificios en pie y en obra (con la obra y la mejora en curso y el daño; no los de la cola, que aún no están en el suelo) y sus recintos de
/// muralla (lo levantado y lo comprometido, celda a celda), y su forja con los metales de su Armería (Heroe_Y_Tropa §4.6). Nada más de su interior: ni la cola, ni lo parado por almacén lleno, ni de qué fuente sale cada uno, ni el almacén, la población, la
/// puerta, los cargos o quién está dentro.
/// Lo que está en el suelo: en pie, en obra, o en la cola pero dañado (la ruina que deja una conquista, `combate::conquista::aplicar_conquista`). Lo encargado
/// que aún no se ha empezado no se ve.
pub(crate) fn se_ve_desde_dentro(b: &asentamiento::edificio::Edificio) -> bool {
    b.estado != EstadoEdificio::EnCola || b.danado
}

pub fn plaza_desde_dentro(n: &Nucleo, id: u64) -> pb::Asentamiento {
    let mut p = pb::Asentamiento { trazado: interior::trazado_de(n, id), ..plaza_avistada(n, id) };
    let eco = &n.estado().asentamientos[&id].economia;
    if let Some(ciudad) = n.vista_ciudad(id) {
        p.edificios = eco
            .edificios
            .iter()
            .filter(|b| se_ve_desde_dentro(b))
            .map(|b| pb::Edificio { fuente_id: None, prioridad: None, mejora_en_cola: None, pausado_por_almacen_lleno: false, semilla_saturada: false, ancla_llena: false, ..interior::edificio(id, b, &ciudad) })
            .collect();
    }
    p.recintos = interior::recintos(id, eco).into_iter().map(|r| pb::Recinto { siguiente_celda_en_ms: None, ..r }).collect();
    // Su forja y los metales de su Armería (Heroe_Y_Tropa §4.6): quien está dentro sabe si puede forjar y cuánto pagaría.
    let (forja, metales) = interior::forja_de(n, &n.estado().asentamientos[&id]);
    (p.forja, p.metales_armeria) = (Some(forja), metales);
    // Su estilo de época (Tecnologia_Aedas §4.2): el aspecto de lo que se ve al recorrerla.
    p.estilo_epoca = Some(super::estilo_epoca(n.estado().asentamientos[&id].estilo));
    p
}

/// El pueblo donde está el héroe de la sesión (2026-11-02, pedido del hilo de la vista 3D): lo de fuera —entero si es de su Facción (`propios::pueblo`), avistado si no— más su planta
/// (`Nucleo::planta_de_pueblo`), su trazado y el nivel alcanzado de su plaza madre. `None` si ya no está activo.
pub fn pueblo_desde_dentro(n: &Nucleo, madre: u64, pid: u64, de_su_faccion: bool) -> Option<Cuerpo> {
    let (_, p) = n.pueblo(pid).filter(|(_, p)| p.activo())?;
    let base = if de_su_faccion {
        propios::pueblo(n, madre, p)
    } else {
        pb::Pueblo {
            id: ids::pueblo(pid),
            version: n.version_de(Clase::Pueblo, pid),
            asentamiento_madre_id: ids::asentamiento(madre),
            nodo_id: p.nodo().map(ids::nodo).unwrap_or_default(),
            tipo_extractor: p.nombre_de_tipo().to_owned(),
            posicion: n.posicion_de_pueblo(pid).map(punto),
            batalla_id: propios::batalla_sobre(n, Ubicacion::Pueblo(pid)),
            rebano_especie: p.rebano.as_ref().map(|r| r.especie.clone()),
            rebano_cabezas: p.rebano.as_ref().map(|r| r.cabezas),
            nombre: p.nombre.clone(),
            incidente: propios::incidente(p.incidente),
            ..Default::default()
        }
    };
    let planta = n.planta_de_pueblo(pid)?;
    let lugar = ids::pueblo(pid);
    Some(Cuerpo::Pueblo(pb::Pueblo {
        planta: planta.piezas.iter().map(|x| interior::pieza_de_planta(&lugar, x)).collect(),
        trazado: Some(interior::trazado_de_vista(&planta)),
        nivel_madre: n.estado().asentamientos.get(&madre).map(|a| a.nivel()),
        estilo_epoca_madre: n.estado().asentamientos.get(&madre).map(|a| super::estilo_epoca(a.estilo)),
        ..base
    }))
}

/// Una escuadra tal como la ve quien no es su dueño (`EscuadraQueLleva`): su tropa, cuántos soldados quedan y su nivel.
/// Una escuadra ajena tal como se ve: su tropa por su id del catálogo (`miliciaLanceros`; hasta el 2026-11-16 viajaba el nombre, «Milicia de lanceros»), sus soldados y su nivel.
pub(super) fn escuadra_que_lleva(s: &Escuadra) -> pb::EscuadraQueLleva {
    pb::EscuadraQueLleva { tropa_id: s.tropa.nombre().to_owned(), cantidad: u32::try_from(s.cantidad.max(0)).unwrap_or(u32::MAX), nivel: u32::from(s.nivel) }
}

/// El héroe ajeno (`HeroePublico`): nombre, clase, lo que lleva puesto (canon 5.16), su Facción y la tropa de cada escuadra que lleva en su columna. Nada de su
/// campamento, sus puntos, su Liderazgo, su mochila, su almacén de objetos ni si es humano o bot.
/// Si es de los tuyos (`suyo`: de la Facción de quien mira), además su nivel, hasta cuándo está herido, cuántos soldados y de qué nivel lleva cada escuadra y, si es mercenario, su marca
/// y su ficha pública: rango, renombre y grado de cada medalla, nunca su historial ni su contrato (Mercenarios_Por_Contrato §10). Del de otra Facción eso se sabe inspeccionando su columna
/// (decisión del autor del 2026-12-14).
pub fn heroe_publico(n: &Nucleo, id: u64, suyo: bool) -> pb::Heroe {
    let (h, r) = (n.heroe(id).expect("el héroe existe"), &n.estado().reglas.economia.militar);
    let en_columna = h.heroe.escuadras.iter().filter(|s| matches!(s.contenedor, Contenedor::Ejercito(_)));
    let entero = pb::Heroe {
        id: ids::heroe(id),
        version: h.heroe.escuadras.iter().map(|s| n.version_de(Clase::Escuadra, s.id)).fold(n.version_de(Clase::Heroe, id), u64::max),
        display_name: propios::nombre_de_heroe(n, id),
        class_definition_id: h.heroe.clase(r).to_owned(),
        femenino: propios::aspecto_de_heroe(n, id).0,
        avatar: Some(propios::aspecto_de_heroe(n, id).1),
        nivel: h.heroe.nivel,
        equipamiento: Some(solo_que_pieza(propios::equipamiento(&r.objetos, &h.heroe.equipo))),
        herido_hasta_ms: h.heroe.herido_hasta,
        // Su ciudadanía es pública (decisión del autor del 2026-10-27): la dice su Facción en `ciudadanos_ids` y así se sabe también de un héroe que se ve sin columna.
        faccion_id: h.faccion.map(ids::faccion),
        escuadras_que_lleva: en_columna.clone().map(escuadra_que_lleva).collect(),
        ..mercenarios::del_heroe(n, id, false)
    };
    if suyo {
        return entero;
    }
    let escuadras_que_lleva = en_columna.map(|s| pb::EscuadraQueLleva { tropa_id: s.tropa.nombre().to_owned(), ..Default::default() }).collect();
    pb::Heroe { nivel: 0, herido_hasta_ms: None, contratado: None, ficha_mercenario: None, escuadras_que_lleva, ..entero }
}

/// Del equipo de otro héroe, qué pieza lleva en cada hueco (tanda 5 de tráfico, 2026-12-07): es lo que viste su modelo en el mapa y lo que dice su ficha; sus cifras de forja, su precio y su
/// tipo no los usa nadie y viajaban con cada pieza.
fn solo_que_pieza(e: pb::Equipamiento) -> pb::Equipamiento {
    let p = |x: Option<pb::ItemInstancia>| x.map(|i| pb::ItemInstancia { item_definition_id: i.item_definition_id, ..Default::default() });
    pb::Equipamiento { arma: p(e.arma), casco: p(e.casco), torso: p(e.torso), guantes: p(e.guantes), pantalones: p(e.pantalones), botas: p(e.botas), montura: p(e.montura) }
}

/// Una Mirada de la Facción, abierta o enfriando su zona.
pub(crate) fn mirada_intel(m: &MiradaIntel) -> pb::MiradaIntel {
    pb::MiradaIntel {
        id: ids::mirada(m.id),
        version: 0,
        faccion_id: ids::faccion(m.faccion),
        origen_id: match m.origen {
            OrigenIntel::Plaza(a) => ids::asentamiento(a),
            OrigenIntel::Campamento(c) => ids::campamento(c),
        },
        centro: Some(punto(m.centro)),
        radio: m.radio,
        comprada_en_ms: m.comprada_en,
        expira_en_ms: m.expira_en,
        libre_en_ms: m.libre_en,
    }
}

/// El Informe de una plaza ajena que conserva la Facción: lo que había el día que se compró (edificios levantados y en obra, recintos, guarnición y quién estaba dentro). Nunca el almacén.
pub(crate) fn informe_de_plaza(id: u64, i: &InformeDePlaza) -> pb::InformePlaza {
    let militar::inspeccion::Contenido::Plaza { faccion, heroes, guarnicion, recintos } = &i.defensa else { unreachable!("un Informe guarda la defensa de una plaza") };
    pb::InformePlaza {
        asentamiento_id: ids::asentamiento(id),
        version: 0,
        faccion_id: ids::faccion(*faccion),
        nombre: None,
        nivel: i.nivel,
        conocido_en_ms: i.conocido_en,
        posicion: Some(punto(i.posicion)),
        edificios: i
            .edificios
            .iter()
            .map(|b| pb::EdificioInforme {
                tipo: b.tipo.nombre().to_owned(),
                posicion: b.sitio.map(punto),
                estado: if b.en_obra { pb::EstadoEdificio::EdificioEnConstruccion } else { pb::EstadoEdificio::EdificioActivo } as i32,
                nivel_interno: Some(u32::from(b.nivel_interno)),
                ambito: pb::AmbitoEdificio::Asentamiento as i32,
            })
            .collect(),
        recintos: recintos.iter().map(|r| pb::RecintoInforme { nivel: u32::from(r.nivel), celdas: propios::celdas(&r.celdas), avance: r.avance }).collect(),
        guarnicion: propios::avistadas(guarnicion),
        heroes_ids: heroes.iter().map(|&h| ids::heroe(h)).collect(),
    }
}

/// El id de un sitio recordado en el contrato: `as-N`, `pueblo-N` o `av-N`.
/// El número de la ficha de un sitio en la vista: las de plazas, pueblos y avanzadas son de una misma clase del contrato.
fn numero_de_sitio(s: Sitio) -> u64 {
    match s {
        Sitio::Plaza(x) => x << 2,
        Sitio::Pueblo(x) => x << 2 | 1,
        Sitio::Avanzada(x) => x << 2 | 2,
    }
}

fn id_de_sitio(s: Sitio) -> String {
    match s {
        Sitio::Plaza(x) => ids::asentamiento(x),
        Sitio::Pueblo(x) => ids::pueblo(x),
        Sitio::Avanzada(x) => ids::avanzada(x),
    }
}

/// La ficha de lo que se recuerda de un sitio ajeno.
pub(crate) fn ficha_conocida(s: Sitio, id: String, f: &Ficha) -> pb::FichaConocida {
    let tipo = match s {
        Sitio::Plaza(_) => pb::TipoEntidad::Asentamiento,
        Sitio::Pueblo(_) => pb::TipoEntidad::Pueblo,
        Sitio::Avanzada(_) => pb::TipoEntidad::Avanzada,
    };
    let estado = match f.datos.estado {
        EstadoSitio::Activo => pb::EstadoSitio::SitioActivo,
        EstadoSitio::EnObra => pb::EstadoSitio::SitioEnObra,
        EstadoSitio::EnRuinas => pb::EstadoSitio::SitioEnRuinas,
    };
    pb::FichaConocida {
        asentamiento_id: id,
        nombre: (!f.datos.nombre.is_empty()).then(|| f.datos.nombre.clone()),
        faccion_id: (f.datos.faccion > 0).then(|| ids::faccion(f.datos.faccion)).unwrap_or_default(),
        posicion: Some(punto(f.datos.posicion)),
        nivel: f.datos.nivel,
        conocido_en_ms: f.conocido_en,
        radio_potencial: matches!(s, Sitio::Plaza(_)).then_some(f.datos.radio),
        tipo: tipo as i32,
        estado: estado as i32,
    }
}

/// La zona de la Facción `f`, fundida: el contorno de la unión de las zonas recortadas de sus plazas, con los huecos que rodea sin reclamar (sin contornos si no tiene plazas).
pub(crate) fn zona_faccion(n: &Nucleo, f: u32) -> pb::ZonaFaccion {
    let zonas: Vec<Vec<Punto>> = n.plazas_de(f).flat_map(|a| n.lazos_zona(a.id)).collect();
    pb::ZonaFaccion { faccion_id: ids::faccion(f), contornos: territorio::contornos(&zonas).into_iter().map(|l| pb::ContornoZona { puntos: l.into_iter().map(punto).collect() }).collect() }
}

/// La red de caminos con estas aristas (el escalón de cada una cuenta todas las rutas vigentes) y las rutas vigentes que pasan `ruta`.
pub(crate) fn red_caminos(n: &Nucleo, aristas: &[&Arista], ruta: impl Fn(&RutaComercial) -> bool) -> pb::RedCaminos {
    let (pesos, reglas) = (n.pesos_de_red(), &n.estado().reglas.economia.comercio.red);
    let con_escalon: Vec<(Arista, u8)> = aristas.iter().map(|a| (**a, escalon_de_peso(reglas, pesos.get(*a).copied().unwrap_or(0)))).collect();
    let escalones = con_escalon.iter().map(|&(_, e)| u32::from(e)).collect();
    let tramos = comercio::red_caminos::tramos_de_red(&con_escalon)
        .into_iter()
        .enumerate()
        .map(|(i, t)| pb::TramoDeRed { id: format!("tramo-{i}"), escalon: u32::from(t.escalon), puntos: t.puntos.into_iter().map(|(x, y)| pb::Punto { x: x * 1_000, y: y * 1_000 }).collect() })
        .collect();
    let rutas = n.rutas_vigentes().filter(|r| ruta(r)).map(|r| ruta_comercial(n, r)).collect();
    pb::RedCaminos { version: 0, aristas: aristas.iter().map(|a| id_de_arista(a)).collect(), rutas, escalones, tramos }
}

/// Una ruta comercial vigente en el contrato (`ruta-<origen>-<destino>`), con sus aristas. La del carro de acarreo de un pueblo (paridad, 2026-10-27) va de la plaza madre al pueblo (`pueblo-N`).
fn ruta_comercial(n: &Nucleo, r: &RutaComercial) -> pb::RutaComercial {
    let destino = u64::from(r.destino);
    pb::RutaComercial {
        id: format!("ruta-{}-{}", r.origen, r.destino),
        origen_id: ids::asentamiento(u64::from(r.origen)),
        destino_id: if n.estado().comercio.rutas_acarreo.contains_key(&destino) { ids::pueblo(destino) } else { ids::asentamiento(destino) },
        faccion_id: ids::faccion(r.faccion),
        aristas: r.aristas.iter().map(id_de_arista).collect(),
        ultimo_lanzamiento_ms: r.ultimo_lanzamiento,
    }
}

/// ¿Cumple algún extremo de la arista la condición?
fn arista_en(a: &comercio::red_caminos::Arista, f: impl Fn(Punto) -> bool) -> bool {
    [a.0, a.1].into_iter().any(|(x, y)| f(Punto::new(x * 1000, y * 1000)))
}

/// El id de una arista de la red en el contrato: sus dos extremos en unidades enteras, `x1,y1:x2,y2` (los de la clave canónica, ordenados).
fn id_de_arista(a: &comercio::red_caminos::Arista) -> String {
    format!("{},{}:{},{}", a.0 .0, a.0 .1, a.1 .0, a.1 .1)
}

/// Una entidad de `ADMIN` que no tiene clase en el registro de cambios, por tipo e id del contrato.
pub type ClaveAdmin = (pb::TipoEntidad, String);

/// Mezcla `x` en una huella (FNV-1a por palabras): basta para saber si algo cambió, no es criptográfica.
fn mezclar(h: u64, x: u64) -> u64 {
    (h ^ x).wrapping_mul(0x0100_0000_01b3)
}

/// Lo que `ADMIN` ve y no tiene clase en el registro de cambios (paridad, 2026-10-27; lo llevaba el `admin/partida` del TypeScript), cada cosa con una huella que cambia si cambia lo que se
/// proyecta: la memoria de la niebla de cada Facción (`MemoriaFaccion`: lo explorado, las fichas y los Informes de plaza), las Miradas que aún enfrían su zona, la zona fundida de cada Facción con
/// plazas (con el sello de la `VISTA`: la última versión de sus plazas y cuántas son) y la red de caminos entera con todas las rutas vigentes. La sesión compara las huellas en cada reparto.
pub fn huellas_de_admin(n: &Nucleo) -> BTreeMap<ClaveAdmin, u64> {
    let (e, t) = (n.estado(), n.ahora());
    let mem = &e.memoria;
    let mut v = BTreeMap::new();
    let facciones: BTreeSet<u32> = mem.exploracion.keys().chain(mem.fichas.keys()).chain(mem.informes.keys()).copied().collect();
    for f in facciones {
        let mut h = 0xcbf2_9ce4_8422_2325;
        for c in mem.exploracion.get(&f).map(Mascara::bytes).unwrap_or_default().chunks(8) {
            h = mezclar(h, c.iter().fold(0u64, |a, &b| a << 8 | u64::from(b)));
        }
        for (&s, x) in mem.fichas.get(&f).into_iter().flatten() {
            let (k, i) = match s {
                Sitio::Plaza(i) => (0, i),
                Sitio::Pueblo(i) => (1, i),
                Sitio::Avanzada(i) => (2, i),
            };
            let d = &x.datos;
            for y in [k, i, x.conocido_en as u64, u64::from(d.faccion), u64::from(d.nivel), d.estado as u64, d.radio as u64, d.posicion.x as u64, d.posicion.y as u64] {
                h = mezclar(h, y);
            }
        }
        for (&p, i) in mem.informes.get(&f).into_iter().flatten() {
            h = mezclar(mezclar(h, p), i.conocido_en as u64);
        }
        v.insert((pb::TipoEntidad::MemoriaFaccion, ids::faccion(f)), h);
    }
    for m in mem.miradas.iter().filter(|m| m.libre_en > t) {
        v.insert((pb::TipoEntidad::MiradaIntel, ids::mirada(m.id)), m.libre_en as u64);
    }
    let mut plazas: BTreeMap<u32, (u64, u64)> = BTreeMap::new();
    for a in e.asentamientos.values() {
        let x = plazas.entry(a.faccion).or_default();
        *x = (x.0.max(a.version), x.1 + 1);
    }
    for (f, (version, cuantas)) in plazas {
        v.insert((pb::TipoEntidad::ZonaFaccion, ids::faccion(f)), mezclar(version, cuantas));
    }
    let aristas = e.comercio.red.aristas().count() as u64;
    if aristas > 0 {
        let huella = n.rutas_vigentes().fold(aristas, |h, r| mezclar(mezclar(h, u64::from(r.origen) << 32 | u64::from(r.destino)), r.ultimo_lanzamiento as u64));
        v.insert((pb::TipoEntidad::RedCaminos, "red".into()), huella);
    }
    v
}

/// El cuerpo de una entidad de [`huellas_de_admin`]. La memoria de una Facción va sin la exploración personal de los héroes sin bandera (no es de ninguna Facción).
pub fn de_admin(n: &Nucleo, (tipo, id): &ClaveAdmin) -> Option<Cuerpo> {
    let e = n.estado();
    let mem = &e.memoria;
    match tipo {
        pb::TipoEntidad::MemoriaFaccion => {
            let f = ids::parse_faccion(id)?;
            Some(Cuerpo::Memoria(pb::MemoriaFaccion {
                faccion_id: id.clone(),
                version: 0,
                exploracion: mem.exploracion.get(&f).map(|m| m.bytes().to_vec()).unwrap_or_default(),
                asentamientos: mem.fichas.get(&f).into_iter().flatten().map(|(&s, x)| (id_de_sitio(s), ficha_conocida(s, id_de_sitio(s), x))).collect(),
                informes: mem.informes.get(&f).into_iter().flatten().map(|(&p, i)| (ids::asentamiento(p), informe_de_plaza(p, i))).collect(),
            }))
        }
        pb::TipoEntidad::MiradaIntel => mem.miradas.iter().find(|m| ids::mirada(m.id) == *id).map(|m| Cuerpo::Mirada(mirada_intel(m))),
        pb::TipoEntidad::ZonaFaccion => Some(Cuerpo::ZonaFaccion(zona_faccion(n, ids::parse_faccion(id)?))),
        pb::TipoEntidad::RedCaminos => Some(Cuerpo::RedCaminos(red_caminos(n, &e.comercio.red.aristas().collect::<Vec<_>>(), |_| true))),
        _ => None,
    }
}

#[cfg(test)]
mod pruebas_desde_dentro {
    use super::*;
    use asentamiento::catalogo::Tipo;
    use asentamiento::edificio::Edificio;

    #[test]
    fn desde_dentro_se_ve_lo_que_esta_en_el_suelo_y_la_ruina_pero_no_la_cola() {
        let con = |estado, danado| Edificio { danado, ..Edificio::nuevo(1, Tipo::Mercado, estado) };
        assert!(se_ve_desde_dentro(&con(EstadoEdificio::Activo, false)));
        assert!(se_ve_desde_dentro(&con(EstadoEdificio::EnConstruccion, false)));
        assert!(se_ve_desde_dentro(&con(EstadoEdificio::EnCola, true)), "la ruina de una conquista sigue en pie");
        assert!(!se_ve_desde_dentro(&con(EstadoEdificio::EnCola, false)), "lo encargado y sin empezar no se ve");
    }
}

use super::propios;
use super::{con_brechas_y_descanso, contornos, ficha_de_asentamiento, ids, interior, mercenarios, plan, punto, sin_signo};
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
use vision::{radios, tramo_visible, Mascara, Ojos, Rect};

type Ojo = (Punto, Mil);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Perspectiva {
    Faccion(u32),
    Heroe(u64),
    Grupo { faccion: Option<u32>, heroe: u64 },
}

pub type Clave = (i32, u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sello(pub u64, pub i64);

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

pub struct DeTodas<'n> {
    columnas: Vec<(&'n Ejercito, Punto)>,
    en_el_mapa: Vec<bool>,
    publicas: Vec<(u32, Clave, Sello)>,
    de_faccion: BTreeMap<u32, BTreeSet<u64>>,
    de_cuenta: BTreeMap<&'n str, BTreeSet<u64>>,
    heroes: BTreeMap<u64, OnceLock<u64>>,
    dentro: OnceLock<BTreeMap<u32, Vec<u64>>>,
    rejilla: HashMap<(Mil, Mil), Vec<usize>>,
}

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

    fn indices<'a>(&'a self, ids: impl IntoIterator<Item = &'a u64> + 'a) -> impl Iterator<Item = usize> + 'a {
        ids.into_iter().filter_map(|id| self.columnas.binary_search_by_key(id, |(x, _)| x.id).ok())
    }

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

type Propias = Arc<Vec<(pb::TipoEntidad, String, Cuerpo)>>;

pub struct Mirada<'n> {
    n: &'n Nucleo,
    faccion: Option<u32>,
    t: Instante,
    de_todas: Arc<DeTodas<'n>>,
    ojos: Ojos,
    de_pueblo: Vec<usize>,
    grandes: OnceLock<Ojos>,
    propias: BTreeSet<u64>,
    suelo: BTreeMap<u64, Option<u32>>,
    celdas: Option<Mascara>,
    niebla: Option<pb::NieblaProyectada>,
    fichas: BTreeMap<Sitio, Ficha>,
    informes: BTreeMap<u64, &'n InformeDePlaza>,
    ordenes_a_la_vista: BTreeSet<u64>,
    aedas: Vec<(&'n tecnologia::itinerantes::AedaItinerante, Punto)>,
    candidatas: Vec<usize>,
    vistas: Vec<usize>,
    tramo_col: Vec<OnceLock<Vec<Vertice>>>,
    avistado_col: Vec<OnceLock<pb::Ejercito>>,
    propias_hechas: Mutex<BTreeMap<(Clase, u64), Propias>>,
    red: OnceLock<(Vec<&'n Arista>, u64)>,
}

fn aliados(n: &Nucleo, f: u32) -> Vec<u32> {
    n.estado().politica.relaciones.activas().filter(|r| r.incluye(f) && r.tipo != politica::relaciones::TipoRelacion::Guerra).map(|r| r.otra(f)).collect()
}

fn huella_de_zona(zona: &[Vec<Punto>]) -> u64 {
    zona.iter().flat_map(|l| std::iter::once(l.len() as u64).chain(l.iter().flat_map(|p| [p.x.cast_unsigned(), p.y.cast_unsigned()]))).fold(0xcbf2_9ce4_8422_2325, mezclar)
}

fn cuenta_de(n: &Nucleo, viewer: u64) -> Option<&str> {
    n.estado().militar.heroes.get(&viewer).map(|h| h.cuenta.as_str())
}

fn anotar(fichas: &mut BTreeMap<Sitio, Ficha>, faccion: u32, s: Sitio, datos: DatosSitio, en: Instante) {
    if datos.faccion != faccion && fichas.get(&s).is_none_or(|f| en >= f.conocido_en) {
        fichas.insert(s, Ficha { datos, conocido_en: en });
    }
}

impl<'n> Mirada<'n> {
    pub fn de(n: &'n Nucleo, perspectiva: Perspectiva) -> Self {
        Self::con(n, perspectiva, Arc::new(DeTodas::de(n)))
    }

    pub fn con(n: &'n Nucleo, perspectiva: Perspectiva, de_todas: Arc<DeTodas<'n>>) -> Self {
        let (e, t) = (n.estado(), n.ahora());
        let mem = &e.memoria;
        let (perspectiva, en_grupo) = match perspectiva {
            // shortcut: una Mirada por héroe con grupo, una por grupo si pesa con muchos grupos.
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
        let mut miran: Vec<usize> = mias.iter().copied().chain(grupo.iter().filter(|&&f| Some(f) != faccion).filter_map(|f| de_todas.de_faccion.get(f)).flat_map(|c| de_todas.indices(c))).collect();
        miran.sort_unstable();
        miran.dedup();
        let mut ojos: Vec<Ojo> = Vec::new();
        let mut de_pueblo = Vec::new();
        let mut propios = 0;
        for mios in [true, false] {
            ojos.extend(miran.iter().filter(|&&i| de_todas.en_el_mapa[i] && propias.contains(&columnas[i].0.id) == mios).map(|&i| (columnas[i].1, n.radio_de_vista(columnas[i].0))));
            for a in e.asentamientos.values().filter(|a| grupo.contains(&a.faccion) && (Some(a.faccion) == faccion) == mios) {
                for (s, p, r) in n.ojos_de(a) {
                    if matches!(s, Sitio::Pueblo(_)) {
                        de_pueblo.push(ojos.len());
                    }
                    ojos.push((p, r));
                }
            }
            if mios {
                propios = ojos.len();
            }
        }
        ojos.extend(mem.miradas.iter().filter(|m| grupo.contains(&m.faccion) && m.activa(t)).map(|m| (m.centro, m.radio)));
        if let Some(h) = en_grupo {
            let suyas: Vec<u64> = e.grupos.de_heroe(h).into_iter().flat_map(|g| &g.miembros).filter(|&&m| m != h).filter_map(|&m| e.ejercito_de_heroe(m)).collect();
            ojos.extend(de_todas.indices(&suyas).filter(|&i| de_todas.en_el_mapa[i] && miran.binary_search(&i).is_err()).map(|i| (columnas[i].1, n.radio_de_vista(columnas[i].0))));
        }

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
            let propios_ojos = &ojos[..propios];
            let a_la_vista = |p: Punto| propios_ojos.iter().any(|&(c, r)| crate::nucleo::cerca(c, p, r));
            fichas.retain(|&s, x| n.existe_sitio(s) || !a_la_vista(x.datos.posicion));
            informes.retain(|&id, i| n.existe_sitio(Sitio::Plaza(id)) || !a_la_vista(i.posicion));
        }
        let ordenes_a_la_vista = faccion
            .map(|f| {
                let mut s = n.plazas_con_ordenes_informadas(f, t);
                s.extend(e.asentamientos.values().filter(|a| a.faccion != f && e.comercian(f, a.faccion)).map(|a| a.id));
                s
            })
            .unwrap_or_default();
        let niebla = celdas.as_ref().zip(visibles.as_ref()).map(|(c, v)| vision::niebla_proyectada(c, v));
        let suelo = mias.iter().map(|&i| columnas[i].0.id).zip(n.faccion_del_suelo(&mias.iter().map(|&i| columnas[i].1).collect::<Vec<_>>())).collect();
        let vistas = de_todas.a_la_vista(&ojos);
        let ojos = Ojos::nuevos(ojos);
        let ve = |p: Punto| ojos.ve(p);
        let aedas = e.aedas.iter().map(|a| (a, a.plan.as_ref().and_then(|x| x.posicion_en(t)).unwrap_or(a.posicion))).filter(|&(_, p)| ve(p)).collect();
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
            de_pueblo,
            grandes: OnceLock::new(),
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

    pub fn ve(&self, p: Punto) -> bool {
        self.ojos.ve(p)
    }

    pub(crate) fn recuerda(&self, s: Sitio) -> bool {
        self.fichas.contains_key(&s) || matches!(s, Sitio::Plaza(id) if self.informes.contains_key(&id))
    }

    fn ojos_de_grandes(&self) -> &Ojos {
        self.grandes.get_or_init(|| Ojos::nuevos(self.ojos.lista().iter().enumerate().map(|(i, &(p, r))| (p, if self.de_pueblo.binary_search(&i).is_ok() { r } else { r.max(radios::CARAVANA_GRANDE) })).collect()))
    }

    pub fn niebla(&self) -> Option<&pb::NieblaProyectada> {
        self.niebla.as_ref()
    }

    pub fn contenido(&self, viewer: Option<u64>, rect: Rect, tiene: &BTreeMap<Clave, Sello>) -> Vec<Visible<'_>> {
        let (n, t) = (self.n, self.t);
        let e = n.estado();
        let mut v: Vec<Visible<'_>> = Vec::new();
        let mut nombradas: Vec<u32> = Vec::new();
        let suyas = viewer.and_then(|h| cuenta_de(n, h)).and_then(|c| self.de_todas.de_cuenta.get(c));
        let propia = |x: &Ejercito| self.propias.contains(&x.id) || suyas.is_some_and(|s| s.contains(&x.id));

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
            if c.estado == EstadoCaravana::EnBatalla || (matches!(c.estado, EstadoCaravana::EnTransito | EstadoCaravana::Retornando) && !crate::Nucleo::caravana_en_el_mapa(c, t)) {
                continue;
            }
            let Some(p) = n.posicion_de_caravana(c.id, t) else { continue };
            if !rect.contiene(p) {
                continue;
            }
            let id = c.id;
            let version = n.version_de(Clase::Caravana, c.id);
            if de_la_faccion(Some(c.origen)) || (c.estado != EstadoCaravana::Retornando && de_la_faccion(c.destino)) || propias_adjunta(e, c, &self.propias) {
                v.push(visible(pb::TipoEntidad::Caravana, id, Sello(version, 0), move || Some(Cuerpo::Caravana(propios::caravana(n, c)))));
                continue;
            }
            let columna = n.columna_de_caravana(c);
            if columna.is_some_and(|x| !n.en_el_mapa(x.id)) {
                continue;
            }
            let version = columna.map_or(version, |x| version.max(x.version));
            let grande = c.es_grande(flota) && matches!(c.estado, EstadoCaravana::Preparando | EstadoCaravana::EnTransito);
            let ojos = if grande { self.ojos_de_grandes() } else { &self.ojos };
            if ojos.ve(p) {
                let plan = match columna {
                    Some(x) => x.plan.clone(),
                    None => c.plan.clone().filter(|_| matches!(c.estado, EstadoCaravana::EnTransito | EstadoCaravana::Retornando)).unwrap_or_default(),
                };
                let tramo = self.tramo(&plan, version, tiene.get(&(pb::TipoEntidad::Caravana as i32, id)), ojos);
                let sello = Sello(version, tramo.as_ref().map_or_else(|v| *v, |t| t.last().map_or(0, |v| v.en)));
                nombradas.extend(e.asentamientos.get(&u64::from(c.origen)).map(|a| a.faccion));
                v.push(visible(pb::TipoEntidad::Caravana, id, sello, move || Some(Cuerpo::Caravana(self.caravana_avistada(c, p, &plan, ojos)))));
            }
        }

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

        let mut vistos: BTreeSet<Sitio> = BTreeSet::new();
        let dentro_de = match viewer.and_then(|h| n.heroe(h)).map(|h| h.heroe.presencia.ubicacion) {
            Some(Ubicacion::Asentamiento(a)) => e.asentamientos.get(&u64::from(a)).filter(|a| Some(a.faccion) != self.faccion).map(|a| a.id),
            _ => None,
        };
        let en_pueblo = match viewer.and_then(|h| n.heroe(h)).map(|h| h.heroe.presencia.ubicacion) {
            Some(Ubicacion::Pueblo(p)) => Some(p),
            _ => None,
        };
        let en_avanzada = match viewer.and_then(|h| n.heroe(h)).map(|h| h.heroe.presencia.ubicacion) {
            Some(Ubicacion::Avanzada(x)) => Some(x),
            _ => None,
        };
        let mut con_ordenes = BTreeSet::new();
        for a in e.asentamientos.values() {
            let duena = Some(a.faccion) == self.faccion;
            let dentro = dentro_de == Some(a.id);
            let cercada = n.cercos_de(a.id).any(|c| Some(c.atacante) == self.faccion);
            if dentro || (rect.contiene(a.posicion) && (duena || cercada || self.ve(a.posicion))) {
                vistos.insert(Sitio::Plaza(a.id));
                let id = a.id;
                if duena {
                    v.extend(self.propia_a_la_puerta(viewer, a).unwrap_or_else(|| self.propias_de(Clase::Asentamiento, a.id, a.version)));
                } else if dentro {
                    nombradas.push(a.faccion);
                    v.push(visible(pb::TipoEntidad::Asentamiento, id, Sello(n.version_de(Clase::Asentamiento, a.id), 1), move || Some(Cuerpo::Asentamiento(plaza_desde_dentro(n, a.id)))));
                } else {
                    nombradas.push(a.faccion);
                    v.push(visible(pb::TipoEntidad::Asentamiento, id, Sello(a.version, if cercada { 2 } else { 0 }), move || Some(Cuerpo::Asentamiento(plaza_cercada_o_avistada(n, a.id, cercada)))));
                }
            }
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
        for c in e.cercos.cercos.values() {
            let quien = propios::Espectador::Heroe(viewer);
            let dentro = viewer.and_then(|h| n.heroe(h)).is_some_and(|h| h.heroe.presencia.ubicacion == Ubicacion::Cerco(c.id));
            let parte = self.faccion.is_some_and(|f| f == c.atacante || f == c.defensor);
            let ve_la_plaza = dentro_de == Some(c.plaza) || e.asentamientos.get(&c.plaza).is_some_and(|a| self.ve(a.posicion));
            if dentro || (rect.contiene(c.posicion) && (parte || self.ve(c.posicion) || ve_la_plaza)) {
                nombradas.extend([c.atacante, c.defensor]);
                let id = c.id;
                let (suyo, defiende) = (propios::del_cerco(n, quien, c), propios::del_defensor(n, quien, c));
                let sello = Sello(n.version_de(Clase::Cerco, id), n.peso_de_turno(c, t) << 2 | i64::from(defiende) << 1 | i64::from(suyo));
                v.push(visible(pb::TipoEntidad::Cerco, id, sello, move || Some(Cuerpo::Cerco(propios::cerco(n, c, suyo, defiende)))));
            }
        }
        for x in n.avanzadas_huerfanas().filter(|x| rect.contiene(x.posicion) && self.ve(x.posicion)) {
            vistos.insert(Sitio::Avanzada(x.id));
            v.extend(self.avanzada_avistada(None, x, n.version_de(Clase::Avanzada, x.id), None));
        }
        for (&s, f) in self.fichas.iter().filter(|(s, _)| !vistos.contains(s)) {
            let d = &f.datos;
            nombradas.push(d.faccion);
            let sello = Sello(u64::from(d.faccion) << 32 | u64::from(d.nivel) << 2 | d.estado as u64, f.conocido_en ^ huella_de_zona(&d.zona).rotate_left(20).cast_signed());
            v.push(visible(pb::TipoEntidad::FichaConocida, numero_de_sitio(s), sello, move || Some(Cuerpo::FichaConocida(ficha_conocida(s, id_de_sitio(s), f)))));
        }

        if let Some(f) = self.faccion {
            for m in e.memoria.miradas.iter().filter(|m| m.faccion == f && m.libre_en > t) {
                v.push(visible(pb::TipoEntidad::MiradaIntel, m.id, Sello(m.id, m.libre_en), move || Some(Cuerpo::Mirada(mirada_intel(m)))));
            }
            for (&id, &i) in &self.informes {
                v.push(visible(pb::TipoEntidad::InformePlaza, id, Sello(0, i.conocido_en), move || Some(Cuerpo::Informe(informe_de_plaza(id, i)))));
            }
        }

        for b in e.combate.bandidos.values().filter(|b| rect.contiene(b.posicion) && self.ve(b.posicion)) {
            v.push(visible(pb::TipoEntidad::CampamentoBandidos, b.id, Sello(n.version_de(Clase::Bandidos, b.id), 0), move || Some(Cuerpo::CampamentoBandidos(propios::campamento_bandidos(n, b)))));
        }

        for &(a, p) in self.aedas.iter().filter(|(_, p)| rect.contiene(*p)) {
            let id = u64::from(a.id);
            let (plan_, huella) = (a.plan.clone().unwrap_or_default(), huella_de_aeda(a));
            let tramo = self.tramo(&plan_, huella, tiene.get(&(pb::TipoEntidad::Aeda as i32, id)), &self.ojos);
            let sello = Sello(huella, tramo.as_ref().map_or_else(|v| *v, |t| t.last().map_or(0, |v| v.en)));
            v.push(visible(pb::TipoEntidad::Aeda, id, sello, move || Some(Cuerpo::AedaItinerante(self.aeda_avistado(a, p, &plan_)))));
        }

        let suyo = |c: u32| viewer.and_then(|h| n.heroe(h)).is_some_and(|h| h.heroe.presencia.ubicacion == Ubicacion::Mercenarios(c) || h.heroe.residencia == Some(militar::heroe::Residencia::Campamento(c)));
        for (c, puerta) in n.puertas_de_campamentos() {
            if rect.contiene(puerta) && (suyo(c) || self.celdas.as_ref().is_some_and(|m| m.explorado_en(puerta))) {
                let de_fuera = move || interior::campamento_de_fuera(n, c).map(Cuerpo::CampamentoMercenarios);
                v.push(visible(pb::TipoEntidad::CampamentoMercenarios, u64::from(c), Sello(n.version_de(Clase::Campamento, u64::from(c)), 0), de_fuera));
            }
        }

        for b in n.batallas_activas() {
            let suya = self.faccion.is_some_and(|f| [b.ticket.atacante.faccion, b.ticket.defensor.faccion].contains(&Some(f)));
            if rect.contiene(b.punto) && (suya || self.ve(b.punto)) {
                nombradas.extend([b.ticket.atacante.faccion, b.ticket.defensor.faccion].into_iter().flatten());
                v.push(visible(pb::TipoEntidad::Batalla, b.id, Sello(n.version_de(Clase::Batalla, b.id), 0), move || Some(Cuerpo::Batalla(propios::batalla(n, b, propios::Espectador::Heroe(viewer))))));
            }
        }

        if let Some(Ubicacion::Asentamiento(a)) = viewer.and_then(|h| n.heroe(h)).map(|h| h.heroe.presencia.ubicacion) {
            heroes.extend(self.de_todas.dentro_de(n, a));
        }
        heroes.sort_unstable();
        heroes.dedup();
        for h in heroes.into_iter().filter(|&h| Some(h) != viewer) {
            let Some(version) = self.de_todas.version_de_heroe(n, h) else { continue };
            let suyo = self.faccion.is_some() && n.heroe(h).is_some_and(|x| x.faccion == self.faccion);
            v.push(visible(pb::TipoEntidad::Heroe, h, Sello(version, i64::from(suyo)), move || Some(Cuerpo::Heroe(heroe_publico(n, h, suyo)))));
        }

        if let Some(f) = self.faccion {
            let plazas: Vec<&crate::estado::Asentamiento> = n.plazas_de(f).collect();
            if !plazas.is_empty() {
                let version = plazas.iter().map(|a| a.version).max().unwrap_or(0);
                v.push(visible(pb::TipoEntidad::ZonaFaccion, u64::from(f), Sello(version, plazas.len() as i64), move || Some(Cuerpo::ZonaFaccion(zona_faccion(n, f)))));
            }
        }

        if let Some(m) = &self.celdas {
            let faccion = self.faccion;
            let propia = move |r: &RutaComercial| Some(r.faccion) == faccion;
            let (exploradas, huella) = self.red.get_or_init(|| {
                let exploradas = e.comercio.red.aristas().filter(|a| arista_en(a, |p| m.explorado_en(p))).collect();
                let huella = n.rutas_vigentes().fold(0u64, |h, r| h.rotate_left(7) ^ (u64::from(r.origen) << 32 | u64::from(r.destino)) ^ if propia(r) { r.ultimo_lanzamiento as u64 } else { 0 });
                (exploradas, huella)
            });
            let huella = *huella;
            let aristas: Vec<&Arista> = exploradas.iter().copied().filter(|a| arista_en(a, |p| rect.contiene(p))).collect();
            if !aristas.is_empty() {
                let cuales = aristas.iter().fold(0, |h, ((ax, ay), (bx, by))| [ax, ay, bx, by].iter().fold(h, |h, x| mezclar(h, x.cast_unsigned())));
                v.push(visible(pb::TipoEntidad::RedCaminos, 0, Sello(huella, cuales.cast_signed()), move || Some(Cuerpo::RedCaminos(red_caminos(n, &aristas, propia)))));
            }
        }

        for r in e.politica.relaciones.activas() {
            nombradas.extend([r.a, r.b]);
            v.push(visible(pb::TipoEntidad::RelacionPolitica, r.id, Sello(n.version_de(Clase::Relacion, r.id), 0), move || Some(Cuerpo::Relacion(propios::relacion(n, r)))));
        }
        nombradas.sort_unstable();
        nombradas.dedup();
        let todas = self.faccion.is_none();
        for (f, clave, sello) in self.de_todas.publicas.iter().filter(|(f, _, _)| Some(*f) != self.faccion && (todas || nombradas.binary_search(f).is_ok())) {
            let f = *f;
            v.push(Visible { clave: *clave, sello: *sello, cuerpo: Box::new(move || Some(Cuerpo::Faccion(propios::faccion_publica(n, f)))) });
        }
        for x in &e.politica.titulos {
            nombradas.push(x.poseedor);
            v.push(visible(pb::TipoEntidad::Titulo, x.id.indice(), Sello(n.version_de(Clase::Titulo, x.id.indice()), 0), move || Some(Cuerpo::Titulo(propios::titulo(n, x)))));
        }
        v
    }

    fn ordenes_activas(&self, plazas: BTreeSet<u64>) -> impl Iterator<Item = Visible<'_>> + '_ {
        let n = self.n;
        n.estado().comercio.libro.ordenes.iter().filter(move |o| o.estado == EstadoOrden::Activa && plazas.contains(&u64::from(o.asentamiento))).map(move |o| {
            visible(pb::TipoEntidad::OrdenMercado, o.id, Sello(n.version_de(Clase::OrdenMercado, o.id), 0), move || Some(Cuerpo::OrdenMercado(pb::OrdenMercado { apartado: 0, comision_propia: 0, comision_ajena: 0, ..propios::orden_de_mercado(n, o) })))
        })
    }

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

    fn tramo(&self, plan: &Plan, version: u64, tiene: Option<&Sello>, ojos: &Ojos) -> Result<Vec<Vertice>, i64> {
        self.tramo_con(plan, version, tiene, || tramo_visible(plan, self.t, radios::HORIZONTE_MS, ojos))
    }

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

    fn tramo_de_columna(&self, k: usize) -> &Vec<Vertice> {
        self.tramo_col[k].get_or_init(|| tramo_visible(&self.de_todas.columnas[self.vistas[k]].0.plan, self.t, radios::HORIZONTE_MS, &self.ojos))
    }

    fn propias_de(&self, clase: Clase, id: u64, version: u64) -> Vec<Visible<'_>> {
        let n = self.n;
        let hecha = self.propias_hechas.lock().unwrap_or_else(|e| e.into_inner()).get(&(clase, id)).cloned();
        let hecha = hecha.unwrap_or_else(|| {
            let nueva = Arc::new(propios::proyectar(n, propios::Espectador::Heroe(None), clase, id).existen);
            self.propias_hechas.lock().unwrap_or_else(|e| e.into_inner()).entry((clase, id)).or_insert(nueva).clone()
        });
        (0..hecha.len())
            .map(|k| {
                let (tipo, hecha) = (hecha[k].0, hecha.clone());
                visible(tipo, id, Sello(version, 0), move || Some(hecha[k].2.clone()))
            })
            .collect()
    }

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
            caravana_fundacion_id: self.n.estado().fundacion.de_columna(x.id).map(ids::caravana),
            caravanas_adjuntas_ids: x.caravanas_adjuntas.iter().map(|c| ids::caravana(*c)).collect(),
            ..Default::default()
        }
    }

    fn caravana_avistada(&self, c: &Caravana, p: Punto, plan_: &Plan, ojos: &Ojos) -> pb::Caravana {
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

    fn pueblo_avistado(&self, madre: u64, p: &asentamiento::pueblos::Pueblo, pos: Punto, version: u64) -> Vec<Visible<'_>> {
        let n = self.n;
        let (pid, madre_id) = (p.id, ids::asentamiento(madre));
        if p.activo() {
            let tipo = p.nombre_de_tipo().to_owned();
            let nodo = p.nodo().map(ids::nodo).unwrap_or_default();
            let rebano = p.rebano.as_ref().map(|r| (r.especie.clone(), r.cabezas));
            let nombre = p.nombre.clone();
            let incidente = propios::incidente(p.incidente);
            let sin_sujetar_hasta_ms = p.saqueado_hasta;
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
                    rebano_especie: rebano.as_ref().map(|r| r.0.clone()),
                    rebano_cabezas: rebano.as_ref().map(|r| r.1),
                    nombre: nombre.clone(),
                    incidente,
                    sin_sujetar_hasta_ms,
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

    fn avanzada_avistada(&self, madre: Option<u64>, x: &asentamiento::avanzadas::Avanzada, version: u64, estilo: Option<pb::EstiloEpoca>) -> Vec<Visible<'_>> {
        let n = self.n;
        let (vid, madre_id, pos) = (x.id, madre.map(ids::asentamiento).unwrap_or_default(), x.posicion);
        let mut v = Vec::new();
        if x.estado != asentamiento::avanzadas::Estado::EnConstruccion {
            let (etapa, ruinas) = (x.etapa.indice() as u32 + 1, x.en_ruinas());
            let radio_vision = n.estado().reglas.economia.militar.vision.avanzada[x.etapa.indice()];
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
                    radio_vision,
                    invulnerable_hasta_ms: invulnerable,
                    batalla_id: propios::batalla_sobre(n, Ubicacion::Avanzada(vid)),
                    estilo_epoca_madre: estilo,
                    incidente,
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

fn huella_de_aeda(a: &tecnologia::itinerantes::AedaItinerante) -> u64 {
    let cuando = a.plan.as_ref().and_then(Plan::inicio).or(a.hasta).unwrap_or(0) as u64;
    cuando.rotate_left(8) ^ a.en.map_or(0, |x| u64::from(x) + 1) ^ (a.posicion.x as u64).rotate_left(21) ^ (a.posicion.y as u64).rotate_left(42)
}

fn propias_adjunta(e: &crate::estado::Estado, c: &Caravana, propias: &BTreeSet<u64>) -> bool {
    c.estado == EstadoCaravana::Adjunta && propias.iter().filter_map(|id| e.ejercitos.get(id)).any(|x| x.caravanas_adjuntas.contains(&c.id))
}

pub fn plaza_avistada(n: &Nucleo, id: u64) -> pb::Asentamiento {
    let a = &n.estado().asentamientos[&id];
    let mut p = con_brechas_y_descanso(n, id, ficha_de_asentamiento(a, &n.lazos_zona(id), propios::batalla_sobre(n, Ubicacion::Asentamiento(id as u32))));
    p.pueblos_ids.clear();
    p.avanzadas_ids.clear();
    p.levantamiento = propios::levantamiento(n, id, false);
    p
}

fn plaza_cercada_o_avistada(n: &Nucleo, id: u64, cercada: bool) -> pb::Asentamiento {
    let mut p = plaza_avistada(n, id);
    if cercada {
        let datos = &n.estado().reglas.economia.datos;
        p.decisiones = interior::decisiones_de_ciudad(datos, n.estado().asentamientos[&id].economia.decisiones.values());
    }
    p
}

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
    let (forja, metales) = interior::forja_de(n, &n.estado().asentamientos[&id]);
    (p.forja, p.metales_armeria) = (Some(forja), metales);
    p.estilo_epoca = Some(super::estilo_epoca(n.estado().asentamientos[&id].estilo));
    p
}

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
            sin_sujetar_hasta_ms: p.saqueado_hasta,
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

pub(super) fn escuadra_que_lleva(s: &Escuadra) -> pb::EscuadraQueLleva {
    pb::EscuadraQueLleva { tropa_id: s.tropa.nombre().to_owned(), cantidad: sin_signo(s.cantidad), nivel: u32::from(s.nivel) }
}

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

fn solo_que_pieza(e: pb::Equipamiento) -> pb::Equipamiento {
    let p = |x: Option<pb::ItemInstancia>| x.map(|i| pb::ItemInstancia { item_definition_id: i.item_definition_id, ..Default::default() });
    pb::Equipamiento { arma: p(e.arma), casco: p(e.casco), torso: p(e.torso), guantes: p(e.guantes), pantalones: p(e.pantalones), botas: p(e.botas), montura: p(e.montura) }
}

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

pub(crate) fn informe_de_plaza(id: u64, i: &InformeDePlaza) -> pb::InformePlaza {
    let militar::inspeccion::Contenido::Plaza { faccion, heroes, guarnicion, recintos, .. } = &i.defensa else { unreachable!("un Informe guarda la defensa de una plaza") };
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

fn numero_de_sitio(s: Sitio) -> u64 {
    match s {
        Sitio::Plaza(x) => x << 2,
        Sitio::Pueblo(x) => x << 2 | 1,
        Sitio::Avanzada(x) => x << 2 | 2,
    }
}

pub(crate) fn id_de_sitio(s: Sitio) -> String {
    match s {
        Sitio::Plaza(x) => ids::asentamiento(x),
        Sitio::Pueblo(x) => ids::pueblo(x),
        Sitio::Avanzada(x) => ids::avanzada(x),
    }
}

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
        faccion_id: if f.datos.faccion > 0 { ids::faccion(f.datos.faccion) } else { Default::default() },
        posicion: Some(punto(f.datos.posicion)),
        nivel: f.datos.nivel,
        conocido_en_ms: f.conocido_en,
        zona: contornos(&f.datos.zona),
        tipo: tipo as i32,
        estado: estado as i32,
    }
}

pub(crate) fn zona_faccion(n: &Nucleo, f: u32) -> pb::ZonaFaccion {
    pb::ZonaFaccion { faccion_id: ids::faccion(f), contornos: contornos(&n.contorno_de_faccion(f)) }
}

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

fn arista_en(a: &comercio::red_caminos::Arista, f: impl Fn(Punto) -> bool) -> bool {
    [a.0, a.1].into_iter().any(|(x, y)| f(Punto::new(x * 1000, y * 1000)))
}

fn id_de_arista(a: &comercio::red_caminos::Arista) -> String {
    format!("{},{}:{},{}", a.0 .0, a.0 .1, a.1 .0, a.1 .1)
}

pub type ClaveAdmin = (pb::TipoEntidad, String);

fn mezclar(h: u64, x: u64) -> u64 {
    (h ^ x).wrapping_mul(0x0100_0000_01b3)
}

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
            for y in [k, i, x.conocido_en as u64, u64::from(d.faccion), u64::from(d.nivel), d.estado as u64, huella_de_zona(&d.zona), d.posicion.x as u64, d.posicion.y as u64] {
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

use super::depositar;
use crate::estado::{CambioVersion, Clase, EventoNucleo};
use crate::nucleo::Nucleo;
use crate::proyeccion::ambito::Ambito;
use crate::proyeccion::audiencia::{heroe_de_sesion, principal};
use crate::proyeccion::propios::Espectador;
use crate::proyeccion::vista::{cambio_de_niebla, Clave, Mirada, Perspectiva, Sello};
use crate::proyeccion::eventos::{batalla_de, evento_dominio};
use crate::proyeccion::{cambio_quita, interior, propios, vista};
use base::Punto;
use contrato::v1 as pb;
use militar::presencia::Ubicacion;
use servidor::{Centralita, Difusion, FichaDeChat, Lugar, SesionId, Sitio};
use std::collections::{BTreeMap, BTreeSet};
use prost::Message;
use rayon::prelude::*;
use std::sync::{Arc, OnceLock};
use tokio::sync::mpsc;
use vision::Rect;

pub(super) struct Sesion {
    pub(super) cliente: String,
    pub(super) rol: pb::TipoCliente,
    pub(super) tx: mpsc::Sender<Difusion>,
    pub(super) heroe: Option<u64>,
    pub(super) abiertos: BTreeMap<Ambito, u64>,
    pub(super) vista: Option<(Punto, Punto)>,
    pub(super) pausa: bool,
    pub(super) plazas: BTreeMap<u64, pb::Asentamiento>,
    pub(super) mapa: Option<Mapa>,
    pub(super) moderador: bool,
    pub(super) alijos: Option<BTreeSet<u32>>,
    pub(super) informes: Option<BTreeSet<String>>,
    pub(super) contadores: Option<([u64; tecnologia::Contador::N], base::Instante)>,
    pub(super) campamento: Option<interior::CampamentoVisto>,
    pub(super) admin_visto: Option<AdminVisto>,
    pub(super) pueblo_dentro: Option<(u64, u64)>,
    pub(super) propias: BTreeMap<u64, u64>,
    pub(super) faccion: BTreeMap<u64, pb::Asentamiento>,
    chat: Option<FichaDeChat>,
}

pub(super) struct AdminVisto {
    tecnologia: tecnologia::EstadoTecnologia,
    aedas: Vec<tecnologia::itinerantes::AedaItinerante>,
    sin_clase: BTreeMap<vista::ClaveAdmin, u64>,
}

impl AdminVisto {
    fn de(n: &Nucleo) -> Self {
        Self::con(n, vista::huellas_de_admin(n))
    }

    fn con(n: &Nucleo, sin_clase: BTreeMap<vista::ClaveAdmin, u64>) -> Self {
        let t = &n.estado().tecnologia;
        let tecnologia = tecnologia::EstadoTecnologia {
            era: t.era,
            era_desde: t.era_desde,
            contadores: t.contadores,
            restos: [0; tecnologia::Contador::N],
            logros: t.logros.clone(),
            plazas_al_cumplir: t.plazas_al_cumplir.clone(),
            ciudades: t.ciudades.clone(),
            primeros: t.primeros.clone(),
            cantadas: t.cantadas,
            por_faccion: BTreeMap::new(),
        };
        AdminVisto { tecnologia, aedas: n.estado().aedas.clone(), sin_clase }
    }

    fn igual_tecnologia(&self, n: &Nucleo) -> bool {
        let (v, t) = (&self.tecnologia, &n.estado().tecnologia);
        v.era == t.era && v.era_desde == t.era_desde && v.contadores == t.contadores && v.logros == t.logros && v.ciudades == t.ciudades && v.primeros == t.primeros && v.cantadas == t.cantadas
    }
}

pub(super) struct Mapa {
    tiene: BTreeMap<Clave, Sello>,
    huellas: BTreeMap<Clave, (contrato::parcial::Huella, u64, String)>,
    niebla: Option<Arc<pb::NieblaProyectada>>,
    directorio: Arc<Vec<pb::FaccionDelDirectorio>>,
    pasada: u64,
    en_pausa: bool,
}

impl Sesion {
    pub(super) fn nueva(n: &Nucleo, cliente: String, rol: pb::TipoCliente, tx: mpsc::Sender<Difusion>) -> Self {
        let heroe = es_jugador(rol).then(|| heroe_de_cuenta(n, &cliente)).flatten();
        Sesion { cliente, rol, tx, heroe, abiertos: BTreeMap::new(), vista: None, pausa: false, plazas: BTreeMap::new(), mapa: None, moderador: false, alijos: None, informes: None, contadores: None, campamento: None, admin_visto: None, pueblo_dentro: None, propias: BTreeMap::new(), faccion: BTreeMap::new(), chat: None }
    }

    pub(super) fn es_admin(&self) -> bool {
        self.rol == pb::TipoCliente::ClienteAdminWeb
    }

    pub(super) fn espectador(&self) -> Espectador {
        if self.es_admin() {
            Espectador::Admin
        } else {
            Espectador::Heroe(self.heroe)
        }
    }

    fn ambito_de_plaza(&self, p: u64) -> Ambito {
        if self.es_admin() {
            Ambito::Admin
        } else {
            Ambito::Asentamiento(p)
        }
    }

    fn rect(&self) -> Option<Rect> {
        self.vista.map(|(min, max)| Rect { min, max })
    }
}

pub(super) fn es_jugador(rol: pb::TipoCliente) -> bool {
    matches!(rol, pb::TipoCliente::ClienteUnity | pb::TipoCliente::ClienteBot)
}

pub(super) fn heroe_de_cuenta(n: &Nucleo, cuenta: &str) -> Option<u64> {
    heroe_de_sesion(n.estado(), cuenta)
}

pub(super) fn derechos(n: &Nucleo, s: &Sesion) -> BTreeSet<Ambito> {
    if s.es_admin() {
        return BTreeSet::from([Ambito::Admin]);
    }
    let Some(h) = s.heroe.and_then(|h| n.heroe(h)) else { return BTreeSet::new() };
    let mut d = BTreeSet::from([Ambito::Heroe(h.heroe.id)]);
    let faccion = h.faccion.filter(|_| n.estado().politica.facciones.marca_de(h.heroe.id).is_none());
    d.extend(faccion.map(Ambito::Faccion));
    if s.vista.is_some() {
        let en_grupo = n.estado().grupos.de_heroe(h.heroe.id).is_some();
        d.insert(Ambito::Vista(if en_grupo { Perspectiva::Grupo { faccion, heroe: h.heroe.id } } else { faccion.map_or(Perspectiva::Heroe(h.heroe.id), Perspectiva::Faccion) }));
    }
    match h.heroe.presencia.ubicacion {
        Ubicacion::Asentamiento(a) if n.estado().asentamientos.get(&u64::from(a)).is_some_and(|p| Some(p.faccion) == h.faccion) => {
            d.insert(Ambito::Asentamiento(u64::from(a)));
        }
        Ubicacion::Mercenarios(c) => {
            d.insert(Ambito::Campamento(c));
        }
        Ubicacion::Columna(c) => d.extend(n.campamento_a_la_puerta(c).map(Ambito::Campamento)),
        _ => {}
    }
    let e = n.estado();
    let suyo = |c: u64| e.militar.heroes.get(&c).is_some_and(|x| principal(e, x) == Some(h.heroe.id));
    d.extend(n.batallas().filter(|b| b.heroes_que_combaten().chain(b.salidas.iter().map(|s| s.heroe)).any(suyo)).map(|b| Ambito::Batalla(b.id)));
    d
}

pub(super) fn reanudable(n: &Nucleo, a: Ambito, k: u64, ki: u64) -> bool {
    n.cambios_desde(k).is_some()
        && match a {
            Ambito::Asentamiento(p) => k >= n.pertenencias_desde() && n.version_interior(p).is_some_and(|actual| ki <= actual),
            Ambito::Heroe(_) | Ambito::Faccion(_) | Ambito::Batalla(_) | Ambito::Campamento(_) => k >= n.pertenencias_desde(),
            Ambito::Admin => true,
            Ambito::Vista(_) => false,
        }
}

pub(super) fn plazas_de(n: &Nucleo, a: Ambito) -> BTreeMap<u64, pb::Asentamiento> {
    let ids: Vec<u64> = match a {
        Ambito::Asentamiento(p) => vec![p],
        Ambito::Admin => n.estado().asentamientos.keys().copied().collect(),
        _ => Vec::new(),
    };
    ids.into_iter().filter_map(|p| Some((p, plaza_de(n, a, p)?))).collect()
}

fn plaza_de(n: &Nucleo, a: Ambito, p: u64) -> Option<pb::Asentamiento> {
    let mut plaza = interior::asentamiento(n, p)?;
    if a == Ambito::Admin {
        plaza.base_por_nivel.clear();
    }
    Some(plaza)
}

pub(super) fn foto(n: &Nucleo, s: &Sesion, a: Ambito, version: u64) -> pb::Foto {
    let de = |(clase, id): (Clase, u64)| propios::proyectar(n, s.espectador(), clase, id).existen.into_iter().map(|(_, _, cuerpo)| pb::Entidad { cuerpo: Some(cuerpo) });
    let plazas = || plazas_de(n, a).into_values().map(|p| pb::Entidad { cuerpo: Some(pb::entidad::Cuerpo::Asentamiento(p)) });
    let entidad = |c: pb::entidad::Cuerpo| pb::Entidad { cuerpo: Some(c) };
    let entidades = match a {
        Ambito::Heroe(h) => n
            .entidades_de(a)
            .into_iter()
            .chain([(Clase::Tecnologia, 0)])
            .flat_map(de)
            .chain(alijos_a_la_vista(n, h).into_iter().filter_map(|i| propios::alijo(n, i)).map(|x| entidad(pb::entidad::Cuerpo::Alijo(x))))
            .collect(),
        Ambito::Faccion(_) | Ambito::Batalla(_) => n.entidades_de(a).into_iter().flat_map(de).collect(),
        Ambito::Vista(p) => return foto_de_vista(n, s, p, version).0,
        Ambito::Asentamiento(_) => plazas().chain(n.entidades_de(a).into_iter().flat_map(de)).collect(),
        Ambito::Admin => {
            let aedas = n.estado().aedas.iter().map(|x| entidad(pb::entidad::Cuerpo::AedaItinerante(propios::aeda_itinerante(x))));
            let sin_clase = vista::huellas_de_admin(n).into_keys().filter_map(|k| vista::de_admin(n, &k)).map(entidad);
            plazas().chain(propios::todo_menos_plazas(n).into_iter().flat_map(de)).chain(aedas).chain(sin_clase).collect()
        }
        Ambito::Campamento(c) => de((Clase::Campamento, u64::from(c))).collect(),
    };
    let guardados = if let Ambito::Heroe(h) = a { n.avisos_de_su_ausencia(h) } else { &[] };
    let eventos = guardados.iter().map(|x| pb::EventoDominio::decode(x.datos.as_slice()).expect("lo codificó el núcleo")).collect();
    pb::Foto { ambito: Some(a.a_contrato(&|b| n.uuid_de_batalla(b))), version, entidades, niebla: None, eventos }
}

fn alijos_a_la_vista(n: &Nucleo, h: u64) -> Vec<u32> {
    n.alijos_a_la_vista(h, n.ahora())
}

fn foto_de_vista(n: &Nucleo, s: &Sesion, p: Perspectiva, version: u64) -> (pb::Foto, Mapa) {
    let m = Mirada::de(n, p);
    let rect = s.rect().expect("la vista se abre con su rectángulo");
    let (mut entidades, mut tiene, mut huellas) = (Vec::new(), BTreeMap::new(), BTreeMap::new());
    for x in m.contenido(s.heroe, rect, &BTreeMap::new()) {
        if let Some(c) = x.cuerpo() {
            let eid = id_del_contrato(x.clave, &c);
            let e = pb::Entidad { cuerpo: Some(c) };
            huellas.insert(x.clave, (contrato::parcial::envio(None, &e).0, 0, eid));
            entidades.push(e);
            tiene.insert(x.clave, x.sello);
        }
    }
    let directorio = Arc::new(propios::directorio_facciones(n));
    entidades.extend(directorio.iter().map(|f| pb::Entidad { cuerpo: Some(pb::entidad::Cuerpo::FaccionDelDirectorio(f.clone())) }));
    let niebla = m.niebla().cloned();
    (pb::Foto { ambito: Some(Ambito::Vista(p).a_contrato(&|b| n.uuid_de_batalla(b))), version, entidades, niebla: niebla.clone(), eventos: vec![] }, Mapa { tiene, huellas, niebla: niebla.map(Arc::new), directorio, pasada: 0, en_pausa: false })
}

fn motivo(n: &Nucleo, a: Ambito) -> &'static str {
    match a {
        Ambito::Asentamiento(p) if !n.estado().asentamientos.contains_key(&p) => "ya_no_existe",
        Ambito::Batalla(b) if n.batalla(b).is_none() => "ya_no_existe",
        _ => "sin_derecho",
    }
}

#[derive(Default)]
pub(super) struct Cubo<'r> {
    entidades: BTreeMap<(Clase, u64), bool>,
    eventos: Vec<(u64, &'r EventoNucleo)>,
}

impl Cubo<'_> {
    pub(super) fn interior_de(&mut self, n: &Nucleo, id: u64) {
        self.entidades.insert((Clase::Asentamiento, id), true);
        self.entidades.extend(n.pueblos_de(id).iter().filter(|p| p.activo()).map(|p| ((Clase::Pueblo, p.id), true)));
    }
}

pub(super) struct Entrega {
    pub(super) delta: Option<pb::Delta>,
    pub(super) plazas: Vec<(u64, Option<pb::Asentamiento>)>,
    pub(super) campamento: Option<Option<interior::CampamentoVisto>>,
}

#[derive(Default)]
pub(super) struct Proyectadas {
    plazas: BTreeMap<(u64, bool, bool), Vec<pb::Cambio>>,
    campamentos: interior::CampamentosRepartidos,
}

pub(super) fn delta(n: &Nucleo, s: &Sesion, a: Ambito, desde: u64, hasta: u64, cubo: Cubo<'_>, proyectadas: &mut Proyectadas) -> Entrega {
    let (mut plazas, mut cambios, mut campamento) = (Vec::new(), Vec::new(), None);
    for (&(clase, id), &pertenece) in &cubo.entidades {
        if let (Clase::Campamento, Ambito::Campamento(c)) = (clase, a) {
            if u64::from(c) == id && pertenece {
                let (cambio, despues) = proyectadas.campamentos.cambio(n, c, s.campamento.as_ref(), s.espectador());
                cambios.extend(cambio);
                campamento = Some(despues);
                continue;
            }
        }
        if clase == Clase::Asentamiento && matches!(a, Ambito::Asentamiento(_) | Ambito::Admin) {
            let (cambio, despues) = interior::cambio_de_plaza(id, plaza_de(n, a, id), s.plazas.get(&id));
            cambios.extend(cambio);
            plazas.push((id, despues));
            continue;
        }
        if clase == Clase::Asentamiento {
            let propia = n.estado().asentamientos.get(&id).is_some_and(|x| propios::de_su_faccion(n, s.espectador(), x.faccion));
            let completos = proyectadas.plazas.entry((id, pertenece, propia)).or_insert_with(|| propios::cambios(n, s.espectador(), clase, id, pertenece));
            let ahora = completos.iter().find_map(|c| match c.datos.as_ref().and_then(|d| d.cuerpo.as_ref()) {
                Some(pb::entidad::Cuerpo::Asentamiento(x)) => Some(x),
                _ => None,
            });
            match (a, ahora) {
                (Ambito::Faccion(_), Some(ahora)) if propia => {
                    match s.faccion.get(&id) {
                        Some(antes) => cambios.extend(interior::mascara_o_version(antes, ahora).map(|(campos, datos)| pb::Cambio {
                            tipo: pb::TipoCambio::CambioActualiza as i32,
                            entidad: pb::TipoEntidad::Asentamiento as i32,
                            id: crate::proyeccion::ids::asentamiento(id),
                            datos: Some(pb::Entidad { cuerpo: Some(pb::entidad::Cuerpo::Asentamiento(datos)) }),
                            reemplaza: false,
                            campos,
                            ..Default::default()
                        })),
                        None => cambios.extend(completos.iter().cloned()),
                    }
                    plazas.push((id, Some(ahora.clone())));
                }
                (Ambito::Faccion(_), _) => {
                    cambios.extend(completos.iter().cloned());
                    plazas.push((id, None));
                }
                _ => cambios.extend(completos.iter().cloned()),
            }
            continue;
        }
        cambios.extend(propios::cambios(n, s.espectador(), clase, id, pertenece));
    }
    let eventos: Vec<pb::EventoDominio> = cubo.eventos.into_iter().map(|(version, ev)| evento_dominio(n, ev, version)).collect();
    let delta = (!cambios.is_empty() || !eventos.is_empty()).then(|| pb::Delta { ambito: Some(a.a_contrato(&|b| n.uuid_de_batalla(b))), desde, hasta, cambios, eventos, niebla: None, ..Default::default() });
    Entrega { delta, plazas, campamento }
}

#[derive(Clone, Copy)]
pub(super) struct Reanuda {
    pub(super) sesion: SesionId,
    pub(super) oido: u64,
}

pub(super) fn cambia_derechos(cv: &CambioVersion) -> bool {
    [Clase::Heroe, Clase::Faccion, Clase::Asentamiento, Clase::Campamento, Clase::Batalla].into_iter().any(|c| !cv.tocados.de(c).is_empty())
}

#[derive(Default)]
pub(super) struct Mesa {
    sesiones: BTreeMap<SesionId, Sesion>,
    por_cliente: BTreeMap<String, SesionId>,
    suscriptores: BTreeMap<Ambito, BTreeSet<SesionId>>,
    nieblas: BTreeMap<Perspectiva, Arc<pb::NieblaProyectada>>,
    directorio: Arc<Vec<pb::FaccionDelDirectorio>>,
    sello_del_directorio: Vec<(u32, u64, bool)>,
    descartadas: u32,
    propias: BTreeMap<u64, (u64, pb::Asentamiento)>,
}

impl Mesa {
    pub(super) fn get(&self, id: SesionId) -> Option<&Sesion> {
        self.sesiones.get(&id)
    }

    pub(super) fn get_mut(&mut self, id: SesionId) -> Option<&mut Sesion> {
        self.sesiones.get_mut(&id)
    }

    pub(super) fn ids(&self) -> Vec<SesionId> {
        self.sesiones.keys().copied().collect()
    }

    pub(super) fn tomar_descartadas(&mut self) -> u32 {
        std::mem::take(&mut self.descartadas)
    }

    pub(super) fn canales_medio_llenos(&self) -> usize {
        self.sesiones.values().filter(|s| s.tx.capacity() * 2 <= s.tx.max_capacity()).count()
    }

    pub(super) fn cuantas(&self) -> usize {
        self.sesiones.len()
    }

    pub(super) fn vistas_abiertas(&self) -> usize {
        self.suscriptores.iter().filter(|(a, _)| matches!(a, Ambito::Vista(_))).map(|(_, ss)| ss.len()).sum()
    }

    pub(super) fn a_bordo_de(&self, n: &Nucleo, columnas: &BTreeSet<u64>) -> Vec<SesionId> {
        let a_bordo = |s: &Sesion| s.heroe.and_then(|h| n.heroe(h)).is_some_and(|h| matches!(h.heroe.presencia.ubicacion, Ubicacion::Columna(c) if columnas.contains(&c)));
        self.sesiones.iter().filter(|(_, s)| a_bordo(s)).map(|(&id, _)| id).collect()
    }

    pub(super) fn fichas_de_chat(&mut self, n: &Nucleo, centralita: &Centralita, solo: Option<SesionId>) {
        let mut sesiones = self.sesiones.iter_mut().filter(|(id, s)| s.rol == pb::TipoCliente::ClienteUnity && solo.is_none_or(|u| u == **id)).peekable();
        if sesiones.peek().is_none() {
            return;
        }
        let grupos: BTreeMap<u64, u64> = n.estado().grupos.grupos.values().flat_map(|g| g.miembros.iter().map(|&m| (m, g.id))).collect();
        let combatientes: BTreeMap<u64, u64> = n.batallas_activas().flat_map(|b| b.heroes_que_combaten().map(|h| (h, b.id))).collect();
        for (&id, s) in sesiones {
            let ficha = s.heroe.and_then(|h| ficha_de_chat(n, h, &grupos, &combatientes));
            if ficha != s.chat {
                centralita.ficha(id, ficha.clone());
                s.chat = ficha;
            }
        }
    }

    pub(super) fn sesiones(&self) -> impl Iterator<Item = (SesionId, &Sesion)> {
        self.sesiones.iter().map(|(&id, s)| (id, s))
    }

    pub(super) fn servidores(&self) -> impl Iterator<Item = (SesionId, &Sesion)> {
        self.sesiones().filter(|(_, s)| s.rol == pb::TipoCliente::ClienteServidorBatalla)
    }

    pub(super) fn insertar(&mut self, id: SesionId, s: Sesion) {
        for &a in s.abiertos.keys() {
            self.suscriptores.entry(a).or_default().insert(id);
        }
        self.por_cliente.insert(s.cliente.clone(), id);
        self.sesiones.insert(id, s);
    }

    pub(super) fn quitar(&mut self, id: SesionId) -> bool {
        let Some(s) = self.sesiones.remove(&id) else { return false };
        if self.por_cliente.get(&s.cliente) == Some(&id) {
            self.por_cliente.remove(&s.cliente);
        }
        for a in s.abiertos.keys() {
            self.baja(*a, id);
        }
        true
    }

    fn baja(&mut self, a: Ambito, id: SesionId) {
        if let Some(ids) = self.suscriptores.get_mut(&a) {
            ids.remove(&id);
            if ids.is_empty() {
                self.suscriptores.remove(&a);
            }
        }
    }

    fn abrir(&mut self, n: &Nucleo, id: SesionId, a: Ambito, version: u64) {
        if let Some(s) = self.sesiones.get_mut(&id) {
            s.abiertos.insert(a, version);
            s.plazas.extend(plazas_de(n, a));
            if let Ambito::Faccion(_) = a {
                s.faccion.clear();
            }
            self.suscriptores.entry(a).or_default().insert(id);
        }
    }

    pub(super) fn cerrar(&mut self, id: SesionId, a: Ambito) {
        if self.sesiones.get_mut(&id).is_some_and(|s| s.abiertos.remove(&a).is_some()) {
            let s = self.sesiones.get_mut(&id).expect("existe");
            match a {
                Ambito::Asentamiento(p) => drop(s.plazas.remove(&p)),
                Ambito::Admin => s.plazas.clear(),
                Ambito::Vista(_) => s.mapa = None,
                Ambito::Faccion(_) => {
                    s.propias.clear();
                    s.faccion.clear();
                }
                Ambito::Campamento(_) => s.campamento = None,
                _ => {}
            }
            self.baja(a, id);
        }
    }

    pub(super) fn avanzar(&mut self, n: &Nucleo, id: SesionId, a: Ambito, version: u64, plazas: Vec<(u64, Option<pb::Asentamiento>)>, campamento: Option<Option<interior::CampamentoVisto>>) {
        let Some(s) = self.sesiones.get_mut(&id) else { return };
        let Some(v) = s.abiertos.get_mut(&a) else { return };
        *v = version;
        if let Ambito::Faccion(f) = a {
            for p in n.plazas_de(f) {
                if let Some(secuencia) = n.version_interior(p.id) {
                    s.propias.entry(p.id).or_insert(secuencia);
                }
            }
        }
        if let Some(c) = campamento {
            s.campamento = c;
        }
        let recordadas = if let Ambito::Faccion(_) = a { &mut s.faccion } else { &mut s.plazas };
        for (p, x) in plazas {
            match x {
                Some(x) => drop(recordadas.insert(p, x)),
                None => drop(recordadas.remove(&p)),
            }
        }
    }

    pub(super) fn reasignar_heroes<'r>(&mut self, n: &Nucleo, registros: impl Iterator<Item = &'r CambioVersion>) {
        let cuentas: BTreeSet<&str> = registros.flat_map(|cv| cv.tocados.de(Clase::Heroe)).filter_map(|&h| n.heroe(h)).map(|h| h.cuenta.as_str()).collect();
        for cuenta in cuentas {
            let Some(s) = self.por_cliente.get(cuenta).and_then(|id| self.sesiones.get_mut(id)) else { continue };
            if es_jugador(s.rol) && s.heroe.is_none_or(|h| n.heroe(h).is_none_or(|h| h.sintetico)) {
                s.heroe = heroe_de_cuenta(n, cuenta);
            }
        }
    }

    pub(super) fn sincronizar(&mut self, n: &Nucleo, id: SesionId, refoto: bool, envios: &mut Vec<(SesionId, Difusion)>) {
        let Some(s) = self.sesiones.get(&id) else { return };
        let ahora = derechos(n, s);
        let perdidos: Vec<Ambito> = s.abiertos.keys().filter(|a| !ahora.contains(a)).copied().collect();
        let nuevos: Vec<Ambito> = ahora.iter().filter(|a| refoto || !s.abiertos.contains_key(a)).copied().collect();
        let version = n.version();
        for a in perdidos {
            self.cerrar(id, a);
            envios.push((id, Difusion::Revocado(pb::Revocado { ambito: Some(a.a_contrato(&|b| n.uuid_de_batalla(b))), motivo: motivo(n, a).into() })));
        }
        for a in nuevos {
            let Some(s) = self.sesiones.get(&id) else { return };
            let (f, mapa) = match a {
                Ambito::Vista(p) => {
                    let (f, m) = foto_de_vista(n, s, p, version);
                    (f, Some(m))
                }
                _ => (foto(n, s, a, version), None),
            };
            envios.push((id, Difusion::Foto(f)));
            self.abrir(n, id, a, version);
            self.recordar_foto(n, id, a);
            if let (Some(m), Some(s)) = (mapa, self.sesiones.get_mut(&id)) {
                s.mapa = Some(m);
            }
        }
    }

    fn recibe(&self, solo: Option<Reanuda>, id: SesionId, a: Ambito, v: u64) -> bool {
        solo.is_none_or(|r| r.sesion == id) && self.sesiones.get(&id).and_then(|s| s.abiertos.get(&a)).is_some_and(|&k| v > k)
    }

    fn suscritos(&self, a: Ambito) -> impl Iterator<Item = (SesionId, Ambito)> + '_ {
        self.suscriptores.get(&a).into_iter().flatten().map(move |&s| (s, a))
    }

    fn oyentes(&self, n: &Nucleo, ev: &EventoNucleo, v: u64, solo: Option<Reanuda>) -> BTreeMap<SesionId, Ambito> {
        let e = n.estado();
        let mut oyen = BTreeMap::new();
        let mut oir = |(s, a): (SesionId, Ambito)| {
            if self.recibe(solo, s, a, v) {
                oyen.entry(s).or_insert(a);
            }
        };
        let batalla = batalla_de(ev);
        let heroes = ev.heroes.iter().filter_map(|h| e.militar.heroes.get(h)).filter_map(|h| principal(e, h)).map(Ambito::Heroe);
        let ambitos = ev.asentamientos.iter().map(|&p| Ambito::Asentamiento(p)).chain(batalla.map(Ambito::Batalla)).chain(heroes).chain(ev.facciones.iter().map(|&f| Ambito::Faccion(f)));
        for a in ambitos {
            self.suscritos(a).for_each(&mut oir);
        }
        if let Some(b) = batalla {
            let clave = (pb::TipoEntidad::Batalla as i32, b);
            let vistas = self.suscriptores.iter().filter(|(a, _)| matches!(a, Ambito::Vista(_))).flat_map(|(&a, ss)| ss.iter().map(move |&s| (s, a)));
            vistas.filter(|(s, _)| self.sesiones.get(s).and_then(|x| x.mapa.as_ref()).is_some_and(|m| m.tiene.contains_key(&clave))).for_each(&mut oir);
        }
        if !ev.asentamientos.is_empty() {
            let dentro = |h: u64| e.militar.heroes.get(&h).is_some_and(|x| matches!(x.heroe.presencia.ubicacion, Ubicacion::Asentamiento(p) if ev.asentamientos.contains(&u64::from(p))));
            self.suscriptores.iter().filter(|(a, _)| matches!(a, Ambito::Heroe(h) if dentro(*h))).flat_map(|(&a, ss)| ss.iter().map(move |&s| (s, a))).for_each(&mut oir);
        }
        if ev.publico {
            self.suscriptores.iter().filter(|(a, _)| matches!(a, Ambito::Heroe(_))).flat_map(|(&a, ss)| ss.iter().map(move |&s| (s, a))).for_each(&mut oir);
        }
        oyen
    }

    pub(super) fn repartir<'r>(&self, n: &Nucleo, registros: impl Iterator<Item = &'r CambioVersion>, solo: Option<Reanuda>) -> BTreeMap<(SesionId, Ambito), Cubo<'r>> {
        let mut cubos: BTreeMap<(SesionId, Ambito), Cubo<'r>> = BTreeMap::new();
        if self.suscriptores.is_empty() {
            return cubos;
        }
        for cv in registros {
            let v = cv.version;
            for p in &cv.pertenencias {
                for (ambitos, pertenece) in [(&p.ahora, true), (&p.quitan, false)] {
                    for &a in ambitos {
                        for (s, a) in self.suscritos(a) {
                            if self.recibe(solo, s, a, v) {
                                cubos.entry((s, a)).or_default().entidades.insert((p.clase, p.id), pertenece);
                            }
                        }
                    }
                }
            }
            let plazas = cv.tocados.de(Clase::Asentamiento).iter().chain(cv.tocados.de(Clase::Interior)).flat_map(|&id| self.suscritos(Ambito::Asentamiento(id)).map(move |sa| (Clase::Asentamiento, id, sa)));
            let campamentos = cv.tocados.de(Clase::Campamento).iter().flat_map(|&c| self.suscritos(Ambito::Campamento(c as u32)).map(move |sa| (Clase::Campamento, c, sa)));
            for (clase, id, (s, a)) in plazas.chain(campamentos) {
                if self.recibe(solo, s, a, v) {
                    cubos.entry((s, a)).or_default().entidades.insert((clase, id), true);
                }
            }
            if !cv.tocados.de(Clase::Tecnologia).is_empty() {
                let heroes = self.suscriptores.iter().filter(|(a, _)| matches!(a, Ambito::Heroe(_))).flat_map(|(&a, ss)| ss.iter().map(move |&s| (s, a)));
                for (s, a) in heroes.filter(|&(s, a)| self.recibe(solo, s, a, v)).collect::<Vec<_>>() {
                    cubos.entry((s, a)).or_default().entidades.insert((Clase::Tecnologia, 0), true);
                }
            }
            let admins: Vec<SesionId> = self.suscritos(Ambito::Admin).map(|(s, _)| s).filter(|&s| self.recibe(solo, s, Ambito::Admin, v)).collect();
            if !admins.is_empty() {
                let fundacion = &n.estado().fundacion;
                let adjuntas = cv
                    .tocados
                    .de(Clase::Ejercito)
                    .iter()
                    .filter_map(|id| n.estado().ejercitos.get(id))
                    .flat_map(|x| x.caravanas_adjuntas.iter().copied().chain(fundacion.de_columna(x.id)).map(|c| (Clase::Caravana, c)));
                let tocadas: Vec<(Clase, u64)> = Clase::TODAS
                    .into_iter()
                    .filter(|&c| c != Clase::Tecnologia)
                    .flat_map(|c| cv.tocados.de(c).iter().map(move |&id| (if c == Clase::Interior { Clase::Asentamiento } else { c }, id)))
                    .chain(adjuntas)
                    .collect();
                for s in admins {
                    let cubo = cubos.entry((s, Ambito::Admin)).or_default();
                    cubo.entidades.extend(tocadas.iter().map(|&k| (k, true)));
                    cubo.eventos.extend(cv.eventos.iter().map(|ev| (v, ev)));
                }
            }
            if solo.is_some_and(|r| v <= r.oido) {
                continue;
            }
            for ev in &cv.eventos {
                for (s, a) in self.oyentes(n, ev, v, solo) {
                    cubos.entry((s, a)).or_default().eventos.push((v, ev));
                }
            }
        }
        cubos
    }

    pub(super) fn repartir_interior<'r>(&self, n: &Nucleo, cubos: &mut BTreeMap<(SesionId, Ambito), Cubo<'r>>) {
        for (&s, x) in &self.sesiones {
            for (&plaza, p) in &x.plazas {
                if n.version_interior(plaza).is_some_and(|actual| p.version_interior < actual) {
                    cubos.entry((s, x.ambito_de_plaza(plaza))).or_default().interior_de(n, plaza);
                }
            }
        }
    }

    // shortcut: cada sesión recorre en cada muestreo todas las plazas y pueblos y bandidos y caravanas, meterlos en la rejilla de `vista::DeTodas` si el mundo crece mucho más.
    pub(super) fn reconciliar_vistas(&mut self, n: &Nucleo, solo: Option<SesionId>, envios: &mut Vec<(SesionId, Difusion)>) {
        let abiertas: Vec<(SesionId, Perspectiva)> = self
            .suscriptores
            .iter()
            .filter_map(|(a, ss)| if let Ambito::Vista(p) = a { Some(ss.iter().filter(|s| solo.is_none_or(|x| x == **s)).map(|&s| (s, *p)).collect::<Vec<_>>()) } else { None })
            .flatten()
            .collect();
        if abiertas.is_empty() {
            return;
        }
        let v = n.version();
        let perspectivas: Vec<Perspectiva> = abiertas.iter().map(|&(_, p)| p).collect::<BTreeSet<_>>().into_iter().collect();
        let nieblas = &self.nieblas;
        let de_todas = Arc::new(vista::DeTodas::de(n));
        let sello: Vec<(u32, u64, bool)> = n.estado().politica.facciones.iter().map(|f| (f.id, n.version_de(Clase::Faccion, u64::from(f.id)), n.es_faccion_de_bots(f.id))).collect();
        let ahora = if sello == self.sello_del_directorio { self.directorio.clone() } else { Some(propios::directorio_facciones(n)).filter(|d| *d != *self.directorio).map_or_else(|| self.directorio.clone(), Arc::new) };
        let directorio = Directorio { ahora, antes: self.directorio.clone(), cambio: OnceLock::new() };
        let directorio = &directorio;
        let miradas: BTreeMap<Perspectiva, Vista<'_>> = perspectivas
            .par_iter()
            .map(|&p| {
                let m = Mirada::con(n, p, de_todas.clone());
                let niebla = m.niebla().map(|nueva| nieblas.get(&p).filter(|vieja| ***vieja == *nueva).cloned().unwrap_or_else(|| Arc::new(nueva.clone())));
                (p, Vista { m, niebla, cambio: OnceLock::new() })
            })
            .collect();
        let mut orden: Vec<SesionId> = Vec::new();
        let mut suyas: BTreeMap<SesionId, Vec<Perspectiva>> = BTreeMap::new();
        for &(id, p) in &abiertas {
            let e = suyas.entry(id).or_default();
            if e.is_empty() {
                orden.push(id);
            }
            e.push(p);
        }
        let posicion: BTreeMap<SesionId, usize> = orden.iter().enumerate().map(|(k, &id)| (id, k)).collect();
        let mut trabajo: Vec<(usize, SesionId, &mut Sesion)> = self.sesiones.iter_mut().filter_map(|(&id, s)| posicion.get(&id).map(|&k| (k, id, s))).collect();
        trabajo.sort_unstable_by_key(|&(k, _, _)| k);
        let por_sesion: Vec<Vec<(SesionId, Difusion)>> = trabajo
            .par_iter_mut()
            .map(|(_, id, s)| {
                let mut salida = Vec::new();
                for &p in &suyas[id] {
                    salida.extend(reconciliar_una(n, s, p, &miradas[&p], nieblas, directorio, v).map(|d| (*id, d)));
                }
                salida
            })
            .collect();
        envios.extend(por_sesion.into_iter().flatten());
        if solo.is_none() {
            self.nieblas.clear();
            self.directorio = directorio.ahora.clone();
            self.sello_del_directorio = sello;
        }
        for (p, vista) in miradas {
            match vista.niebla {
                Some(x) => drop(self.nieblas.insert(p, x)),
                None => drop(self.nieblas.remove(&p)),
            }
        }
    }

    pub(super) fn reconciliar_vista_de(&mut self, n: &Nucleo, id: SesionId, envios: &mut Vec<(SesionId, Difusion)>) {
        let antes = envios.len();
        self.reconciliar_vistas(n, Some(id), envios);
        if envios.len() > antes {
            return;
        }
        let Some(s) = self.sesiones.get_mut(&id) else { return };
        let v = n.version();
        for (a, desde) in s.abiertos.iter_mut().filter(|(a, _)| matches!(a, Ambito::Vista(_))) {
            envios.push((id, Difusion::Delta(pb::Delta { ambito: Some(a.a_contrato(&|b| n.uuid_de_batalla(b))), desde: *desde, hasta: v, ..Default::default() })));
            *desde = v;
        }
    }

    pub(super) fn recordar_foto(&mut self, n: &Nucleo, id: SesionId, a: Ambito) {
        let Some(s) = self.sesiones.get_mut(&id) else { return };
        match a {
            Ambito::Heroe(h) => {
                s.alijos = Some(alijos_a_la_vista(n, h).into_iter().collect());
                s.informes = Some(informes_vigentes(n, h));
                s.contadores = Some((n.estado().tecnologia.contadores, n.ahora()));
            }
            Ambito::Admin => s.admin_visto = Some(AdminVisto::de(n)),
            Ambito::Faccion(f) => {
                s.propias = n.plazas_de(f).filter_map(|a| Some((a.id, n.version_interior(a.id)?))).collect();
                let quien = s.espectador();
                s.faccion = n
                    .plazas_de(f)
                    .filter_map(|a| match propios::proyectar(n, quien, Clase::Asentamiento, a.id).existen.into_iter().next() {
                        Some((_, _, pb::entidad::Cuerpo::Asentamiento(x))) => Some((a.id, x)),
                        _ => None,
                    })
                    .collect();
            }
            Ambito::Campamento(c) => {
                s.campamento = interior::CampamentoVisto::de(n, c, s.espectador());
            }
            _ => {}
        }
    }

    pub(super) fn fuera_del_registro(&mut self, n: &Nucleo, id: SesionId, a: Ambito) -> Vec<pb::Cambio> {
        let Some(s) = self.sesiones.get_mut(&id) else { return Vec::new() };
        match a {
            Ambito::Heroe(h) => cambios_de_heroe(n, s, h, true),
            Ambito::Admin => cambios_de_admin(n, s, &vista::huellas_de_admin(n)),
            Ambito::Campamento(c) => cambios_de_campamento(n, s, c, &mut Default::default()),
            _ => Vec::new(),
        }
    }

    pub(super) fn campamentos_al_dia(&mut self, n: &Nucleo, solo: Option<SesionId>, envios: &mut Vec<(SesionId, Difusion)>) {
        let dentro: Vec<(SesionId, u32)> = self
            .suscriptores
            .iter()
            .filter_map(|(a, ss)| if let Ambito::Campamento(c) = a { Some(ss.iter().filter(|s| solo.is_none_or(|x| x == **s)).map(|&s| (s, *c)).collect::<Vec<_>>()) } else { None })
            .flatten()
            .collect();
        let mut repartidos = interior::CampamentosRepartidos::default();
        for (id, c) in dentro {
            let Some(s) = self.sesiones.get_mut(&id) else { continue };
            let cambios = cambios_de_campamento(n, s, c, &mut repartidos);
            entregar_fuera_del_registro(n, id, s, Ambito::Campamento(c), cambios, envios);
        }
    }

    pub(super) fn pueblos_al_dia(&mut self, n: &Nucleo, solo: Option<SesionId>, envios: &mut Vec<(SesionId, Difusion)>) {
        let faccion: Vec<(SesionId, u32)> = self
            .suscriptores
            .iter()
            .filter_map(|(a, ss)| if let Ambito::Faccion(f) = a { Some(ss.iter().filter(|s| solo.is_none_or(|x| x == **s)).map(|&s| (s, *f)).collect::<Vec<_>>()) } else { None })
            .flatten()
            .collect();
        for (id, f) in faccion {
            let Some(s) = self.sesiones.get_mut(&id) else { continue };
            let dentro = s.heroe.and_then(|h| n.heroe(h)).and_then(|h| if let Ubicacion::Pueblo(x) = h.heroe.presencia.ubicacion { Some(x) } else { None });
            let Some((x, madre, p)) = dentro.and_then(|x| n.pueblo(x).map(|(madre, p)| (x, madre, p))).filter(|(_, madre, p)| p.activo() && n.estado().asentamientos.get(madre).is_some_and(|a| a.faccion == f)) else {
                s.pueblo_dentro = None;
                continue;
            };
            let actual = n.version_interior(madre).unwrap_or(0);
            if s.pueblo_dentro == Some((x, actual)) {
                continue;
            }
            s.pueblo_dentro = Some((x, actual));
            let cambios = vec![actualiza(pb::TipoEntidad::Pueblo, crate::proyeccion::ids::pueblo(x), pb::entidad::Cuerpo::Pueblo(propios::pueblo(n, madre, p)))];
            entregar_fuera_del_registro(n, id, s, Ambito::Faccion(f), cambios, envios);
        }
    }

    pub(super) fn propias_al_dia(&mut self, n: &Nucleo, envios: &mut Vec<(SesionId, Difusion)>) {
        let faccion: Vec<(SesionId, u32)> = self
            .suscriptores
            .iter()
            .filter_map(|(a, ss)| if let Ambito::Faccion(f) = a { Some(ss.iter().map(|&s| (s, *f)).collect::<Vec<_>>()) } else { None })
            .flatten()
            .collect();
        let mut proyectadas: BTreeMap<u64, Option<(u64, pb::Asentamiento)>> = BTreeMap::new();
        for (id, f) in faccion {
            let Some(s) = self.sesiones.get_mut(&id) else { continue };
            let cambios = cambios_de_propias(n, s, f, &self.propias, &mut proyectadas);
            entregar_fuera_del_registro(n, id, s, Ambito::Faccion(f), cambios, envios);
        }
        self.propias.extend(proyectadas.into_iter().filter_map(|(p, x)| Some((p, x?))));
        self.propias.retain(|p, _| n.estado().asentamientos.contains_key(p));
    }

    pub(super) fn propias_al_reanudar(&mut self, n: &Nucleo, id: SesionId, f: u32, conocidas: &BTreeMap<u64, u64>) -> Vec<pb::Cambio> {
        let Some(s) = self.sesiones.get_mut(&id) else { return Vec::new() };
        s.propias = conocidas.clone();
        cambios_de_propias(n, s, f, &BTreeMap::new(), &mut BTreeMap::new())
    }

    pub(super) fn reconciliar_alijos(&mut self, n: &Nucleo, solo: Option<SesionId>, causantes: &BTreeSet<SesionId>, envios: &mut Vec<(SesionId, Difusion)>) {
        let heroes: Vec<(SesionId, u64)> = self
            .suscriptores
            .iter()
            .filter_map(|(a, ss)| if let Ambito::Heroe(h) = a { Some(ss.iter().filter(|s| solo.is_none_or(|x| x == **s)).map(|&s| (s, *h)).collect::<Vec<_>>()) } else { None })
            .flatten()
            .collect();
        let mut suyos: BTreeMap<SesionId, Vec<(usize, u64)>> = BTreeMap::new();
        for (k, &(id, h)) in heroes.iter().enumerate() {
            suyos.entry(id).or_default().push((k, h));
        }
        let mut trabajo: Vec<(SesionId, &mut Sesion)> = self.sesiones.iter_mut().filter(|(id, _)| suyos.contains_key(id)).map(|(&id, s)| (id, s)).collect();
        trabajo.sort_unstable_by_key(|&(id, _)| suyos[&id][0].0);
        let mut por_heroe: Vec<(usize, (SesionId, Difusion))> = trabajo
            .par_iter_mut()
            .flat_map_iter(|(id, s)| {
                let mut salida = Vec::new();
                for &(k, h) in &suyos[id] {
                    let cambios = cambios_de_heroe(n, s, h, causantes.contains(id));
                    let mut uno = Vec::new();
                    entregar_fuera_del_registro(n, *id, s, Ambito::Heroe(h), cambios, &mut uno);
                    salida.extend(uno.into_iter().map(|d| (k, d)));
                }
                salida
            })
            .collect();
        por_heroe.sort_by_key(|&(k, _)| k);
        envios.extend(por_heroe.into_iter().map(|(_, d)| d));
    }

    pub(super) fn admin_al_dia(&mut self, n: &Nucleo, solo: Option<SesionId>, envios: &mut Vec<(SesionId, Difusion)>) {
        let admins: Vec<SesionId> = self.suscritos(Ambito::Admin).map(|(s, _)| s).filter(|&s| solo.is_none_or(|x| x == s)).collect();
        let mut huellas = None;
        for id in admins {
            let Some(s) = self.sesiones.get_mut(&id) else { continue };
            let cambios = cambios_de_admin(n, s, huellas.get_or_insert_with(|| vista::huellas_de_admin(n)));
            entregar_fuera_del_registro(n, id, s, Ambito::Admin, cambios, envios);
        }
    }

    pub(super) fn hay_vistas(&self) -> bool {
        self.suscriptores.keys().any(|a| matches!(a, Ambito::Vista(_)))
    }

    pub(super) fn entregar(&mut self, envios: Vec<(SesionId, Difusion)>) {
        for (id, d) in envios {
            if self.sesiones.get(&id).is_some_and(|s| !depositar(&s.tx, d)) {
                self.descartadas += 1;
                self.quitar(id);
            }
        }
    }
}

fn actualiza(tipo: pb::TipoEntidad, id: String, cuerpo: pb::entidad::Cuerpo) -> pb::Cambio {
    pb::Cambio { tipo: pb::TipoCambio::CambioActualiza as i32, entidad: tipo as i32, id, datos: Some(pb::Entidad { cuerpo: Some(cuerpo) }), reemplaza: true, ..Default::default() }
}

fn cambios_de_heroe(n: &Nucleo, s: &mut Sesion, h: u64, al_momento: bool) -> Vec<pb::Cambio> {
    let mut cambios = cambios_de_alijos(n, s, h);
    cambios.extend(cambios_de_informes(n, s, h));
    cambios.extend(cambios_de_contadores(n, s, al_momento));
    cambios
}

fn cambios_de_contadores(n: &Nucleo, s: &mut Sesion, al_momento: bool) -> Vec<pb::Cambio> {
    let (ahora, t) = (n.estado().tecnologia.contadores, n.ahora());
    if s.contadores.is_some_and(|(tiene, en)| tiene == ahora || (!al_momento && t < en + base::MS_POR_MINUTO)) {
        return Vec::new();
    }
    s.contadores = Some((ahora, t));
    let t = propios::estado_tecnologia(n, s.espectador());
    vec![actualiza(pb::TipoEntidad::EstadoTecnologia, propios::ID_ESTADO_TECNOLOGIA.into(), pb::entidad::Cuerpo::EstadoTecnologia(t))]
}

fn informes_vigentes(n: &Nucleo, h: u64) -> BTreeSet<String> {
    let Some(cuenta) = n.heroe(h).map(|x| x.cuenta.as_str()) else { return BTreeSet::new() };
    let de_la_cuenta = n.estado().militar.heroes_de_cuenta(cuenta).iter().copied();
    de_la_cuenta.flat_map(|x| n.informes_de_inspeccion(x).into_iter().map(move |i| propios::id_de_informe(x, i))).collect()
}

fn cambios_de_informes(n: &Nucleo, s: &mut Sesion, h: u64) -> Vec<pb::Cambio> {
    let ahora = informes_vigentes(n, h);
    let quitar: Vec<String> = s.informes.as_ref().map(|antes| antes.difference(&ahora).cloned().collect()).unwrap_or_default();
    s.informes = Some(ahora);
    quitar.into_iter().map(|id| cambio_quita(pb::TipoEntidad::InformeInspeccion, id)).collect()
}

fn cambios_de_alijos(n: &Nucleo, s: &mut Sesion, h: u64) -> Vec<pb::Cambio> {
    let busca = n.puede_buscar_alijos(h);
    if !busca && s.alijos.as_ref().is_none_or(BTreeSet::is_empty) {
        s.alijos = Some(BTreeSet::new());
        return Vec::new();
    }
    let ahora: BTreeSet<u32> = if busca { alijos_a_la_vista(n, h).into_iter().collect() } else { BTreeSet::new() };
    let quitar: Vec<u32> = match &s.alijos {
        Some(antes) => antes.difference(&ahora).copied().collect(),
        None => (0..n.alijos_del_artefacto()).filter(|i| !ahora.contains(i)).collect(),
    };
    let entran: Vec<u32> = ahora.iter().copied().filter(|i| s.alijos.as_ref().is_none_or(|x| !x.contains(i))).collect();
    s.alijos = Some(ahora);
    let mut cambios: Vec<pb::Cambio> = entran.into_iter().filter_map(|i| propios::alijo(n, i)).map(|x| actualiza(pb::TipoEntidad::Alijo, x.id.clone(), pb::entidad::Cuerpo::Alijo(x))).collect();
    cambios.extend(quitar.into_iter().filter_map(|i| n.alijo(i)).map(|x| cambio_quita(pb::TipoEntidad::Alijo, x.id.clone())));
    cambios
}

fn cambios_de_campamento(n: &Nucleo, s: &mut Sesion, c: u32, repartidos: &mut interior::CampamentosRepartidos) -> Vec<pb::Cambio> {
    let quien = s.espectador();
    if s.campamento.as_mut().is_some_and(|visto| repartidos.lo_suyo_al_dia(n, c, visto, quien)) {
        return Vec::new();
    }
    let (cambio, despues) = repartidos.cambio(n, c, s.campamento.as_ref(), quien);
    s.campamento = despues;
    cambio.into_iter().collect()
}

fn cambios_de_admin(n: &Nucleo, s: &mut Sesion, huellas: &BTreeMap<vista::ClaveAdmin, u64>) -> Vec<pb::Cambio> {
    let visto = s.admin_visto.as_ref();
    let tecnologia = visto.is_none_or(|x| !x.igual_tecnologia(n));
    let movidos: Vec<&tecnologia::itinerantes::AedaItinerante> = n.estado().aedas.iter().enumerate().filter(|(i, x)| visto.and_then(|v| v.aedas.get(*i)) != Some(*x)).map(|(_, x)| x).collect();
    let cambiadas: Vec<&vista::ClaveAdmin> = huellas.iter().filter(|(k, h)| visto.and_then(|v| v.sin_clase.get(*k)) != Some(*h)).map(|(k, _)| k).collect();
    let quitadas: Vec<&vista::ClaveAdmin> = visto.map(|v| v.sin_clase.keys().filter(|k| !huellas.contains_key(*k)).collect()).unwrap_or_default();
    if !tecnologia && movidos.is_empty() && cambiadas.is_empty() && quitadas.is_empty() {
        return Vec::new();
    }
    let mut cambios = Vec::new();
    if tecnologia {
        cambios.push(actualiza(pb::TipoEntidad::EstadoTecnologia, propios::ID_ESTADO_TECNOLOGIA.into(), pb::entidad::Cuerpo::EstadoTecnologia(propios::estado_tecnologia(n, Espectador::Admin))));
    }
    cambios.extend(movidos.into_iter().map(|x| actualiza(pb::TipoEntidad::Aeda, crate::proyeccion::ids::aeda(x.id), pb::entidad::Cuerpo::AedaItinerante(propios::aeda_itinerante(x)))));
    cambios.extend(cambiadas.into_iter().filter_map(|k| Some(actualiza(k.0, k.1.clone(), vista::de_admin(n, k)?))));
    cambios.extend(quitadas.into_iter().map(|k| cambio_quita(k.0, k.1.clone())));
    s.admin_visto = Some(AdminVisto::con(n, huellas.clone()));
    cambios
}

fn cambios_de_propias(
    n: &Nucleo,
    s: &mut Sesion,
    f: u32,
    previas: &BTreeMap<u64, (u64, pb::Asentamiento)>,
    proyectadas: &mut BTreeMap<u64, Option<(u64, pb::Asentamiento)>>,
) -> Vec<pb::Cambio> {
    if !propios::de_su_faccion(n, s.espectador(), f) {
        s.propias.clear();
        return Vec::new();
    }
    let mut suyas: Vec<u64> = n.plazas_de(f).map(|a| a.id).collect();
    suyas.sort_unstable();
    let mut campos: Option<Vec<String>> = None;
    s.propias.retain(|p, _| suyas.contains(p));
    let mut cambios = Vec::new();
    for p in suyas {
        let Some(actual) = n.version_interior(p) else { continue };
        let tenia = s.propias.insert(p, actual);
        if tenia == Some(actual) {
            continue;
        }
        let espectador = s.espectador();
        let ahora = proyectadas.entry(p).or_insert_with(|| match propios::proyectar(n, espectador, Clase::Asentamiento, p).existen.into_iter().next() {
            Some((_, _, pb::entidad::Cuerpo::Asentamiento(x))) => Some((actual, propios::solo_lo_propio(&x))),
            _ => None,
        });
        let Some((_, ahora)) = ahora.as_ref() else { continue };
        let (campos, datos) = match previas.get(&p).filter(|(secuencia, _)| tenia == Some(*secuencia)) {
            Some((_, antes)) => match contrato::plaza::mascara(antes, ahora) {
                Some(x) => x,
                None => continue,
            },
            None => (campos.get_or_insert_with(|| ["version"].into_iter().chain(propios::CAMPOS_DE_PLAZA_PROPIA).map(str::to_owned).collect()).clone(), ahora.clone()),
        };
        if let Some(x) = s.faccion.get_mut(&p) {
            contrato::plaza::aplicar(x, &datos, &campos);
        }
        cambios.push(pb::Cambio {
            tipo: pb::TipoCambio::CambioActualiza as i32,
            entidad: pb::TipoEntidad::Asentamiento as i32,
            id: crate::proyeccion::ids::asentamiento(p),
            datos: Some(pb::Entidad { cuerpo: Some(pb::entidad::Cuerpo::Asentamiento(datos)) }),
            reemplaza: false,
            campos,
            ..Default::default()
        });
    }
    cambios
}


fn entregar_fuera_del_registro(n: &Nucleo, id: SesionId, s: &mut Sesion, a: Ambito, cambios: Vec<pb::Cambio>, envios: &mut Vec<(SesionId, Difusion)>) {
    if cambios.is_empty() {
        return;
    }
    let (Some(&desde), v) = (s.abiertos.get(&a), n.version()) else { return };
    envios.push((id, Difusion::Delta(pb::Delta { ambito: Some(a.a_contrato(&|b| n.uuid_de_batalla(b))), desde, hasta: v, cambios, eventos: Vec::new(), niebla: None, ..Default::default() })));
    s.abiertos.insert(a, v);
}

struct Vista<'n> {
    m: Mirada<'n>,
    niebla: Option<Arc<pb::NieblaProyectada>>,
    cambio: OnceLock<pb::NieblaProyectada>,
}

struct Directorio {
    ahora: Arc<Vec<pb::FaccionDelDirectorio>>,
    antes: Arc<Vec<pb::FaccionDelDirectorio>>,
    cambio: OnceLock<Vec<pb::Cambio>>,
}

fn cambio_de_directorio(antes: &[pb::FaccionDelDirectorio], ahora: &[pb::FaccionDelDirectorio]) -> Vec<pb::Cambio> {
    let tipo = pb::TipoEntidad::FaccionDelDirectorio;
    let viejas: BTreeMap<&str, &pb::FaccionDelDirectorio> = antes.iter().map(|f| (f.id.as_str(), f)).collect();
    let cambian = ahora.iter().filter(|f| viejas.get(f.id.as_str()) != Some(f)).map(|f| actualiza(tipo, f.id.clone(), pb::entidad::Cuerpo::FaccionDelDirectorio(f.clone())));
    let quedan: BTreeSet<&str> = ahora.iter().map(|f| f.id.as_str()).collect();
    cambian.chain(antes.iter().filter(|f| !quedan.contains(f.id.as_str())).map(|f| cambio_quita(tipo, f.id.clone()))).collect()
}

fn id_del_contrato(clave: Clave, c: &pb::entidad::Cuerpo) -> String {
    let (tipo, id) = contrato::almacen::clave(c);
    debug_assert_eq!(tipo, clave.0, "la clase de la clave es la del cuerpo");
    id
}

fn reconciliar_una(n: &Nucleo, s: &mut Sesion, p: Perspectiva, vista: &Vista<'_>, nieblas: &BTreeMap<Perspectiva, Arc<pb::NieblaProyectada>>, directorio: &Directorio, v: u64) -> Option<Difusion> {
    let m = &vista.m;
    let (pausa, rect) = (s.pausa, if s.pausa { donde_esta(n, s.heroe) } else { s.rect()? });
    let mapa = s.mapa.as_mut()?;
    let pasada = mapa.pasada + 1;
    let (mut cambios, mut siguen) = (Vec::new(), Vec::new());
    for x in m.contenido(s.heroe, rect, &mapa.tiene) {
        if mapa.tiene.get(&x.clave) == Some(&x.sello) {
            siguen.push(x.clave);
            continue;
        }
        let Some(c) = x.cuerpo() else { continue };
        let eid = id_del_contrato(x.clave, &c);
        let e = pb::Entidad { cuerpo: Some(c) };
        let (huella, envio) = contrato::parcial::envio(mapa.huellas.get(&x.clave).map(|h| &h.0), &e);
        let cambio = |datos, reemplaza, campos| pb::Cambio { tipo: pb::TipoCambio::CambioActualiza as i32, entidad: x.clave.0, id: eid.clone(), datos: Some(datos), reemplaza, campos, ..Default::default() };
        match envio {
            contrato::parcial::Envio::Entera => cambios.push(cambio(e, true, Vec::new())),
            contrato::parcial::Envio::Parcial(campos, datos) => cambios.push(cambio(*datos, false, campos)),
            contrato::parcial::Envio::Nada => {}
        }
        mapa.huellas.insert(x.clave, (huella, pasada, eid));
        mapa.tiene.insert(x.clave, x.sello);
    }
    let antes_en_pausa = std::mem::replace(&mut mapa.en_pausa, pausa);
    mapa.pasada = pasada;
    let mut salen: Vec<(Clave, String)> = Vec::new();
    siguen.sort_unstable();
    mapa.huellas.retain(|c, h| {
        if siguen.binary_search(c).is_ok() {
            h.1 = pasada;
        }
        let sale = h.1 != pasada && (!pausa || (antes_en_pausa && h.1 + 1 == pasada));
        if sale {
            salen.push((*c, std::mem::take(&mut h.2)));
        }
        !sale
    });
    for (c, _) in &salen {
        mapa.tiene.remove(c);
    }
    cambios.extend(salen.into_iter().map(|((tipo, _), eid)| cambio_quita(pb::TipoEntidad::try_from(tipo).unwrap_or_default(), eid)));
    if !Arc::ptr_eq(&mapa.directorio, &directorio.ahora) {
        if Arc::ptr_eq(&mapa.directorio, &directorio.antes) {
            cambios.extend(directorio.cambio.get_or_init(|| cambio_de_directorio(&directorio.antes, &directorio.ahora)).iter().cloned());
        } else {
            cambios.extend(cambio_de_directorio(&mapa.directorio, &directorio.ahora));
        }
        mapa.directorio = directorio.ahora.clone();
    }
    let niebla = if pausa { mapa.niebla.clone() } else { vista.niebla.clone() };
    let nueva_niebla = match (niebla.as_ref(), mapa.niebla.as_ref()) {
        (Some(ahora), Some(antes)) => !Arc::ptr_eq(ahora, antes) && **ahora != **antes,
        (ahora, _) => ahora.is_some(),
    };
    let envio = niebla.as_ref().filter(|_| nueva_niebla).map(|ahora| match &mapa.niebla {
        Some(antes) if nieblas.get(&p).is_some_and(|x| Arc::ptr_eq(x, antes)) => vista.cambio.get_or_init(|| cambio_de_niebla(antes, ahora)).clone(),
        Some(antes) => cambio_de_niebla(antes, ahora),
        None => (**ahora).clone(),
    });
    mapa.niebla = niebla;
    if cambios.is_empty() && !nueva_niebla {
        return None;
    }
    let a = Ambito::Vista(p);
    let desde = s.abiertos[&a];
    s.abiertos.insert(a, v);
    Some(Difusion::Delta(pb::Delta { ambito: Some(a.a_contrato(&|b| n.uuid_de_batalla(b))), desde, hasta: v, cambios, eventos: Vec::new(), niebla: envio, ..Default::default() }))
}

fn donde_esta(n: &Nucleo, heroe: Option<u64>) -> Rect {
    const MARGEN: i64 = 100_000;
    let p = heroe.and_then(|h| posicion_de(n, h)).unwrap_or(Punto::new(-MARGEN * 10, -MARGEN * 10));
    Rect { min: Punto::new(p.x - MARGEN, p.y - MARGEN), max: Punto::new(p.x + MARGEN, p.y + MARGEN) }
}

fn posicion_de(n: &Nucleo, heroe: u64) -> Option<Punto> {
    let e = n.estado();
    n.heroe(heroe).and_then(|h| match h.heroe.presencia.ubicacion {
        Ubicacion::Asentamiento(a) => e.asentamientos.get(&u64::from(a)).map(|x| x.posicion),
        Ubicacion::Mercenarios(c) => n.puerta_de_campamento(c),
        Ubicacion::Columna(c) => e.ejercitos.get(&c).map(|x| x.posicion_en(n.ahora())),
        Ubicacion::Pueblo(p) => n.posicion_de_pueblo(p),
        Ubicacion::Avanzada(x) => n.posicion_de_avanzada(x),
        Ubicacion::Cerco(x) => n.cerco(x).map(|c| c.posicion),
        Ubicacion::Caravana(c) => n.posicion_de_caravana(c, n.ahora()),
        Ubicacion::Desconectado(_) => None,
    })
}

fn ficha_de_chat(n: &Nucleo, h: u64, grupos: &BTreeMap<u64, u64>, combatientes: &BTreeMap<u64, u64>) -> Option<FichaDeChat> {
    let x = n.heroe(h).filter(|_| n.es_de_jugador(h))?;
    let lugar = match (combatientes.get(&h).and_then(|&b| n.batalla(b)), x.heroe.presencia.ubicacion) {
        (Some(b), _) => Lugar::Batalla { batalla: b.id, lado: b.lado_de(h).map_or(0, |l| l as u8) },
        (None, Ubicacion::Asentamiento(a)) => Lugar::Dentro(Sitio::Plaza(u64::from(a))),
        (None, Ubicacion::Mercenarios(c)) => Lugar::Dentro(Sitio::Campamento(u64::from(c))),
        (None, Ubicacion::Pueblo(p)) => Lugar::Dentro(Sitio::Pueblo(p)),
        (None, Ubicacion::Avanzada(a)) => Lugar::Dentro(Sitio::Avanzada(a)),
        (None, Ubicacion::Cerco(c)) => Lugar::Dentro(Sitio::Cerco(c)),
        // shortcut: sin mundo o fuera de él cae en la región 255 y oye a quien esté igual, darle canal propio si hace falta.
        (None, _) => Lugar::Region(posicion_de(n, h).and_then(|p| n.region_en(p)).unwrap_or(u8::MAX)),
    };
    let relaciones = n.estado().social.get(&h);
    Some(FichaDeChat {
        heroe: h,
        nombre: n.estado().militar.nombres.get(&h).cloned().unwrap_or_else(|| format!("Héroe {h}")),
        nivel: x.heroe.nivel,
        clase: x.heroe.clase(&n.estado().reglas.economia.militar).to_owned(),
        faccion: x.faccion.and_then(|f| n.estado().politica.facciones.get(f)).map(|f| (u64::from(f.id), f.nombre.clone())),
        lugar,
        grupo: grupos.get(&h).copied(),
        amigos: relaciones.map(|r| r.amigos.iter().copied().collect()).unwrap_or_default(),
        bloqueados: relaciones.map(|r| r.bloqueados.iter().copied().collect()).unwrap_or_default(),
    })
}

#[allow(dead_code)]
fn _comprobar_sync() {
    fn s<T: Sync + Send>() {}
    s::<Nucleo>();
    s::<Sesion>();
    s::<Mirada<'static>>();
}

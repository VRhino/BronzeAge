use super::*;
use crate::economia::Mapa;
use crate::estado::{Asentamiento, Forja};
use asentamiento::pueblos::Cultivo;
use crate::estado::{SucesoMilitar, PRIO_LLEGADA};
use crate::estado_fundacion::{entidad_fundacion_pendiente, FundacionPendiente};
use base::{Instante, Punto};
use militar::columna::TipoColumna;
use mundo::Mundo;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, PoisonError, Weak};
use territorio::{DistanciasDeFundacion, Friccion, Motivo, ReglasTierra, Terreno, Tierra, Viabilidad};
use super::tierra::SUPUESTA;
use trazado::Eje;

pub(super) const MUESTRAS_FERTILIDAD: usize = 40;

const PLAZO_DE_MUDANZA: Instante = 60_000;

struct FundacionValida {
    caravana: u64,
    punto: Punto,
    faccion: u32,
    fundadores: Vec<u64>,
    tiene: usize,
}

const DIRECCIONES_FERTILIDAD: [(i64, i64); MUESTRAS_FERTILIDAD] = [(1000000, 0), (987688, 156434), (951057, 309017), (891007, 453990), (809017, 587785), (707107, 707107), (587785, 809017), (453990, 891007), (309017, 951057), (156434, 987688), (0, 1000000), (-156434, 987688), (-309017, 951057), (-453990, 891007), (-587785, 809017), (-707107, 707107), (-809017, 587785), (-891007, 453990), (-951057, 309017), (-987688, 156434), (-1000000, 0), (-987688, -156434), (-951057, -309017), (-891007, -453990), (-809017, -587785), (-707107, -707107), (-587785, -809017), (-453990, -891007), (-309017, -951057), (-156434, -987688), (0, -1000000), (156434, -987688), (309017, -951057), (453990, -891007), (587785, -809017), (707107, -707107), (809017, -587785), (891007, -453990), (951057, -309017), (987688, -156434)];

type FriccionViva = (Weak<Mundo>, ReglasTierra, Weak<Friccion>);
static FRICCIONES: Mutex<Vec<FriccionViva>> = Mutex::new(Vec::new());

fn friccion_de(mundo: &Arc<Mundo>, reglas: &ReglasTierra) -> Arc<Friccion> {
    let mut vivas = FRICCIONES.lock().unwrap_or_else(PoisonError::into_inner);
    vivas.retain(|(_, _, f)| f.strong_count() > 0);
    if let Some(f) = vivas.iter().find(|(m, r, _)| std::ptr::eq(m.as_ptr(), Arc::as_ptr(mundo)) && r == reglas).and_then(|(_, _, f)| f.upgrade()) {
        return f;
    }
    let f = Arc::new(Friccion::de(mundo, reglas));
    vivas.push((Arc::downgrade(mundo), *reglas, Arc::downgrade(&f)));
    f
}

pub(crate) struct Geografia {
    mundo: Arc<Mundo>,
    pub(super) mapa: Arc<Mapa>,
    pub(super) alijos: super::alijos::AlijosDelMundo,
    pub(super) cauces: super::rios::Cauces,
    pub(super) friccion: Arc<Friccion>,
}

impl Geografia {
    pub(crate) fn de(mundo: Arc<Mundo>, monedas_de_un_trigo: i64, tierra: &ReglasTierra) -> Self {
        Self { friccion: friccion_de(&mundo, tierra), mapa: Mapa::de(&mundo), alijos: super::alijos::AlijosDelMundo::de(&mundo, monedas_de_un_trigo), cauces: super::rios::Cauces::de(&mundo), mundo }
    }

    pub(super) fn junto_al_rio(&self, p: Punto, radio: Mil, orilla: &asentamiento::datos::OrillaRio) -> bool {
        self.cauces.junto_al_rio(p, radio, orilla.media_anchura, orilla.media_anchura_navegable)
    }

    pub(super) fn mundo(&self) -> &Mundo {
        &self.mundo
    }

    pub(super) fn tamano(&self) -> (i64, i64) {
        self.mundo.tamano()
    }

    pub(super) fn fertilidad_de_zona(&self, centro: Punto, radio: Mil, en_zona: &dyn Fn(Punto) -> bool) -> i64 {
        let en = |p: Punto| self.mundo.fertilidad_en(p.x, p.y);
        let muestras = DIRECCIONES_FERTILIDAD.iter().enumerate().filter_map(|(i, &(c, s))| {
            let r = radio as i128 * (i % 5) as i128 / 5;
            let p = Punto::new(centro.x + (r * c as i128 / 1_000_000) as i64, centro.y + (r * s as i128 / 1_000_000) as i64);
            en_zona(p).then(|| en(p)).flatten()
        });
        let mejor = en(centro).into_iter().chain(muestras).max().unwrap_or(0);
        mejor as i64 * asentamiento::datos::UNO / 255
    }

    pub(super) fn bosques(&self) -> &[contrato::v1::ZonaBosque] {
        self.mundo.bosques()
    }

    pub(super) fn bandidos_del_artefacto(&self) -> Vec<(Punto, u8)> {
        self.mundo.bandidos_iniciales().iter().filter_map(|b| b.posicion.as_ref().map(|p| (Punto::new(p.x, p.y), b.nivel.clamp(1, 5) as u8))).collect()
    }

    pub(super) fn campamentos_del_artefacto(&self) -> Vec<(Punto, u32)> {
        self.mundo.campamentos().iter().filter_map(|c| c.posicion.as_ref().map(|p| (Punto::new(p.x, p.y), c.origen))).collect()
    }

    pub(super) fn fertilidad_en(&self, p: Punto, cultivo: Cultivo) -> Option<i64> {
        let capa = match cultivo {
            Cultivo::Trigo => self.mundo.fertilidad_en(p.x, p.y),
            Cultivo::Vid => self.mundo.fertilidad_vid_en(p.x, p.y),
            Cultivo::Oliva => self.mundo.fertilidad_oliva_en(p.x, p.y),
            Cultivo::Cebada => self.mundo.fertilidad_cebada_en(p.x, p.y),
            Cultivo::Sesamo => self.mundo.fertilidad_sesamo_en(p.x, p.y),
            Cultivo::Ganado => self.mundo.fertilidad_en(p.x, p.y),
        };
        capa.map(|f| f as i64 * asentamiento::datos::UNO / 255)
    }

    pub(super) fn region_en(&self, p: Punto) -> Option<u8> {
        self.mundo.region_en(p.x, p.y)
    }

    pub(super) fn transitable(&self, p: Punto) -> bool {
        self.mundo.pisable_en(p.x, p.y)
    }

    pub(super) fn es_tierra_firme(&self, p: Punto) -> bool {
        self.terreno(p) == Terreno::Firme
    }

    fn terreno(&self, p: Punto) -> Terreno {
        use contrato::v1::ClaseTerreno as C;
        match self.mundo.terreno_en(p.x, p.y) {
            None => Terreno::FueraDelMapa,
            Some(C::TerrenoAgua) => Terreno::Agua,
            Some(_) if !self.mundo.transitable_en(p.x, p.y) => Terreno::NoTransitable,
            Some(_) => Terreno::Firme,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InformeViabilidad {
    pub color: Viabilidad,
    pub motivo: Option<Motivo>,
    pub parcelas_libres: usize,
    pub piedra: usize,
    pub parcelas_en_techo: usize,
    pub madera_potencial: Mil,
    pub condenada: bool,
}

fn contar_sitio<'m>(mapa: &'m Mapa, tierra: &Tierra, centro: Punto, libre: impl Fn(u32) -> bool) -> (Vec<&'m territorio::Parcela>, usize) {
    let radio = tierra.radio_que_cubre(SUPUESTA);
    let mia = |p: Punto| tierra.dueno_de(p) == Some(SUPUESTA);
    let parcelas = mapa.parcelas_en(centro, radio).into_iter().filter(|&i| libre(i)).map(|i| &mapa.parcelas[i as usize]).filter(|pa| mia(pa.centro)).collect();
    let piedra = mapa.piedra_en(centro, radio).into_iter().filter(|&n| mia(mapa.nodos[n as usize].pos)).count();
    (parcelas, piedra)
}

impl Nucleo {
    pub fn radio_zona(&self, id: u64) -> Option<Mil> {
        self.estado.asentamientos.get(&id).map(|a| a.radio)
    }

    pub fn fertilidad_de_zona(&self, id: u64) -> Option<i64> {
        let geo = self.geografia.as_ref()?;
        let a = self.estado.asentamientos.get(&id)?;
        Some(geo.fertilidad_de_zona(a.posicion, self.radio_que_cubre(id), &|p| self.en_zona(id, p)))
    }

    pub fn es_agua(&self, p: Punto) -> bool {
        self.tierra.es_agua(p)
    }

    pub fn en_zona(&self, id: u64, p: Punto) -> bool {
        self.tierra.dueno_de(p) == Some(id)
    }

    pub fn faccion_del_suelo(&self, puntos: &[Punto]) -> Vec<Option<u32>> {
        puntos.iter().map(|&p| self.tierra.faccion_de(p)).collect()
    }

    pub fn lazos_zona(&self, id: u64) -> Vec<Vec<Punto>> {
        self.tierra.contorno(id).to_vec()
    }

    pub fn ciudad(&self, id: u64) -> Option<&trazado::Ciudad> {
        self.estado.asentamientos.get(&id).map(|a| a.urbe.ciudad())
    }

    pub fn vista_ciudad(&self, id: u64) -> Option<crate::urbanismo::VistaCiudad> {
        let a = self.estado.asentamientos.get(&id)?;
        let u = a.economia.urbano(&self.estado.reglas.economia.datos);
        Some(a.urbe.vista(a.urbe.radio_ul(&u), &a.economia.recintos))
    }

    pub fn plazas_de(&self, faccion: u32) -> impl Iterator<Item = &Asentamiento> + Clone {
        self.espacio.plazas_por_faccion.get(&faccion).into_iter().flatten().filter_map(|id| self.estado.asentamientos.get(id))
    }

    pub fn viabilidad(&self, p: Punto, faccion: u32) -> Option<InformeViabilidad> {
        let geo = self.geografia.as_ref()?;
        if let Err(m) = self.validar_fundacion(geo, p, faccion) {
            return Some(InformeViabilidad { color: Viabilidad::Rojo, motivo: Some(m), parcelas_libres: 0, piedra: 0, parcelas_en_techo: 0, madera_potencial: 0, condenada: false });
        }
        let r = &self.estado.reglas.territorio;
        let libre = |i: u32| !self.estado.parcelas_ocupadas.contains_key(&i);
        let mut con = self.supuesta(p, r.radio_inicial, faccion);
        let (libres, piedra) = contar_sitio(&geo.mapa, &con, p, libre);
        let parcelas_libres = libres.len();
        self.suponer(&mut con, p, r.techo(1), faccion);
        let (libres_en_techo, _) = contar_sitio(&geo.mapa, &con, p, libre);
        let parcelas_en_techo = libres_en_techo.len();
        let base_lenera = self.estado.reglas.economia.datos.catalogo.tipo(asentamiento::Tipo::Lenera).produccion.map_or(0, |(_, b)| b);
        let madera_potencial = base_lenera * libres_en_techo.iter().map(|pa| pa.densidad as Mil).sum::<Mil>() / 1000;
        let condenada = parcelas_en_techo == 0 || madera_potencial < crate::economia::MADERA_MINIMA_POTENCIAL;
        Some(InformeViabilidad { color: territorio::viabilidad(true, parcelas_libres, piedra), motivo: None, parcelas_libres, piedra, parcelas_en_techo, madera_potencial, condenada })
    }

    fn validar_fundacion(&self, geo: &Geografia, p: Punto, faccion: u32) -> Result<(), Motivo> {
        let r = &self.estado.reglas.territorio;
        let plazas: Vec<Punto> = self.estado.asentamientos.values().map(|a| a.posicion).collect();
        let dist = DistanciasDeFundacion { separacion_plazas: r.separacion_plazas, exclusion_campamento: r.exclusion_campamento, distancia_nodo: r.distancia_nodo };
        let datos = &self.estado.reglas.economia.datos;
        let (maxima, pendiente) = (datos.densidad_bosque_maxima_fundar, datos.pendiente_maxima_fundar);
        let terreno = match geo.terreno(p) {
            Terreno::Firme if geo.mundo.pendiente_en(p.x, p.y).is_some_and(|q| q > pendiente) => Terreno::Empinado,
            Terreno::Firme if geo.mundo.densidad_bosque_en(p.x, p.y).is_some_and(|d| d as Mil * 1000 >= maxima * 255) => Terreno::BosqueDenso,
            Terreno::Firme if geo.agua_a_menos_de(p, datos.orilla.plaza) => Terreno::JuntoAlRio,
            t => t,
        };
        let junto = r.nucleo_ciudad + r.sitio;
        let con_dueno = self.tierra.dueno_de(p).is_some() || self.tierra.a_menos_de(p, junto).iter().any(|&f| f != faccion) || self.huerfana_a_menos_de(p, r.sitio);
        territorio::validar(p, terreno, con_dueno, &plazas, geo.mapa.campamentos.iter().copied(), geo.mapa.nodos.iter().map(|n| n.pos), &dist)
    }

    pub(super) fn agrandar_zona(&mut self, id: u64, edificios: i64, t: Instante) -> bool {
        let r = &self.estado.reglas.territorio;
        let a = self.estado.asentamientos.get_mut(&id).expect("existe");
        let nuevo = (a.radio + edificios * r.crecimiento_por_edificio).min(r.techo(a.nivel()));
        if nuevo <= a.radio {
            return false;
        }
        a.radio = nuevo;
        let faccion = a.faccion;
        self.tr.tocar(Clase::Asentamiento, id);
        self.mirar_aparicion(faccion);
        self.actualizar_tierra(t);
        true
    }

    pub(super) fn ejecutar_territorio(&mut self, t: Instante, p: &Peticion) -> Result<Option<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let sin_cambios = || Respuesta::sin_cambios(v);
        let existe = |s: &Self, id: u64| s.estado.asentamientos.contains_key(&id).then_some(()).ok_or_else(|| rechazo(rechazos::ASENTAMIENTO_DESCONOCIDO, ids::asentamiento(id)));
        match &p.comando {
            Comando::FijarNivelFaccion { faccion, nivel } => {
                if *nivel == 0 {
                    return Err(rechazo(rechazos::NIVEL_INVALIDO, "el nivel de Facción empieza en 1".into()));
                }
                if self.nivel_de_faccion(*faccion) == *nivel {
                    return Err(sin_cambios());
                }
                let r = self.estado.reglas.economia.politica.clone();
                self.estado.politica.facciones.crear_vacia(&r, *faccion);
                self.estado.politica.facciones.fijar_experiencia(*faccion, politica::nivel::experiencia_minima(&r.nivel, *nivel));
                self.tr.tocar(Clase::Faccion, u64::from(*faccion));
                self.tr.emitir(&self.estado, EventoNucleo { codigo: "faccion.nivel".into(), en: t, ejercitos: vec![], asentamientos: vec![], punto: None, datos: vec![("faccion", *faccion as i64), ("nivel", *nivel as i64)], ..Default::default() });
                Ok(None)
            }
            Comando::DarCaravanaFundacion { ejercito } => {
                if !self.estado.ejercitos.contains_key(ejercito) {
                    return Err(rechazo(rechazos::EJERCITO_DESCONOCIDO, ids::ejercito(*ejercito)));
                }
                if !self.dar_fundacion(t, *ejercito) {
                    return Err(sin_cambios());
                }
                Ok(None)
            }
            Comando::Fundar { ejercito, calle } => self.fundar(t, p, *ejercito, *calle),
            Comando::ResponderMudanzaAlFundar { heroe, mudarse } => self.responder_mudanza(t, p, *heroe, *mudarse),
            Comando::CancelarFundacionPendiente { heroe } => self.cancelar_fundacion_pendiente(t, p, *heroe),
            Comando::FijarNivelAsentamiento { asentamiento, nivel } => {
                existe(self, *asentamiento)?;
                let (actual, max_nivel) = (self.estado.asentamientos[asentamiento].nivel(), self.estado.reglas.territorio.techos.len() as u32);
                if *nivel < actual || *nivel > max_nivel {
                    return Err(rechazo(rechazos::NIVEL_INVALIDO, format!("el nivel va de {actual} a {max_nivel}, no a {nivel}")));
                }
                if *nivel == actual {
                    return Err(sin_cambios());
                }
                let eco = &mut self.estado.asentamientos.get_mut(asentamiento).expect("existe").economia;
                let (nivel_antes, alcanzado_antes) = (eco.nivel_actual(), eco.nivel);
                eco.nivel = *nivel;
                eco.medidor.nivel_actual = *nivel;
                if eco.ascenso.is_some_and(|s| s.nivel_objetivo <= *nivel) {
                    eco.ascenso = None;
                }
                self.tr.tocar(Clase::Asentamiento, *asentamiento);
                self.tr.emitir(&self.estado, EventoNucleo { codigo: "asentamiento.nivel".into(), en: t, ejercitos: vec![], asentamientos: vec![*asentamiento], punto: None, datos: vec![("nivel", *nivel as i64)], ..Default::default() });
                let faccion = self.estado.asentamientos[asentamiento].faccion;
                self.contar_nivel(t, faccion, Some(nivel_antes), Some(*nivel));
                self.contar_alcanzado(Some(alcanzado_antes), Some(*nivel));
                self.revisar_residentes(*asentamiento, t);
                self.mirar_misiones(t, Dueno::Asentamiento(*asentamiento));
                Ok(None)
            }
            Comando::AgrandarZona { asentamiento } => {
                existe(self, *asentamiento)?;
                if !self.agrandar_zona(*asentamiento, 1, t) {
                    return Err(sin_cambios());
                }
                Ok(None)
            }
            Comando::ReclamarParcela { asentamiento } => {
                let Some(geo) = &self.geografia else { return Err(rechazo(rechazos::SIN_MUNDO, "el núcleo no tiene mundo cargado".into())) };
                existe(self, *asentamiento)?;
                let a = &self.estado.asentamientos[asentamiento];
                let elegida = geo.mapa.parcela(a.posicion, self.radio_que_cubre(*asentamiento), &|i| !self.estado.parcelas_ocupadas.contains_key(&i), &|c| self.en_zona(*asentamiento, c));
                let Some(parcela) = elegida else { return Err(rechazo(rechazos::PARCELA_SIN_LIBRES, "no hay parcelas libres en la zona".into())) };
                let centro = geo.mapa.parcelas[parcela as usize].centro;
                self.estado.parcelas_ocupadas.insert(parcela, *asentamiento);
                self.estado.asentamientos.get_mut(asentamiento).expect("existe").parcelas.insert(parcela);
                self.tr.tocar(Clase::Asentamiento, *asentamiento);
                self.tr.emitir(&self.estado, EventoNucleo { codigo: "parcela.reclamada".into(), en: t, ejercitos: vec![], asentamientos: vec![*asentamiento], punto: Some(centro), datos: vec![("parcela", parcela as i64)], ..Default::default() });
                Ok(Some(parcela as u64))
            }
            Comando::SoltarParcela { asentamiento, parcela } => {
                existe(self, *asentamiento)?;
                if !self.estado.asentamientos[asentamiento].parcelas.contains(parcela) {
                    return Err(rechazo(rechazos::PARCELA_AJENA, format!("la parcela {parcela} no la explota as-{asentamiento}")));
                }
                self.estado.parcelas_ocupadas.remove(parcela);
                self.estado.asentamientos.get_mut(asentamiento).expect("existe").parcelas.remove(parcela);
                self.tr.tocar(Clase::Asentamiento, *asentamiento);
                self.tr.emitir(&self.estado, EventoNucleo { codigo: "parcela.liberada".into(), en: t, ejercitos: vec![], asentamientos: vec![*asentamiento], punto: None, datos: vec![("parcela", *parcela as i64)], ..Default::default() });
                Ok(None)
            }
            _ => unreachable!("solo se llama con órdenes de territorio"),
        }
    }

    fn fundar(&mut self, t: Instante, p: &Peticion, ejercito: u64, calle: Option<Eje>) -> Result<Option<u64>, Respuesta> {
        let v = self.estado.version;
        let Some(e) = self.estado.ejercitos.get(&ejercito) else { return Err(Respuesta::rechazo(rechazos::EJERCITO_DESCONOCIDO, ids::ejercito(ejercito), v)) };
        if !self.manda_columna(p, e, true) {
            return Err(Respuesta::rechazo(rechazos::NO_AUTORIZADO, "la columna no es tuya", v));
        }
        self.exigir_miembro(e.columna.lider)?;
        let f = self.preparar_fundacion(t, ejercito)?;
        let preguntas: BTreeMap<u64, Option<bool>> = f.fundadores.iter().filter(|&&h| self.reside_en_plaza(h) && !self.es_mercenario(h)).map(|&h| (h, None)).collect();
        if preguntas.is_empty() {
            return Ok(Some(self.fundar_ya(t, ejercito, f, calle, &preguntas)));
        }
        if self.estado.ejercitos[&ejercito].marchando() {
            self.detener(ejercito, t);
        }
        let vence = t + PLAZO_DE_MUDANZA;
        self.estado.fundacion.pendientes.insert(ejercito, FundacionPendiente { vence, calle, preguntas: preguntas.clone() });
        let clave = self.estado.generaciones.clave(entidad_fundacion_pendiente(ejercito));
        self.estado.cola.programar(vence, PRIO_LLEGADA, clave, Carga::Militar(SucesoMilitar::VenceMudanza));
        self.tr.tocar(Clase::Ejercito, ejercito);
        self.tr.tocar_todos(Clase::Heroe, preguntas.keys().copied());
        let punto = Some(self.estado.ejercitos[&ejercito].posicion_en(t));
        self.tr.emitir(&self.estado, EventoNucleo { ejercitos: vec![ejercito], heroes: f.fundadores, punto, ..EventoNucleo::nuevo("fundacion.mudanza_pendiente", t, vec![("ejercito", ejercito as i64), ("vence", vence)]) });
        Ok(None)
    }

    fn responder_mudanza(&mut self, t: Instante, p: &Peticion, heroe: u64, mudarse: bool) -> Result<Option<u64>, Respuesta> {
        self.autorizar_heroe(p, heroe, true)?;
        let v = self.estado.version;
        let Some((&ejercito, pendiente)) = self.estado.fundacion.pendientes.iter_mut().find(|(_, p)| p.preguntas.contains_key(&heroe)) else {
            return Err(Respuesta::rechazo(rechazos::FUNDACION_SIN_PENDIENTE, "ninguna fundación te pregunta por una mudanza", v));
        };
        if pendiente.preguntas.insert(heroe, Some(mudarse)) == Some(Some(mudarse)) {
            return Err(Respuesta::sin_cambios(v));
        }
        let completa = pendiente.preguntas.values().all(Option::is_some);
        self.tr.tocar(Clase::Heroe, heroe);
        if completa {
            self.cerrar_fundacion_pendiente(t, ejercito);
        }
        Ok(None)
    }

    fn cancelar_fundacion_pendiente(&mut self, t: Instante, p: &Peticion, heroe: u64) -> Result<Option<u64>, Respuesta> {
        self.autorizar_heroe(p, heroe, true)?;
        let v = self.estado.version;
        let Some(ejercito) = self.estado.ejercito_de_heroe(heroe).filter(|e| self.estado.fundacion.pendientes.contains_key(e)) else {
            return Err(Respuesta::rechazo(rechazos::FUNDACION_SIN_PENDIENTE, "tu columna no tiene una fundación pendiente", v));
        };
        if self.estado.ejercitos[&ejercito].columna.lider != heroe {
            return Err(Respuesta::rechazo(rechazos::COLUMNA_SOLO_EL_LIDER, "solo el Líder cancela la fundación", v));
        }
        let pendiente = self.quitar_fundacion_pendiente(ejercito).expect("estaba pendiente");
        self.tr.emitir(&self.estado, EventoNucleo { ejercitos: vec![ejercito], heroes: pendiente.preguntas.into_keys().collect(), ..EventoNucleo::nuevo("fundacion.cancelada", t, vec![("ejercito", ejercito as i64), ("heroe", heroe as i64)]) });
        Ok(None)
    }

    pub(super) fn vence_mudanza(&mut self, ejercito: u64, t: Instante) {
        if self.estado.fundacion.pendientes.get(&ejercito).is_some_and(|p| p.vence <= t) {
            self.cerrar_fundacion_pendiente(t, ejercito);
        }
    }

    fn quitar_fundacion_pendiente(&mut self, ejercito: u64) -> Option<FundacionPendiente> {
        let pendiente = self.estado.fundacion.pendientes.remove(&ejercito)?;
        self.estado.generaciones.subir(entidad_fundacion_pendiente(ejercito));
        if self.estado.ejercitos.contains_key(&ejercito) {
            self.tr.tocar(Clase::Ejercito, ejercito);
        }
        self.tr.tocar_todos(Clase::Heroe, pendiente.preguntas.keys().copied());
        Some(pendiente)
    }

    fn cerrar_fundacion_pendiente(&mut self, t: Instante, ejercito: u64) {
        let Some(pendiente) = self.quitar_fundacion_pendiente(ejercito) else { return };
        match self.preparar_fundacion(t, ejercito) {
            Ok(f) => {
                self.fundar_ya(t, ejercito, f, pendiente.calle, &pendiente.preguntas);
            }
            Err(r) => {
                let Resultado::Rechazada { codigo, .. } = r.resultado else { unreachable!("preparar_fundacion solo rechaza") };
                let valores = vec![("motivo", crate::estado::Dato::Texto(codigo.to_owned()))];
                self.tr.emitir(&self.estado, EventoNucleo { ejercitos: vec![ejercito], heroes: pendiente.preguntas.into_keys().collect(), valores, ..EventoNucleo::nuevo("fundacion.no_fundada", t, vec![("ejercito", ejercito as i64)]) });
            }
        }
    }

    fn reside_en_plaza(&self, heroe: u64) -> bool {
        self.heroe(heroe).is_some_and(|h| matches!(h.heroe.residencia, Some(militar::heroe::Residencia::Asentamiento(_))))
    }

    fn preparar_fundacion(&self, t: Instante, ejercito: u64) -> Result<FundacionValida, Respuesta> {
        let v = self.estado.version;
        let Some(geo) = &self.geografia else { return Err(Respuesta::rechazo(rechazos::SIN_MUNDO, "el núcleo no tiene mundo cargado", v)) };
        let Some(e) = self.estado.ejercitos.get(&ejercito) else { return Err(Respuesta::rechazo(rechazos::EJERCITO_DESCONOCIDO, ids::ejercito(ejercito), v)) };
        if e.en_batalla {
            return Err(Respuesta::rechazo(rechazos::BATALLA_BLOQUEADO, "la columna está en una batalla", v));
        }
        let Some(caravana) = self.estado.fundacion.de_columna(ejercito) else {
            return Err(Respuesta::rechazo(rechazos::SIN_CARAVANA, "la columna no lleva una Caravana de Fundación", v));
        };
        let (punto, lider) = (e.posicion_en(t), e.columna.lider);
        let faccion = e.columna.faccion.ok_or_else(|| Respuesta::rechazo(rechazos::FUNDACION_SIN_FACCION, "una columna sin Facción no funda", v))?;
        let titular = self.estado.fundacion.caravanas.get(&caravana).map(|c| c.titular);
        let mut orden = Self::participantes_de(e);
        orden.sort_by_key(|&h| (h != lider, Some(h) != titular));
        let fundadores: Vec<u64> = orden
            .into_iter()
            .filter(|h| self.estado.militar.heroes.get(h).is_some_and(|x| x.faccion == Some(faccion)))
            .take(self.estado.reglas.economia.datos.max_fundadores)
            .collect();
        if fundadores.is_empty() {
            return Err(Respuesta::rechazo(rechazos::FUNDACION_SIN_FUNDADORES, "ningún héroe de la columna es ciudadano de su Facción", v));
        }
        let cap = politica::nivel::cap_fundacion(&self.estado.reglas.economia.politica.nivel, self.nivel_de_faccion(faccion)) as usize;
        let tiene = self.plazas_de(faccion).count();
        if tiene >= cap {
            return Err(Respuesta::rechazo(rechazos::CAP_ALCANZADO, format!("la Facción tiene {tiene} plazas y su cap es {cap}"), v));
        }
        if let Err(m) = self.validar_fundacion(geo, punto, faccion) {
            return Err(Respuesta::rechazo(m.codigo(), format!("no se puede fundar en ({}, {})", punto.x, punto.y), v));
        }
        Ok(FundacionValida { caravana, punto, faccion, fundadores, tiene })
    }

    fn fundar_ya(&mut self, t: Instante, ejercito: u64, f: FundacionValida, calle: Option<Eje>, respuestas: &BTreeMap<u64, Option<bool>>) -> u64 {
        let FundacionValida { caravana, punto, faccion, fundadores, tiene } = f;
        let radio = self.estado.reglas.territorio.radio_inicial;
        let id = self.estado.siguiente_id;
        self.estado.siguiente_id += 1;
        let eco = &self.estado.reglas.economia.datos;
        let economia = asentamiento::asentamiento::Asentamiento::fundar(eco, t, &eco.materiales_iniciales, eco.viviendas_iniciales);
        let agua = self.geografia.as_ref().and_then(|g| g.agua_del_sitio(punto));
        let relieve = self.geografia.as_ref().and_then(|g| g.relieve_del_sitio(punto));
        let urbe = crate::urbanismo::Urbe::fundar_en(&self.estado.reglas.economia, self.semilla, id, agua, relieve, calle);
        let nombre = self.nombre_de_ciudad_libre(id);
        self.estado.asentamientos.insert(id, Asentamiento { id, faccion, posicion: punto, fundado_en: t, radio, parcelas: BTreeSet::new(), version: 0, economia, urbe, protegida_hasta: None, conquistada_hasta: None, ocupada_hasta: None, puerta: Default::default(), cargos: Default::default(), nombre: nombre.clone(), capital_de: None, de_la_faccion_desde: t, resto_tributo: 0, permite_reabastecer_aliados: false, almacen_cerrado_a_ciudadanos: false, reclutamiento_cerrado_a_ciudadanos: false, fundadores, forja: Forja::de_partida(&self.estado.reglas.economia.militar.objetos.forja), estilo: tecnologia::estilo::Estilo::BASE });
        self.situar_plaza(id, punto, faccion);
        self.tr.tocar(Clase::Asentamiento, id);
        self.actualizar_tierra(t);
        self.proteger_al_fundar(id, t);
        self.programar_minuto(id, t + base::MS_POR_MINUTO);
        self.programar_bandidos_de_plaza(id, t);
        self.fundacionales_de(id, t);
        self.gastar_fundacion(caravana);
        self.tr.tocar(Clase::Ejercito, ejercito);
        let fundadores = self.estado.asentamientos[&id].fundadores.clone();
        for &h in &fundadores {
            let se_muda = !self.es_mercenario(h)
                && match respuestas.get(&h) {
                    Some(&respuesta) => respuesta.unwrap_or(false),
                    None => !self.reside_en_plaza(h),
                };
            if se_muda {
                self.mudar_de_residencia(h, Some(militar::heroe::Residencia::Asentamiento(id as u32)));
                self.heroe_mut(h).residencia_cambiada_en = Some(t);
            }
        }

        self.tr.tocar(Clase::Asentamiento, id);
        self.tr.emitir(&self.estado, EventoNucleo {
            codigo: "fundacion.asentamiento_fundado".into(),
            en: t,
            ejercitos: vec![ejercito],
            asentamientos: vec![id],
            punto: Some(punto),
            datos: vec![("faccion", faccion as i64), ("caravana", caravana as i64)],
            valores: if nombre.is_empty() { vec![] } else { vec![("nombre", crate::estado::Dato::Texto(nombre))] },
            ..Default::default()
        });
        self.entrar_al_fundar(t, ejercito, id);
        self.avance(t, Dueno::Faccion(faccion), "fundaciones", 1);
        self.avance_de_heroes(t, &fundadores, "fundaciones", 1);
        self.mirar_misiones_de_faccion(t, faccion);
        self.mirar_misiones(t, Dueno::Faccion(faccion));
        self.mirar_misiones(t, Dueno::Asentamiento(id));
        self.estado.politica.facciones.anular_derrota(faccion);
        self.tr.tocar(Clase::Faccion, u64::from(faccion));
        self.dar_experiencia_por(t, faccion, politica::nivel::Hecho::Fundacion { primera: tiene == 0 }, super::experiencia::motivo::FUNDACION);
        self.dar_prestigio(t, faccion, self.estado.reglas.economia.politica.prestigio.fundacion, super::prestigio::motivo::FUNDACION);
        id
    }

    fn entrar_al_fundar(&mut self, t: Instante, ejercito: u64, plaza: u64) {
        let Some(e) = self.estado.ejercitos.get(&ejercito) else { return };
        let heroes = Self::participantes_de(e);
        if heroes.len() > 1 || e.columna.tipo != TipoColumna::Personal {
            self.desarmar_columna(t, ejercito);
        }
        for h in heroes {
            if self.estado.ejercito_de_heroe(h).is_some() && self.puede_entrar_en_plaza(h, plaza) {
                self.entrar_en_plaza(t, h, plaza);
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::super::pueblos::pruebas::{alrededor, avanzada};
    use super::super::tomada::pruebas::dos_plazas;
    use asentamiento::avanzadas::Estado as EstadoAvanzada;
    use super::*;
    use crate::economia::NodoMapa;
    use asentamiento::Tipo;
    use base::Rng;
    use territorio::{Friccion, Parcela, Pieza, Plaza, Tierra};

    #[test]
    fn la_rejilla_cuenta_lo_mismo_que_el_recorrido_lineal() {
        let mut rng = Rng::nuevo(20_261_024);
        let reglas = super::super::tierra::reglas_de(&crate::estado::ReglasTerritorio::default());
        let pieza = |pos: Punto| Pieza { pos, radio: 10_000, techo: 30_000, funciona: true };
        let mut alguna = 0;
        for _ in 0..3 {
            let (ancho, alto) = (100_000 + rng.por_debajo(200_000) as i64, 100_000 + rng.por_debajo(200_000) as i64);
            let punto = |rng: &mut Rng| Punto::new(rng.por_debajo(ancho as u64) as i64, rng.por_debajo(alto as u64) as i64);
            let parcelas: Vec<Parcela> = (0..2000).map(|_| Parcela { bosque: rng.por_debajo(3) as u32, centro: punto(&mut rng), densidad: rng.por_debajo(1001) as u32 }).collect();
            let tipos = [Tipo::Cantera, Tipo::Corral, Tipo::Mina];
            let nodos: Vec<NodoMapa> = (0..600).map(|_| NodoMapa { pos: punto(&mut rng), tipo: tipos[rng.por_debajo(3) as usize], inicial: 1000 }).collect();
            let mapa = Mapa::nuevo(nodos, parcelas, vec![], ancho, alto);
            let ocupadas: BTreeSet<u32> = (0..500).map(|_| rng.por_debajo(2000) as u32).collect();
            let mut tierra = Tierra::nueva(Arc::new(Friccion::llana(ancho, alto)), reglas);
            let plazas: Vec<(u64, Option<Plaza>)> = (1..=8).map(|id| (id, Some(Plaza { faccion: 1 + rng.por_debajo(4) as u32, ciudad: pieza(punto(&mut rng)), obras: vec![] }))).collect();
            tierra.actualizar(&plazas);
            for _ in 0..8 {
                let p = punto(&mut rng);
                let mut con = tierra.clone();
                con.actualizar(&[(SUPUESTA, Some(Plaza { faccion: 1 + rng.por_debajo(4) as u32, ciudad: pieza(p), obras: vec![] }))]);
                let mia = |q: Punto| con.dueno_de(q) == Some(SUPUESTA);
                let libre = |i: u32| !ocupadas.contains(&i);
                let lineal: Vec<&Parcela> = mapa.parcelas.iter().enumerate().filter(|(i, pa)| libre(*i as u32) && mia(pa.centro)).map(|(_, pa)| pa).collect();
                let lineal_piedra = mapa.nodos.iter().filter(|n| n.tipo == Tipo::Cantera && mia(n.pos)).count();
                let (en_zona, piedra) = contar_sitio(&mapa, &con, p, libre);
                assert_eq!(piedra, lineal_piedra);
                assert_eq!(en_zona, lineal, "mismas parcelas y en el mismo orden");
                alguna += en_zona.len();
            }
        }
        assert!(alguna > 0);
    }

    #[test]
    fn reclamar_parcela_con_la_rejilla_es_lo_mismo_que_el_recorrido_lineal() {
        let mut rng = Rng::nuevo(202_610_242);
        let mut vistos = [0usize; 2];
        for _ in 0..15 {
            let (ancho, alto) = (100_000 + rng.por_debajo(300_000) as i64, 100_000 + rng.por_debajo(300_000) as i64);
            let punto = |rng: &mut Rng| Punto::new(rng.por_debajo(ancho as u64 + 40_000) as i64 - 20_000, rng.por_debajo(alto as u64 + 40_000) as i64 - 20_000);
            let parcelas: Vec<Parcela> = (0..2000).map(|_| Parcela { bosque: rng.por_debajo(3) as u32, centro: punto(&mut rng), densidad: rng.por_debajo(4) as u32 * 250 }).collect();
            let mapa = Mapa::nuevo(vec![], parcelas, vec![], ancho, alto);
            let ocupadas: BTreeSet<u32> = (0..800).map(|_| rng.por_debajo(2000) as u32).collect();
            for _ in 0..300 {
                let (centro, radio) = (punto(&mut rng), 6_000 + rng.por_debajo(24_001) as i64);
                let (ajeno, fuera) = (punto(&mut rng), 6_000 + rng.por_debajo(60_001) as i64);
                let en = |c: Punto| c.dist2(ajeno) > (fuera as i128).pow(2);
                let libre = |i: u32| !ocupadas.contains(&i);
                let r2 = (radio as i128).pow(2);
                let lineal = territorio::elegir_parcela(&mapa.parcelas, centro, libre, |c| c.dist2(centro) <= r2 && en(c));
                let rejilla = mapa.parcela(centro, radio, &libre, &en);
                assert_eq!(rejilla, lineal);
                vistos[lineal.is_none() as usize] += 1;
            }
        }
        assert!(vistos.iter().all(|&k| k > 0), "se prueban los dos desenlaces: {vistos:?}");
    }

    #[test]
    fn no_se_funda_a_menos_de_19_u_de_lo_construido_por_otra_faccion() {
        let Some((mut n, a, b)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        n.estado.asentamientos.get_mut(&b).expect("existe").faccion = 2;
        let centro = n.estado.asentamientos[&a].posicion;
        let motivo = |n: &Nucleo, p: Punto, f: u32| n.viabilidad(p, f).expect("mundo").motivo;
        let p = alrededor(centro, 150_000, 200_000).find(|&p| motivo(&n, p, 1).is_none()).expect("sitio libre");
        let obra = |d| avanzada(9_001, Punto::new(p.x + d, p.y), EstadoAvanzada::EnConstruccion);
        n.estado.asentamientos.get_mut(&b).expect("existe").economia.avanzadas = vec![obra(18_000)];
        n.rehacer_tierra();
        assert_eq!(motivo(&n, p, 1), Some(Motivo::DentroDeZona));
        assert_eq!(motivo(&n, p, 2), None, "lo propio no estorba");
        n.estado.asentamientos.get_mut(&b).expect("existe").economia.avanzadas = vec![obra(19_000)];
        n.rehacer_tierra();
        assert_eq!(motivo(&n, p, 1), None);
        n.estado.asentamientos.get_mut(&b).expect("existe").economia.avanzadas.clear();
        n.rehacer_tierra();
        n.estado.combate.huerfanas.insert(9_001, obra(3_999));
        assert_eq!(motivo(&n, p, 1), Some(Motivo::DentroDeZona), "no se funda encima de unas ruinas sin dueño");
        n.estado.combate.huerfanas.insert(9_001, obra(4_000));
        assert_eq!(motivo(&n, p, 1), None, "las ruinas no guardan tierra: a 4 u ya se funda");
    }

    #[test]
    fn la_viabilidad_cuenta_la_tierra_que_la_ciudad_tendria_de_verdad() {
        let Some((mut n, a, b)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        n.estado.asentamientos.remove(&b);
        let geo = n.geografia.clone().expect("mundo");
        let mut vecina = n.estado.asentamientos[&a].clone();
        let separacion = n.estado.reglas.territorio.separacion_plazas;
        vecina.radio = separacion * 3 / 4;
        n.estado.asentamientos.insert(a, vecina.clone());
        let vacio = super::super::tierra::vacia(Some(&geo), &n.estado.reglas.territorio);
        let puesta = std::mem::replace(&mut n.tierra, vacio);
        let sola: Vec<(Punto, usize)> = alrededor(vecina.posicion, separacion, separacion + 20_000).step_by(5).filter_map(|p| n.viabilidad(p, 1).filter(|v| v.motivo.is_none()).map(|v| (p, v.parcelas_en_techo))).collect();
        n.tierra = puesta;
        n.rehacer_tierra();
        let (p, v) = sola.into_iter().find_map(|(p, de_sola)| n.viabilidad(p, 1).filter(|v| v.motivo.is_none() && v.parcelas_en_techo < de_sola).map(|v| (p, v))).expect("un sitio donde la vecina le quita parcelas");
        let r = n.estado.reglas.territorio.clone();
        for (radio, esperadas) in [(r.radio_inicial, v.parcelas_libres), (r.techo(1), v.parcelas_en_techo)] {
            n.estado.asentamientos.insert(999_999, Asentamiento { id: 999_999, posicion: p, radio, ..vecina.clone() });
            n.rehacer_tierra();
            let mias = geo.mapa.parcelas.iter().zip(0u32..).filter(|(pa, i)| !n.estado.parcelas_ocupadas.contains_key(i) && n.en_zona(999_999, pa.centro)).count();
            assert_eq!(mias, esperadas);
            if radio == r.radio_inicial {
                let piedra = geo.mapa.piedra_en(p, 200_000).into_iter().filter(|&x| n.en_zona(999_999, geo.mapa.nodos[x as usize].pos)).count();
                assert_eq!(piedra, v.piedra);
            }
        }
    }
}

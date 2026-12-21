//! Mundo y territorio sobre el núcleo (Doc 1): fundar, zonas de influencia que crecen y chocan, y parcelas de bosque.
//! Las reglas puras viven en el crate `territorio`; aquí está el estado, los eventos y las órdenes.
//!
//! La zona de una plaza es un disco cuyo radio **solo crece con los edificios completados** (`AgrandarZona`: 1 unidad cada
//! uno, hasta el techo de su nivel); no crece con el tiempo (Economia_Construccion §3.1). Subir de nivel solo levanta el
//! techo. Por eso no hay eventos programados: el contacto entre zonas de Facciones distintas se comprueba en el momento en que
//! un radio cambia (fundar, agrandar) y se anuncia una sola vez por pareja. Desde entonces la frontera dura recorta ambas
//! zonas; el recorte es una consulta ([`Nucleo::en_zona`]), no un estado.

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
use territorio::{Disco, DistanciasDeFundacion, Motivo, Terreno, Viabilidad};

/// Muestras de la fertilidad de una zona (`SITIO.muestrasFertilidad`). Va fija en el código porque sus direcciones son una tabla de enteros (el paso
/// tiene que ser determinista en cualquier máquina); una prueba comprueba que es la del documento.
pub(super) const MUESTRAS_FERTILIDAD: usize = 40;

/// Lo que dan de plazo los fundadores que residen en una plaza para decir si se mudan a la nueva (Víctor, 2026-12-11): 60 s.
const PLAZO_DE_MUDANZA: Instante = 60_000;

/// Lo que valida [`Nucleo::preparar_fundacion`] y necesita [`Nucleo::fundar_ya`].
struct FundacionValida {
    caravana: u64,
    punto: Punto,
    faccion: u32,
    fundadores: Vec<u64>,
    /// Las plazas que tenía la Facción: la primera no da experiencia.
    tiene: usize,
}

/// `ZONA_INFLUENCIA.segmentosPoligono`: los lados del polígono de la zona que se enseña (`Asentamiento.zona`).
fn lados_del_poligono() -> usize {
    static LADOS: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *LADOS.get_or_init(|| asentamiento::datos::bloque("ZONA_INFLUENCIA")["segmentosPoligono"].as_u64().expect("ZONA_INFLUENCIA.segmentosPoligono") as usize)
}
/// Coseno y seno de `i/40·2π` en ppm: las direcciones de las muestras, en enteros para que el paso sea determinista en cualquier máquina.
const DIRECCIONES_FERTILIDAD: [(i64, i64); MUESTRAS_FERTILIDAD] = [(1000000, 0), (987688, 156434), (951057, 309017), (891007, 453990), (809017, 587785), (707107, 707107), (587785, 809017), (453990, 891007), (309017, 951057), (156434, 987688), (0, 1000000), (-156434, 987688), (-309017, 951057), (-453990, 891007), (-587785, 809017), (-707107, 707107), (-809017, 587785), (-891007, 453990), (-951057, 309017), (-987688, 156434), (-1000000, 0), (-987688, -156434), (-951057, -309017), (-891007, -453990), (-809017, -587785), (-707107, -707107), (-587785, -809017), (-453990, -891007), (-309017, -951057), (-156434, -987688), (0, -1000000), (156434, -987688), (309017, -951057), (453990, -891007), (587785, -809017), (707107, -707107), (809017, -587785), (891007, -453990), (951057, -309017), (987688, -156434)];

/// Lo que el núcleo necesita del artefacto de mundo, ya preparado: no es estado de la partida.
pub(crate) struct Geografia {
    mundo: Arc<Mundo>,
    /// Parcelas, nodos y campamentos con su rejilla de búsqueda (los comparte la economía de las plazas).
    pub(super) mapa: Arc<Mapa>,
    /// Los alijos del artefacto con su rejilla (6F).
    pub(super) alijos: super::alijos::AlijosDelMundo,
    /// Los tramos de los ríos, para la orilla (`ORILLA_RIO`).
    cauces: super::rios::Cauces,
}

impl Geografia {
    pub(crate) fn de(mundo: Arc<Mundo>, monedas_de_un_trigo: i64) -> Self {
        Self { mapa: Mapa::de(&mundo), alijos: super::alijos::AlijosDelMundo::de(&mundo, monedas_de_un_trigo), cauces: super::rios::Cauces::de(&mundo), mundo }
    }

    /// ¿Entraría en el cauce que se ve algo de `radio` levantado en `p`? (`ORILLA_RIO`, Economia_Construccion §14.3, decisión del autor del
    /// 2026-11-18). `radio` es uno de los de `orilla`.
    pub(super) fn junto_al_rio(&self, p: Punto, radio: Mil, orilla: &asentamiento::datos::OrillaRio) -> bool {
        self.cauces.junto_al_rio(p, radio, orilla.media_anchura, orilla.media_anchura_navegable)
    }

    pub(super) fn mundo(&self) -> &Mundo {
        &self.mundo
    }

    /// Ancho y alto del mapa, en milésimas.
    pub(super) fn tamano(&self) -> (i64, i64) {
        self.mundo.tamano()
    }

    /// `fertilidadZona` (`mejorFertilidadEnZona`, Economia_Construccion §5): la mayor fertilidad del artefacto entre la posición de la plaza y las [`MUESTRAS_FERTILIDAD`] muestras
    /// `i` a ángulo `i/40·2π` y distancia `(i mód 5)/5 · radio` que caen en su zona real (`yo` recortado por `vecinos`), en ppm (el raster es u8: 255 = 1,0). Las muestras fuera
    /// del mapa no cuentan.
    pub(super) fn fertilidad_de_zona(&self, yo: &Disco, vecinos: &[Disco]) -> i64 {
        let en = |p: Punto| self.mundo.fertilidad_en(p.x, p.y);
        let muestras = DIRECCIONES_FERTILIDAD.iter().enumerate().filter_map(|(i, &(c, s))| {
            let r = yo.radio as i128 * (i % 5) as i128 / 5;
            let p = Punto::new(yo.centro.x + (r * c as i128 / 1_000_000) as i64, yo.centro.y + (r * s as i128 / 1_000_000) as i64);
            territorio::en_zona(p, yo, vecinos).then(|| en(p)).flatten()
        });
        let mejor = en(yo.centro).into_iter().chain(muestras).max().unwrap_or(0);
        mejor as i64 * asentamiento::datos::UNO / 255
    }

    /// Las masas de bosque del artefacto, en su orden (el índice es el que guarda un campamento de bandidos).
    pub(super) fn bosques(&self) -> &[contrato::v1::ZonaBosque] {
        self.mundo.bosques()
    }

    /// Los campamentos de bandidos que trae el artefacto (junto a las vetas de estaño y oro): posición y nivel (1 a 3), en su orden.
    pub(super) fn bandidos_del_artefacto(&self) -> Vec<(Punto, u8)> {
        self.mundo.bandidos_iniciales().iter().filter_map(|b| b.posicion.as_ref().map(|p| (Punto::new(p.x, p.y), b.nivel.clamp(1, 3) as u8))).collect()
    }

    /// Los campamentos de mercenarios del artefacto: su puerta y su origen, en su orden (el índice es el del campamento).
    pub(super) fn campamentos_del_artefacto(&self) -> Vec<(Punto, u32)> {
        self.mundo.campamentos().iter().filter_map(|c| c.posicion.as_ref().map(|p| (Punto::new(p.x, p.y), c.origen))).collect()
    }

    /// La fertilidad del artefacto en `p` para `cultivo`, en ppm (el raster es u8: 255 = 1,0); `None` fuera del mapa. Cada cultivo mira su capa del
    /// mundo (trigo, vid, oliva, cebada o sésamo) y es la que manda en las granjas de una aldea agrícola.
    pub(super) fn fertilidad_en(&self, p: Punto, cultivo: Cultivo) -> Option<i64> {
        let capa = match cultivo {
            Cultivo::Trigo => self.mundo.fertilidad_en(p.x, p.y),
            Cultivo::Vid => self.mundo.fertilidad_vid_en(p.x, p.y),
            Cultivo::Oliva => self.mundo.fertilidad_oliva_en(p.x, p.y),
            Cultivo::Cebada => self.mundo.fertilidad_cebada_en(p.x, p.y),
            Cultivo::Sesamo => self.mundo.fertilidad_sesamo_en(p.x, p.y),
            // La ganadera pasta donde se daría el trigo (2026-11-11): su capa y su mínimo; la fertilidad no cambia la cría.
            Cultivo::Ganado => self.mundo.fertilidad_en(p.x, p.y),
        };
        capa.map(|f| f as i64 * asentamiento::datos::UNO / 255)
    }

    /// La región del relieve del artefacto en `p` (la del generador: Altiplano interior, Estepa abierta...); `None` fuera del mapa.
    pub(super) fn region_en(&self, p: Punto) -> Option<u8> {
        self.mundo.region_en(p.x, p.y)
    }

    /// ¿Lo pisa una ruta? Lo que el A\* de las rutas da por transitable: una celda transitable o el punto de un vado (desde el 2026-11-18 el
    /// cauce va cerrado entero y el vado es un punto).
    pub(super) fn transitable(&self, p: Punto) -> bool {
        self.mundo.pisable_en(p.x, p.y)
    }

    /// ¿Se puede pisar `p`? Tierra firme dentro del mapa y transitable (ni agua ni río sin vado ni ladera de más de 35°).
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

/// Lo que se sabe de un sitio antes de fundar (Doc 1.2: el aviso de viabilidad, que no impide fundar).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InformeViabilidad {
    pub color: Viabilidad,
    /// Por qué no se puede fundar ahí, si no se puede.
    pub motivo: Option<Motivo>,
    /// Parcelas de bosque libres cuyo centro caería en la zona con la que nacería.
    pub parcelas_libres: usize,
    /// Nodos de piedra en esa zona.
    pub piedra: usize,
    /// Parcelas de bosque libres en la zona del techo del nivel 1 (30 u desde el 2026-11-23) del punto, recortada por las plazas de otras Facciones que tocan ese
    /// disco aunque no toquen el inicial (decidido el 2026-10-24). Con 0 la plaza **caerá en ruinas**: sin
    /// Leñera no hay madera para el mantenimiento y no llega a crecer lo bastante para alcanzar otro bosque (decidido el 2026-10-18).
    pub parcelas_en_techo: usize,
    /// Madera por minuto (milésimas) que daría ese bosque si se explotase entero: base de la Leñera × Σ densidades de las parcelas libres.
    pub madera_potencial: Mil,
    /// La plaza caerá en ruinas: sin parcela a 10 u o con menos madera potencial que `economia::MADERA_MINIMA_POTENCIAL`.
    pub condenada: bool,
}

/// Lo que cuenta el aviso de viabilidad: parcelas libres en la zona `nuevo`, piedra en esa zona y las parcelas libres en la zona
/// `techo`. Cada zona la recortan las plazas de otras Facciones que tocan **su** disco: el techo, también las que no tocan el disco
/// inicial (decidido el 2026-10-24). Solo mira lo que la rejilla del mapa da dentro de los discos (`en_zona` exige estar en el
/// disco), así que cuenta lo mismo que recorrer el mapa entero.
fn contar_sitio<'m>(mapa: &'m Mapa, nuevo: &Disco, techo: &Disco, plazas: impl IntoIterator<Item = Disco>, libre: impl Fn(u32) -> bool) -> (usize, usize, Vec<&'m territorio::Parcela>) {
    // Las que tocan el disco mayor; `en_zona` descarta para cada disco las que no lo tocan.
    let mayor = if techo.radio >= nuevo.radio { techo } else { nuevo };
    let tocan: Vec<Disco> = plazas.into_iter().filter(|d| territorio::se_tocan(mayor, d)).collect();
    let tocan = &tocan[..];
    let libres: Vec<&territorio::Parcela> = mapa.parcelas_en(nuevo.centro, nuevo.radio.max(techo.radio)).into_iter().filter(|&i| libre(i)).map(|i| &mapa.parcelas[i as usize]).collect();
    let parcelas_libres = libres.iter().filter(|pa| territorio::en_zona(pa.centro, nuevo, tocan)).count();
    let piedra = mapa.piedra_en(nuevo.centro, nuevo.radio).into_iter().filter(|&n| territorio::en_zona(mapa.nodos[n as usize].pos, nuevo, tocan)).count();
    let en_techo = libres.into_iter().filter(|pa| territorio::en_zona(pa.centro, techo, tocan)).collect();
    (parcelas_libres, piedra, en_techo)
}

impl Nucleo {
    // ───────────────────────────── Consultas ─────────────────────────────

    fn disco_de(&self, a: &Asentamiento) -> Disco {
        Disco { centro: a.posicion, radio: a.radio, faccion: a.faccion }
    }

    /// Los discos de todas las plazas en `t`, por id.
    pub(super) fn discos(&self) -> Vec<(u64, Disco)> {
        self.estado.asentamientos.values().map(|a| (a.id, self.disco_de(a))).collect()
    }

    /// Radio de la zona de una plaza ahora, en milésimas.
    pub fn radio_zona(&self, id: u64) -> Option<Mil> {
        self.estado.asentamientos.get(&id).map(|a| a.radio)
    }

    /// `fertilidadZona` de la plaza (ppm): la mejor fertilidad del artefacto en su zona real, recortada por las vecinas en contacto como sus sitios (Economia_Construccion §5).
    /// `None` sin plaza o sin mundo.
    pub fn fertilidad_de_zona(&self, id: u64) -> Option<i64> {
        let geo = self.geografia.as_ref()?;
        let (yo, vecinos) = self.zona_real(id)?;
        Some(geo.fertilidad_de_zona(&yo, &vecinos))
    }

    /// El disco de la plaza y los de las vecinas de otra Facción en contacto, que lo recortan: su zona real para muchas consultas seguidas (`territorio::en_zona`).
    pub(super) fn zona_real(&self, id: u64) -> Option<(Disco, Vec<Disco>)> {
        let a = self.estado.asentamientos.get(&id)?;
        let disco = |o: &Asentamiento| Disco { centro: o.posicion, radio: o.radio, faccion: o.faccion };
        let vecinos = self
            .estado
            .contactos
            .iter()
            .filter_map(|&(x, y)| if x == id { Some(y) } else { (y == id).then_some(x) })
            .filter_map(|o| self.estado.asentamientos.get(&o))
            .map(disco)
            .collect();
        Some((disco(a), vecinos))
    }

    /// ¿Cae `p` en la zona real de la plaza (disco recortado por las fronteras con otras Facciones)?
    pub fn en_zona(&self, id: u64, p: Punto) -> bool {
        let Some(a) = self.estado.asentamientos.get(&id) else { return false };
        let yo = self.disco_de(a);
        let vecinos: Vec<Disco> = self.discos().into_iter().filter(|&(o, _)| o != id).map(|(_, d)| d).collect();
        territorio::en_zona(p, &yo, &vecinos)
    }

    /// De quién es el suelo en cada punto: la Facción de la zona real que lo contiene (las de Facciones distintas no se solapan) o `None` en tierra de nadie (`territorioPorEjercito`,
    /// Niebla_De_Guerra §5.4). Las zonas se leen una vez para todos los puntos.
    pub fn faccion_del_suelo(&self, puntos: &[Punto]) -> Vec<Option<u32>> {
        let discos = self.discos();
        // `en_zona` mira primero el disco (enteros, sin raíz) y solo a los vecinos si el punto cae dentro.
        let suelo = |p: Punto| discos.iter().find(|(id, d)| territorio::en_zona(p, d, discos.iter().filter(|(o, _)| o != id).map(|(_, x)| x))).map(|(_, d)| d.faccion);
        puntos.iter().map(|&p| suelo(p)).collect()
    }

    /// Polígono de la zona real (presentación: `Asentamiento.zona`), con `ZONA_INFLUENCIA.segmentosPoligono` lados.
    pub fn poligono_zona(&self, id: u64) -> Vec<Punto> {
        let Some(a) = self.estado.asentamientos.get(&id) else { return vec![] };
        let vecinos: Vec<Disco> = self.discos().into_iter().filter(|&(o, _)| o != id).map(|(_, d)| d).collect();
        territorio::poligono(&self.disco_de(a), &vecinos, lados_del_poligono())
    }

    pub fn lazos_zona(&self, id: u64) -> Vec<Vec<Punto>> {
        let Some(a) = self.estado.asentamientos.get(&id) else { return vec![] };
        let vecinos: Vec<Disco> = self.discos().into_iter().filter(|&(o, _)| o != id).map(|(_, d)| d).collect();
        territorio::zona(&self.disco_de(a), &vecinos, lados_del_poligono()).into_iter().flatten().collect()
    }

    /// La ciudad de una plaza (solo lectura): sus piezas con el rectángulo de cada edificio, las calles y los caminos. Para pintar, véase
    /// también [`Nucleo::vista_ciudad`].
    pub fn ciudad(&self, id: u64) -> Option<&trazado::Ciudad> {
        self.estado.asentamientos.get(&id).map(|a| a.urbe.ciudad())
    }

    /// Todo lo que un cliente necesita para dibujar la ciudad de una plaza (T §10), en unidades locales.
    pub fn vista_ciudad(&self, id: u64) -> Option<crate::urbanismo::VistaCiudad> {
        let a = self.estado.asentamientos.get(&id)?;
        let u = a.economia.urbano(&self.estado.reglas.economia.datos);
        Some(a.urbe.vista(a.urbe.radio_ul(&u), &a.economia.recintos))
    }

    /// Plazas vigentes de una Facción, por id (del índice de `Espacio`: no recorre todas las plazas).
    pub fn plazas_de(&self, faccion: u32) -> impl Iterator<Item = &Asentamiento> + Clone {
        self.espacio.plazas_por_faccion.get(&faccion).into_iter().flatten().filter_map(|id| self.estado.asentamientos.get(id))
    }

    /// El aviso de viabilidad de fundar en `p` para esa Facción. `None` si el núcleo no tiene mundo cargado.
    pub fn viabilidad(&self, p: Punto, faccion: u32) -> Option<InformeViabilidad> {
        let geo = self.geografia.as_ref()?;
        let motivo = self.validar_fundacion(geo, p).err();
        let nuevo = Disco { centro: p, radio: self.estado.reglas.territorio.radio_inicial, faccion };
        // El mismo cálculo con el disco que alcanzará la zona en el nivel 1.
        let techo = Disco { radio: self.estado.reglas.territorio.techo(1), ..nuevo };
        // La zona con la que nacería y la del techo, cada una recortada contra las plazas de otras Facciones que la tocan.
        let plazas = self.estado.asentamientos.values().map(|a| self.disco_de(a));
        let (parcelas_libres, piedra, libres_en_techo) = contar_sitio(&geo.mapa, &nuevo, &techo, plazas, |i| !self.estado.parcelas_ocupadas.contains_key(&i));
        let parcelas_en_techo = libres_en_techo.len();
        let base_lenera = self.estado.reglas.economia.datos.catalogo.tipo(asentamiento::Tipo::Lenera).produccion.map_or(0, |(_, b)| b);
        let madera_potencial = base_lenera * libres_en_techo.iter().map(|pa| pa.densidad as Mil).sum::<Mil>() / 1000;
        let condenada = motivo.is_none() && (parcelas_en_techo == 0 || madera_potencial < crate::economia::MADERA_MINIMA_POTENCIAL);
        Some(InformeViabilidad { color: territorio::viabilidad(motivo.is_none(), parcelas_libres, piedra), motivo, parcelas_libres, piedra, parcelas_en_techo, madera_potencial, condenada })
    }

    fn validar_fundacion(&self, geo: &Geografia, p: Punto) -> Result<(), Motivo> {
        let r = &self.estado.reglas.territorio;
        let plazas: Vec<Disco> = self.discos().into_iter().map(|(_, d)| d).collect();
        let dist = DistanciasDeFundacion { separacion_plazas: r.separacion_plazas, exclusion_campamento: r.exclusion_campamento, distancia_nodo: r.distancia_nodo };
        // La ladera empinada y el bosque cerrado se cruzan pero no se funda en ellos: la pendiente del raster de altura contra su
        // máximo, y la celda de bosque (0-255) contra el umbral, en milésimas.
        let datos = &self.estado.reglas.economia.datos;
        let (maxima, pendiente) = (datos.densidad_bosque_maxima_fundar, datos.pendiente_maxima_fundar);
        let terreno = match geo.terreno(p) {
            Terreno::Firme if geo.mundo.pendiente_en(p.x, p.y).is_some_and(|q| q > pendiente) => Terreno::Empinado,
            Terreno::Firme if geo.mundo.densidad_bosque_en(p.x, p.y).is_some_and(|d| d as Mil * 1000 >= maxima * 255) => Terreno::BosqueDenso,
            // La ciudad más grande que puede tener la plaza, fuera del cauce que se ve (2026-11-18).
            Terreno::Firme if geo.junto_al_rio(p, datos.orilla.plaza, &datos.orilla) => Terreno::JuntoAlRio,
            t => t,
        };
        territorio::validar(p, terreno, &plazas, geo.mapa.campamentos.iter().copied(), geo.mapa.nodos.iter().map(|n| n.pos), &dist)
    }

    // ───────────────────────────── Fronteras ─────────────────────────────

    /// Tras cambiar el radio de `id` (o nacer), anuncia las parejas con una plaza de otra Facción cuyas zonas ya se tocan y
    /// no se habían tocado antes. Las zonas nunca se encogen, así que un contacto no se deshace.
    pub(super) fn contactos_nuevos(&mut self, id: u64, t: Instante) {
        let a = &self.estado.asentamientos[&id];
        let (yo, faccion, posicion) = (self.disco_de(a), a.faccion, a.posicion);
        let nuevos: Vec<u64> = self
            .estado
            .asentamientos
            .values()
            .filter(|o| o.faccion != faccion && territorio::se_tocan(&yo, &self.disco_de(o)) && !self.estado.contactos.contains(&(id.min(o.id), id.max(o.id))))
            .map(|o| o.id)
            .collect();
        for otra in nuevos {
            let b = &self.estado.asentamientos[&otra];
            let (fa, fb) = (faccion as i64, b.faccion as i64);
            let punto = Punto::new((posicion.x + b.posicion.x) / 2, (posicion.y + b.posicion.y) / 2);
            self.estado.contactos.insert((id.min(otra), id.max(otra)));
            self.tr.tocar_todos(Clase::Asentamiento, [id, otra]);
            self.tr.emitir(&self.estado, EventoNucleo {
                codigo: "zona.frontera".into(),
                en: t,
                ejercitos: vec![],
                asentamientos: vec![id.min(otra), id.max(otra)],
                punto: Some(punto),
                datos: vec![("faccionA", fa), ("faccionB", fb)],
                ..Default::default()
            });
        }
    }

    /// La zona de `id` crece `edificios` unidades de `crecimiento_por_edificio` (uno por edificio completado), sin pasar del techo del
    /// nivel alcanzado. Anuncia los contactos nuevos. Devuelve si el radio cambió. Es el único sitio donde crece una zona.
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
        // Una zona mayor puede contener un yacimiento (`yacimientoEnTerritorio`, 6C).
        self.mirar_aparicion(faccion);
        // Las plazas con las que se toca recortan su zona contra esta: su polígono cambia con el radio.
        let vecinas: Vec<u64> = self.estado.contactos.iter().filter_map(|&(x, y)| if x == id { Some(y) } else { (y == id).then_some(x) }).collect();
        self.tr.tocar_todos(Clase::Asentamiento, vecinas);
        self.contactos_nuevos(id, t);
        true
    }

    // ───────────────────────────── Órdenes ─────────────────────────────

    /// Ejecuta las órdenes de territorio. `Ok(Some(n))` = cambió algo y creó `n` (una plaza o una parcela); `Ok(None)` =
    /// cambió algo sin crear nada. Rechazos y «sin cambios» salen como `Err` sin haber tocado el estado.
    pub(super) fn ejecutar_territorio(&mut self, t: Instante, p: &Peticion) -> Result<Option<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let sin_cambios = || Respuesta::sin_cambios(v);
        let existe = |s: &Self, id: u64| s.estado.asentamientos.contains_key(&id).then_some(()).ok_or_else(|| rechazo(rechazos::ASENTAMIENTO_DESCONOCIDO, ids::asentamiento(id)));
        match &p.comando {
            // Andamiaje sobre la regla real (decisión 9 del plan del sistema 5): fija la experiencia al umbral del nivel. La Facción que no existe nace vacía.
            Comando::FijarNivelFaccion { faccion, nivel } => {
                if *nivel == 0 {
                    return Err(rechazo(rechazos::NIVEL_INVALIDO, "el nivel de Facción empieza en 1".into()));
                }
                if self.nivel_de_faccion(*faccion) == *nivel {
                    return Err(sin_cambios());
                }
                let r = self.estado.reglas.economia.politica.clone();
                self.estado.politica.facciones.crear_vacia(&r, *faccion);
                self.asegurar_tablon(t, Dueno::Faccion(*faccion));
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
            Comando::Fundar { ejercito } => self.fundar(t, p, *ejercito),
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
                // Solo sube el techo: el radio no salta (Doc 1.2). Fija el nivel alcanzado y el operativo de la economía.
                let eco = &mut self.estado.asentamientos.get_mut(asentamiento).expect("existe").economia;
                let (nivel_antes, alcanzado_antes) = (eco.nivel_actual(), eco.nivel);
                eco.nivel = *nivel;
                eco.medidor.nivel_actual = *nivel;
                // Una obra de ascenso hacia un nivel que el atajo ya concede se descarta: al acabar bajaría el nivel (Economia_Construccion §11).
                if eco.ascenso.is_some_and(|s| s.nivel_objetivo <= *nivel) {
                    eco.ascenso = None;
                }
                self.tr.tocar(Clase::Asentamiento, *asentamiento);
                self.tr.emitir(&self.estado, EventoNucleo { codigo: "asentamiento.nivel".into(), en: t, ejercitos: vec![], asentamientos: vec![*asentamiento], punto: None, datos: vec![("nivel", *nivel as i64)], ..Default::default() });
                let faccion = self.estado.asentamientos[asentamiento].faccion;
                self.contar_nivel(t, faccion, Some(nivel_antes), Some(*nivel));
                self.contar_alcanzado(Some(alcanzado_antes), Some(*nivel));
                // El nivel actual decide el cupo de Aedas residentes (6E).
                self.revisar_residentes(*asentamiento, t);
                // Y el contador de estado `nivel` de sus misiones (Misiones §3), como cuando sube por su obra.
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
                let yo = self.disco_de(a);
                // Solo importan las vecinas que recortan esta zona; el resto no cambia la respuesta.
                let tocan: Vec<Disco> = self.discos().into_iter().filter(|&(o, d)| o != *asentamiento && territorio::se_tocan(&yo, &d)).map(|(_, d)| d).collect();
                let elegida = geo.mapa.parcela(a.posicion, yo.radio, &|i| !self.estado.parcelas_ocupadas.contains_key(&i), &|c| territorio::en_zona(c, &yo, &tocan));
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

    /// `fundar` (Doc 1.8): el titular, con la caravana enganchada, funda donde está la columna. Si algún fundador reside en una plaza no funda aún (Víctor, 2026-12-11): la columna queda parada
    /// hasta 60 s esperando que cada uno de ellos diga si se muda a la plaza nueva (`fundacion.en_mudanza`); funda cuando todos han contestado o al vencer el plazo
    /// ([`Nucleo::cerrar_fundacion_pendiente`]). Si no, funda al instante y se mudan todos.
    fn fundar(&mut self, t: Instante, p: &Peticion, ejercito: u64) -> Result<Option<u64>, Respuesta> {
        let v = self.estado.version;
        let Some(e) = self.estado.ejercitos.get(&ejercito) else { return Err(Respuesta::rechazo(rechazos::EJERCITO_DESCONOCIDO, ids::ejercito(ejercito), v)) };
        if !self.manda_columna(p, e, true) {
            return Err(Respuesta::rechazo(rechazos::NO_AUTORIZADO, "la columna no es tuya", v));
        }
        let f = self.preparar_fundacion(t, ejercito)?;
        let preguntas: BTreeMap<u64, Option<bool>> = f.fundadores.iter().filter(|&&h| self.reside_en_plaza(h)).map(|&h| (h, None)).collect();
        if preguntas.is_empty() {
            return Ok(Some(self.fundar_ya(t, ejercito, f, &preguntas)));
        }
        if self.estado.ejercitos[&ejercito].marchando() {
            self.detener(ejercito, t);
        }
        let vence = t + PLAZO_DE_MUDANZA;
        self.estado.fundacion.pendientes.insert(ejercito, FundacionPendiente { vence, preguntas: preguntas.clone() });
        let clave = self.estado.generaciones.clave(entidad_fundacion_pendiente(ejercito));
        self.estado.cola.programar(vence, PRIO_LLEGADA, clave, Carga::Militar(SucesoMilitar::VenceMudanza));
        self.tr.tocar(Clase::Ejercito, ejercito);
        self.tr.tocar_todos(Clase::Heroe, preguntas.keys().copied());
        let punto = Some(self.estado.ejercitos[&ejercito].posicion_en(t));
        self.tr.emitir(&self.estado, EventoNucleo { ejercitos: vec![ejercito], heroes: f.fundadores, punto, ..EventoNucleo::nuevo("fundacion.mudanza_pendiente", t, vec![("ejercito", ejercito as i64), ("vence", vence)]) });
        Ok(None)
    }

    /// Un fundador de la columna contesta a su aviso de mudanza (`responderMudanzaAlFundar`). Contestar lo mismo otra vez no cambia nada. Con la última respuesta se funda en ese instante.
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

    /// El Líder cancela la fundación pendiente de su columna: no se funda y la caravana sigue enganchada.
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

    /// Vence el plazo de la mudanza (`SucesoMilitar::VenceMudanza`): funda con lo contestado hasta ahora.
    pub(super) fn vence_mudanza(&mut self, ejercito: u64, t: Instante) {
        if self.estado.fundacion.pendientes.get(&ejercito).is_some_and(|p| p.vence <= t) {
            self.cerrar_fundacion_pendiente(t, ejercito);
        }
    }

    /// Saca la fundación pendiente de `ejercito` (su plazo queda descartado) y avisa a la columna y a los héroes a quienes se preguntaba.
    fn quitar_fundacion_pendiente(&mut self, ejercito: u64) -> Option<FundacionPendiente> {
        let pendiente = self.estado.fundacion.pendientes.remove(&ejercito)?;
        self.estado.generaciones.subir(entidad_fundacion_pendiente(ejercito));
        if self.estado.ejercitos.contains_key(&ejercito) {
            self.tr.tocar(Clase::Ejercito, ejercito);
        }
        self.tr.tocar_todos(Clase::Heroe, pendiente.preguntas.keys().copied());
        Some(pendiente)
    }

    /// Cierra la fundación pendiente: la valida otra vez, con lo que haya cambiado en estos segundos, y funda; si ya no se puede (otro fundó cerca, cap alcanzado, la columna o la caravana ya
    /// no están, batalla...) no funda y lo dice con `fundacion.no_fundada` y el código del motivo.
    fn cerrar_fundacion_pendiente(&mut self, t: Instante, ejercito: u64) {
        let Some(pendiente) = self.quitar_fundacion_pendiente(ejercito) else { return };
        match self.preparar_fundacion(t, ejercito) {
            Ok(f) => {
                self.fundar_ya(t, ejercito, f, &pendiente.preguntas);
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

    /// Todo lo que pide fundar con la columna salvo mandarla: la caravana, los fundadores (Fundacion_Y_Refundacion §5.2: el Líder primero, luego el titular y los demás de la columna en su
    /// orden, solo los ciudadanos de su Facción y hasta `maxJugadoresFundacionGrupal`), el cap de la Facción y el sitio. No toca nada.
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
        // Con el Líder delante, el recorte nunca lo deja fuera.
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
        if let Err(m) = self.validar_fundacion(geo, punto) {
            return Err(Respuesta::rechazo(m.codigo(), format!("no se puede fundar en ({}, {})", punto.x, punto.y), v));
        }
        Ok(FundacionValida { caravana, punto, faccion, fundadores, tiene })
    }

    /// Levanta la plaza que validó [`Nucleo::preparar_fundacion`] y devuelve su id. `respuestas` son las de los fundadores a quienes se preguntó: quien dijo sí se muda a ella, aunque estuviera
    /// dentro del enfriamiento de residencia, y eso abre un enfriamiento nuevo; quien dijo no o no contestó sigue viviendo donde vivía, con sus cargos. Los que no estaban en una plaza
    /// (campamento o sin residencia) se mudan sin preguntar: en un campamento no hay cargos que perder. La plaza nace sin Gobernador: solo lo nombra el Rey.
    fn fundar_ya(&mut self, t: Instante, ejercito: u64, f: FundacionValida, respuestas: &BTreeMap<u64, Option<bool>>) -> u64 {
        let FundacionValida { caravana, punto, faccion, fundadores, tiene } = f;
        let radio = self.estado.reglas.territorio.radio_inicial;
        let id = self.estado.siguiente_id;
        self.estado.siguiente_id += 1;
        let eco = &self.estado.reglas.economia.datos;
        let economia = asentamiento::asentamiento::Asentamiento::fundar(eco, t, &eco.materiales_iniciales, eco.viviendas_iniciales);
        // Su ciudad nace con los mismos edificios iniciales que la economía (ids 0..=viviendas+1).
        let urbe = crate::urbanismo::Urbe::fundar(&self.estado.reglas.economia, self.semilla, id);
        let nombre = self.nombre_de_ciudad_libre(id);
        self.estado.asentamientos.insert(id, Asentamiento { id, faccion, posicion: punto, fundado_en: t, radio, parcelas: BTreeSet::new(), version: 0, economia, urbe, protegida_hasta: None, conquistada_hasta: None, ocupada_hasta: None, puerta: Default::default(), cargos: Default::default(), nombre: nombre.clone(), capital_de: None, de_la_faccion_desde: t, resto_tributo: 0, permite_reabastecer_aliados: false, almacen_cerrado_a_ciudadanos: false, reclutamiento_cerrado_a_ciudadanos: false, fundadores, forja: Forja::de_partida(&self.estado.reglas.economia.militar.objetos.forja), estilo: tecnologia::estilo::Estilo::BASE });
        self.situar_plaza(id, punto, faccion);
        self.proteger_al_fundar(id, t);
        self.programar_minuto(id, t + base::MS_POR_MINUTO);
        self.programar_bandidos_de_plaza(id, t);
        self.fundacionales_de(id, t);
        self.gastar_fundacion(caravana);
        self.tr.tocar(Clase::Ejercito, ejercito);
        // Pasan a residir en ella (dejan la plaza o el campamento donde vivieran; su campamento se traslada con ellos) los que no tenían plaza y los que dijeron que sí, y la mudanza abre
        // su enfriamiento de residencia (Víctor, 2026-12-11).
        let fundadores = self.estado.asentamientos[&id].fundadores.clone();
        for &h in &fundadores {
            let se_muda = match respuestas.get(&h) {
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
        self.asegurar_tablon(t, Dueno::Asentamiento(id));
        self.asegurar_tablon(t, Dueno::Faccion(faccion));
        self.avance(t, Dueno::Faccion(faccion), "fundaciones", 1);
        // H18 (Misiones §3, 2026-11-22): cada fundador, se mude o no.
        self.avance_de_heroes(t, &fundadores, "fundaciones", 1);
        self.misiones_con_plaza_de_faccion(t, faccion);
        self.mirar_misiones(t, Dueno::Faccion(faccion));
        self.mirar_misiones(t, Dueno::Asentamiento(id));
        // La derrota se borra al fundar (§8) y la fundación da experiencia salvo la primera plaza de la Facción (§3.5). La capital puede cambiar: la Facción cambia.
        self.estado.politica.facciones.anular_derrota(faccion);
        self.tr.tocar(Clase::Faccion, u64::from(faccion));
        self.dar_experiencia_por(t, faccion, politica::nivel::Hecho::Fundacion { primera: tiene == 0 }, super::experiencia::motivo::FUNDACION);
        self.dar_prestigio(t, faccion, self.estado.reglas.economia.politica.prestigio.fundacion, super::prestigio::motivo::FUNDACION);
        self.contactos_nuevos(id, t);
        id
    }

    /// La columna que funda entra en la plaza que acaba de levantar (Fundacion_Y_Refundacion §5.5, decisión del autor del 2026-11-02), como lo haría a su puerta: una
    /// columna de un solo héroe entra con `entrarEnAsentamiento`; un ejército o una columna con compañía se desarma y cada héroe entra como lo haría solo (como `guarnecer`).
    /// Los que se mudaron entran en su residencia (la tropa al campamento, el carro se queda con el héroe); los demás, de visita si la plaza les deja; quien no puede entrar se queda fuera con su columna.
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
    use super::*;

    #[test]
    fn las_muestras_de_fertilidad_son_las_del_documento() {
        assert_eq!(asentamiento::datos::bloque("SITIO")["muestrasFertilidad"].as_u64(), Some(MUESTRAS_FERTILIDAD as u64), "SITIO.muestrasFertilidad es la tabla de direcciones del código");
        assert_eq!(lados_del_poligono(), 48);
    }
    use crate::economia::NodoMapa;
    use asentamiento::Tipo;
    use base::Rng;
    use territorio::Parcela;

    /// La rejilla cuenta lo mismo que recorrer el mapa entero (como hacía `viabilidad` hasta el 2026-10-24), en mundos al azar.
    #[test]
    fn la_rejilla_cuenta_lo_mismo_que_el_recorrido_lineal() {
        let mut rng = Rng::nuevo(2026_10_24);
        for _ in 0..15 {
            let (ancho, alto) = (100_000 + rng.por_debajo(400_000) as i64, 100_000 + rng.por_debajo(400_000) as i64);
            let punto = |rng: &mut Rng| Punto::new(rng.por_debajo(ancho as u64 + 40_000) as i64 - 20_000, rng.por_debajo(alto as u64 + 40_000) as i64 - 20_000);
            let parcelas: Vec<Parcela> = (0..2000).map(|_| Parcela { bosque: rng.por_debajo(3) as u32, centro: punto(&mut rng), densidad: rng.por_debajo(1001) as u32 }).collect();
            let tipos = [Tipo::Cantera, Tipo::Corral, Tipo::Mina];
            let nodos: Vec<NodoMapa> = (0..600).map(|_| NodoMapa { pos: punto(&mut rng), tipo: tipos[rng.por_debajo(3) as usize], inicial: 1000 }).collect();
            let mapa = Mapa::nuevo(nodos, parcelas, vec![], ancho, alto);
            let ocupadas: BTreeSet<u32> = (0..500).map(|_| rng.por_debajo(2000) as u32).collect();
            let plazas: Vec<Disco> = (0..60).map(|_| Disco { centro: punto(&mut rng), radio: 6_000 + rng.por_debajo(24_001) as i64, faccion: 1 + rng.por_debajo(4) as u32 }).collect();
            for _ in 0..300 {
                let nuevo = Disco { centro: punto(&mut rng), radio: 6_000, faccion: 1 + rng.por_debajo(4) as u32 };
                let techo = Disco { radio: 10_000, ..nuevo };
                let libre = |i: u32| !ocupadas.contains(&i);
                let lineal_libres = mapa.parcelas.iter().enumerate().filter(|(i, pa)| libre(*i as u32) && territorio::en_zona(pa.centro, &nuevo, &plazas)).count();
                let lineal_piedra = mapa.nodos.iter().filter(|n| n.tipo == Tipo::Cantera && territorio::en_zona(n.pos, &nuevo, &plazas)).count();
                let lineal_techo: Vec<&Parcela> = mapa.parcelas.iter().enumerate().filter(|(i, pa)| libre(*i as u32) && territorio::en_zona(pa.centro, &techo, &plazas)).map(|(_, pa)| pa).collect();
                let (libres, piedra, en_techo) = contar_sitio(&mapa, &nuevo, &techo, plazas.iter().copied(), libre);
                assert_eq!((libres, piedra), (lineal_libres, lineal_piedra));
                assert_eq!(en_techo, lineal_techo, "mismas parcelas y en el mismo orden");
            }
        }
    }

    /// El techo del nivel 1 lo recortan también las plazas de otras Facciones que lo tocan sin tocar el disco inicial (2026-10-24).
    #[test]
    fn el_techo_lo_recortan_las_plazas_que_solo_tocan_el_techo() {
        // Rival de r 6 a 14 u: no toca el disco inicial (6 + 6 < 14) pero sí el techo (10 + 6 ≥ 14). La frontera del techo queda a
        // 14 · 10 / 16 = 8,75 u, así que la parcela a 9 u en su dirección no es de la zona; la de 9 u al otro lado, sí.
        let parcela = |x: i64| Parcela { bosque: 0, centro: Punto::new(x, 100_000), densidad: 500 };
        let mapa = Mapa::nuevo(vec![], vec![parcela(109_000), parcela(91_000)], vec![], 200_000, 200_000);
        let nuevo = Disco { centro: Punto::new(100_000, 100_000), radio: 6_000, faccion: 1 };
        let techo = Disco { radio: 10_000, ..nuevo };
        let rival = Disco { centro: Punto::new(114_000, 100_000), radio: 6_000, faccion: 2 };
        assert!(!territorio::se_tocan(&nuevo, &rival) && territorio::se_tocan(&techo, &rival));
        let (_, _, en_techo) = contar_sitio(&mapa, &nuevo, &techo, [rival], |_| true);
        assert_eq!(en_techo, vec![&mapa.parcelas[1]]);
        // De la misma Facción no recorta.
        let (_, _, en_techo) = contar_sitio(&mapa, &nuevo, &techo, [Disco { faccion: 1, ..rival }], |_| true);
        assert_eq!(en_techo.len(), 2);
    }

    /// `ReclamarParcela` con la rejilla elige lo mismo (o ninguna, igual) que `elegir_parcela` sobre el mapa entero.
    #[test]
    fn reclamar_parcela_con_la_rejilla_es_lo_mismo_que_el_recorrido_lineal() {
        let mut rng = Rng::nuevo(2026_10_24_2);
        let mut vistos = [0usize; 2];
        for _ in 0..15 {
            let (ancho, alto) = (100_000 + rng.por_debajo(300_000) as i64, 100_000 + rng.por_debajo(300_000) as i64);
            let punto = |rng: &mut Rng| Punto::new(rng.por_debajo(ancho as u64 + 40_000) as i64 - 20_000, rng.por_debajo(alto as u64 + 40_000) as i64 - 20_000);
            let parcelas: Vec<Parcela> = (0..2000).map(|_| Parcela { bosque: rng.por_debajo(3) as u32, centro: punto(&mut rng), densidad: rng.por_debajo(4) as u32 * 250 }).collect();
            let mapa = Mapa::nuevo(vec![], parcelas, vec![], ancho, alto);
            let ocupadas: BTreeSet<u32> = (0..800).map(|_| rng.por_debajo(2000) as u32).collect();
            let plazas: Vec<Disco> = (0..60).map(|_| Disco { centro: punto(&mut rng), radio: 6_000 + rng.por_debajo(24_001) as i64, faccion: 1 + rng.por_debajo(4) as u32 }).collect();
            for _ in 0..300 {
                let yo = Disco { centro: punto(&mut rng), radio: 6_000 + rng.por_debajo(24_001) as i64, faccion: 1 + rng.por_debajo(4) as u32 };
                let tocan: Vec<Disco> = plazas.iter().copied().filter(|d| territorio::se_tocan(&yo, d)).collect();
                let libre = |i: u32| !ocupadas.contains(&i);
                let r2 = (yo.radio as i128).pow(2);
                let lineal = territorio::elegir_parcela(&mapa.parcelas, yo.centro, libre, |c| c.dist2(yo.centro) <= r2 && territorio::en_zona(c, &yo, &tocan));
                let rejilla = mapa.parcela(yo.centro, yo.radio, &libre, &|c| territorio::en_zona(c, &yo, &tocan));
                assert_eq!(rejilla, lineal);
                vistos[lineal.is_none() as usize] += 1;
            }
        }
        assert!(vistos.iter().all(|&k| k > 0), "se prueban los dos desenlaces: {vistos:?}");
    }
}

//! Los ámbitos de las sesiones (contrato 05 §3, 4H T3a): a cuáles tiene derecho cada una, qué entidades hay en cada ámbito (la `Foto`), qué cambió en ellos (la `Delta`) y a quién
//! hay que contárselo sin recorrer todas las sesiones.
//!
//! - **Autorización** ([`derechos`]): el servidor suscribe, el cliente nunca elige (salvo el interés del mapa, `VISTA`). El héroe propio (`HEROE`) y la Facción propia (`FACCION`) los
//!   tiene quien tenga héroe y Facción, salvo un mercenario con contrato (marcado), que no recibe `FACCION` y cuya `VISTA` es la personal (Mercenarios_Por_Contrato §10); la plaza (`ASENTAMIENTO`) y el campamento (`CAMPAMENTO`), mientras el héroe está dentro y, en la plaza, es ciudadano de su Facción (dentro de
//!   una plaza ajena no se ve ningún interior); `VISTA`, quien tiene Facción y ha fijado su rectángulo; `ADMIN`, solo una sesión de administración. Un servidor de batalla no tiene
//!   ninguno. Los derechos se calculan del estado: cuando cambian (el héroe sale de la plaza, cambia de Facción...) la sesión recibe `Revocado` o la `Foto` del ámbito nuevo.
//! - **Versión por ámbito**: cada sesión guarda la última versión que el cliente tiene de cada ámbito abierto. Una `Delta` va de esa versión a la del mundo y solo existe si algo del ámbito
//!   cambió en medio; el registro de cambios por clase de T0 dice qué entidades se tocaron en cada versión.
//! - **Reparto** ([`Mesa::repartir`]): por cada entidad tocada se busca quién tiene abierto un ámbito que la contiene, con un índice de suscriptores por ámbito.
//!
//! Qué lleva cada ámbito (el resto es de T3d-T3e): `HEROE` y `FACCION`, lo que el registro de cambios dice que les pertenece (`proyeccion::audiencia`): del héroe, su ficha con sus
//! loadouts, sus escuadras, las columnas en que participa, las caravanas que le tocan y las batallas en que combate; de la Facción, su ficha, sus relaciones y tecnologías, sus plazas en
//! resumen, su flota, sus pueblos y avanzadas con sus obras, sus trueques, sus órdenes de mercado y sus convocatorias; `ASENTAMIENTO`, la plaza completa vista desde dentro
//! (`proyeccion::interior`) con los pueblos de la plaza, y `CAMPAMENTO`, el campamento de mercenarios completo (T3c); `VISTA`, el mundo que ve su Facción (o él, sin bandera) dentro del rectángulo,
//! filtrado por la niebla (T3d, abajo); `ADMIN`, todo el mundo sin niebla ni redacción (T3e, abajo).
//!
//! La plaza viaja como **cambio parcial con máscara de campos** (decisión 2): la sesión recuerda la plaza tal como el cliente la tiene ([`Sesion::plaza`]) y cada `Delta` lleva solo los campos que
//! cambiaron respecto de ella (el paso de minuto: el almacén y la población; una obra: los edificios...). Una reanudación, que no sabe qué tiene el cliente, la manda entera; el campamento
//! y todo lo demás viajan completos. Una `Delta` sin nada que contar no se manda.
//!
//! **El interior tiene su propia secuencia** (decisión del autor 2026-10-23): lo que cambia el paso de minuto dentro de la plaza no sube la versión del mundo ni entra en su registro de cambios
//! (con o sin sesiones el contador `version` y el hash son los mismos) sino que avanza `Nucleo::version_interior`, que viaja en `Asentamiento.version_interior`. La sesión compara la de la plaza que
//! recuerda con la de hoy ([`Mesa::repartir_interior`]) y manda la `Delta` del interior sin que el mundo haya avanzado.
//!
//! **La `VISTA` no sale del registro de cambios** (T3d): lo que se ve cambia sin que nada del mundo cambie (una columna que anda entra en el alcance de un ojo, a una columna ajena se le acaba el tramo
//! que se le mandó). La sesión recuerda qué entidades tiene el cliente en su vista y con qué sello ([`Mapa`]) y [`Mesa::reconciliar_vistas`] le manda lo que cambió respecto de lo que se ve ahora
//! (`proyeccion::vista::Mirada`, una por perspectiva para todas sus sesiones): tras cada reparto y en cada muestreo de 250 ms de mundo. La `NieblaProyectada` viaja con la `Foto` y con la `Delta`
//! en que cambia; una `Delta` solo de la vista va de la versión que tiene el cliente a la del mundo (puede ser la misma).
//!
//! **`ADMIN` sale del registro de cambios** (T3e), como `HEROE` y `FACCION` pero sin pertenencias: todo es suyo, así que lo que le toca de cada versión es lo que la versión tocó (de todas las clases;
//! el interior es su plaza), más las caravanas que lleva una columna tocada (se mueven con ella) y todos los hechos. No hace falta reconciliar por sellos como en `VISTA`: en `ADMIN` nada entra ni sale
//! sin que cambie el estado (no hay niebla ni rectángulo) y el registro está auditado (ninguna entidad cambia sin quedar en él), mientras que reconciliar recorrería el mundo entero en cada muestreo.
//! Cada entidad viaja con las proyecciones de siempre ([`Espectador::Admin`]: la batalla entera con su asignación sin tokens, la convocatoria con todas sus peticiones) y las plazas con su
//! interior, su máscara y su secuencia interior como en `ASENTAMIENTO` (la sesión las recuerda todas, [`Sesion::plazas`]). Nunca viaja un token de batalla. Al reanudar, la secuencia interior de cada
//! plaza la da el cliente con la clave de su ámbito (`ASENTAMIENTO:as-N`) en `Hola.versiones_interiores_conocidas`.
//!
//! DUDA: lo que una entidad enseña de otra (el `dentro_de` de una columna, los ciudadanos de una Facción) llega cuando la versión toca la entidad, como en `HEROE` y `FACCION`; y la posición de una
//! caravana en marcha la interpola el cliente con su plan (no se manda en cada muestreo).
// ponytail: la sesión de administración recuerda todas las plazas proyectadas (unos KB cada una) para calcular su máscara; con miles de plazas, recordar solo su secuencia y mandarlas enteras.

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
use std::collections::{BTreeMap, BTreeSet, HashMap};
use rayon::prelude::*;
use std::sync::{Arc, OnceLock};
use tokio::sync::mpsc;
use vision::Rect;

/// Una sesión abierta.
pub(super) struct Sesion {
    pub(super) cliente: String,
    pub(super) rol: pb::TipoCliente,
    pub(super) tx: mpsc::Sender<Difusion>,
    /// El héroe de la sesión: el de la cuenta (`HEROE:<héroe>`). DUDA: una cuenta que solo tiene héroes de campo (el andamiaje de administración, `CrearEjercito`) usa el primero.
    pub(super) heroe: Option<u64>,
    /// Los ámbitos abiertos, con la última versión que el cliente tiene de cada uno.
    pub(super) abiertos: BTreeMap<Ambito, u64>,
    /// El interés en el mapa que fijó `CambiarVista`.
    pub(super) vista: Option<(Punto, Punto)>,
    /// El mapa del cliente está cerrado (`CambiarVista.pausa`, 2026-12-07): su `VISTA` sigue lo que rodea al héroe (`donde_esta`) en vez del rectángulo, sin niebla ni `QUITA` de lo demás.
    pub(super) pausa: bool,
    /// Las plazas con su interior tal como el cliente las tiene: la de su `ASENTAMIENTO` abierto o, en `ADMIN`, todas. Contra ellas se calcula la máscara de campos de cada cambio.
    pub(super) plazas: BTreeMap<u64, pb::Asentamiento>,
    /// Lo que el cliente tiene de su `VISTA` abierta.
    pub(super) mapa: Option<Mapa>,
    /// Una sesión de administración de un moderador (`servidor::RolTecnico::Moderador`): ve `ADMIN` y no da órdenes (5E).
    pub(super) moderador: bool,
    /// Los alijos que el cliente tiene en su `HEROE` (6G: los que el héroe tiene a la vista, que cambian al andar su columna sin que nada del mundo cambie). `None`: no se sabe (reanudó por deltas).
    pub(super) alijos: Option<BTreeSet<u32>>,
    /// Los informes de inspección vigentes que el cliente tiene en su `HEROE`, por id. Al caducar uno sale con `QUITA` en la reconciliación siguiente (caducar no cambia el mundo). `None`: no se
    /// sabe (reanudó por deltas): se toma lo vigente de ahora, sin quitar nada.
    pub(super) informes: Option<BTreeSet<String>>,
    /// Los contadores de los logros que el cliente tiene en la forma pública del estado de tecnología de su `HEROE` (2026-11-06, pedido del autor: la barra «x / y» del logro). Suben sin que
    /// suba la versión (lo extraído y lo fabricado, con el paso de minuto), y cuándo se le mandaron: llegan agrupados, como mucho una vez por minuto de mundo ([`cambios_de_contadores`]).
    /// `None`: no se sabe (reanudó por deltas): se manda el estado.
    pub(super) contadores: Option<([u64; tecnologia::Contador::N], base::Instante)>,
    /// El campamento de su `CAMPAMENTO` como lo tiene el cliente, para mandarle solo lo que cambia (máscara de campos, 2026-12-07), también de lo que le cobra (los precios del mercado y, al
    /// residente, los de reclutar), que cambia sin que cambie la versión. `None`: no se sabe (reanudó por deltas): se manda entero.
    pub(super) campamento: Option<interior::CampamentoVisto>,
    /// Lo que el cliente de `ADMIN` tiene de lo que no pasa por el registro de cambios (6G). `None`: no se sabe (reanudó por deltas).
    pub(super) admin_visto: Option<AdminVisto>,
    /// El pueblo en que está dentro el héroe de la sesión, siendo de su Facción, y la secuencia interior de su madre con la que se le mandó por última vez (2026-10-29: el almacén local que el paso de
    /// minuto refresca le llega por su `FACCION`, [`Mesa::pueblos_al_dia`]). `None`: no está dentro de ninguno o no se sabe.
    pub(super) pueblo_dentro: Option<(u64, u64)>,
    /// De cada plaza de su Facción, la secuencia interior con la que su `FACCION` la tiene (2026-11-04: lo de [`propios::plaza_propia`] que cambia el paso de minuto, [`Mesa::propias_al_dia`]).
    /// Una que no está se da por recibida entera (en la foto o por el registro) con la secuencia de hoy.
    pub(super) propias: BTreeMap<u64, u64>,
    /// Las plazas de su Facción tal como el cliente las tiene en su `FACCION`, de las que le llegaron por el registro: contra ellas va la máscara de la siguiente (2026-12-14, coste en AWS: entrar o
    /// salir de una plaza mandaba la plaza propia entera, almacén, zona y edificios, a toda la Facción). Una que no está llega entera.
    pub(super) faccion: BTreeMap<u64, pb::Asentamiento>,
    /// La última ficha que se mandó de ella a la centralita del chat (`Mesa::fichas_de_chat`).
    chat: Option<FichaDeChat>,
}

/// Lo que no pasa por el registro de cambios y `ADMIN` ve igual (6G): el estado de tecnología del mundo con sus contadores (los suma el paso de minuto, que no sube la versión; sin las tecnologías de
/// cada Facción, que viajan con ella), los Aedas itinerantes (su viaje no sube la versión) y, desde la paridad del 2026-10-27, lo que no tiene clase en el registro (la memoria de la niebla de cada
/// Facción, sus Miradas, las zonas fundidas y la red de caminos: `vista::huellas_de_admin`), por su huella. Se compara en cada reparto con lo de ahora.
pub(super) struct AdminVisto {
    tecnologia: tecnologia::EstadoTecnologia,
    aedas: Vec<tecnologia::itinerantes::AedaItinerante>,
    sin_clase: BTreeMap<vista::ClaveAdmin, u64>,
}

impl AdminVisto {
    fn de(n: &Nucleo) -> Self {
        Self::con(n, vista::huellas_de_admin(n))
    }

    /// Con las huellas ya calculadas (en un reparto, una vez para todas las sesiones de administración).
    fn con(n: &Nucleo, sin_clase: BTreeMap<vista::ClaveAdmin, u64>) -> Self {
        let t = &n.estado().tecnologia;
        let tecnologia = tecnologia::EstadoTecnologia {
            era: t.era,
            era_desde: t.era_desde,
            contadores: t.contadores,
            restos: [0; tecnologia::Contador::N],
            logros: t.logros.clone(),
            plazas_al_cumplir: t.plazas_al_cumplir.clone(),
            plazas: t.plazas,
            primeros: t.primeros.clone(),
            cantadas: t.cantadas,
            por_faccion: BTreeMap::new(),
        };
        AdminVisto { tecnologia, aedas: n.estado().aedas.clone(), sin_clase }
    }

    /// ¿Lo ve igual que ahora? (Sin copiar nada: es lo que se pregunta en cada reparto.)
    fn igual_tecnologia(&self, n: &Nucleo) -> bool {
        let (v, t) = (&self.tecnologia, &n.estado().tecnologia);
        v.era == t.era && v.era_desde == t.era_desde && v.contadores == t.contadores && v.logros == t.logros && v.plazas == t.plazas && v.primeros == t.primeros && v.cantadas == t.cantadas
    }
}

/// Lo que el cliente tiene de su `VISTA`: cada entidad con el sello con que se le mandó y la última niebla (la de su perspectiva, compartida: `Mesa::nieblas`).
pub(super) struct Mapa {
    tiene: BTreeMap<Clave, Sello>,
    /// De cada entidad que tiene (las mismas claves que `tiene`), cómo la tiene campo a campo: lo que cambia le llega con solo lo que cambió (tanda 5 de tráfico, 2026-12-07). En qué
    /// pasada de [`reconciliar_una`] se vio por última vez (0: en la `Foto`). Y su id del contrato, para el `QUITA` de cuando salga.
    huellas: BTreeMap<Clave, (contrato::parcial::Huella, u64, String)>,
    niebla: Option<Arc<pb::NieblaProyectada>>,
    /// El directorio de las Facciones como lo tiene (el último entregado, compartido: `Mesa::directorio`).
    directorio: Arc<Vec<pb::FaccionDelDirectorio>>,
    /// Las pasadas de [`reconciliar_una`] que lleva.
    pasada: u64,
    /// Si la última pasada fue en pausa. En pausa, de lo que se le puso al día en la pasada anterior (también en pausa), lo que deja de estar sale con `QUITA` (una orden de mercado tomada
    /// en la plaza donde está); lo demás que tiene se queda como estaba hasta que vuelve al mapa.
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

    /// Quién mira en las proyecciones: la administración o el héroe de la sesión.
    pub(super) fn espectador(&self) -> Espectador {
        if self.es_admin() {
            Espectador::Admin
        } else {
            Espectador::Heroe(self.heroe)
        }
    }

    /// El ámbito por el que le llega el interior de la plaza `p` que recuerda.
    fn ambito_de_plaza(&self, p: u64) -> Ambito {
        if self.es_admin() {
            Ambito::Admin
        } else {
            Ambito::Asentamiento(p)
        }
    }

    /// El rectángulo de su vista.
    fn rect(&self) -> Option<Rect> {
        self.vista.map(|(min, max)| Rect { min, max })
    }
}

/// Un jugador (Unity o un bot) tiene héroe; el administrador y el servidor de batalla, no.
pub(super) fn es_jugador(rol: pb::TipoCliente) -> bool {
    matches!(rol, pb::TipoCliente::ClienteUnity | pb::TipoCliente::ClienteBot)
}

/// El héroe de una cuenta: el de verdad si lo hay y, si no, el primer héroe de campo.
pub(super) fn heroe_de_cuenta(n: &Nucleo, cuenta: &str) -> Option<u64> {
    heroe_de_sesion(n.estado(), cuenta)
}

/// Los ámbitos a los que tiene derecho la sesión ahora.
pub(super) fn derechos(n: &Nucleo, s: &Sesion) -> BTreeSet<Ambito> {
    if s.es_admin() {
        return BTreeSet::from([Ambito::Admin]);
    }
    let Some(h) = s.heroe.and_then(|h| n.heroe(h)) else { return BTreeSet::new() };
    let mut d = BTreeSet::from([Ambito::Heroe(h.heroe.id)]);
    // Un mercenario con contrato es ciudadano de quien le paga, pero no recibe su `FACCION` (su contrato, su orden y lo que necesita de su objetivo le llegan por su `HEROE`) ni mira por su vista
    // (duda 3 del plan de los mercenarios, Mercenarios_Por_Contrato §10).
    let faccion = h.faccion.filter(|_| n.estado().politica.facciones.marca_de(h.heroe.id).is_none());
    d.extend(faccion.map(Ambito::Faccion));
    // La vista es de su Facción o, sin bandera, la suya (su niebla personal); con grupo, además la de las columnas de sus compañeros.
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
        // A bordo de su columna parada a la puerta de un campamento, también lo ve desde fuera (2026-11-10): su mercado, sus tropas y su tablón, como dentro.
        Ubicacion::Columna(c) => d.extend(n.campamento_a_la_puerta(c).map(Ambito::Campamento)),
        _ => {}
    }
    // Las batallas en que combate o de las que salió (el suyo o el héroe de campo de su cuenta; quien sale la sigue viendo, 2026-11-16), también las cerradas mientras el núcleo las conserve:
    // así ve el resultado.
    let e = n.estado();
    let suyo = |c: u64| e.militar.heroes.get(&c).is_some_and(|x| principal(e, x) == Some(h.heroe.id));
    d.extend(n.batallas().filter(|b| b.heroes_que_combaten().chain(b.salidas.iter().map(|s| s.heroe)).any(suyo)).map(|b| Ambito::Batalla(b.id)));
    d
}

/// ¿Puede el cliente que tiene el ámbito en la versión `k` seguir con él por deltas? El registro tiene que alcanzar `k`. Todos los ámbitos que se abren al conectar se reanudan así: el registro dice qué
/// entidad cambió en cada versión y a qué ámbito pertenecía (también cuando el héroe no lo tenía abierto), así que los cambios de `k` a hoy, `QUITA` incluido, son exactos aunque el héroe haya salido y
/// vuelto (siempre que `k` no sea anterior a las pertenencias: `Nucleo::pertenencias_desde`). Desde T3c eso vale también para `ASENTAMIENTO` y `CAMPAMENTO`: quién entra y sale marca el interior en el registro.
/// El interior de la plaza que cambia el paso de minuto no está en el registro del mundo sino en su propia secuencia (`Nucleo::version_interior`): `ki` es la que el cliente conserva (0 si no trae
/// ninguna) y no puede ser mayor que la de hoy (un cliente «del futuro», p. ej. tras recuperar un registro más corto que el proceso vivo, recibe la foto). Que sea menor no cuesta la reanudación por deltas:
/// la plaza se manda entera, sin hacer falta un registro del interior. `VISTA` no se reanuda: se abre con `CambiarVista`.
pub(super) fn reanudable(n: &Nucleo, a: Ambito, k: u64, ki: u64) -> bool {
    n.cambios_desde(k).is_some()
        && match a {
            Ambito::Asentamiento(p) => k >= n.pertenencias_desde() && n.version_interior(p).is_some_and(|actual| ki <= actual),
            Ambito::Heroe(_) | Ambito::Faccion(_) | Ambito::Batalla(_) | Ambito::Campamento(_) => k >= n.pertenencias_desde(),
            Ambito::Admin => true,
            Ambito::Vista(_) => false,
        }
}

/// Las plazas que el cliente tiene con su interior cuando el ámbito está al día: la de `ASENTAMIENTO` o, en `ADMIN`, todas.
pub(super) fn plazas_de(n: &Nucleo, a: Ambito) -> BTreeMap<u64, pb::Asentamiento> {
    let ids: Vec<u64> = match a {
        Ambito::Asentamiento(p) => vec![p],
        Ambito::Admin => n.estado().asentamientos.keys().copied().collect(),
        _ => Vec::new(),
    };
    ids.into_iter().filter_map(|p| Some((p, interior::asentamiento(n, p)?))).collect()
}

/// La `Foto` de un ámbito en la versión `version`.
pub(super) fn foto(n: &Nucleo, s: &Sesion, a: Ambito, version: u64) -> pb::Foto {
    let de = |(clase, id): (Clase, u64)| propios::proyectar(n, s.espectador(), clase, id).existen.into_iter().map(|(_, _, cuerpo)| pb::Entidad { cuerpo: Some(cuerpo) });
    let plazas = || plazas_de(n, a).into_values().map(|p| pb::Entidad { cuerpo: Some(pb::entidad::Cuerpo::Asentamiento(p)) });
    let entidad = |c: pb::entidad::Cuerpo| pb::Entidad { cuerpo: Some(c) };
    let entidades = match a {
        // El héroe lleva además la forma pública del estado de tecnología (es de todos) y los alijos que tiene a la vista (6G).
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
        // Y lo que no es una clase del registro de cambios: los Aedas itinerantes enteros (6G), la memoria de la niebla de cada Facción, sus Miradas, las zonas y la red (paridad, 2026-10-27).
        Ambito::Admin => {
            let aedas = n.estado().aedas.iter().map(|x| entidad(pb::entidad::Cuerpo::AedaItinerante(propios::aeda_itinerante(x))));
            let sin_clase = vista::huellas_de_admin(n).into_keys().filter_map(|k| vista::de_admin(n, &k)).map(entidad);
            plazas().chain(propios::todo_menos_plazas(n).into_iter().flat_map(de)).chain(aedas).chain(sin_clase).collect()
        }
        Ambito::Campamento(c) => de((Clase::Campamento, u64::from(c))).collect(),
    };
    pb::Foto { ambito: Some(a.a_contrato(&|b| n.uuid_de_batalla(b))), version, entidades, niebla: None }
}

/// Los alijos que el héroe `h` tiene a la vista ahora (6G; ninguno si no puede buscarlos).
fn alijos_a_la_vista(n: &Nucleo, h: u64) -> Vec<u32> {
    n.alijos_a_la_vista(h, n.ahora())
}

/// La `Foto` de la `VISTA` desde la perspectiva `p` (con su `NieblaProyectada`) y lo que el cliente tendrá con ella.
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
    // El directorio de todas las Facciones, en ligero (2026-10-29, pedido del autor): con Facción, también las que no nombra lo que ve.
    let directorio = Arc::new(propios::directorio_facciones(n));
    entidades.extend(directorio.iter().map(|f| pb::Entidad { cuerpo: Some(pb::entidad::Cuerpo::FaccionDelDirectorio(f.clone())) }));
    let niebla = m.niebla().cloned();
    (pb::Foto { ambito: Some(Ambito::Vista(p).a_contrato(&|b| n.uuid_de_batalla(b))), version, entidades, niebla: niebla.clone() }, Mapa { tiene, huellas, niebla: niebla.map(Arc::new), directorio, pasada: 0, en_pausa: false })
}

/// Por qué se revoca un ámbito.
fn motivo(n: &Nucleo, a: Ambito) -> &'static str {
    match a {
        Ambito::Asentamiento(p) if !n.estado().asentamientos.contains_key(&p) => "ya_no_existe",
        Ambito::Batalla(b) if n.batalla(b).is_none() => "ya_no_existe",
        _ => "sin_derecho",
    }
}

/// Lo que cambió en un ámbito para una sesión: las entidades tocadas (`true` si pertenecen al ámbito, `false` si dejaron de pertenecerle; en un mismo tramo manda la última versión) y los
/// eventos, cada uno con la versión que lo produjo.
#[derive(Default)]
pub(super) struct Cubo<'r> {
    entidades: BTreeMap<(Clase, u64), bool>,
    eventos: Vec<(u64, &'r EventoNucleo)>,
}

impl Cubo<'_> {
    /// El interior de la plaza `id` avanzó (pasos de minuto, que no suben la versión del mundo): la plaza y sus pueblos activos (su almacén local es parte del paso) entran en lo que hay que contar.
    ///
    /// DUDA: los pueblos van completos en cada delta del interior aunque su almacén no haya cambiado (la sesión no recuerda cómo los tiene el cliente, solo la plaza): unas decenas de bytes por pueblo y
    /// minuto. Si el tráfico de T6 lo pide, la sesión puede recordar también el último pueblo mandado y comparar. Y una delta solo del interior lleva como `hasta` la versión del mundo de ese momento
    /// (que puede ser igual a `desde`): el contrato 05 §7 lo dice, pero ningún cliente real lo ha leído aún.
    pub(super) fn interior_de(&mut self, n: &Nucleo, id: u64) {
        self.entidades.insert((Clase::Asentamiento, id), true);
        self.entidades.extend(n.pueblos_de(id).iter().filter(|p| p.activo()).map(|p| ((Clase::Pueblo, p.id), true)));
    }
}

/// Lo que se manda a una sesión de un ámbito: la `Delta` si hay algo que contar, y cómo quedan las plazas que el cliente tiene con su interior (`None`: ya no la tiene), aunque no haya `Delta`: la plaza
/// que se recuerda avanza su secuencia interior para no volver a compararla hasta el paso siguiente.
pub(super) struct Entrega {
    pub(super) delta: Option<pb::Delta>,
    pub(super) plazas: Vec<(u64, Option<pb::Asentamiento>)>,
    /// El campamento de `CAMPAMENTO` como queda en el cliente, si se proyectó (`Some(None)`: ya no existe).
    pub(super) campamento: Option<Option<interior::CampamentoVisto>>,
}

/// La `Delta` `desde → hasta` de un ámbito con lo que cambió (`hasta` es la versión del mundo: un tramo solo del interior, que no la sube, va de la que tiene el cliente a la misma o a una posterior sin que haya
/// cambiado nada más suyo), y cómo quedan las plazas que el cliente tiene con su interior. Una entidad que ya no es del ámbito, o que ya no existe, sale con
/// `QUITA`. La plaza de `ASENTAMIENTO` y las de `ADMIN` viajan como cambio parcial con máscara contra la que el cliente ya tiene ([`Sesion::plazas`]; si no
/// se sabe, entera). Sin nada que contar no hay `Delta`: un cambio que no mueve nada de lo que ve el cliente (la ficha de la plaza sin cambios) no cuesta un mensaje.
/// Lo proyectado en un reparto para todas sus sesiones. De las plazas: la de una plaza solo depende de si quien mira es de su Facción (`plaza_propia` construye el interior
/// entero), así que se proyecta una vez por `(plaza, pertenece, propia)` y no una por sesión (revisión del 2026-11-29, hallazgo 36). De los campamentos, cada parte una vez
/// ([`interior::CampamentosRepartidos`]; escalado, 2026-12-08: con 200 dentro se proyectaba 200 veces en cada entrada o salida).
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
            let (cambio, despues) = interior::cambio_de_plaza(n, id, s.plazas.get(&id));
            cambios.extend(cambio);
            plazas.push((id, despues));
            continue;
        }
        if clase == Clase::Asentamiento {
            let propia = n.estado().asentamientos.get(&id).is_some_and(|x| propios::de_su_faccion(n, s.espectador(), x.faccion));
            let completos = proyectadas.plazas.entry((id, pertenece, propia)).or_insert_with(|| propios::cambios(n, s.espectador(), clase, id, pertenece));
            // La plaza propia en `FACCION`: solo lo que cambió desde la que tiene el cliente (nada, si nada cambió).
            let ahora = completos.iter().find_map(|c| match c.datos.as_ref().and_then(|d| d.cuerpo.as_ref()) {
                Some(pb::entidad::Cuerpo::Asentamiento(x)) => Some(x),
                _ => None,
            });
            match (a, ahora) {
                (Ambito::Faccion(_), Some(ahora)) if propia => {
                    match s.faccion.get(&id) {
                        Some(antes) => cambios.extend(contrato::plaza::mascara(antes, ahora).map(|(campos, datos)| pb::Cambio {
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

/// La sesión que reanuda y hasta qué versión oyó ya los hechos: la mayor que declara en `Hola.versiones_conocidas`. Un cliente que tuvo un ámbito al día hasta la versión `k` estaba conectado cuando se
/// repartió `k` (o reanudó entonces), así que recibió los hechos que le tocaban hasta `k` por el ámbito que los oía, aunque ese ámbito ya no lo tenga (la plaza que dejó) y otro que también los oye vaya
/// por detrás (su `FACCION`, que no cambió desde entonces). Sin estado nuevo: lo dice el `Hola` (duda 8 de T5, 4H T6).
///
/// Regla (decisión del autor del 2026-10-27): un cliente que el servidor descarta por lento a mitad de un reparto pudo aplicar la `Delta` de un ámbito y no la de otro con un hecho de esa misma versión: al reanudar declara la mayor y ese
/// hecho no le vuelve (el estado sí: lo que le faltó del otro ámbito llega en su `Delta` de reanudación).
#[derive(Clone, Copy)]
pub(super) struct Reanuda {
    pub(super) sesion: SesionId,
    pub(super) oido: u64,
}

/// ¿Cambia algo de lo que decide los derechos de una sesión (el héroe, su Facción, su plaza, su campamento)?
pub(super) fn cambia_derechos(cv: &CambioVersion) -> bool {
    [Clase::Heroe, Clase::Faccion, Clase::Asentamiento, Clase::Campamento, Clase::Batalla].into_iter().any(|c| !cv.tocados.de(c).is_empty())
}

/// Las sesiones abiertas y el índice de quién tiene abierto cada ámbito: ninguna se abre ni se cierra sin pasar por aquí, así que el índice siempre coincide con `abiertos`.
#[derive(Default)]
pub(super) struct Mesa {
    sesiones: HashMap<SesionId, Sesion>,
    por_cliente: HashMap<String, SesionId>,
    suscriptores: BTreeMap<Ambito, BTreeSet<SesionId>>,
    /// La última niebla de cada perspectiva con alguna `VISTA` abierta, la que tienen sus sesiones al día (4H T6).
    nieblas: BTreeMap<Perspectiva, Arc<pb::NieblaProyectada>>,
    /// El último directorio de las Facciones entregado, el que tienen las sesiones con `VISTA` al día (2026-12-08, escalado): es igual para todas, así que compararlo es comparar punteros
    /// y lo que cambia de él se proyecta una vez.
    directorio: Arc<Vec<pb::FaccionDelDirectorio>>,
    /// De qué se hizo: cada Facción con su versión y si es de bots. Mientras no cambie, el directorio es el mismo y no se rehace (con cientos de Facciones, rehacerlo y compararlo en cada
    /// muestreo y tras cada orden se notaba).
    sello_del_directorio: Vec<(u32, u64, bool)>,
    /// Las sesiones descartadas por tener el canal lleno desde la última vez que se preguntó (la medida de carga).
    descartadas: u32,
    /// De cada plaza de una Facción con sesiones, la última que se mandó por `FACCION` (su secuencia interior y sus campos de [`propios::CAMPOS_DE_PLAZA_PROPIA`]): quien la tiene recibe
    /// en el paso siguiente solo lo que cambió (2026-12-07, recorte de tráfico).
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

    /// Las sesiones descartadas por canal lleno desde la última vez (y vuelve a cero).
    pub(super) fn tomar_descartadas(&mut self) -> u32 {
        std::mem::take(&mut self.descartadas)
    }

    /// Cuántas sesiones tienen su canal a medio llenar o más (clientes que no leen al ritmo del servidor).
    pub(super) fn canales_medio_llenos(&self) -> usize {
        self.sesiones.values().filter(|s| s.tx.capacity() * 2 <= s.tx.max_capacity()).count()
    }

    /// Cuántas sesiones hay abiertas.
    pub(super) fn cuantas(&self) -> usize {
        self.sesiones.len()
    }

    /// Cuántas sesiones tienen su `VISTA` abierta.
    pub(super) fn vistas_abiertas(&self) -> usize {
        self.suscriptores.iter().filter(|(a, _)| matches!(a, Ambito::Vista(_))).map(|(_, ss)| ss.len()).sum()
    }

    /// Las sesiones cuyo héroe va a bordo de alguna de `columnas`: una columna que para a la puerta de un campamento o arranca de ella le da o le quita su `CAMPAMENTO` (2026-11-10). Sin tocar
    /// al héroe, así que `cambia_derechos` no lo ve: se sincronizan solo estas.
    pub(super) fn a_bordo_de(&self, n: &Nucleo, columnas: &BTreeSet<u64>) -> Vec<SesionId> {
        let a_bordo = |s: &Sesion| s.heroe.and_then(|h| n.heroe(h)).is_some_and(|h| matches!(h.heroe.presencia.ubicacion, Ubicacion::Columna(c) if columnas.contains(&c)));
        self.sesiones.iter().filter(|(_, s)| a_bordo(s)).map(|(&id, _)| id).collect()
    }

    /// Pone al día el padrón del chat: la ficha de cada sesión de Unity (la de `solo`, si se da) va a la `centralita` solo si cambió desde la última que se mandó, y `None` si su héroe dejó de ser de
    /// jugador. Barato: dos índices que se arman una vez (grupos y combatientes) y una ficha por sesión, sin recorrer el estado.
    pub(super) fn fichas_de_chat(&mut self, n: &Nucleo, centralita: &Centralita, solo: Option<SesionId>) {
        let mut sesiones = self.sesiones.iter_mut().filter(|(id, s)| s.rol == pb::TipoCliente::ClienteUnity && solo.is_none_or(|u| u == **id)).peekable();
        if sesiones.peek().is_none() {
            return;
        }
        let grupos: HashMap<u64, u64> = n.estado().grupos.grupos.values().flat_map(|g| g.miembros.iter().map(|&m| (m, g.id))).collect();
        let combatientes: HashMap<u64, u64> = n.batallas_activas().flat_map(|b| b.heroes_que_combaten().map(|h| (h, b.id))).collect();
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

    /// Las sesiones de servidores de batalla (`CLIENTE_SERVIDOR_BATALLA`): reciben los tickets y no tienen ningún ámbito.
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

    /// Quita la sesión y la baja de todos los ámbitos. Devuelve si existía.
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

    /// Abre el ámbito `a` en la versión `version`; el de una plaza (y `ADMIN`) recuerda cómo las tiene el cliente (la `Foto` que acaba de recibir).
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

    /// Anota la versión que el cliente tiene ahora de un ámbito abierto y cómo quedan las plazas que tiene con su interior y su campamento. En `FACCION`, la plaza que acaba de pasar a la
    /// Facción llegó entera por el registro: se anota con la secuencia interior de ahora ([`Mesa::propias_al_dia`]).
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
        // Las plazas de `FACCION` se recuerdan aparte: no son las de dentro (`ASENTAMIENTO`) sino la plaza propia vista desde fuera.
        let recordadas = if let Ambito::Faccion(_) = a { &mut s.faccion } else { &mut s.plazas };
        for (p, x) in plazas {
            match x {
                Some(x) => drop(recordadas.insert(p, x)),
                None => drop(recordadas.remove(&p)),
            }
        }
    }

    /// Los héroes que cambiaron pueden ser el de una sesión: el héroe de verdad de una cuenta gana al de campo y no se vuelve a buscar.
    pub(super) fn reasignar_heroes<'r>(&mut self, n: &Nucleo, registros: impl Iterator<Item = &'r CambioVersion>) {
        let cuentas: BTreeSet<&str> = registros.flat_map(|cv| cv.tocados.de(Clase::Heroe)).filter_map(|&h| n.heroe(h)).map(|h| h.cuenta.as_str()).collect();
        for cuenta in cuentas {
            let Some(s) = self.por_cliente.get(cuenta).and_then(|id| self.sesiones.get_mut(id)) else { continue };
            if es_jugador(s.rol) && s.heroe.is_none_or(|h| n.heroe(h).is_none_or(|h| h.sintetico)) {
                s.heroe = heroe_de_cuenta(n, cuenta);
            }
        }
    }

    /// DUDA: `distribuir` lo llama para todas las sesiones en cada versión que toca un héroe, una Facción, una plaza o un campamento (barato por sesión, O(sesiones) por versión: T6 lo mide con 500).
    /// Pone los ámbitos abiertos de la sesión al día con sus derechos: `Revocado` de los que perdió y `Foto` de los que ganó (de todos con `refoto`).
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

    /// ¿Debe `(sesión, ámbito)` enterarse de lo que cambió en la versión `v`? Si el cliente ya tiene esa versión del ámbito (o es otra la sesión que reanuda), no.
    fn recibe(&self, solo: Option<Reanuda>, id: SesionId, a: Ambito, v: u64) -> bool {
        solo.is_none_or(|r| r.sesion == id) && self.sesiones.get(&id).and_then(|s| s.abiertos.get(&a)).is_some_and(|&k| v > k)
    }

    fn suscritos(&self, a: Ambito) -> impl Iterator<Item = (SesionId, Ambito)> + '_ {
        self.suscriptores.get(&a).into_iter().flatten().map(move |&s| (s, a))
    }

    /// A quién se cuenta un hecho de la versión `v` (contrato 05 §8, 4H T5) y por qué ámbito: a cada sesión **una sola vez**, por el primero de sus ámbitos abiertos que lo oye y aún no tiene la versión
    /// `v`, en este orden: la plaza a la que se atribuye (`ASENTAMIENTO`, quien está dentro), la batalla del hecho (`BATALLA`, quien combate), los héroes nombrados (`HEROE`), las Facciones que lo oyen
    /// (`FACCION`) y, para un hecho de batalla, la `VISTA` de quien tiene esa batalla en su mapa (la ve bajo la niebla: el hecho no le dice nada que no vea). Un ámbito que se acaba de abrir en este mismo
    /// reparto ya tiene la versión (su `Foto`) pero no el hecho (una `Foto` no lleva hechos): el hecho va por el siguiente que lo oye (4H T6; antes se perdía: el de entrar en la plaza no llegaba a quien
    /// entraba). Un hecho público llega a todo jugador con héroe, por su `HEROE`. Nada más: un hecho sin plaza que nombra a alguien no es de todos (no puede revelar lo que oculta la niebla). La
    /// administración, que lo oye todo, no pasa por aquí.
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
        // Quien está dentro de una plaza del hecho lo oye por su `HEROE`, sea de su Facción o visitante, aliado o neutral (decisión del autor, 2026-10-24).
        if !ev.asentamientos.is_empty() {
            let dentro = |h: u64| e.militar.heroes.get(&h).is_some_and(|x| matches!(x.heroe.presencia.ubicacion, Ubicacion::Asentamiento(p) if ev.asentamientos.contains(&u64::from(p))));
            self.suscriptores.iter().filter(|(a, _)| matches!(a, Ambito::Heroe(h) if dentro(*h))).flat_map(|(&a, ss)| ss.iter().map(move |&s| (s, a))).for_each(&mut oir);
        }
        if ev.publico {
            self.suscriptores.iter().filter(|(a, _)| matches!(a, Ambito::Heroe(_))).flat_map(|(&a, ss)| ss.iter().map(move |&s| (s, a))).for_each(&mut oir);
        }
        oyen
    }

    /// Agrupa por `(sesión, ámbito)` lo que cambió en los registros y le toca al cliente (`solo`: la sesión que reanuda, y nadie más). Una pasada por los registros, no una por sesión.
    pub(super) fn repartir<'r>(&self, n: &Nucleo, registros: impl Iterator<Item = &'r CambioVersion>, solo: Option<Reanuda>) -> BTreeMap<(SesionId, Ambito), Cubo<'r>> {
        let mut cubos: BTreeMap<(SesionId, Ambito), Cubo<'r>> = BTreeMap::new();
        // Sin ningún ámbito abierto no hay a quién contar nada (ni siquiera hace falta buscar los oyentes de los hechos).
        if self.suscriptores.is_empty() {
            return cubos;
        }
        for cv in registros {
            let v = cv.version;
            // Los ámbitos de jugador reciben lo que el registro dice que les pertenece (`ahora`) y la baja de lo que dejó de pertenecerles (`quitan`).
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
            // La plaza y el campamento llegan a quien está dentro (la plaza, cuando cambia la ficha o quién entra y sale; el paso de minuto no está aquí: lo reparte `repartir_interior`).
            let plazas = cv.tocados.de(Clase::Asentamiento).iter().chain(cv.tocados.de(Clase::Interior)).flat_map(|&id| self.suscritos(Ambito::Asentamiento(id)).map(move |sa| (Clase::Asentamiento, id, sa)));
            let campamentos = cv.tocados.de(Clase::Campamento).iter().flat_map(|&c| self.suscritos(Ambito::Campamento(c as u32)).map(move |sa| (Clase::Campamento, c, sa)));
            for (clase, id, (s, a)) in plazas.chain(campamentos) {
                if self.recibe(solo, s, a, v) {
                    cubos.entry((s, a)).or_default().entidades.insert((clase, id), true);
                }
            }
            // La forma pública del estado de tecnología es de todos (6G): cuando la versión la toca (un logro, una Era, un canto; pocas veces en una partida), a cada `HEROE`.
            if !cv.tocados.de(Clase::Tecnologia).is_empty() {
                let heroes = self.suscriptores.iter().filter(|(a, _)| matches!(a, Ambito::Heroe(_))).flat_map(|(&a, ss)| ss.iter().map(move |&s| (s, a)));
                for (s, a) in heroes.filter(|&(s, a)| self.recibe(solo, s, a, v)).collect::<Vec<_>>() {
                    cubos.entry((s, a)).or_default().entidades.insert((Clase::Tecnologia, 0), true);
                }
            }
            // La administración lo ve todo: lo que la versión tocó, de todas las clases (el interior es su plaza; lo que ya no existe sale con `QUITA`), las caravanas que lleva una columna tocada y todos
            // los hechos.
            let admins: Vec<SesionId> = self.suscritos(Ambito::Admin).map(|(s, _)| s).filter(|&s| self.recibe(solo, s, Ambito::Admin, v)).collect();
            if !admins.is_empty() {
                let fundacion = &n.estado().fundacion;
                let adjuntas = cv
                    .tocados
                    .de(Clase::Ejercito)
                    .iter()
                    .filter_map(|id| n.estado().ejercitos.get(id))
                    .flat_map(|x| x.caravanas_adjuntas.iter().copied().chain(fundacion.de_columna(x.id)).map(|c| (Clase::Caravana, c)));
                // El estado de tecnología no: `ADMIN` lo ve entero, con los contadores que no marcan nada, y lo pone al día `admin_al_dia` en cada reparto.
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
            // Los hechos que el cliente que reanuda ya oyó no vuelven (`Reanuda::oido`).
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

    /// Suma a los cubos el interior de las plazas que avanzaron su secuencia (pasos de minuto: no suben la versión del mundo, así que no están en ningún registro de cambios) desde la que cada cliente tiene,
    /// que es la de la plaza que se recuerda ([`Sesion::plazas`]: la de su `ASENTAMIENTO` o, en `ADMIN`, todas). Una consulta por plaza recordada; la proyección, solo si hay algo nuevo.
    pub(super) fn repartir_interior<'r>(&self, n: &Nucleo, cubos: &mut BTreeMap<(SesionId, Ambito), Cubo<'r>>) {
        for (&s, x) in &self.sesiones {
            for (&plaza, p) in &x.plazas {
                if n.version_interior(plaza).is_some_and(|actual| p.version_interior < actual) {
                    cubos.entry((s, x.ambito_de_plaza(plaza))).or_default().interior_de(n, plaza);
                }
            }
        }
    }

    /// Pone al día la `VISTA` de cada sesión que la tiene abierta con lo que se ve ahora: `ACTUALIZA` de lo que entra o cambió (su sello), `QUITA` de lo que ya no se ve o salió del rectángulo y la niebla
    /// si cambió, en una sola `Delta` de la versión que tiene el cliente a la de ahora. Lo que se ve se calcula una vez por perspectiva (`Mirada`) para todas sus sesiones, y la niebla también: todas
    /// comparten la última de su perspectiva (`Mesa::nieblas`), así que compararla es comparar punteros, y a quien tiene la anterior le llega solo lo que cambió (`vista::cambio_de_niebla`, calculado una
    /// vez por perspectiva).
    // shortcut: las columnas se buscan en una rejilla (`vista::DeTodas`), pero cada sesión sigue recorriendo en cada muestreo todos los sitios del mundo (plazas, pueblos, bandidos, caravanas); meterlos en la rejilla si el mundo crece mucho más.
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
        // Escalado (2026-11-05): primero la Mirada de cada perspectiva y después cada sesión, las dos cosas en paralelo. Solo leen el núcleo; cada sesión escribe solo lo suyo, así que el
        // resultado no depende de los hilos. La niebla de cada perspectiva se compara una vez con la última entregada y su cambio se calcula una vez para las sesiones que la tienen.
        let perspectivas: Vec<Perspectiva> = abiertas.iter().map(|&(_, p)| p).collect::<BTreeSet<_>>().into_iter().collect();
        let nieblas = &self.nieblas;
        let de_todas = Arc::new(vista::DeTodas::de(n));
        // El directorio de las Facciones: el último entregado si no cambió; si cambió, lo que cambia se proyecta una vez para las sesiones que tienen el anterior (casi todas).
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
        // Las sesiones, en el orden en que salen en `abiertas` (cada una con sus vistas, en orden).
        let mut orden: Vec<SesionId> = Vec::new();
        let mut suyas: HashMap<SesionId, Vec<Perspectiva>> = HashMap::new();
        for &(id, p) in &abiertas {
            let e = suyas.entry(id).or_default();
            if e.is_empty() {
                orden.push(id);
            }
            e.push(p);
        }
        let posicion: HashMap<SesionId, usize> = orden.iter().enumerate().map(|(k, &id)| (id, k)).collect();
        let mut trabajo: Vec<(usize, SesionId, &mut Sesion)> = self.sesiones.iter_mut().filter_map(|(&id, s)| posicion.get(&id).map(|&k| (k, id, s))).collect();
        trabajo.sort_unstable_by_key(|&(k, _, _)| k);
        let por_sesion: Vec<Vec<(SesionId, Difusion)>> = trabajo
            .par_iter_mut()
            .map(|(_, id, s)| {
                let mut salida = Vec::new();
                for &p in &suyas[id] {
                    salida.extend(reconciliar_una(n, *id, s, p, &miradas[&p], nieblas, directorio, v));
                }
                salida
            })
            .collect();
        envios.extend(por_sesion.into_iter().flatten());
        // La niebla de cada perspectiva que se miró queda como la última entregada; con todas las vistas, las de perspectivas que ya nadie mira se olvidan.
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

    /// Pone al día la `VISTA` de una sesión que acaba de cambiar de rectángulo (2026-12-07): como el muestreo, y si nada entra ni sale, una `Delta` vacía, para que quien espera la
    /// respuesta a su `CambiarVista` (los bots) la tenga.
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

    /// Tras mandar la `Foto` de un ámbito: lo que lleva de lo que no pasa por el registro de cambios es lo que el cliente tiene (los alijos de `HEROE`; en `ADMIN`, el estado de tecnología y los
    /// Aedas itinerantes).
    pub(super) fn recordar_foto(&mut self, n: &Nucleo, id: SesionId, a: Ambito) {
        let Some(s) = self.sesiones.get_mut(&id) else { return };
        match a {
            Ambito::Heroe(h) => {
                s.alijos = Some(alijos_a_la_vista(n, h).into_iter().collect());
                s.informes = Some(informes_vigentes(n, h));
                s.contadores = Some((n.estado().tecnologia.contadores, n.ahora()));
            }
            Ambito::Admin => s.admin_visto = Some(AdminVisto::de(n)),
            // Las plazas de su Facción, con la secuencia interior de la `Foto`: el repaso de `Mesa::propias_al_dia` puede tardar un muestreo y un paso de minuto dado entretanto no se pierde.
            Ambito::Faccion(f) => s.propias = n.plazas_de(f).filter_map(|a| Some((a.id, n.version_interior(a.id)?))).collect(),
            Ambito::Campamento(c) => {
                s.campamento = interior::CampamentoVisto::de(n, c, s.espectador());
            }
            _ => {}
        }
    }

    /// Lo que no pasa por el registro de cambios y le falta al cliente de un ámbito (6G), dejando anotado que ya lo tiene: los alijos de su `HEROE` o, en `ADMIN`, la tecnología con sus contadores
    /// y los Aedas itinerantes. Lo usa la reanudación por deltas, que lo manda en su misma `Delta`.
    pub(super) fn fuera_del_registro(&mut self, n: &Nucleo, id: SesionId, a: Ambito) -> Vec<pb::Cambio> {
        let Some(s) = self.sesiones.get_mut(&id) else { return Vec::new() };
        match a {
            Ambito::Heroe(h) => cambios_de_heroe(n, s, h, true),
            Ambito::Admin => cambios_de_admin(n, s, &vista::huellas_de_admin(n)),
            Ambito::Campamento(c) => cambios_de_campamento(n, s, c, &mut Default::default()),
            _ => Vec::new(),
        }
    }

    /// Pone al día lo que cobra el `CAMPAMENTO` de cada sesión (de `solo`, si se da): si los precios del mercado o, del residente, los de reclutar cambiaron respecto de lo que tiene el
    /// cliente, lo que cambió del campamento en una `Delta` del ámbito (2026-10-27). Lo que cobra se calcula una vez para los que lo ven igual y comparar
    /// no copia el campamento.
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

    /// Pone al día el almacén local del pueblo en que está dentro el héroe de cada sesión, si es de su Facción (2026-10-29, pedido del autor): el paso de minuto lo refresca sin subir la versión del
    /// mundo y, por el registro, solo llega a `ASENTAMIENTO` de la madre; aquí llega en su `FACCION`, una vez por paso (cuando avanza la secuencia interior de la madre).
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

    /// Pone al día en el `FACCION` de cada sesión lo que el paso de minuto cambia de las plazas de su Facción (2026-11-04, pedido del autor: el almacén y lo demás de [`propios::plaza_propia`]): de
    /// cada plaza cuya secuencia interior avanzó desde la que el cliente tiene, un cambio parcial con los campos de [`propios::CAMPOS_DE_PLAZA_PROPIA`] que cambiaron desde la última que se mandó
    /// (`Mesa::propias`; todos a quien no tenía esa). La plaza se proyecta una vez por paso para todas las sesiones de la Facción. Siempre a todas las sesiones: la que se recuerda es la que
    /// tienen todas.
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

    /// Al reanudar `FACCION:f-N`, las plazas de su Facción cuyo interior avanzó desde la secuencia con que el cliente dice tenerlas (`conocidas`: `PROPIA:as-N` en
    /// `Hola.versiones_interiores_conocidas`, 2026-11-04; sin ella, 0): su cambio parcial con lo de [`propios::plaza_propia`]. Deja anotada la secuencia de hoy de todas.
    pub(super) fn propias_al_reanudar(&mut self, n: &Nucleo, id: SesionId, f: u32, conocidas: &BTreeMap<u64, u64>) -> Vec<pb::Cambio> {
        let Some(s) = self.sesiones.get_mut(&id) else { return Vec::new() };
        s.propias = conocidas.clone();
        cambios_de_propias(n, s, f, &BTreeMap::new(), &mut BTreeMap::new())
    }

    /// Pone al día los alijos que tiene a la vista el `HEROE` de cada sesión (6G; de `solo`, si se da), en una `Delta` del ámbito de la versión que tiene el cliente a la de ahora. Va con el muestreo
    /// de la vista (y tras cada reparto, como ella): la columna anda sin que nada del mundo cambie.
    pub(super) fn reconciliar_alijos(&mut self, n: &Nucleo, solo: Option<SesionId>, causante: Option<SesionId>, envios: &mut Vec<(SesionId, Difusion)>) {
        let heroes: Vec<(SesionId, u64)> = self
            .suscriptores
            .iter()
            .filter_map(|(a, ss)| if let Ambito::Heroe(h) = a { Some(ss.iter().filter(|s| solo.is_none_or(|x| x == **s)).map(|&s| (s, *h)).collect::<Vec<_>>()) } else { None })
            .flatten()
            .collect();
        // Cada sesión, en paralelo (2026-11-05, escalado): solo lee el núcleo y escribe lo suyo. Los envíos salen en el orden de `heroes`.
        let mut suyos: HashMap<SesionId, Vec<(usize, u64)>> = HashMap::new();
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
                    let cambios = cambios_de_heroe(n, s, h, causante == Some(*id));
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

    /// Pone al día en cada `ADMIN` (de `solo`, si se da) lo que no pasa por el registro de cambios (6G): el estado de tecnología con sus contadores, si cambió, y los Aedas itinerantes que se movieron
    /// de plaza o de plan.
    pub(super) fn admin_al_dia(&mut self, n: &Nucleo, solo: Option<SesionId>, envios: &mut Vec<(SesionId, Difusion)>) {
        let admins: Vec<SesionId> = self.suscritos(Ambito::Admin).map(|(s, _)| s).filter(|&s| solo.is_none_or(|x| x == s)).collect();
        // Las huellas de lo que no tiene clase, una vez por reparto para todas las sesiones de administración (2026-11-05, escalado).
        let mut huellas = None;
        for id in admins {
            let Some(s) = self.sesiones.get_mut(&id) else { continue };
            let cambios = cambios_de_admin(n, s, huellas.get_or_insert_with(|| vista::huellas_de_admin(n)));
            entregar_fuera_del_registro(n, id, s, Ambito::Admin, cambios, envios);
        }
    }

    /// ¿Tiene alguna sesión su `VISTA` abierta? (Si no, no hay nada que muestrear.)
    pub(super) fn hay_vistas(&self) -> bool {
        self.suscriptores.keys().any(|a| matches!(a, Ambito::Vista(_)))
    }

    /// Deposita los envíos en el orden dado; las sesiones lentas o cerradas se descartan.
    pub(super) fn entregar(&mut self, envios: Vec<(SesionId, Difusion)>) {
        for (id, d) in envios {
            if self.sesiones.get(&id).is_some_and(|s| !depositar(&s.tx, d)) {
                self.descartadas += 1;
                self.quitar(id);
            }
        }
    }
}

/// Un `ACTUALIZA` completo de una entidad.
fn actualiza(tipo: pb::TipoEntidad, id: String, cuerpo: pb::entidad::Cuerpo) -> pb::Cambio {
    pb::Cambio { tipo: pb::TipoCambio::CambioActualiza as i32, entidad: tipo as i32, id, datos: Some(pb::Entidad { cuerpo: Some(cuerpo) }), reemplaza: true, ..Default::default() }
}

/// Lo que el `HEROE` de `h` ve cambiar sin que cambie el mundo: los alijos a la vista, los informes de inspección que caducaron y los contadores de los logros.
fn cambios_de_heroe(n: &Nucleo, s: &mut Sesion, h: u64, al_momento: bool) -> Vec<pb::Cambio> {
    let mut cambios = cambios_de_alijos(n, s, h);
    cambios.extend(cambios_de_informes(n, s, h));
    cambios.extend(cambios_de_contadores(n, s, al_momento));
    cambios
}

/// La forma pública del estado de tecnología entera si sus contadores cambiaron respecto de los que tiene el cliente (todo, si no se sabe), dejándolos anotados (2026-11-06). La Era, los logros y lo
/// cantado llegan por el registro de cambios; los contadores suben sin subir la versión y se miran aquí, en cada muestreo. Llegan **agrupados** (decisión del autor, 2026-12-08, escalado):
/// a cada sesión, como mucho una vez por minuto de mundo, salvo a quien acaba de dar una orden o reanuda (`al_momento`: ve al instante lo que su orden sumó). Con cientos de plazas, cada una con su paso de minuto, cambian en casi todos los muestreos, y el estado entero viajaba cada vez a
/// todas las sesiones (52-72 KB/s con 1.000).
fn cambios_de_contadores(n: &Nucleo, s: &mut Sesion, al_momento: bool) -> Vec<pb::Cambio> {
    let (ahora, t) = (n.estado().tecnologia.contadores, n.ahora());
    if s.contadores.is_some_and(|(tiene, en)| tiene == ahora || (!al_momento && t < en + base::MS_POR_MINUTO)) {
        return Vec::new();
    }
    s.contadores = Some((ahora, t));
    let t = propios::estado_tecnologia(n, s.espectador());
    vec![actualiza(pb::TipoEntidad::EstadoTecnologia, propios::ID_ESTADO_TECNOLOGIA.into(), pb::entidad::Cuerpo::EstadoTecnologia(t))]
}

/// Los ids de los informes de inspección vigentes del héroe de la sesión `h` y de los de campo de su cuenta, que viajan en su `HEROE`.
fn informes_vigentes(n: &Nucleo, h: u64) -> BTreeSet<String> {
    let Some(cuenta) = n.heroe(h).map(|x| x.cuenta.as_str()) else { return BTreeSet::new() };
    // Por el índice de la cuenta (revisión del 2026-11-29: antes recorría todos los héroes del mundo por cada sesión y cada muestreo).
    let de_la_cuenta = n.estado().militar.heroes_de_cuenta(cuenta).iter().copied();
    de_la_cuenta.flat_map(|x| n.informes_de_inspeccion(x).into_iter().map(move |i| propios::id_de_informe(x, i))).collect()
}

/// Los informes de inspección que el cliente tenía y ya no están vigentes (caducaron): `QUITA` (paridad, 2026-10-27; antes los
/// descartaba el cliente por su `expira_en_ms`). Los nuevos llegan por el registro de cambios, con el héroe.
fn cambios_de_informes(n: &Nucleo, s: &mut Sesion, h: u64) -> Vec<pb::Cambio> {
    let ahora = informes_vigentes(n, h);
    let quitar: Vec<String> = s.informes.as_ref().map(|antes| antes.difference(&ahora).cloned().collect()).unwrap_or_default();
    s.informes = Some(ahora);
    quitar.into_iter().map(|id| cambio_quita(pb::TipoEntidad::InformeInspeccion, id)).collect()
}

/// Los alijos que entran a la vista del héroe `h` (`ACTUALIZA`) y los que salen (`QUITA`: se alejó, los abrió o ya no puede buscarlos) respecto de lo que el cliente tiene, que queda al día. Si no se
/// sabe qué tiene (reanudó por deltas) y el héroe puede buscarlos, se le quitan todos los demás alijos del mundo; si no puede buscar, no se le manda nada.
// Decidido por el autor (2026-10-26, duda 4 de 6G): un héroe que deja de poder buscar alijos estando desconectado y reanuda por deltas conserva en su cliente los que tenía hasta su
// siguiente `Foto` de `HEROE` (arreglarlo pediría quitar todos los alijos del mundo a cada héroe que reconecta).
fn cambios_de_alijos(n: &Nucleo, s: &mut Sesion, h: u64) -> Vec<pb::Cambio> {
    // Lo barato primero: quien no puede buscar y no tiene ninguno (casi todos) no cuesta nada más.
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

/// El campamento si lo que cobra cambió respecto de lo que tiene el cliente (todo, si no se sabe), dejándolo anotado: con máscara, solo lo que cambió (2026-12-07).
fn cambios_de_campamento(n: &Nucleo, s: &mut Sesion, c: u32, repartidos: &mut interior::CampamentosRepartidos) -> Vec<pb::Cambio> {
    let quien = s.espectador();
    if s.campamento.as_mut().is_some_and(|visto| repartidos.lo_suyo_al_dia(n, c, visto, quien)) {
        return Vec::new();
    }
    let (cambio, despues) = repartidos.cambio(n, c, s.campamento.as_ref(), quien);
    s.campamento = despues;
    cambio.into_iter().collect()
}

/// Lo que `ADMIN` ve y no pasa por el registro, si cambió respecto de lo que el cliente tiene (todo, si no se sabe): el estado de tecnología entero, los Aedas itinerantes que se movieron y lo que no
/// tiene clase cuya huella cambió (`ACTUALIZA`) o que ya no está (`QUITA`: una Mirada que dejó de enfriar, la zona de una Facción que se quedó sin plazas). Al reanudar no se sabe qué tiene el
/// cliente: se manda todo lo de ahora y nada se quita.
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

/// De las plazas de la Facción `f`, el cambio parcial con lo de [`propios::plaza_propia`] que cambia el paso de minuto (los campos de [`propios::CAMPOS_DE_PLAZA_PROPIA`]) de las que avanzaron su
/// secuencia interior desde la que tiene el cliente (`todas`: de todas, al reanudar), dejando anotada la de hoy: a quien tiene la de `previas`, solo lo que cambió desde ella; a los demás, todos
/// esos campos. `proyectadas` guarda cada plaza proyectada (con su secuencia) para las demás sesiones del mismo paso.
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
    // Las plazas por el índice de la Facción, y los campos solo si hay algo que mandar (revisión del 2026-11-29: esto corre por cada sesión de Facción tras cada orden).
    let mut suyas: Vec<u64> = n.plazas_de(f).map(|a| a.id).collect();
    suyas.sort_unstable();
    let mut campos: Option<Vec<String>> = None;
    s.propias.retain(|p, _| suyas.contains(p));
    let mut cambios = Vec::new();
    for p in suyas {
        let Some(actual) = n.version_interior(p) else { continue };
        // La que no se recuerda (al reanudar, la que el cliente no declara) va con todos sus campos; la de la `Foto` y la que llega por el registro se anotan al mandarlas.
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
        // Quien tiene la última que se mandó recibe solo lo que cambió desde ella (nada, si nada cambió); los demás, todo.
        let (campos, datos) = match previas.get(&p).filter(|(secuencia, _)| tenia == Some(*secuencia)) {
            Some((_, antes)) => match contrato::plaza::mascara(antes, ahora) {
                Some(x) => x,
                None => continue,
            },
            None => (campos.get_or_insert_with(|| ["version"].into_iter().chain(propios::CAMPOS_DE_PLAZA_PROPIA).map(str::to_owned).collect()).clone(), ahora.clone()),
        };
        // La que el cliente tiene en su `FACCION` queda como él la deja al aplicar este parcial.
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


/// Manda lo que no pasa por el registro en una `Delta` del ámbito, de la versión que tiene el cliente a la de ahora (puede ser la misma), y el ámbito queda en la de ahora.
fn entregar_fuera_del_registro(n: &Nucleo, id: SesionId, s: &mut Sesion, a: Ambito, cambios: Vec<pb::Cambio>, envios: &mut Vec<(SesionId, Difusion)>) {
    if cambios.is_empty() {
        return;
    }
    let (Some(&desde), v) = (s.abiertos.get(&a), n.version()) else { return };
    envios.push((id, Difusion::Delta(pb::Delta { ambito: Some(a.a_contrato(&|b| n.uuid_de_batalla(b))), desde, hasta: v, cambios, eventos: Vec::new(), niebla: None, ..Default::default() })));
    s.abiertos.insert(a, v);
}

/// Lo que [`Mesa::reconciliar_vistas`] calcula una vez por perspectiva: la Mirada, su niebla (la última entregada si no cambió) y el cambio de esa niebla para las sesiones que tienen la
/// anterior de la perspectiva (casi todas), que se calcula la primera vez que una lo pide.
struct Vista<'n> {
    m: Mirada<'n>,
    niebla: Option<Arc<pb::NieblaProyectada>>,
    cambio: OnceLock<pb::NieblaProyectada>,
}

/// El directorio de las Facciones en un muestreo: el de ahora, el último entregado y lo que va de uno a otro, que se calcula la primera vez que una sesión lo pide.
struct Directorio {
    ahora: Arc<Vec<pb::FaccionDelDirectorio>>,
    antes: Arc<Vec<pb::FaccionDelDirectorio>>,
    cambio: OnceLock<Vec<pb::Cambio>>,
}

/// Lo que va del directorio `antes` al de `ahora`: `ACTUALIZA` de cada Facción nueva o que cambió y `QUITA` de la que ya no está.
fn cambio_de_directorio(antes: &[pb::FaccionDelDirectorio], ahora: &[pb::FaccionDelDirectorio]) -> Vec<pb::Cambio> {
    let tipo = pb::TipoEntidad::FaccionDelDirectorio;
    let viejas: BTreeMap<&str, &pb::FaccionDelDirectorio> = antes.iter().map(|f| (f.id.as_str(), f)).collect();
    let cambian = ahora.iter().filter(|f| viejas.get(f.id.as_str()) != Some(f)).map(|f| actualiza(tipo, f.id.clone(), pb::entidad::Cuerpo::FaccionDelDirectorio(f.clone())));
    let quedan: BTreeSet<&str> = ahora.iter().map(|f| f.id.as_str()).collect();
    cambian.chain(antes.iter().filter(|f| !quedan.contains(f.id.as_str())).map(|f| cambio_quita(tipo, f.id.clone()))).collect()
}

/// El id del contrato de una entidad de la vista: el de su cuerpo (su clave lleva solo el número).
fn id_del_contrato(clave: Clave, c: &pb::entidad::Cuerpo) -> String {
    let (tipo, id) = contrato::almacen::clave(c);
    debug_assert_eq!(tipo, clave.0, "la clase de la clave es la del cuerpo");
    id
}

/// Pone al día la `VISTA` de la perspectiva `p` de una sesión: lo que entra, cambia o sale de lo que tiene y, si cambió, su niebla, en una `Delta`. `None` si no hay nada que mandar.
fn reconciliar_una(n: &Nucleo, id: SesionId, s: &mut Sesion, p: Perspectiva, vista: &Vista<'_>, nieblas: &BTreeMap<Perspectiva, Arc<pb::NieblaProyectada>>, directorio: &Directorio, v: u64) -> Option<(SesionId, Difusion)> {
    let m = &vista.m;
    // En pausa (el mapa cerrado, 2026-12-07) el rectángulo es lo que rodea al héroe, y la niebla no viaja: el cliente se queda con la que tiene.
    let (pausa, rect) = (s.pausa, if s.pausa { donde_esta(n, s.heroe) } else { s.rect()? });
    // Lo que tiene se pone al día en su sitio (escalado, 2026-12-08: rehacerlo entero en cada muestreo, con nada que mandar, era lo que más costaba con cientos de sesiones).
    let mapa = s.mapa.as_mut()?;
    let pasada = mapa.pasada + 1;
    // Lo que sigue como lo tiene: su pasada se anota después, de una vez (buscar cada huella aquí, con cientos de entidades por sesión y casi ninguna cambiada, costaba más que todo lo demás).
    let (mut cambios, mut siguen) = (Vec::new(), Vec::new());
    for x in m.contenido(s.heroe, rect, &mapa.tiene) {
        if mapa.tiene.get(&x.clave) == Some(&x.sello) {
            siguen.push(x.clave);
            continue;
        }
        let Some(c) = x.cuerpo() else { continue };
        // Lo que ya tiene le llega con solo lo que cambió (tanda 5 de tráfico, 2026-12-07); lo nuevo, entero.
        let eid = id_del_contrato(x.clave, &c);
        let e = pb::Entidad { cuerpo: Some(c) };
        let (huella, envio) = contrato::parcial::envio(mapa.huellas.get(&x.clave).map(|h| &h.0), &e);
        let cambio = |datos, reemplaza, campos| pb::Cambio { tipo: pb::TipoCambio::CambioActualiza as i32, entidad: x.clave.0, id: eid.clone(), datos: Some(datos), reemplaza, campos, ..Default::default() };
        match envio {
            contrato::parcial::Envio::Entera => cambios.push(cambio(e, true, Vec::new())),
            contrato::parcial::Envio::Parcial(campos, datos) => cambios.push(cambio(datos, false, campos)),
            contrato::parcial::Envio::Nada => {}
        }
        mapa.huellas.insert(x.clave, (huella, pasada, eid));
        mapa.tiene.insert(x.clave, x.sello);
    }
    // Sale lo que ya no se ve; en pausa, solo lo que se le puso al día en la pasada anterior, y lo demás se queda como lo tiene.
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
    // El directorio de las Facciones, que no depende de quién mira ni de su rectángulo: quien tiene el último entregado recibe lo que cambió, calculado una vez para todos.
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
    // Aunque sea la misma con otro puntero (tras una `Foto`): en adelante, la de la perspectiva.
    mapa.niebla = niebla;
    if cambios.is_empty() && !nueva_niebla {
        return None;
    }
    let a = Ambito::Vista(p);
    let desde = s.abiertos[&a];
    s.abiertos.insert(a, v);
    Some((id, Difusion::Delta(pb::Delta { ambito: Some(a.a_contrato(&|b| n.uuid_de_batalla(b))), desde, hasta: v, cambios, eventos: Vec::new(), niebla: envio, ..Default::default() })))
}

/// Lo que rodea al héroe, como rectángulo de la `VISTA` en pausa: su plaza, su campamento, su pueblo o su avanzada, su columna o la caravana que escolta, con 100 u alrededor, lo que cubre la
/// zona más grande de una plaza (90 u), el anillo de bandidos de un campamento (25 u) y lo que ve una columna (30 u): las pantallas de dentro (los objetivos del Séquito, «Ir a por los
/// bandidos», los avisos de la plaza) siguen al día con el mapa cerrado. Sin héroe, o fuera del mundo, un rectángulo donde no hay nada.
fn donde_esta(n: &Nucleo, heroe: Option<u64>) -> Rect {
    const MARGEN: i64 = 100_000;
    let p = heroe.and_then(|h| posicion_de(n, h)).unwrap_or(Punto::new(-MARGEN * 10, -MARGEN * 10));
    Rect { min: Punto::new(p.x - MARGEN, p.y - MARGEN), max: Punto::new(p.x + MARGEN, p.y + MARGEN) }
}

/// Dónde está el héroe en el mapa: su plaza, su campamento, su pueblo o su avanzada, su columna o la caravana que escolta; `None` si no existe o está fuera del mundo.
fn posicion_de(n: &Nucleo, heroe: u64) -> Option<Punto> {
    let e = n.estado();
    n.heroe(heroe).and_then(|h| match h.heroe.presencia.ubicacion {
        Ubicacion::Asentamiento(a) => e.asentamientos.get(&u64::from(a)).map(|x| x.posicion),
        Ubicacion::Mercenarios(c) => n.puerta_de_campamento(c),
        Ubicacion::Columna(c) => e.ejercitos.get(&u64::from(c)).map(|x| x.posicion_en(n.ahora())),
        Ubicacion::Pueblo(p) => n.posicion_de_pueblo(p),
        Ubicacion::Avanzada(x) => n.posicion_de_avanzada(u64::from(x)),
        Ubicacion::Caravana(c) => n.posicion_de_caravana(c, n.ahora()),
        Ubicacion::Desconectado(_) => None,
    })
}

/// La ficha del héroe `h` para el chat. `grupos` dice el grupo de cada miembro y `combatientes` la batalla de cada héroe que combate (se arman una vez por reparto: ver `Mesa::fichas_de_chat`).
/// `None` si no es un jugador de verdad (un bot, un mercenario, uno de campo del andamiaje).
fn ficha_de_chat(n: &Nucleo, h: u64, grupos: &HashMap<u64, u64>, combatientes: &HashMap<u64, u64>) -> Option<FichaDeChat> {
    let x = n.heroe(h).filter(|_| n.es_de_jugador(h))?;
    let lugar = match (combatientes.get(&h).and_then(|&b| n.batalla(b)), x.heroe.presencia.ubicacion) {
        (Some(b), _) => Lugar::Batalla { batalla: b.id, lado: b.lado_de(h).map_or(0, |l| l as u8) },
        (None, Ubicacion::Asentamiento(a)) => Lugar::Dentro(Sitio::Plaza(u64::from(a))),
        (None, Ubicacion::Mercenarios(c)) => Lugar::Dentro(Sitio::Campamento(u64::from(c))),
        (None, Ubicacion::Pueblo(p)) => Lugar::Dentro(Sitio::Pueblo(p)),
        (None, Ubicacion::Avanzada(a)) => Lugar::Dentro(Sitio::Avanzada(u64::from(a))),
        // shortcut: sin mundo o fuera de él (desconectado sin punto) cae en la región 255, una más que oye a quien esté igual; darle canal propio si hace falta.
        (None, _) => Lugar::Region(posicion_de(n, h).and_then(|p| n.region_en(p)).unwrap_or(u8::MAX)),
    };
    let relaciones = n.estado().social.get(&h);
    Some(FichaDeChat {
        heroe: h,
        nombre: n.estado().militar.nombres.get(&h).cloned().unwrap_or_else(|| format!("Héroe {h}")),
        nivel: x.heroe.nivel,
        faccion: x.faccion.and_then(|f| n.estado().politica.facciones.get(f)).map(|f| (u64::from(f.id), f.nombre.clone())),
        lugar,
        grupo: grupos.get(&h).copied(),
        amigos: relaciones.map(|r| r.amigos.iter().copied().collect()).unwrap_or_default(),
        bloqueados: relaciones.map(|r| r.bloqueados.iter().copied().collect()).unwrap_or_default(),
    })
}

/// Lo que `reconciliar_vistas` reparte entre hilos tiene que poder compartirse (2026-11-05): si una pieza nueva del núcleo deja de ser `Sync`, esto no compila.
#[allow(dead_code)]
fn _comprobar_sync() {
    fn s<T: Sync + Send>() {}
    s::<Nucleo>();
    s::<Sesion>();
    s::<Mirada<'static>>();
}

//! El estado determinista del mundo: arena de ejércitos, cola de eventos, generaciones, azar, versión y reloj. Es TODO lo
//! que entra en `hash_estado` y en las fotos; lo que no está aquí (sesiones, registro de cambios, métricas) se reconstruye.

use crate::codec::{ErrorFormato, Escritor, Lector};
use crate::codec_batallas;
use crate::codec_ciudad;
use crate::codec_columna;
use crate::codec_combate;
use crate::codec_comercio;
use crate::codec_economia;
use crate::codec_militar;
use crate::codec_politica;
use crate::codec_tecnologia;
use crate::economia::StockNodo;
use crate::memoria::{self, Memoria};
use crate::estado_batallas::EstadoBatallas;
use crate::estado_combate::EstadoCombate;
use crate::estado_comercio::EstadoComercio;
use crate::estado_fundacion::{self, EstadoFundacion};
use crate::estado_militar::{EstadoMilitar, Relacion, Trato};
use politica::puerta::Puerta;
use politica::Cargos;
use politica::relaciones::TipoRelacion;
use crate::proyeccion::ambito::Ambito;
use crate::urbanismo::{Urbanismo, Urbe};
use base::{Instante, Mil, Plan, Punto, Rng};
use cola::{Clave, Cola, Evento, Generaciones};
use militar::columna::Columna;
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, OnceLock};

/// Prioridad de la salida del mundo de quien se desconectó: la de «cierre de batallas vencidas y salidas del mundo» (Reloj_Y_Eventos §2). Sale
/// antes que todo lo demás del mismo instante.
pub const PRIO_SALIDA: u8 = 1;
/// Prioridad de los plazos de una batalla de Unity: el fin de la convocatoria, el vencimiento de su estado y la retirada de la cerrada. Es la misma
/// fila que la salida del mundo (Reloj_Y_Eventos §2): una batalla que vence en un instante ya no bloquea en ese mismo instante.
pub const PRIO_BATALLA: u8 = 1;
/// Prioridad de la regeneración, la aparición y el ataque de los bandidos (Reloj_Y_Eventos §2): ven a las columnas tal como estaban antes de moverse
/// en ese instante (las llegadas y los encuentros son de la 8).
pub const PRIO_BANDIDOS: u8 = 7;
/// Prioridad de los umbrales de víveres y de la deserción por hambre: «consumo de población y de tropa» (Reloj_Y_Eventos §2).
pub const PRIO_UMBRAL: u8 = 3;
/// Prioridad del comercio: «comercio, trueques, órdenes de mercado, caravanas» (Reloj_Y_Eventos §2). Va después de los mantenimientos y las ruinas
/// (5): una plaza arruinada ya no existe para el comercio de ese instante. Dentro de la prioridad el orden es el de [`SucesoComercio::rango`].
pub const PRIO_COMERCIO: u8 = 6;
/// Prioridad de las llegadas: «llegadas y encuentros de columnas». También la de la caducidad de una formación y de una petición de unión (son
/// asuntos de la columna que no tienen fila propia en la tabla de Reloj_Y_Eventos §2).
pub const PRIO_LLEGADA: u8 = 8;
/// Prioridad de la reputación: «diplomacia, tributos, experiencia, reputación».
pub const PRIO_REPUTACION: u8 = 9;
/// Prioridad del fin de una obra, una mejora o un ascenso de una plaza (`Carga::FinDeObras`, Reloj_Y_Eventos §2): la fila 1, compartida con las
/// batallas y las salidas del mundo (no interactúan con ellas). Sale **antes** del paso de minuto de la plaza del mismo instante, para que el
/// edificio terminado (o el nivel nuevo) cuente en ese minuto, como siempre.
pub const PRIO_FIN_DE_OBRAS: u8 = 1;
/// Prioridad del paso de un minuto de una plaza (Reloj_Y_Eventos §2). El paso es atómico y, dentro de él, el crate `asentamiento` ya respeta el
/// orden de la regla: pueblos y arranque de la cola, producción y recetas, auto-construcción, comida, crecimiento y recaudación, y por último
/// mantenimiento y ruinas. La plaza come antes que las tropas (3) y que el comercio (6).
pub const PRIO_ASENTAMIENTO: u8 = 2;
/// Prioridad de la caducidad de una política (`Carga::CaducaPolitica`): **después** del paso de minuto de la plaza (2), para que una política de
/// `d` minutos se aplique en los `d` pasos de su duración, incluido el que cae en su instante de caducidad. Comparte fila con el consumo (3).
///
/// Es la regla (decisión del autor, 2026-10-23, Economia_Construccion §1): el fin de obra va antes del paso y la caducidad de una política, después, como
/// en el TypeScript (`caducar` iba después de producir).
pub const PRIO_CADUCA_POLITICA: u8 = 3;

/// Prioridad del plazo de los títulos (`Reloj_Y_Eventos` §2: los títulos van después de todo lo demás del mismo instante).
pub const PRIO_TITULOS: u8 = 10;

/// La entidad del plazo de los títulos: una sola para todo el mundo (etiqueta 17 de `estado_comercio::ETIQUETA`).
pub fn entidad_titulos() -> u64 {
    17 * crate::estado_comercio::ETIQUETA
}

/// ¿Está la tecnología `id` (su id de cadena) entre las `adoptadas`? Se mira en el paso de minuto de cada plaza (recetas, auto-construcción): compara solo con las adoptadas, que son pocas (las dos de
/// arranque en una Facción que no ha adoptado nada), en lugar de buscar el id en el catálogo entero.
pub(crate) fn adopta(r: &tecnologia::Reglas, adoptadas: tecnologia::Conjunto, id: &str) -> bool {
    adoptadas.iter().any(|t| r.def(t).id == id)
}

/// Prioridad del plazo de la tabla de precios de mercado (`Carga::Precios`, Reloj_Y_Eventos §2: con los títulos, después de todo lo demás del mismo instante).
pub const PRIO_PRECIOS: u8 = 10;

/// La entidad del plazo de la tabla de precios de mercado: una sola para todo el mundo (etiqueta 22 de `estado_comercio::ETIQUETA`).
pub fn entidad_precios() -> u64 {
    22 * crate::estado_comercio::ETIQUETA
}

/// Prioridad de la renovación del tablón de misiones recurrentes (`Carga::Tablon`, Reloj_Y_Eventos §2: con los títulos y los precios, después de todo lo demás del mismo instante).
pub const PRIO_TABLON: u8 = 10;

/// La entidad de la renovación del tablón: una sola para todo el mundo (etiqueta 23 de `estado_comercio::ETIQUETA`).
pub fn entidad_tablon() -> u64 {
    23 * crate::estado_comercio::ETIQUETA
}

/// Prioridad de la cita del fin del plazo de la Era (`Carga::Era`, Reloj_Y_Eventos §2: con los títulos, después de todo lo demás del mismo instante).
pub const PRIO_ERA: u8 = 10;

/// La entidad de la cita de la Era: una sola para todo el mundo (etiqueta 18 de `estado_comercio::ETIQUETA`).
pub fn entidad_era() -> u64 {
    18 * crate::estado_comercio::ETIQUETA
}

/// Prioridad de las citas de cada tecnología descubierta (`Carga::Tecnologia`, Reloj_Y_Eventos §2: la de la Era y los títulos, después de todo lo demás del mismo instante).
pub const PRIO_TECNOLOGIA: u8 = 10;

/// La entidad de las citas de una tecnología descubierta (la de conocimiento y la del campamento): una por tecnología, por su índice del catálogo (etiqueta 19 de
/// `estado_comercio::ETIQUETA`). Nunca sube de generación: cada cita vence una sola vez.
pub fn entidad_tecnologia(t: tecnologia::TecId) -> u64 {
    19 * crate::estado_comercio::ETIQUETA | u64::from(t)
}

/// Prioridad del único evento de un Aeda itinerante (`Carga::Aeda`: su llegada o el fin de su estancia; decisión técnica 2 del plan del sistema 6: con las citas de la tecnología, después de todo lo
/// demás del mismo instante).
pub const PRIO_AEDAS: u8 = 10;

/// La entidad de un Aeda itinerante `aeda-N` (etiqueta 20 de `estado_comercio::ETIQUETA`): sube de generación cuando su evento pendiente deja de valer (le cierran la puerta, su plaza o su destino
/// desaparecen).
pub fn entidad_aeda(n: u32) -> u64 {
    20 * crate::estado_comercio::ETIQUETA | u64::from(n)
}

/// Prioridad de la cita de llegada de un Aeda residente (`Carga::Residentes`, Reloj_Y_Eventos §2: con las demás citas de la tecnología, después de todo lo demás del mismo instante).
pub const PRIO_RESIDENTES: u8 = 10;

/// La entidad de la cita de llegada de un Aeda residente a una plaza que espera con cupo libre (etiqueta 21 de `estado_comercio::ETIQUETA`; la 20 es la de los itinerantes): una por
/// plaza. Sube de generación cada vez que cambia el instante de la cita o la plaza deja de esperar.
pub fn entidad_residentes(plaza: u64) -> u64 {
    21 * crate::estado_comercio::ETIQUETA | plaza
}

/// Prioridad de los plazos de los contratos de mercenarios (`Carga::Contrato`): la fila de la diplomacia (Reloj_Y_Eventos §2), con la reputación.
pub const PRIO_CONTRATO: u8 = 9;

/// La entidad de los plazos del contrato de un mercenario (etiqueta 24 de `estado_comercio::ETIQUETA`): una por héroe para sus tres clases de cita. Nunca sube de generación: cada cita
/// mira al vencer si su instante sigue siendo el del contrato y, si no, no hace nada.
pub fn entidad_contrato(mercenario: u64) -> u64 {
    (24 * crate::estado_comercio::ETIQUETA) | mercenario
}

/// BAN55: BAN54 con el nombre de cada caravana comercial (`Caravana::nombre`, `renombrarCaravana`, 2026-11-02; al final de cada caravana, en `codec_comercio`). BAN54 a BAN40 ya no
/// se admiten.
///
/// BAN54: BAN53 con los mercenarios por contrato (entrada 48): las marcas de ciudadanía de cada Facción (`politica::Faccion::marcas`, en el códec de la política) y
/// `Estado::contratos` al final, tras las misiones recurrentes. BAN53 a BAN40 ya no se admiten.
///
/// BAN53: BAN52 sin los minutos sin cupo de los extractores de la cola automática (`Asentamiento::extractor_minutos_sin_cupo`; desde el 2026-11-01 la
/// cola no propone ningún extractor: la Cantera es de pueblo extractor). BAN52 a BAN40 ya no se admiten.
///
/// BAN52: BAN51 con el encargo de cada caravana (`Caravana::encargo`, rutas de caravanas automáticas, 2026-10-31; `codec_comercio`) y un sexto cargo local por plaza (el
/// Maestro de Caravanas, tras los cinco de antes). BAN51 a BAN40 ya no se admiten.
///
/// BAN51: BAN50 con el cierre del almacén a los ciudadanos de cada plaza (`Asentamiento::almacen_cerrado_a_ciudadanos`, detrás de `permite_reabastecer_aliados`; 2026-10-29). BAN50 a BAN40
/// ya no se admiten.
///
/// BAN50: BAN49 con las misiones recurrentes (mecánica 55, 2026-10-28; `Estado::recurrentes`, al final: el catálogo vigente, el origen de las semanas, la renovación en la cola y cada
/// tablón). BAN49 a BAN40 ya no se admiten.
///
/// BAN49: BAN48 con la participación de cada héroe en cada plaza (mecánica 54, 2026-10-28; `Estado::participacion`, al final). BAN48 a BAN40 ya no se
/// admiten.
///
/// BAN48: BAN47 con lo producido y lo consumido de cada recurso en el último paso de minuto, por separado (mecánica 60, 2026-10-28; `Tendencia::producido` y `consumido`, en
/// `codec_economia`). BAN47 a BAN40 ya no se admiten.
///
/// BAN47: BAN46 con las aldeas agrícolas (mecánica 50, 2026-10-27): cada pueblo guarda su sitio (nodo o punto con su fertilidad), su nivel y su subida en curso
/// (`codec_economia`). BAN46 a BAN40 ya no se admiten.
///
/// BAN46: BAN45 con las misiones de cada dueño (`Estado::misiones`, al final; mecánica 49, 2026-10-27). BAN45 a BAN40 ya no se admiten.
///
/// BAN45: BAN44 con las columnas en marcha forzada (la lista de sus ids, al final del estado; `Columna::forzada`; 2026-10-27). BAN44 a BAN40 ya no se admiten.
///
/// BAN44: BAN43 con la tabla de precios de mercado vigente y su plazo (`Estado::precios`, `Estado::precios_en` y `Estado::precios_rearmar`, al final; `Carga::Precios` en la cola; 2026-10-27). BAN43 a BAN40 ya no se
/// admiten.
///
/// BAN43: BAN42 con el nombre que eligió el jugador para cada héroe (`EstadoMilitar::nombres`, al final del estado militar; 2026-10-27). BAN42, BAN41 y BAN40 ya no se
/// admiten.
///
/// BAN42: BAN41 con la ruta guardada del carro de acarreo de cada pueblo (`EstadoComercio::rutas_acarreo`, al final del comercio; decisión del autor del 2026-10-27).
/// BAN41 y BAN40 ya no se admiten.
///
/// BAN41: BAN40 con cuántos héroes eligieron cada campamento de mercenarios para nacer (`EstadoMilitar::eligieron`, paridad P6, al final del estado militar). BAN40 ya no se
/// admite.
///
/// BAN40: BAN39 (6D, los Aedas itinerantes) con los Aedas residentes y sus épicas (sistema 6, tanda 6E; `codec_tecnologia::escribir_residentes`): cada residente (su N, su plaza,
/// su Facción, cuándo llegó y su épica con el capítulo, los hechos, el último y sus claves), el contador de ids, desde cuándo espera cada plaza con cupo libre, las épicas cumplidas por Facción
/// y la cita de llegada de cada plaza que espera (`Estado::residentes_citas` y `Carga::Residentes`). BAN39 y BAN38 se rechazan: no traen los residentes ni las épicas, que no se pueden deducir.
///
/// BAN39: BAN38 con los Aedas itinerantes (sistema 6, tanda 6D; `Estado::aedas`): dónde está cada uno, en qué plaza se detuvo y hasta cuándo, adónde va y por qué plan, y las plazas que visitó hace
/// poco, más su único evento en la cola (`Carga::Aeda`). BAN38 se rechaza: no trae los Aedas, y los que ya habían nacido, con lo que han recorrido, no se pueden deducir del estado.
///
/// BAN38: BAN37 con las dos citas de cada tecnología descubierta (sistema 6, tanda 6C; `Carga::Tecnologia`): la de conocimiento (`primeros.en + retrasoConocimiento`: la cantan los Aedas) y la
/// del campamento (`primeros.en + horasTrasLaPrimera`: la desbloquean los campamentos de mercenarios); lo ya cantado (`cantadas`) iba ya en BAN37. BAN37 se rechaza: sus tecnologías ya
/// descubiertas no traen esas citas en la cola, y sin ellas nunca se cantarían ni llegarían a los campamentos por plazo.
///
/// BAN37: BAN36 con el estado de tecnología del mundo (sistema 6, tanda 6B; `codec_tecnologia`): la Era vigente y desde cuándo, los 24 contadores de los logros con el resto oculto de los que
/// crecen por un flujo, cuándo se cumplió cada logro, la descubridora de cada tecnología, lo que los Aedas ya cantaron y las tecnologías de cada Facción (aparecidas, adoptadas y reveladas, por
/// índice del catálogo), más la cita del fin del plazo de la Era (`Estado::era_en` y `Carga::Era`). Sustituye a las tecnologías que daba la administración (`EstadoMilitar::tecnologias`, que
/// desaparece). BAN36 se rechaza: no trae los contadores ni los logros, que no se pueden deducir del estado.
///
/// BAN36: BAN35 con los alijos que abrió cada héroe (sistema 6, tanda 6F: `HeroeNucleo::alijos_abiertos`, por índice del artefacto de mundo). BAN35 se rechaza: sus héroes no dicen qué
/// alijos abrieron, y cada uno se abre una sola vez.
///
/// BAN35: BAN34 con los fundadores de cada plaza (sistema 5, tanda 5H, 5B-9: `Asentamiento::fundadores`, quienes la fundaron y siguen residiendo en ella). BAN34 se rechaza: sus plazas no dicen
/// quién las fundó.
///
/// BAN34: BAN33 con los cargos locales y la puerta del sistema 5 (tanda 5E): cada plaza guarda el titular de sus cinco cargos (`cargos`) y su puerta por grupos con los vetos (`puerta`, que
/// sustituye al acceso provisional por relación). BAN33 se rechaza: sus plazas no traen cargos y su acceso no tiene el grupo de los Aedas ni vetos.
///
/// BAN33: BAN32 con los títulos de prestigio (sistema 5, tanda 5F; Diplomacia_Facciones §7): los de la última evaluación (`politica::Politica::titulos`, para narrar el cambio de la
/// siguiente), el instante del plazo de títulos pendiente (`Estado::titulos_en`) y su plazo en la cola (`Carga::Titulos`). BAN32 se rechaza: no trae los títulos de la última evaluación, y
/// sin ellos la primera de después contaría como «nace» lo que ya existía.
///
/// BAN32: BAN31 con las correcciones del autor a 5C y la diplomacia de 5D (sistema 5): cada plaza guarda desde cuándo es de su Facción (`de_la_faccion_desde`, 5C-1: la capital
/// efectiva es la que lleva más tiempo en la Facción), el resto oculto de su tributo (`resto_tributo`, Q3) y si abre su almacén a los aliados (`permite_reabastecer_aliados`); las
/// relaciones dejan el mapa de pares del andamiaje (`EstadoMilitar::relaciones`) y viven solo en `Estado::politica` (con dirección, estado, fechas, tributo y su historia), y las propuestas
/// de relación, con ellas. BAN31 se rechaza: sus plazas no dicen desde cuándo son de su Facción y sus relaciones no tienen dirección (no se sabe quién es la señora ni quién declaró).
///
/// BAN31: BAN30 con la Caravana de Fundación como entidad y el fondo de refundación de los campamentos (sistema 5, tanda 5G-b; `estado_fundacion`): cada caravana con su Facción,
/// titular, origen (plaza, campamento o ninguno), posición, lo que costó, los aportes, si está suelta, enganchada o volviendo sola (con su plan) y su caducidad; y por campamento lo que aportó
/// cada héroe al fondo. La columna deja de llevar la marca `caravana_fundacion` y la cola gana dos plazos (`Carga::Fundacion`: caducar, llegar). BAN30 se rechaza: su Caravana de Fundación era
/// una marca de la columna sin titular, origen ni coste que devolver.
///
/// BAN30: BAN29 con la experiencia, la capital y el nombre de las plazas (sistema 5, tanda 5C): cada plaza guarda su nombre (`nombreDeCiudadLibre` al fundar, `RenombrarAsentamiento`) y
/// la marca de capital que deja `DesignarCapital` (`capital_de`); el nivel de Facción ya no se guarda suelto (`niveles_faccion` desaparece: se deriva de la experiencia de la Facción) y
/// las reglas del territorio pierden el cap de fundación por nivel (lo da `politica::nivel::cap_fundacion`). BAN29 se rechaza: sus plazas no traen nombre ni marca de capital y su
/// nivel de Facción fijado no se puede convertir en experiencia sin inventarla.
///
/// BAN29: BAN28 con la ciudad de cada plaza de la geometría `LAYOUT_VERSION` 6 (calibración 2, Cal-6 y Cal2-1, decisiones del autor del 2026-10-24): ningún anillo
/// tiene más de 4 puertas, contadas por aberturas, ninguna puerta mide más de 2 celdas y la red de fuera de un cruce cortado o estrechado rodea el muro hasta la puerta.
/// El formato no cambia; BAN28 se rechaza porque sus recintos se trazaron con otra regla y sus ciudades son de otra geometría.
///
/// BAN28: BAN27 con la Facción como entidad (sistema 5, tanda 5B; `codec_politica`): cada Facción con su nombre, sigilo, Rey, Embajador, ciudadanos en orden de ingreso,
/// solicitudes, experiencia, capital designada, derrota y ajuste de admisión, cuándo dejó cada héroe su última Facción, y las relaciones y propuestas del crate `politica`
/// (vacías hasta 5D y 5F); y en cada héroe el instante de su último cambio de residencia (`HeroeNucleo::residencia_cambiada_en`, `codec_militar`). BAN27 se rechaza: sus
/// Facciones no existen como entidad (no se puede deducir quién es el Rey ni el orden de ingreso) y sus héroes no traen el cooldown de residencia.
///
/// BAN27: BAN26 con la economía entera (decisión C3b del autor y dudas EE-1 a EE-7, 2026-10-24): todo almacén (plaza, pueblo, avanzada) guarda unidades enteras —múltiplo
/// de 1000— y, por recurso, el **resto oculto** de sus flujos por minuto en `(−1000, 1000)` (`codec_economia`); carros, caravanas, almacén personal y existencias de los
/// campamentos guardan también unidades enteras, y el mercado de mercenarios anota lo que repondrá cada bien (`MercadoMercenario::repone`, `codec_comercio`). BAN26 se
/// rechaza: sus almacenes guardaban milésimas sueltas y no traen el resto.
///
/// BAN26: BAN25 con la red que cada recinto conserva en sus puertas (`Recinto::red_de_puertas` y `tras_pieza`, `codec_economia`) y tres estados que ya no significan lo
/// mismo (calibración del sistema 4, decisiones del autor del 2026-10-24): la ciudad de cada plaza es de la geometría `LAYOUT_VERSION` 5 (una puerta por cruce que no parte
/// la red y la red de las puertas sembrada conectada, Murallas M1), la `repone_en` de la guarnición de serie de una avanzada es la vuelta del siguiente soldado (M2) y un
/// asedio con números es una batalla con convocatoria que se resuelve al acabar (M8). BAN25 se rechaza: su ciudad es de otra geometría, sus recintos no traen la red de
/// las puertas y su avanzada volvería entera de golpe.
///
/// BAN25: BAN24 con la foto del interior de cada plaza de la que un héroe salió al mundo (4H T7, `HeroeNucleo::plazas_recordadas`, Niebla_De_Guerra §4.5: almacén, cola y guarnición tal como
/// los dejó). BAN24 se rechaza: sus héroes no traen lo que recuerdan, que no se puede deducir del estado.
///
/// BAN24: BAN23 con la memoria de la idempotencia **por actor** (las últimas 64 peticiones de cada cuenta, no 500 de toda la partida; decisión del autor del 2026-10-24), las fichas
/// de la niebla con el **estado** del sitio tal como se vio (activo, en obra, en ruinas; también las de unas ruinas sin dueño: Niebla_De_Guerra §4.1, 2026-10-24) y
/// dos estados que ya no significan lo mismo (2026-10-23, decisiones del autor sobre las dudas del código): la ciudad de cada plaza es de la geometría `LAYOUT_VERSION` 4
/// (anclas y satélites sin disco urbano, el ancla que nace al proponer y queda en la economía) y la `repone_en` de la guarnición de un pueblo es la vuelta del siguiente
/// minero (uno cada 12 minutos), no la de la guarnición entera. BAN23 se rechaza: su ciudad es de otra geometría, su guarnición volvería entera de golpe, sus
/// peticiones recordadas no van por actor y sus fichas no traen el estado.
///
/// BAN23: BAN22 con la memoria de la niebla (4H T3d, `memoria`): lo explorado por cada Facción y por cada héroe sin bandera (máscaras de bits sobre la rejilla de celdas de 5 unidades), la última ficha de cada
/// sitio ajeno que vio cada Facción (plazas, pueblos y avanzadas, con el instante en que se vio), desde cuándo tiene grabado cada columna lo que ve (su vigía) y desde cuándo vale lo que se ve de cada sitio.
/// BAN22 se rechaza: no trae lo explorado, que no se puede deducir del estado.
///
/// BAN22: BAN21 con la tendencia «+N/min» de cada plaza (4H T3c, `asentamiento::Asentamiento::tendencia`, en `codec_economia`): lo que cambió cada recurso del almacén y cada clase de la población en el
/// último paso de minuto (`asentamiento::asentamiento::Tendencia`), que el contador del cliente rotula junto al valor en escalones. BAN21 se rechaza: sus plazas no traen la tendencia (y no se puede deducir del estado).
///
/// BAN21: BAN20 con lo que 4H (T4) congela en el ticket de una batalla de Unity (`codec_batallas`): la plaza de un asedio (`Ticket::plaza`: edificios internos y recintos con las celdas en pie, `layoutVersion` y
/// `unidadesPorCelda`) y el nivel, la experiencia y la moral de cada escuadra al abrir (`EscuadraEnBatalla`); y, en el informe de inspección de una plaza ajena, sus recintos con el anillo entero
/// y cuántas celdas están levantadas (`codec_militar`). BAN20 se rechaza: su ticket no congelaba nada de esto.
///
/// BAN20: BAN19 con los recintos de muralla (fase de Murallas, segunda tanda, 2026-10-22): cada plaza los guarda en su economía (`codec_economia`: id, nivel y celdas del anillo en pie con su
/// clase, avance, mejora aparte, cita de la siguiente celda, cuándo se comprometió y cuándo se cerró por primera vez) y la ciudad de la plaza (`codec_ciudad`) **deja de guardarlos**: los
/// recibe derivados al leerla. El bloque `MURALLA` entra en la huella de las reglas. BAN19 se rechaza: su ciudad guardaba solo muros, puertas y un «completo» por recinto, sin nivel, avance ni mejora.
///
/// BAN19: BAN18 con el contexto de una batalla de caravana en lista: lleva **todas** las caravanas en juego, cada una con sus carros (`Contexto::Caravana { caravanas, .. }`,
/// `codec_batallas`; quinta ronda de Entrar con todo, 2026-10-22), porque el acoso de los bandidos a una columna pone en juego todas sus caravanas adjuntas. El resto del formato es el
/// mismo. BAN18 se rechaza: su contexto nombraba una sola caravana.
///
/// BAN18: BAN17 con dos ubicaciones nuevas del héroe, dentro de un pueblo extractor y dentro de una avanzada (`Ubicacion::Pueblo` y `Ubicacion::Avanzada`, etiquetas 4 y 5 en
/// `codec_militar`; Entrar con todo, 2026-10-22). El resto del formato es el mismo. BAN17 se rechaza: sus héroes solo podían estar dentro de una plaza o un campamento.
///
/// BAN17: BAN16 más el acceso de cada plaza (`Asentamiento::acceso`: aliados, neutrales y enemigos; Entrar con todo, 2026-10-22). El resto del formato es el mismo: el carro que
/// un héroe lleva sin columna (`HeroeNucleo::carro`, antes `carro_fuera`) ya estaba en la foto. BAN16 se rechaza: sus plazas no traen acceso.
///
/// BAN16: BAN15 con el fin de la obra de una avanzada en una cita propia (`SucesoCombate::FinObraAvanzada`, de la entidad `entidad_obra_de_avanzada`) en lugar de la
/// cita de fin de obras de su plaza (`Carga::FinDeObras`): así cancelarla, o perderla con la avanzada, la descarta sin tocar nada más. Las cifras del bloque `AVANZADAS`
/// cambian (la huella de reglas). BAN15 se rechaza: sus obras de avanzada esperaban en la cita de la plaza y su huella de reglas no es la de hoy.
///
/// BAN15: BAN14 más las avanzadas (fase 4F, 2026-10-22): cada plaza guarda las suyas en su economía (`codec_economia`: etapa, estado, obra de mapa y almacén), el
/// estado del combate guarda su guarnición de serie con las tropas que eligió el Gobernador y las ruinas de ciudadela sin dueño (`codec_combate`), las escuadras
/// pueden estar en la guarnición de una avanzada (`Contenedor::Avanzada`, `codec_militar`) y la cola gana dos plazos de combate (`SucesoCombate::FinInvulnerabilidad` y
/// `ReponeAvanzada`). BAN14 se rechaza: no traía nada de esto y su huella de reglas no incluye las cifras de las avanzadas.
///
/// BAN14: BAN13 más la economía por minuto con fines exactos (2026-10-22): la población es entera con un resto oculto por clase y una marca de
/// recuperación del hambre (`codec_economia`), y dos cargas nuevas de la cola, `Carga::FinDeObras` y `Carga::CaducaPolitica`. BAN13 se rechaza: su
/// población era continua (milésimas de habitante, sin resto ni marca) y no traía las citas de fin de obra, de mejora, de ascenso y de política.
///
/// Del BAN13 (fase 4E) vienen: las batallas de Unity (`codec_batallas`: ticket congelado, incorporaciones, salidas, bloqueo, asignación con sus tokens y
/// resultado), la regla `batallas_en_unity` en la cabecera, el plan en pausa de las columnas apartadas (`codec_columna`), el estado `Apartada` de la ración y
/// una carga nueva de la cola (`Carga::Batalla`). BAN12 se rechaza: no traía nada de esto y sus columnas apartadas no guardaban su plan.
///
/// Del BAN12 (fase 4D) vienen el estado del combate (`codec_combate`: campamentos de bandidos y sus plazos, guarnición de serie de los pueblos y lo que cada
/// héroe ha destruido), el fin de la protección y de la ocupación de cada plaza y `Carga::Combate`.
/// BAN56: BAN55 más, en el encargo de cada caravana, el inicio del paso en curso y si la ruta está detenida (2026-11-04, `codec_comercio`). BAN55 ya no se admite.
///
/// BAN57: BAN56 sin la cuota de parcelas por masa en la cabecera de reglas (2026-11-06, la regla se quita). BAN56 y anteriores ya no se admiten.
///
/// BAN58: BAN57 con las plazas vivas del mundo cuando se cumplió cada logro (`EstadoTecnologia::plazas_al_cumplir`, tras los logros en `codec_tecnologia`; umbrales por plaza,
/// 2026-11-07). BAN57 y anteriores ya no se admiten.
///
/// BAN59: BAN58 con lo de la tanda 69 (2026-11-08): los nueve recursos nuevos (38 en cada almacén, flujo y tendencia), el cultivo de cada aldea y el buey de cada edificio
/// (`codec_economia`); las monedas del héroe, un solo número en vez de bronce, plata y oro (`codec_militar`); el prestigio de cada Facción (`codec_politica`); los combates entre
/// cada par de Facciones para los rendimientos decrecientes de las monedas (`codec_combate`) y los informes de región de la taberna (`memoria`). BAN58 y anteriores ya no se admiten: sus listas
/// de recursos son de 29 y la partida es nueva.
///
/// BAN60: BAN59 con los cultivos de las zonas húmedas (2026-11-09): los tres recursos nuevos (41 en cada almacén, flujo y tendencia: cebada, cerveza y sésamo) y la
/// receta activa de cada bodega y prensa (`codec_economia`). BAN59 y anteriores ya no se admiten: sus listas de recursos son de 38 y la partida es nueva.
///
/// BAN61: BAN60 con lo del 2026-11-10: el cierre del reclutamiento a los ciudadanos de cada plaza (`Asentamiento::reclutamiento_cerrado_a_ciudadanos`, detrás de
/// `almacen_cerrado_a_ciudadanos`), los bienes de consumo pausados de cada plaza (`codec_economia`) y el nombre de cada plaza en las fichas de la memoria (`memoria`). BAN60 y anteriores
/// ya no se admiten.
///
/// BAN62: BAN61 con la formación de cada escuadra (2026-11-11, Heroe_Y_Tropa §10.4): `Escuadra::formacion` al final de cada escuadra (`codec_militar`) y, en
/// el ticket de cada batalla, la formación elegida y las familias permitidas de cada escuadra (`codec_batallas`). BAN61 y anteriores ya no se admiten.
///
/// BAN63: BAN62 con lo de las Eras IV y V y los objetos del héroe (2026-11-12): los 36 contadores de tecnología (`codec_tecnologia`: 12 más en los
/// contadores y en sus restos) y el recurso 42, el aceite de sésamo (42 en cada almacén, flujo y tendencia, `codec_economia`) y, en cada héroe, los puntos repartidos, el equipo, la mochila y el
/// almacén de objetos donde iban los atributos (`codec_militar`; Heroe_Y_Tropa §4.5); y, en cada plaza, su forja (`Asentamiento::forja`, tras los fundadores: la apertura y el recargo de cada
/// grupo de fuera y el fondo). BAN62 y anteriores ya no se admiten.
///
/// BAN64: BAN63 con el aspecto de cada héroe que lo eligió (2026-11-13): género y piezas del avatar (`EstadoMilitar::aspectos`, al final del estado militar, `codec_militar`)
/// y, en el registro, el aspecto al final de `CrearHeroe`. BAN63 y anteriores ya no se admiten.
///
/// BAN65: BAN64 con el estilo de época de cada plaza (2026-11-16, Tecnologia_Aedas §4.2): `Asentamiento::estilo`, la Era y el grado (dos `u8`) tras la forja. BAN64 y anteriores ya no se
/// admiten.
///
/// BAN66: BAN65 con la distancia mínima a un nodo al fundar en las reglas del territorio (2026-11-23, «Tamaños y distancias del mapa»): un `i64` tras
/// `exclusion_campamento`. BAN65 y anteriores ya no se leen.
/// BAN67: BAN66 con `Encargo::llego_en` (2026-11-23, «Tamaños y distancias del mapa», bloque E: la parada mínima), un `opt_i64` tras `detener`. BAN66 y
/// anteriores ya no se leen.
/// BAN68: BAN67 con las escalas de cada caravana (2026-11-23, bloque E: las plazas que atraviesa), tras sus peajes, y el suceso `EntradaEnPlaza`. BAN67 y
/// anteriores ya no se leen.
/// BAN69: BAN68 con las paradas de la ruta compuesta en cada encargo (2026-11-23): `mas` y `tramo` tras `llego_en`. BAN68 y anteriores ya no se leen.
/// BAN70: BAN69 con las procedencias de cada batalla (2026-11-26, entrada 78: el recorte del lugar), al final de cada batalla (`codec_batallas`). BAN69 y
/// anteriores ya no se leen.
/// BAN71: BAN70 con los primeros contactos de la visión (2026-11-29, revisión del motor, hallazgo 7): `Estado::contactos_vision`, tras los contratos. BAN70 y
/// anteriores ya no se leen.
/// BAN72: BAN71 con lo comido, las necesidades y la saciedad del último paso en la tendencia de cada plaza (2026-12-02, comida de la plaza): tras lo consumido
/// (`codec_economia`). BAN71 y anteriores ya no se leen.
/// BAN73: BAN72 con el Séquito (2026-12-02, entrada 82): el contrato lleva su contratante (Facción o héroe), el cargo con que se firmó es opcional y la espera de recontrato y lo valorable se
/// guardan por contratante; la marca `sequito` y el objetivo `heroe` son nuevos. BAN72 y anteriores ya no se leen.
/// BAN74: BAN73 con los mercenarios del motor (2026-12-03, entrada 85): el contrato es de plaza o personal y lleva sus premios, su retención y su juramento; se guardan la consigna, las
/// elecciones de pieza y los «Contigo», y el héroe sin cuenta es del motor. BAN73 y anteriores ya no se leen.
/// BAN75: BAN74 con la comida y logística v2.1 (2026-12-05, entrada 86): cada plaza guarda su política alimentaria con el instante del último cambio y la ventana de
/// cobertura de 15 minutos; el carro de acarreo guarda su última salida; los cargos ya no llevan Sacerdote. BAN74 y anteriores ya no se leen.
/// BAN76: BAN75 con las peticiones del playtest del 2026-12-07 (entrada 87): el pueblo extractor y la aldea guardan su nombre; la caravana, los mercenarios que van en ella
/// (`escolta_mercenarios`), y la ubicación de un héroe puede ser una caravana. BAN75 y anteriores ya no se leen.
/// BAN77: BAN76 con comercio y caravanas (2026-12-11, entrada 90): la orden de mercado guarda lo que tiene apartado y puede estar cancelada; los carros libres de cada plaza; los
/// acuerdos comerciales entre Facciones y su propuesta. BAN76 y anteriores ya no se leen.
/// BAN78: BAN77 con el instante de «volver a la base» del héroe, la mejora en cola de un edificio y el catálogo de misiones únicas de la partida
/// (2026-12-11, entrada 91). BAN77 y anteriores ya no se leen.
/// BAN79: BAN78 con las llamadas a casa de las caravanas comerciales sin contestar (`EstadoComercio::llamadas`: por cada caravana adjunta, quién la llamó y cuándo vence la
/// pregunta al Líder) y las fundaciones pendientes de mudanza (`EstadoFundacion::pendientes`, tras los fondos de refundación: por columna, el plazo y la respuesta de cada
/// fundador que reside en una plaza), con sus plazos `SucesoMilitar::{CaducaLlamada, VenceMudanza}` en la cola (2026-12-11). `Asentamiento::fundadores` ya no se vacía al mudarse.
/// BAN78 y anteriores ya no se leen.
/// BAN80: BAN79 con los mercenarios sin orden (2026-12-12): `Trabajo` pasa a temporal, permanente y servicio personal; `TipoOrden` sin «ir a»; la orden ya no lleva `contra`; el
/// objetivo ya no puede ser un punto; las medallas ya no llevan Asaltante. BAN79 y anteriores ya no se leen.
/// BAN81: BAN80 con la caravana en taller (2026-12-12): `EstadoCaravana` gana `EnTaller` (8).
/// BAN83: BAN82 con el héroe que propuso cada trueque (2026-12-12, al final de cada acuerdo). BAN82 y anteriores ya no se leen.
/// BAN84: BAN83 con el orden público de cada plaza (2026-12-13: efectivo, minutos seguidos bien alimentada y su último cálculo, en la economía) y `conquistada_hasta` tras
/// `protegida_hasta`. BAN83 y anteriores ya no se leen.
/// BAN85: BAN84 con la fase 2 del orden público (2026-12-13): origen fundacional y de descontento y último saqueo de cada campamento, plazos de descontento por plaza,
/// protección de la caravana saqueada, `sin_incidentes` en el cálculo del orden y el contexto de batalla del saqueo. BAN84 y anteriores ya no se leen.
/// BAN86: BAN85 con la fase 3 del orden público (2026-12-13): el incidente (resistencia u ocupación) de cada pueblo y avanzada. BAN85 y anteriores ya no se leen.
/// BAN87: BAN86 con la fase 4 del orden público (2026-12-13): la plaza tomada y su bonificación al retomarla (en la economía), los plazos del levantamiento por plaza y los
/// contextos de batalla del levantamiento y de la retoma. BAN86 y anteriores ya no se leen.
/// BAN90: BAN89 con los grupos (Grupos_Y_Chat, 2026-12-16) y los amigos, solicitudes de amistad y bloqueados de cada héroe. BAN89 y anteriores ya no se leen.
/// BAN89: BAN88 con el equilibrio del arranque (2026-12-16): 47 recursos (los cinco raros), el Tesoro en el catálogo, la cesta de la población, la última fiesta y el descanso del Tesoro de la plaza, el flujo neto y la cesta importada del comercio, y sin la tropa prestada. BAN88 y anteriores ya no se leen.
/// BAN88: BAN87 con el informe de una columna ajena completo (2026-12-14): el nivel y la herida de cada héroe, y el nivel de cada escuadra. BAN87 y anteriores ya no se leen.
/// BAN91: cabecera común a Inicio y foto con semilla, identidad de partida y relieve.
/// BAN92: las peticiones recordadas incluyen las referencias creadas.
const MAGIA: &[u8; 5] = b"BAN92";

/// Reglas de juego mínimas del núcleo genérico. Entran en el hash y en las fotos: dos mundos con reglas distintas no se
/// pueden confundir (recuperar con otras reglas es un error).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reglas {
    /// Aviso de víveres bajos al caer por debajo de este porcentaje de la capacidad (0 = sin aviso).
    pub viveres_bajos_pct: u32,
    /// Peticiones que se recuerdan **de cada actor** (cuenta o servidor de batalla) para la idempotencia (`INFRA.limiteIdempotenciaPorCuenta`, 64; decisión del
    /// autor, 2026-10-24): un reintento de cualquiera de sus últimas órdenes responde `Duplicada`, por muchos jugadores que haya.
    pub limite_idempotencia: usize,
    /// El proceso tiene servidores de batalla (`SERVIDORES_BATALLA`, Batalla_Unity_Ciclo §8): `atacar` abre siempre una batalla de Unity, también bot contra bot
    /// (cuarta ronda de Entrar con todo, 2026-10-22). Sin ellos el combate se resuelve con números (Combate.md). Es una regla de la partida y no puede
    /// cambiar entre una foto y su recuperación.
    pub batallas_en_unity: bool,
    pub territorio: ReglasTerritorio,
    /// Las reglas de población, economía y construcción de las plazas (Economia_Construccion).
    pub economia: ReglasEconomia,
}

/// `INFRA.limiteIdempotenciaPorCuenta` de `Reloj_Y_Eventos.md` (se lee una vez).
fn limite_idempotencia_del_documento() -> usize {
    static LIMITE: OnceLock<usize> = OnceLock::new();
    *LIMITE.get_or_init(|| {
        let infra = asentamiento::datos::bloque_de(include_str!("../../../Docs/Mechanics/Reloj_Y_Eventos.md"), "INFRA").unwrap_or_else(|e| panic!("{e}"));
        infra["limiteIdempotenciaPorCuenta"].as_u64().expect("INFRA.limiteIdempotenciaPorCuenta") as usize
    })
}

impl Default for Reglas {
    fn default() -> Self {
        Self { viveres_bajos_pct: 25, limite_idempotencia: limite_idempotencia_del_documento(), batallas_en_unity: false, territorio: ReglasTerritorio::default(), economia: ReglasEconomia::default() }
    }
}

/// Las reglas del crate `asentamiento` (datos del documento de Mechanics, ya convertidos a enteros), las huellas del trazado urbano
/// (bloques del documento `Trazado_Urbano.md`), las del comercio (crate `comercio`), las militares (crate `militar`), las del combate (crate `combate`) y las de la política (crate `politica`). No se serializan: en las fotos va su **huella**, el
/// sha256 de los bloques de parámetros de los documentos incrustados (no de su prosa); recuperar con otras reglas falla igual que con
/// `ReglasTerritorio`.
#[derive(Clone, Debug)]
pub struct ReglasEconomia {
    pub datos: Arc<asentamiento::Reglas>,
    /// Tipo → huella y categoría de la ciudad de cada plaza.
    pub urbanismo: Arc<Urbanismo>,
    /// Las cifras del comercio (precios, comisiones, trueques, mercado, flota, reputación).
    pub comercio: Arc<comercio::Reglas>,
    /// Las cifras militares (tropas, Liderazgo, guarnición, reclutamiento, ración, presencia, campamentos de mercenarios).
    pub militar: Arc<militar::Reglas>,
    /// Las cifras del combate (poder, bajas, botín, ocupación, bandidos, pueblos, capacidad de las batallas).
    pub combate: Arc<combate::Reglas>,
    /// Las cifras de la política (ciudadanía, capital, puerta, propuestas, nivel de Facción y sigilo; Diplomacia_Facciones).
    pub politica: Arc<politica::Reglas>,
    /// El catálogo de tecnologías, las Eras, los Aedas y los logros (Tecnologia_Aedas; crate `tecnologia`). Sus bloques ya entran en la huella con los militares.
    pub tecnologia: Arc<tecnologia::Reglas>,
    /// El catálogo inicial de misiones únicas (`MISIONES` de Misiones.md, mecánica 49); el vigente es `EstadoMisiones::catalogo`.
    pub misiones: Arc<crate::misiones::Reglas>,
    /// Los puntos de participación (`PARTICIPACION` de Participacion.md, mecánica 54).
    pub participacion: Arc<crate::participacion::Reglas>,
    /// El tamaño del grupo y lo que viven sus invitaciones (`GRUPO` de Grupos_Y_Chat.md).
    pub grupos: Arc<crate::grupos::Reglas>,
    /// El catálogo inicial de las misiones recurrentes (`MISIONES_RECURRENTES` de Misiones_Recurrentes.md, mecánica 55); el vigente es `EstadoRecurrentes::catalogo`.
    pub recurrentes: Arc<crate::recurrentes::Catalogo>,
    /// Los contratos de mercenarios: plazos, tarifas, renombre, rangos, trabajos y medallas (Mercenarios_Por_Contrato, entrada 48).
    pub contratos: Arc<mercenarios::Datos>,
    /// Los topes de amigos, bloqueados y solicitudes (`SOCIAL` de Grupos_Y_Chat.md).
    pub social: Arc<crate::social::Reglas>,
    huella: String,
}

impl ReglasEconomia {
    /// Carga las cifras de los documentos incrustados (parsea los bloques JSON: hágase una vez).
    pub fn cargar() -> Self {
        let bloques = asentamiento::datos::texto_de_parametros()
            + &asentamiento::datos::texto_de_parametros_de(crate::urbanismo::DOC_TRAZADO)
            + &comercio::datos::texto_de_parametros()
            + &militar::datos::texto_de_parametros()
            + &combate::datos::texto_de_parametros()
            + &politica::datos::texto_de_parametros()
            + &asentamiento::datos::texto_de_parametros_de(crate::misiones::DOC_MISIONES)
            + &asentamiento::datos::texto_de_parametros_de(crate::participacion::DOC_PARTICIPACION)
            + &asentamiento::datos::texto_de_parametros_de(crate::recurrentes::DOC_RECURRENTES)
            + &mercenarios::datos::texto_de_parametros()
            + &asentamiento::datos::texto_de_parametros_de(crate::grupos::DOC_GRUPOS)
            + &asentamiento::datos::texto_de_parametros_de(crate::social::DOC_SOCIAL);
        let huella = crate::hex(&Sha256::digest(bloques).into());
        let datos = asentamiento::Reglas::cargar();
        let urbanismo = Arc::new(Urbanismo::cargar(&datos));
        let militar = militar::Reglas::cargar();
        let misiones = crate::misiones::Reglas::cargar(&militar);
        let unicas: Vec<&str> = misiones.misiones.iter().map(|m| m.id.as_str()).collect();
        let recurrentes = crate::recurrentes::Catalogo::desde(&crate::recurrentes::Catalogo::cargar(&militar).a_json(), &unicas, &militar)
            .unwrap_or_else(|e| panic!("bloque MISIONES_RECURRENTES: {e}"));
        Self { datos: Arc::new(datos), urbanismo, comercio: Arc::new(comercio::Reglas::cargar()), militar: Arc::new(militar), combate: Arc::new(combate::Reglas::cargar()), politica: Arc::new(politica::Reglas::cargar()), tecnologia: Arc::new(tecnologia::Reglas::cargar()), misiones: Arc::new(misiones), participacion: Arc::new(crate::participacion::Reglas::cargar()), grupos: Arc::new(crate::grupos::Reglas::cargar()), recurrentes: Arc::new(recurrentes), contratos: Arc::new(mercenarios::Datos::cargar()), social: Arc::new(crate::social::Reglas::cargar()), huella }
    }
    /// Identidad de las reglas (sha256 en hexadecimal de los bloques de parámetros de los documentos de Mechanics de los que salen).
    pub fn huella(&self) -> &str {
        &self.huella
    }
}

impl Default for ReglasEconomia {
    fn default() -> Self {
        static REGLAS: OnceLock<ReglasEconomia> = OnceLock::new();
        REGLAS.get_or_init(ReglasEconomia::cargar).clone()
    }
}

impl PartialEq for ReglasEconomia {
    fn eq(&self, o: &Self) -> bool {
        self.huella == o.huella
    }
}
impl Eq for ReglasEconomia {}

/// Mundo y territorio (Doc 1.0a, 1.2, 1.7, 1.9c). Distancias y radios en milésimas de unidad estratégica.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasTerritorio {
    /// Radio con el que nace la zona de una plaza (`ZONA_INFLUENCIA.radioInicial`: 24).
    pub radio_inicial: Mil,
    /// Techo del radio por nivel del asentamiento (`ZONA_INFLUENCIA.radioMaximoPorNivel`: 30 / 50 / 70 / 80 / 90).
    pub techos: Vec<Mil>,
    /// Cuánto agranda la zona cada edificio completado (`crecimientoPorEdificioCompletado`: 2). La zona no crece con el tiempo.
    pub crecimiento_por_edificio: Mil,
    /// Distancia mínima entre plazas, de centro a centro (`FUNDACION.separacionPlazas`: 60).
    pub separacion_plazas: Mil,
    /// Distancia mínima a un campamento de mercenarios para fundar (`radioExclusionFundar`: 60).
    pub exclusion_campamento: Mil,
    /// Distancia mínima del centro de una plaza nueva a cualquier nodo de recurso (`FUNDACION.distanciaMinimaANodo`: 12; desde el 2026-11-23).
    pub distancia_nodo: Mil,
}

impl Default for ReglasTerritorio {
    /// Las cifras de los bloques del documento (2026-11-04, decisión del autor: nada de esto va escrito en el código): `ZONA_INFLUENCIA` (radio inicial, crecimiento por edificio,
    /// techos por nivel) y `FUNDACION.separacionPlazas` de `Economia_Construccion.md`, y `MERCENARIOS.radioExclusionFundar` de `Campamentos_Mercenarios.md`.
    fn default() -> Self {
        let (zona, fundacion) = (asentamiento::datos::bloque("ZONA_INFLUENCIA"), asentamiento::datos::bloque("FUNDACION"));
        let mercenarios = militar::datos::bloque(militar::datos::CAMPAMENTOS, "MERCENARIOS");
        let num = |v: &serde_json::Value, k: &str| v[k].as_f64().unwrap_or_else(|| panic!("falta el número «{k}»"));
        let u = |v: &serde_json::Value, k: &str| asentamiento::datos::mil(num(v, k));
        let mut techos: Vec<(u32, Mil)> = zona["radioMaximoPorNivel"]
            .as_object()
            .expect("radioMaximoPorNivel")
            .iter()
            .map(|(n, r)| (n.parse().expect("nivel"), asentamiento::datos::mil(r.as_f64().expect("radio"))))
            .collect();
        techos.sort();
        assert!(techos.iter().enumerate().all(|(i, &(n, _))| n == i as u32 + 1), "radioMaximoPorNivel va del nivel 1 en adelante, sin huecos");
        Self {
            radio_inicial: u(&zona, "radioInicial"),
            techos: techos.into_iter().map(|(_, r)| r).collect(),
            crecimiento_por_edificio: u(&zona, "crecimientoPorEdificioCompletado"),
            separacion_plazas: u(&fundacion, "separacionPlazas"),
            exclusion_campamento: u(&mercenarios, "radioExclusionFundar"),
            distancia_nodo: u(&fundacion, "distanciaMinimaANodo"),
        }
    }
}

impl ReglasTerritorio {
    /// Techo del radio de un asentamiento de ese nivel (los niveles fuera de la tabla usan el último).
    pub fn techo(&self, nivel: u32) -> Mil {
        let i = (nivel.max(1) as usize).min(self.techos.len().max(1)) - 1;
        self.techos.get(i).copied().unwrap_or(self.radio_inicial)
    }
}

/// Bandera que ve la visión y la rejilla de encuentros en una columna sin Facción (`Columna::faccion = None`): una que no coincide con ninguna
/// Facción real, así que esas columnas no se ven como compañeras de nadie.
pub const SIN_BANDERA: u32 = u32::MAX;

/// Una columna en el mapa, personal o ejército (Movimiento_Ejercitos §2). Lo que la compone y la manda —tipo, Líder, participantes, política de
/// unión, escuadras, carro y víveres— es de [`Columna`] (crate `militar`); aquí están su posición y su plan, y lo que solo existe en el mundo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ejercito {
    pub id: u64,
    pub columna: Columna,
    /// Dónde está cuando no tiene plan.
    pub posicion: Punto,
    /// Sin vértices = quieta en `posicion`.
    pub plan: Plan,
    /// Solo la administración (`CrearEjercito`): milésimas de unidad por segundo, antes del coste del terreno (30 unidades/min = 500), con las que
    /// marcha esta columna sea cual sea su composición. Sin ella (`None`, lo normal) la velocidad es el mínimo de sus escuadras con soldados y de
    /// sus caravanas adjuntas (`Nucleo::velocidad_de_columna`).
    pub velocidad_fija: Option<Mil>,
    /// Caravanas enganchadas a la columna (ids ascendentes, §9): viajan con ella y el reparto automático no las ve.
    pub caravanas_adjuntas: Vec<u64>,
    /// A quién persigue (Movimiento_Ejercitos §7): la **entidad** de la presa, que es el id de una columna o, con etiqueta, el de una caravana
    /// (`entidad_caravana`). Se borra al alcanzarla, perderla de vista o a cubierto, y con `marcharA`, `estacionar` o `dejarDePerseguir`.
    pub persiguiendo: Option<u64>,
    /// Apartada por una batalla de Unity (Reloj_Y_Eventos §6): no se mueve, no se la persigue ni se la ataca, no tiene encuentros y no se le dan
    /// órdenes de movimiento. La pone y la quita el sistema militar (`Nucleo::columna_entra_en_batalla`).
    pub en_batalla: bool,
    /// El plan que llevaba cuando una batalla de Unity la apartó, si marchaba: al acabar la batalla lo retoma desde donde está (`columna_sale_de_batalla`).
    pub plan_en_pausa: Option<PlanEnPausa>,
    /// Versión de mundo del último cambio.
    pub version: u64,
}

/// El plan de una columna apartada por una batalla, tal como lo llevaba al entrar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanEnPausa {
    /// Cuándo la apartó la batalla.
    pub desde: Instante,
    /// La velocidad (por segundo) que llevaba: si cambia con las bajas, el resto del plan se reescala.
    pub velocidad: Mil,
    pub plan: Plan,
}

impl Ejercito {
    pub fn marchando(&self) -> bool {
        !self.plan.vertices.is_empty()
    }
    /// Posición en `t`, evaluada del plan vigente (o la fija si está quieta).
    pub fn posicion_en(&self, t: Instante) -> Punto {
        self.plan.posicion_en(t).unwrap_or(self.posicion)
    }
    /// La bandera de la columna para la visión y los encuentros (`SIN_BANDERA` si no tiene Facción).
    pub fn bandera(&self) -> u32 {
        self.columna.faccion.unwrap_or(SIN_BANDERA)
    }
}

/// Una plaza. La zona de influencia es un disco cuyo radio crece con cada edificio completado, hasta el techo de su nivel; el polígono
/// recortado por las fronteras se deriva (`Nucleo::poligono_zona`) y no se guarda. Lleva su economía (población, almacén, edificios,
/// políticas, ascenso: el crate `asentamiento`), que avanza sola un minuto de mundo por evento.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asentamiento {
    pub id: u64,
    pub faccion: u32,
    pub posicion: Punto,
    /// Instante de fundación (el mismo que `economia.fundado_en`): la fase de los pasos de minuto.
    pub fundado_en: Instante,
    /// Radio de la zona, en milésimas.
    pub radio: Mil,
    /// Parcelas de bosque que explota (índices del artefacto).
    pub parcelas: BTreeSet<u32>,
    pub version: u64,
    pub economia: asentamiento::asentamiento::Asentamiento,
    /// Su ciudad: dónde está cada edificio de la economía (los mismos ids). Se guarda en las fotos y entra en el hash.
    pub urbe: Urbe,
    /// Inatacable hasta este instante (`OCUPACION.proteccionMinutos` tras una conquista): un asedio no se admite mientras `ahora < protegida_hasta`.
    pub protegida_hasta: Option<Instante>,
    /// El factor `conquista` del orden público dura hasta este instante (lo mismo que la protección tras una conquista, pero la protección también se pone al fundar y se quita antes si hace falta).
    pub conquistada_hasta: Option<Instante>,
    /// Ocupada hasta este instante (`OCUPACION.duracionMinutos`): su recaudación y su crecimiento valen el `factorRecaudacion` y el `factorCrecimiento` de la
    /// ocupación y su mantenimiento está congelado (`economia.ocupado`). Un evento de la cola la levanta.
    pub ocupada_hasta: Option<Instante>,
    /// Su puerta (5E, Q1; Diplomacia_Facciones §4.3): los grupos a los que está cerrada (`None` = los de `PUERTA.cerradaAPorDefecto`, neutrales y enemigos) y los vetados. La fijan el
    /// Gobernador o el Rey (`FijarPuerta`), veta el Gobernador (`VetarJugador`) y la heredan sus pueblos extractores y sus avanzadas. La conquista la devuelve a la de por defecto.
    pub puerta: Puerta,
    /// Sus cargos locales (5E, Doc 2.2; Diplomacia_Facciones §3.4): el titular de cada uno, que reside en la plaza (Q4). Al dejar de residir, el cargo se vacía; la conquista los vacía todos.
    pub cargos: Cargos,
    /// Su nombre (`nombreDeCiudadLibre` al fundar, `RenombrarAsentamiento`); vacío = sin nombre (se muestra su id). Es presentación (5C).
    pub nombre: String,
    /// `capitalDeFaccionId`: la marca que deja `DesignarCapital` (5C). Sobrevive a un cambio de dueño, y entonces no vale (Diplomacia_Facciones §3.7).
    pub capital_de: Option<u32>,
    /// Desde cuándo es de su Facción (5C-1, decisión del autor del 2026-10-24): al fundarla, su fundación; al conquistarla, el instante de la conquista. La capital efectiva sin
    /// designar es la plaza que lleva más tiempo en la Facción, así que conquistar una plaza más antigua no cambia la capital.
    pub de_la_faccion_desde: Instante,
    /// El resto oculto de su tributo de vasalla (millonésimas de unidad, `politica::tributo`, Q3): lo pagado por minuto en unidades enteras y la fracción que se acumula aquí.
    pub resto_tributo: i64,
    /// `permiteReabastecerAliados` (5D, Movimiento_Ejercitos §8): abre su almacén a las columnas aliadas (alianza o vasallaje) para repostar y cargar caravanas.
    pub permite_reabastecer_aliados: bool,
    /// El Gobernador cerró a los ciudadanos el sacar de su almacén al carro (`cargarDePlaza`, 2026-10-29; BAN51). Solo él sigue pudiendo.
    pub almacen_cerrado_a_ciudadanos: bool,
    /// El Gobernador o un General cerró a los ciudadanos que no residen en ella el reclutar escuadras nuevas (`cerrarReclutamientoACiudadanos`, 2026-11-10; BAN61): solo reponen.
    pub reclutamiento_cerrado_a_ciudadanos: bool,
    /// `heroesFundadoresIds` (5H, 5B-9): quienes la fundaron, en su orden (el Líder primero), residan en ella o no: desde el 2026-12-11 «fundador» es solo un título y mudarse no lo quita. La
    /// conquista la deja sin ninguno; el traslado de una Facción no los toca (la plaza se va con ellos).
    pub fundadores: Vec<u64>,
    /// La forja de su Armería para los de fuera y el fondo de su impuesto (Heroe_Y_Tropa §4.6; el fondo, Mercenarios_Por_Contrato §5.1).
    pub forja: Forja,
    /// Su estilo de época (Tecnologia_Aedas §4.2, decisión del autor del 2026-11-16): el máximo (Era, grado) al que llegó por las tecnologías adoptadas de las Facciones que la tuvieron. Solo sube:
    /// al adoptar su Facción, al fundarla (el de su Facción) y al cambiar de dueño (el del nuevo, si va por delante). Es presentación: el aspecto de sus edificios en el cliente.
    pub estilo: tecnologia::estilo::Estilo,
}

/// La forja de la Armería de una plaza (Heroe_Y_Tropa §4.6): para cada grupo de fuera, si está abierta y su recargo, y el fondo de monedas donde entra el impuesto de forjar en ella.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Forja {
    pub aliados: AperturaForja,
    pub neutrales: AperturaForja,
    pub enemigos: AperturaForja,
    /// Monedas del impuesto de la forja: pagan contratos de mercenarios firmados desde la Taberna de la plaza (Mercenarios_Por_Contrato §5.1).
    pub fondo: i64,
}

/// La forja abierta o cerrada a un grupo de fuera y su recargo sobre el impuesto base, en % (uno de `OBJETOS.forja.recargosPct`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AperturaForja {
    pub abierta: bool,
    pub recargo_pct: u32,
}

impl Forja {
    /// La de una plaza nueva: cerrada a los tres grupos de fuera, con el recargo de partida, y el fondo vacío.
    pub fn de_partida(r: &objetos::datos::ReglasForja) -> Self {
        let cerrada = AperturaForja { abierta: false, recargo_pct: r.recargo_inicial_pct };
        Forja { aliados: cerrada, neutrales: cerrada, enemigos: cerrada, fondo: 0 }
    }

    /// La apertura de un grupo de fuera de la puerta (`politica::puerta::grupo_de_puerta`). Los Aedas no forjan: `grupo_de_puerta` nunca los da para un héroe y
    /// `configurar_forja` no los admite.
    pub(crate) fn de(&self, g: politica::Grupo) -> AperturaForja {
        match g {
            politica::Grupo::Aliados => self.aliados,
            politica::Grupo::Neutrales => self.neutrales,
            politica::Grupo::Enemigos => self.enemigos,
            politica::Grupo::Aedas => unreachable!("la forja no tiene apertura para los Aedas: no son el grupo de un héroe ni se configuran"),
        }
    }

    /// La de [`Forja::de`], para cambiarla.
    pub(crate) fn de_mut(&mut self, g: politica::Grupo) -> &mut AperturaForja {
        match g {
            politica::Grupo::Aliados => &mut self.aliados,
            politica::Grupo::Neutrales => &mut self.neutrales,
            politica::Grupo::Enemigos => &mut self.enemigos,
            politica::Grupo::Aedas => unreachable!("la forja no tiene apertura para los Aedas: no son el grupo de un héroe ni se configuran"),
        }
    }
}

impl Asentamiento {
    /// Nivel alcanzado (vive en la economía; fija el techo de la zona y de la población).
    pub fn nivel(&self) -> u32 {
        self.economia.nivel
    }
    /// Nivel operativo (baja si el mantenimiento no se paga).
    pub fn nivel_actual(&self) -> u32 {
        self.economia.nivel_actual()
    }
}

/// Qué ocurre cuando vence un evento de la cola.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Carga {
    /// El plan llegó a su último vértice.
    Llegada,
    /// Los víveres cruzaron este valor (milésimas).
    Umbral(Mil),
    /// Paso de un minuto de la economía de la plaza (la entidad del evento). Recurrente: cada paso programa el siguiente.
    Minuto,
    /// Acaba una obra, una mejora o un ascenso de la plaza (la entidad del evento; prioridad [`PRIO_FIN_DE_OBRAS`]): cumple lo que vence, libera la
    /// cuadrilla y arranca la cola en ese instante. Una por obra, mejora o ascenso en curso, programada al empezar; no es recurrente.
    FinDeObras,
    /// Caduca una política de la plaza (la entidad del evento; prioridad [`PRIO_CADUCA_POLITICA`]). Una por política activa, programada al activarla.
    CaducaPolitica,
    /// Evento de un [`GeneradorDeEventos`](crate::GeneradorDeEventos): `generador` es su posición en la lista.
    Externa { generador: u16, tipo: u16, a: u64, b: u64 },
    /// Un plazo del comercio (la entidad del evento es el trueque, la orden o la caravana, con la etiqueta de `estado_comercio`).
    /// `aplazos` cuenta las veces que ya se dejó pasar a los de rango menor del mismo instante ([`SucesoComercio::rango`]).
    Comercio { suceso: SucesoComercio, aplazos: u8 },
    /// Cita de la reputación de una Facción (la entidad): cruza el 0 o sale del umbral bajo. Se recalcula tras cada cambio.
    Reputacion(CitaReputacion),
    /// Vence la salida del mundo de un héroe que se desconectó (la entidad es el héroe): `desconectarse` la programa a `retardoDesconexionMs` y
    /// `conectarse` la invalida.
    SalidaDelMundo,
    /// Un plazo de una columna o de una convocatoria (la clave de la entidad depende del suceso).
    Militar(SucesoMilitar),
    /// El primer acercamiento exacto a ≤ `radioEncuentro` (Reloj_Y_Eventos §2, prioridad 8) entre la entidad del evento —la columna o la caravana
    /// cuyo plan acaba de cambiar— y `otra` (una columna, una caravana o una plaza). Vale mientras ninguna de las dos cambie de plan: `otra_generacion`
    /// es la de `otra` al calcularlo (se ignora si `otra` es una plaza, que no se mueve).
    Encuentro { otra: u64, otra_generacion: u32 },
    /// Un plazo del combate: la aparición de bandidos, el fin de la protección o de la ocupación de una plaza, la reposición de la guarnición de
    /// un pueblo (la clave de la entidad depende del suceso).
    Combate(SucesoCombate),
    /// Un plazo de una batalla de Unity (la entidad es `entidad_batalla`; prioridad 1).
    Batalla(SucesoBatalla),
    /// Un plazo de una Caravana de Fundación (la entidad es `entidad_fundacion`; prioridad 6, la de las caravanas).
    Fundacion(SucesoFundacion),
    /// Se recalculan los títulos de prestigio (5F; la entidad es `entidad_titulos`, una sola para todo el mundo; prioridad [`PRIO_TITULOS`]).
    Titulos,
    /// Se recalcula la tabla de precios de mercado (la entidad es `entidad_precios`, una sola para todo el mundo; prioridad [`PRIO_PRECIOS`]).
    Precios,
    /// Las 00:00 de mundo: se renuevan los tablones de misiones recurrentes (mecánica 55; la entidad es `entidad_tablon`, una sola para todo el mundo; prioridad [`PRIO_TABLON`]).
    Tablon,
    /// Se mira si empieza la Era siguiente (6B; la entidad es `entidad_era`, una sola para todo el mundo; prioridad [`PRIO_ERA`]): al fin del plazo de la vigente, o en el instante en que empezó
    /// una Era cuyos logros ya estaban todos cumplidos.
    Era,
    /// Una cita de una tecnología descubierta (6C; la entidad es `entidad_tecnologia`; prioridad [`PRIO_TECNOLOGIA`]).
    Tecnologia(SucesoTecnologia),
    /// El único evento pendiente de un Aeda itinerante (6D; la entidad es `entidad_aeda`; prioridad [`PRIO_AEDAS`]): llega a su destino si va de camino, y si no, acaba su estancia y parte.
    Aeda,
    /// Se mira si llega un Aeda residente a una plaza que espera con cupo libre (6E; la entidad es `entidad_residentes`; prioridad [`PRIO_RESIDENTES`]).
    Residentes,
    /// Un plazo del contrato de un mercenario (la entidad es `entidad_contrato`; prioridad [`PRIO_CONTRATO`]).
    Contrato(SucesoContrato),
}

/// Qué plazo del contrato de un mercenario vence (Mercenarios_Por_Contrato; decisión 17 del plan). Cada uno comprueba al vencer que su instante sigue siendo el guardado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SucesoContrato {
    /// El plazo de un temporal (`Contrato::vence`).
    Vence,
    /// El plazo de su orden `ir_a` o `atacar` (`Orden::vence`).
    VenceOrden,
    /// Un umbral de la medalla Leal de un permanente, contado desde su firma.
    Leal,
    /// El plazo de la propuesta de cesión abierta del mercenario (`Cesion::hasta`).
    VenceCesion,
    /// Un aviso al comandante de que su contrato personal vence en las horas de `avisosHoras`; se reconoce por lo que falta para `Contrato::vence`.
    Aviso,
    /// El mercenario del motor sin contrato aún no está en su campamento: reintenta volver, o comprueba que ha llegado.
    Volver,
    /// El mercenario del motor da el paso que toca para cumplir su orden: lo despierta una orden nueva, la llegada de su columna, el fin de una batalla suya o un reintento.
    Conducta,
    /// El mercenario del motor con la orden «Contigo» no ha podido seguir a su comandante, o va de camino: reintenta, o comprueba que ha llegado (`Contigo::cita` guarda el instante vigente).
    Seguir,
    /// El plazo de la pieza que quien manda está eligiendo (`Eleccion::vence`): pasado, se pone sola la del peor hueco.
    VenceEleccion,
}

/// Qué cita de una tecnología descubierta vence (Tecnologia_Aedas §5 y §6.1). Se programan las dos al registrarse su descubridora (`primeros`), por cualquier vía, y cada una vence una vez.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SucesoTecnologia {
    /// `primeros.en + retrasoConocimiento`: los Aedas ya la conocen y la cantan (`aedas.canta_descubrimiento`).
    Conocimiento,
    /// `primeros.en + horasTrasLaPrimera`: los campamentos de mercenarios la desbloquean.
    Campamento,
}

/// Qué plazo de una Caravana de Fundación vence (Fundacion_Y_Refundacion §7). Cada cambio de situación sube su generación: a una caravana solo le queda en la cola el plazo de la situación en
/// que está, y a la que va enganchada, ninguno.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SucesoFundacion {
    /// La suelta caduca (`caduca_en`): se desarma y devuelve lo que costó.
    Caduca,
    /// La que vuelve sola llega a su origen: se desarma y devuelve lo que costó.
    Llega,
}

/// Qué plazo de una batalla de Unity vence (Batalla_Unity_Ciclo §6 y §3.3). Los tres comparten la entidad de la batalla: cada cambio de estado sube su
/// generación y se reprograman los que sigan haciendo falta, así que a una batalla activa solo le quedan en la cola los suyos y nunca hay uno por entidad ociosa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SucesoBatalla {
    /// Acaba la convocatoria de un asedio (`convocatoria_hasta`, 30 s exactos): el ticket ya puede publicarse y asignarse.
    FinConvocatoria,
    /// Vence el plazo del estado en que está (`expira_en`): pasa a `fallida` sin que nadie pierda nada.
    Vence,
    /// Una cerrada cumple su retención (`conservarCerradasMinutos`): sale del estado.
    Retira,
}

impl SucesoBatalla {
    pub(crate) fn escribir(self, w: &mut Escritor) {
        w.u8(match self {
            SucesoBatalla::FinConvocatoria => 0,
            SucesoBatalla::Vence => 1,
            SucesoBatalla::Retira => 2,
        });
    }
    pub(crate) fn leer(r: &mut Lector) -> Result<Self, ErrorFormato> {
        Ok(match r.u8()? {
            0 => SucesoBatalla::FinConvocatoria,
            1 => SucesoBatalla::Vence,
            2 => SucesoBatalla::Retira,
            _ => return Err(ErrorFormato("suceso de batalla desconocido")),
        })
    }
}

/// Qué plazo del combate vence. Ninguno es recurrente por entidad ociosa: cada uno se programa cuando hay algo que esperar y se detiene solo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SucesoCombate {
    /// Toca que la plaza (la entidad, con su generación) tenga campamento de bandidos: al fundarla y al vencer el plazo de reaparición del que se
    /// destruyó. Prioridad 7. Consume el generador de la partida solo si encuentra sitio.
    BandidosDeLaPlaza,
    /// Toca mirar si al anillo del campamento de mercenarios (la entidad es `entidad_anillo`) le falta un campamento de bandidos. Prioridad 7. Al
    /// crear uno programa la siguiente cita a `reaparicionMinutos`; si ya no falta ninguno, se detiene.
    BandidosDelAnillo,
    /// Acaba la protección de una plaza conquistada (la entidad es `entidad_conquista`). Prioridad 2.
    FinProteccion,
    /// Acaba la ocupación de una plaza conquistada (la entidad es `entidad_conquista`): vuelven su recaudación, su crecimiento y su mantenimiento.
    /// Prioridad 2.
    FinOcupacion,
    /// Se repone la guarnición de serie de un pueblo (la entidad es `entidad_guarnicion`). Prioridad 3 (el consumo de población y de tropa).
    ReponeGuarnicion,
    /// Acaba la invulnerabilidad de un fuerte en ruinas (la entidad es `entidad_avanzada`): vuelve a poder atacarse. Prioridad 2, como el fin de la protección
    /// de una plaza conquistada.
    FinInvulnerabilidad,
    /// Se repone la guarnición de serie de una avanzada (la entidad es `entidad_avanzada`). Prioridad 3, como la de un pueblo.
    ReponeAvanzada,
    /// Acaba la obra de una avanzada (la entidad es `entidad_obra_de_avanzada`): en ese instante exacto la avanzada pasa a operativa, sube de etapa o sale de sus
    /// ruinas. Prioridad 1 ([`PRIO_FIN_DE_OBRAS`]), como el fin de cualquier obra de la plaza.
    FinObraAvanzada,
    /// Toca que la plaza (la entidad es `entidad_descontento`) tenga otro campamento de bandidos de descontento (Orden_Publico §6.2). Prioridad 7.
    DescontentoAparece,
    /// Toca dispersar campamentos de descontento de la plaza (la entidad es `entidad_descontento`), uno o todos (Orden_Publico §6.3). Prioridad 7.
    DescontentoDispersa,
    /// Toca una resistencia nueva o retirar una de la plaza (la entidad es `entidad_incidentes`) (Orden_Publico §8.2). Prioridad 7.
    ResistenciaToca,
    /// Toca un intento de ocupación rebelde en la plaza (la entidad es `entidad_incidentes`) (Orden_Publico §8.2). Prioridad 7.
    OcupacionToca,
    /// Toca liberar una ocupación de la plaza por recuperación administrativa (la entidad es `entidad_incidentes`) (Orden_Publico §8.2). Prioridad 7.
    LiberacionToca,
}

impl SucesoCombate {
    pub(crate) fn escribir(self, w: &mut Escritor) {
        w.u8(match self {
            SucesoCombate::BandidosDeLaPlaza => 0,
            SucesoCombate::BandidosDelAnillo => 1,
            SucesoCombate::FinProteccion => 2,
            SucesoCombate::FinOcupacion => 3,
            SucesoCombate::ReponeGuarnicion => 4,
            SucesoCombate::FinInvulnerabilidad => 5,
            SucesoCombate::ReponeAvanzada => 6,
            SucesoCombate::FinObraAvanzada => 7,
            SucesoCombate::DescontentoAparece => 8,
            SucesoCombate::DescontentoDispersa => 9,
            SucesoCombate::ResistenciaToca => 10,
            SucesoCombate::OcupacionToca => 11,
            SucesoCombate::LiberacionToca => 12,
        });
    }
    pub(crate) fn leer(r: &mut Lector) -> Result<Self, ErrorFormato> {
        Ok(match r.u8()? {
            0 => SucesoCombate::BandidosDeLaPlaza,
            1 => SucesoCombate::BandidosDelAnillo,
            2 => SucesoCombate::FinProteccion,
            3 => SucesoCombate::FinOcupacion,
            4 => SucesoCombate::ReponeGuarnicion,
            5 => SucesoCombate::FinInvulnerabilidad,
            6 => SucesoCombate::ReponeAvanzada,
            7 => SucesoCombate::FinObraAvanzada,
            8 => SucesoCombate::DescontentoAparece,
            9 => SucesoCombate::DescontentoDispersa,
            10 => SucesoCombate::ResistenciaToca,
            11 => SucesoCombate::OcupacionToca,
            12 => SucesoCombate::LiberacionToca,
            _ => return Err(ErrorFormato("suceso de combate desconocido")),
        })
    }
}

/// Qué plazo militar vence. Ninguno es recurrente por entidad ociosa: la deserción solo existe mientras una columna se está quedando sin tropa
/// por hambre, los tres siguientes duran lo que una formación o una petición de unión (10 s y 10 min) y el último, lo que dure una persecución.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SucesoMilitar {
    /// Toca desertar a alguna escuadra de la columna sin víveres (la entidad es la columna, con su generación: cualquier cambio de ritmo la
    /// reprograma, prioridad 3 como el resto del hambre). Cada escuadra deserta en su propia fase (`Escuadra::desercion_a_partir_de`).
    Desercion,
    /// Vence el plazo de una formación sin llegar al mínimo (la entidad es `entidad_formacion(columna)`): se deshace.
    CaducaFormacion,
    /// Caduca una petición de unión en campo (la entidad es `entidad_peticion_de_union(solicitante)`): se retira y se avisa.
    CaducaPeticion { columna: u64 },
    /// Caduca una petición de unión a una convocatoria (la entidad es `entidad_peticion_de_convocatoria(solicitante)`).
    CaducaPeticionDeConvocatoria { convocatoria: u64 },
    /// Vence la pregunta al Líder sobre una caravana llamada a casa (la entidad es `entidad_caravana(caravana)`): si nadie contestó, se entrega (2026-12-11).
    CaducaLlamada,
    /// La presa de la persecución de la columna (la entidad del evento) sale del alcance de vista de quien la persigue (Movimiento_Ejercitos §7): la
    /// persecución se cancela. Es el primer instante, plan contra plan, en que la distancia pasa de `alcanceDeVista`; se reprograma cada vez que
    /// cualquiera de las dos cambia de plan. `presa_generacion` es la de la presa al calcularlo (se compara al vencer).
    PresaFueraDeVista { presa: u64, presa_generacion: u32 },
    /// Vence el plazo de la fundación pendiente de mudanza de la columna (la entidad es `entidad_fundacion_pendiente`): funda con lo contestado hasta ahora.
    VenceMudanza,
}

impl SucesoMilitar {
    pub(crate) fn escribir(self, w: &mut Escritor) {
        match self {
            SucesoMilitar::Desercion => w.u8(0),
            SucesoMilitar::CaducaFormacion => w.u8(1),
            SucesoMilitar::CaducaPeticion { columna } => {
                w.u8(2);
                w.u64(columna);
            }
            SucesoMilitar::CaducaPeticionDeConvocatoria { convocatoria } => {
                w.u8(3);
                w.u64(convocatoria);
            }
            SucesoMilitar::PresaFueraDeVista { presa, presa_generacion } => {
                w.u8(4);
                w.u64(presa);
                w.u32(presa_generacion);
            }
            SucesoMilitar::CaducaLlamada => w.u8(5),
            SucesoMilitar::VenceMudanza => w.u8(6),
        }
    }
    pub(crate) fn leer(r: &mut Lector) -> Result<Self, ErrorFormato> {
        Ok(match r.u8()? {
            0 => SucesoMilitar::Desercion,
            1 => SucesoMilitar::CaducaFormacion,
            2 => SucesoMilitar::CaducaPeticion { columna: r.u64()? },
            3 => SucesoMilitar::CaducaPeticionDeConvocatoria { convocatoria: r.u64()? },
            4 => SucesoMilitar::PresaFueraDeVista { presa: r.u64()?, presa_generacion: r.u32()? },
            5 => SucesoMilitar::CaducaLlamada,
            6 => SucesoMilitar::VenceMudanza,
            _ => return Err(ErrorFormato("suceso militar desconocido")),
        })
    }
}

/// Qué cita de la reputación de una Facción vence (Reputación como ritmo, Comercio_Caravanas §4.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CitaReputacion {
    /// La reputación negativa sube hasta cruzar el 0: el ritmo cambia de régimen y se reancla.
    CruceDeCero,
    /// La reputación sale del umbral bajo (`umbralBajoParaComision`): deja de pagar el recargo.
    SalidaDelUmbral,
}

impl CitaReputacion {
    pub(crate) fn a_u8(self) -> u8 {
        match self {
            CitaReputacion::CruceDeCero => 0,
            CitaReputacion::SalidaDelUmbral => 1,
        }
    }
    pub(crate) fn de_u8(i: u8) -> Option<Self> {
        match i {
            0 => Some(CitaReputacion::CruceDeCero),
            1 => Some(CitaReputacion::SalidaDelUmbral),
            _ => None,
        }
    }
}

/// Qué plazo de comercio vence. El orden de salida dentro de la prioridad 6 es: llegadas y peajes, fin de preparación, caducidades y reparto
/// (lo que llega cambia de estado antes de lo que caduca): se consigue con [`SucesoComercio::rango`], porque la cola solo ordena por
/// `(instante, prioridad, secuencia)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SucesoComercio {
    /// El fin del tiempo de preparación de una caravana lanzada a mano (la entidad es la caravana): sale con su plan.
    FinPreparacion,
    /// Caducidad de un trueque `propuesto` o `activo` (la entidad es el trueque).
    CaducaTrueque,
    /// Caducidad de una orden de mercado (la entidad es la orden).
    CaducaOrden,
    /// El plan de una caravana llegó a su último vértice (la entidad es la caravana): entrega, regreso o llegada a casa.
    LlegadaCaravana,
    /// El plan de una caravana cruza una ciudad ajena que cobra peaje (la entidad es la caravana; un evento por peaje pendiente).
    PeajeCaravana,
    /// Pulso del reparto automático de una plaza de origen con un lado pendiente sin cargar (la entidad es la plaza); recurrente cada minuto
    /// mientras haya algo que repartir y nada que lo impida, y se detiene solo.
    PulsoReparto,
    /// Reposición de los mercados de mercenarios (la entidad es el mercado, único); solo se programa si algo cambió.
    ReponeMercenarios,
    /// Acaba el paso en curso de una caravana `Esperando` con encargo (la entidad es la caravana): la hora de salida de un envío, la descarga o la carga.
    FinPasoEncargo,
    /// Pulso de un minuto de una caravana con encargo que espera existencias en su parada (la entidad es la caravana); se repite mientras falte algo.
    PulsoEncargo,
    /// Acaba la estancia de una caravana dentro de una plaza (la entidad es la caravana; 2026-11-23): el carro de acarreo que descargó en su madre, o la caravana
    /// que hizo escala en una plaza de paso, vuelve al mapa.
    SalidaDeLaPlaza,
    /// Una caravana comercial llega al contorno de una plaza de paso y entra en ella (la entidad es la caravana; bloque E, 2026-11-23): paga el peaje si es ajena y sale del mapa.
    EntradaEnPlaza,
}

impl SucesoComercio {
    /// Posición dentro de la prioridad 6: 0 = llegadas y peajes, 1 = fin de preparación y de paso de un encargo, 2 = caducidades, 3 = reparto, reposición y pulso de un encargo. Un evento
    /// de rango `r` deja pasar `r` veces a los eventos del mismo instante que ya estaban en la cola antes de ejecutarse.
    pub fn rango(self) -> u8 {
        match self {
            SucesoComercio::LlegadaCaravana | SucesoComercio::PeajeCaravana | SucesoComercio::EntradaEnPlaza => 0,
            SucesoComercio::FinPreparacion | SucesoComercio::FinPasoEncargo | SucesoComercio::SalidaDeLaPlaza => 1,
            SucesoComercio::CaducaTrueque | SucesoComercio::CaducaOrden => 2,
            SucesoComercio::PulsoReparto | SucesoComercio::ReponeMercenarios | SucesoComercio::PulsoEncargo => 3,
        }
    }
    pub(crate) fn a_u8(self) -> u8 {
        match self {
            SucesoComercio::FinPreparacion => 0,
            SucesoComercio::CaducaTrueque => 1,
            SucesoComercio::CaducaOrden => 2,
            SucesoComercio::LlegadaCaravana => 3,
            SucesoComercio::PeajeCaravana => 4,
            SucesoComercio::PulsoReparto => 5,
            SucesoComercio::ReponeMercenarios => 6,
            SucesoComercio::FinPasoEncargo => 7,
            SucesoComercio::PulsoEncargo => 8,
            SucesoComercio::SalidaDeLaPlaza => 9,
            SucesoComercio::EntradaEnPlaza => 10,
        }
    }
    pub(crate) fn de_u8(i: u8) -> Option<Self> {
        match i {
            0 => Some(SucesoComercio::FinPreparacion),
            1 => Some(SucesoComercio::CaducaTrueque),
            2 => Some(SucesoComercio::CaducaOrden),
            3 => Some(SucesoComercio::LlegadaCaravana),
            4 => Some(SucesoComercio::PeajeCaravana),
            5 => Some(SucesoComercio::PulsoReparto),
            6 => Some(SucesoComercio::ReponeMercenarios),
            7 => Some(SucesoComercio::FinPasoEncargo),
            8 => Some(SucesoComercio::PulsoEncargo),
            9 => Some(SucesoComercio::SalidaDeLaPlaza),
            10 => Some(SucesoComercio::EntradaEnPlaza),
            _ => None,
        }
    }
}

/// Un dato de un hecho que no es un entero suelto (los enteros van en `EventoNucleo::datos`): un texto o una lista (de números, textos o listas). Viaja en el `payload` como su valor de `Struct`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dato {
    Numero(i64),
    Texto(String),
    Lista(Vec<Dato>),
}

/// Las claves de `datos` que nombran a un héroe: lo oye aunque no vea la plaza (como `heroesNombrados` del TypeScript: `heroeId` y `liderId`).
const NOMBRAN_HEROE: [&str; 2] = ["heroe", "lider"];
/// La clave de `datos` que nombra la columna de la que trata el hecho (la que entra, la que conquista...): la oyen sus participantes, como las de `ejercitos`.
const NOMBRA_COLUMNA: &str = "ejercito";
/// Las claves de `datos` que nombran a una Facción: la oye entera (los dos bandos de un combate o de un encuentro, la Facción de un ajuste de reputación...).
const NOMBRAN_FACCION: [&str; 6] = ["faccion", "faccionA", "faccionB", "faccionAtacante", "faccionDefensora", "faccionAnterior"];

/// Un hecho ocurrido (crónica y avisos), no el cambio de estado: ese viaja en las entidades.
///
/// **Quién lo oye** (contrato 05 §8, 4H T5) lo dicen `heroes`, `facciones`, `asentamientos` y `publico`, que se completan al emitirlo ([`EventoNucleo::completar`], con el estado de ese instante: una
/// columna que se disuelve en la misma transición sigue nombrando a sus héroes): los héroes de las columnas que nombra (en `ejercitos` y en la clave `ejercito` de `datos`) y los de las claves `heroe` y
/// `lider`, y las Facciones dueñas de sus plazas y las de las claves de Facción de `datos`. Un hecho sin nadie a quien contárselo solo lo oye la administración; los de todos (`publico`) son solo los que no revelan nada que oculte la niebla.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EventoNucleo {
    /// `familia.nombre`, como `ejercito.llega`.
    pub codigo: Cow<'static, str>,
    pub en: Instante,
    /// Columnas implicadas: sus participantes lo oyen.
    pub ejercitos: Vec<u64>,
    /// Plazas a las que se atribuye: lo oyen su Facción y quien está dentro.
    pub asentamientos: Vec<u64>,
    pub punto: Option<Punto>,
    pub datos: Vec<(&'static str, i64)>,
    /// Los datos que no son un entero suelto (textos y listas).
    pub valores: Vec<(&'static str, Dato)>,
    /// Los héroes nombrados (ordenados, sin repetir): lo oyen aunque no vean la plaza.
    pub heroes: Vec<u64>,
    /// Las Facciones que lo oyen enteras (ordenadas, sin repetir).
    pub facciones: Vec<u32>,
    /// Lo oyen todos los jugadores: solo los hechos públicos (la crónica, la reposición de los mercados), que no nombran a nadie ni dicen dónde.
    pub publico: bool,
}

impl EventoNucleo {
    /// Un hecho con sus datos enteros y sin nadie más a quien contárselo que lo que se le añada.
    pub fn nuevo(codigo: impl Into<Cow<'static, str>>, en: Instante, datos: Vec<(&'static str, i64)>) -> Self {
        EventoNucleo { codigo: codigo.into(), en, datos, ..Default::default() }
    }

    /// El dato entero `clave`, si lo lleva.
    pub fn dato(&self, clave: &str) -> Option<i64> {
        self.datos.iter().find(|(k, _)| *k == clave).map(|&(_, v)| v)
    }

    /// Completa a quién se cuenta con el estado del instante en que ocurre: los participantes de sus columnas y los héroes que nombran sus datos, que existan; las Facciones dueñas de sus plazas (también
    /// la de una plaza que acaba de caer en ruinas en la misma transición, `arruinadas`) y las que nombran sus datos (no la «sin bandera» de los bandidos).
    pub(crate) fn completar(&mut self, e: &Estado, arruinadas: &[(u64, u32)]) {
        let columna = self.dato(NOMBRA_COLUMNA).map(|c| c as u64);
        let participantes = self.ejercitos.iter().chain(&columna).filter_map(|id| e.ejercitos.get(id)).flat_map(|x| x.columna.participantes.iter().map(|p| p.heroe));
        let nombrados = self.datos.iter().filter(|(k, _)| NOMBRAN_HEROE.contains(k)).map(|&(_, v)| v as u64);
        let heroes: Vec<u64> = participantes.chain(nombrados).filter(|h| e.militar.heroes.contains_key(h)).collect();
        self.heroes.extend(heroes);
        self.heroes.sort_unstable();
        self.heroes.dedup();
        let duena = |p: &u64| e.asentamientos.get(p).map(|a| a.faccion).or_else(|| arruinadas.iter().find(|(x, _)| x == p).map(|&(_, f)| f));
        let duenas = self.asentamientos.iter().filter_map(duena);
        let nombradas = self.datos.iter().filter(|(k, _)| NOMBRAN_FACCION.contains(k)).filter_map(|&(_, v)| u32::try_from(v).ok());
        let facciones: Vec<u32> = duenas.chain(nombradas).filter(|&f| f != SIN_BANDERA).collect();
        self.facciones.extend(facciones);
        self.facciones.sort_unstable();
        self.facciones.dedup();
    }
}

/// La clase de una entidad con identidad propia en el contrato 05 (las que un cambio de estado puede tocar). Los ids son los del núcleo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Clase {
    Ejercito,
    Asentamiento,
    /// Lo que cambia del interior de una plaza sin cambiar su ficha (id de la plaza): quién y qué hay dentro (los héroes presentes, los residentes, la guarnición, las caravanas aparcadas y la flota). Solo lo lee
    /// `ASENTAMIENTO`, así que no mueve la ficha de `FACCION` ni los derechos. Solo se marca si hay sesiones (`Nucleo::seguir_pertenencias`) y siempre dentro de una versión que ya se cierra por otra razón (un héroe o una
    /// caravana tocados). **No lo marca el paso de minuto**: lo que este cambia en la plaza (almacén, población, medidor, nutrición, tendencia, almacén local de sus pueblos) lleva su propia secuencia por plaza,
    /// `Nucleo::version_interior`, y no sube la versión del mundo.
    Interior,
    /// La Facción (5B: la entidad, con sus ciudadanos, solicitudes, Rey y Embajador), su nivel, reputación, tecnologías y relaciones.
    Faccion,
    Heroe,
    /// Las escuadras de un héroe tocado se dan por tocadas (viajan con él).
    Escuadra,
    Caravana,
    Acuerdo,
    OrdenMercado,
    Pueblo,
    Avanzada,
    /// Campamento de mercenarios (su índice del artefacto de mundo).
    Campamento,
    Bandidos,
    Convocatoria,
    Batalla,
    /// Una relación entre dos Facciones (`Estado::politica.relaciones`, 5D): su id es el de la relación (`rel-N`), que sale del contador común; un mismo par tiene varias a lo largo del tiempo.
    Relacion,
    /// Un título de prestigio (5F): su id es su posición en `politica::titulos::TituloId::TODOS`. Público: va a `VISTA` y a `ADMIN`.
    Titulo,
    /// Una propuesta pendiente entre dos Facciones (5H; relación, anexión o fusión, `Estado::politica.propuestas`): su id es el de la propuesta (`prop-N`). Va a `FACCION` de las dos y a `ADMIN`.
    Propuesta,
    /// Un Aeda residente (6G; `Estado::residentes`): su id es el N de `aeda-rN`. Va a `FACCION` de la dueña de su plaza y a `ADMIN`.
    Residente,
    /// La parte pública del estado de tecnología del mundo (6G; id 0): la Era, los logros, las descubridoras y lo cantado. Va a `HEROE` de todos (es pública) y a `ADMIN`; sus contadores no
    /// se marcan (los cambia el paso de minuto): `ADMIN` los mira en cada reparto.
    Tecnologia,
    /// Un grupo de héroes (`Estado::grupos`): su id es el de `grupo-N`. Va a `HEROE` de cada miembro.
    Grupo,
}

impl Clase {
    pub const TODAS: [Clase; 21] = [
        Clase::Ejercito,
        Clase::Asentamiento,
        Clase::Interior,
        Clase::Faccion,
        Clase::Heroe,
        Clase::Escuadra,
        Clase::Caravana,
        Clase::Acuerdo,
        Clase::OrdenMercado,
        Clase::Pueblo,
        Clase::Avanzada,
        Clase::Campamento,
        Clase::Bandidos,
        Clase::Convocatoria,
        Clase::Batalla,
        Clase::Relacion,
        Clase::Titulo,
        Clase::Propuesta,
        Clase::Residente,
        Clase::Tecnologia,
        Clase::Grupo,
    ];
}

/// Las entidades cuyo estado cambió en una versión, por clase. Al cerrar la versión cada lista queda ordenada y sin repetir.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tocados([Vec<u64>; 21]);

impl Tocados {
    pub fn marcar(&mut self, clase: Clase, id: u64) {
        self.0[clase as usize].push(id);
    }
    pub fn de(&self, clase: Clase) -> &[u64] {
        &self.0[clase as usize]
    }
    pub fn esta_vacio(&self) -> bool {
        self.0.iter().all(Vec::is_empty)
    }
    /// Ordena y quita los repetidos de cada lista.
    pub(crate) fn cerrar(&mut self) {
        for ids in &mut self.0 {
            ids.sort_unstable();
            ids.dedup();
        }
    }
    pub fn contiene(&self, clase: Clase, id: u64) -> bool {
        self.de(clase).contains(&id)
    }
}

/// A qué ámbitos pertenece una entidad al cerrarse una versión y de cuáles salió (4H, T3b): es lo que dice **quién recibe qué**. Solo entran las entidades que viajan a los ámbitos de
/// un jugador (`HEROE`, `FACCION`, `ASENTAMIENTO` y `BATALLA`; la `VISTA` la decide la niebla, no el registro) y solo las tocadas en la versión o las que cambiaron de ámbito sin que nadie las tocara (los pueblos de una plaza
/// que cambia de dueño). `quitan` son los ámbitos que tenían la entidad antes y ya no (porque desapareció o porque dejó de ser suya): reciben un `QUITA`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pertenencia {
    pub clase: Clase,
    pub id: u64,
    pub ahora: Vec<Ambito>,
    pub quitan: Vec<Ambito>,
}

/// Registro de cambios de una versión: lo que alimenta `Delta` y `Foto`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CambioVersion {
    pub version: u64,
    pub en: Instante,
    /// Las entidades cuyo estado cambió, por clase (ordenadas, sin repetir).
    pub tocados: Tocados,
    /// A qué ámbitos de jugador pertenece cada entidad que viaja a ellos y de cuáles salió, por clase e id.
    pub pertenencias: Vec<Pertenencia>,
    pub eventos: Vec<EventoNucleo>,
}

#[derive(Clone)]
pub struct Estado {
    pub reglas: Reglas,
    /// Hash del artefacto de mundo con el que se calcularon las rutas: reproducir sobre otro mundo no tiene sentido.
    pub mundo_hash: String,
    /// Semilla original de la partida, independiente del estado actual del generador.
    pub semilla: u64,
    pub(crate) id_partida: String,
    pub(crate) hash_relieve: String,
    pub version: u64,
    pub ahora: Instante,
    pub factor_milesimas: u32,
    pub pausado: bool,
    pub rng: Rng,
    pub siguiente_id: u64,
    pub ejercitos: BTreeMap<u64, Ejercito>,
    pub asentamientos: BTreeMap<u64, Asentamiento>,
    /// Parcela de bosque (índice del artefacto) → asentamiento que la explota.
    pub parcelas_ocupadas: BTreeMap<u32, u64>,
    /// Nodo de piedra o mineral (índice de `economia::Mapa::nodos`) → asentamiento que lo explota (con un edificio o con un pueblo
    /// extractor). Se reconstruye de las fuentes de los edificios y de los pueblos, igual que `parcelas_ocupadas` de las parcelas.
    pub nodos_reclamados: BTreeMap<u32, u64>,
    /// Stock de los nodos que alguien ha tocado (los demás tienen su cantidad inicial).
    pub yacimientos: BTreeMap<u32, StockNodo>,
    /// Pares de plazas `(menor id, mayor id)` de Facciones distintas cuyas zonas ya se han tocado (nunca se separan).
    pub contactos: BTreeSet<(u64, u64)>,
    /// Trueques, órdenes de mercado, flota de caravanas y reputación entre Facciones (Comercio_Caravanas §2).
    pub comercio: EstadoComercio,
    /// Héroes con sus escuadras y reclutas de los campamentos (Heroe_Y_Tropa, Campamentos_Mercenarios).
    pub militar: EstadoMilitar,
    /// La tecnología del mundo (6B, Tecnologia_Aedas §1): la Era, los contadores y los logros, las descubridoras y las tecnologías de cada Facción.
    pub tecnologia: tecnologia::EstadoTecnologia,
    /// Cuándo vence la cita de la Era que está en la cola (`Carga::Era`), si hay una: se arma como el plazo de los títulos, al pasar algo en el mundo con alguna Facción.
    pub era_en: Option<Instante>,
    /// Los Aedas itinerantes (6D, Tecnologia_Aedas §6.2), por su número: el de `aeda-N` es su posición más uno. Nunca se eliminan.
    pub aedas: Vec<tecnologia::itinerantes::AedaItinerante>,
    /// Los Aedas residentes y sus épicas (6E, Tecnologia_Aedas §7): quiénes viven en cada plaza, desde cuándo espera cada una con cupo libre y las épicas cumplidas por Facción.
    pub residentes: tecnologia::Residentes,
    /// El instante de la cita de llegada que está en la cola para cada plaza que espera (`Carga::Residentes`, generación de `entidad_residentes`).
    pub residentes_citas: BTreeMap<u64, Instante>,
    /// Campamentos de bandidos, guarnición de serie de los pueblos y rendimientos de lo que se destruye (Combate, Generacion_Del_Mundo §13).
    pub combate: EstadoCombate,
    /// Las batallas de Unity abiertas y las cerradas recientes (Batalla_Unity_Ciclo §3).
    pub batallas: EstadoBatallas,
    /// Lo que cada Facción ha explorado y recuerda de lo ajeno (Niebla_De_Guerra §2, §4).
    pub memoria: Memoria,
    /// Las Facciones como entidad, con su índice de ciudadanía, y (desde 5D y 5F) sus relaciones y propuestas (Diplomacia_Facciones; crate `politica`).
    pub politica: politica::Politica,
    /// Las Caravanas de Fundación y el fondo de refundación de los campamentos (Fundacion_Y_Refundacion; 5G-b).
    pub fundacion: EstadoFundacion,
    /// Cuándo vence el plazo de los títulos que está en la cola (`Carga::Titulos`, 5F), si hay uno: se arma al pasar algo en el mundo y no se repite solo.
    pub titulos_en: Option<Instante>,
    /// La tabla de precios de mercado vigente (Comercio_Caravanas §3.1): se calcula al armar su plazo por primera vez y se rehace cada minuto mientras pase algo en el mundo.
    /// `None` hasta entonces: quien la necesite la calcula con lo de ahora.
    pub precios: Option<comercio::precio::TablaPrecios>,
    /// Cuándo vence el plazo de la tabla de precios que está en la cola (`Carga::Precios`), si hay uno: se arma como el de los títulos, al pasar algo en el mundo.
    pub precios_en: Option<Instante>,
    /// Pasó algo en el mundo con el plazo de la tabla pendiente: al vencer, se rearma.
    pub precios_rearmar: bool,
    /// Las misiones de cada dueño (mecánica 49, Misiones §2; BAN46).
    pub misiones: crate::misiones::EstadoMisiones,
    /// La participación de cada héroe en cada plaza (mecánica 54, Participacion §2; BAN49).
    pub participacion: crate::participacion::EstadoParticipacion,
    /// El catálogo vigente de las misiones recurrentes y el tablón de cada plaza y cada Facción (mecánica 55, Misiones_Recurrentes; BAN50).
    pub recurrentes: crate::recurrentes::EstadoRecurrentes,
    /// Las ofertas del tablón, los contratos, las fichas de progresión, las esperas tras un despido y lo que aún se puede valorar (Mercenarios_Por_Contrato; BAN54).
    pub contratos: mercenarios::EstadoContratos,
    /// Los amigos, las solicitudes de amistad y los bloqueados de cada héroe (Grupos_Y_Chat §5).
    pub social: crate::social::EstadoSocial,
    /// Los pares `(Facción que ve, Facción vista)` que ya tuvieron su primer contacto (`vision.contacto`, Niebla_De_Guerra §3): lo lleva la visión muestreada
    /// (`espacial::GeneradorVision`) y va en la foto, para que un reinicio no repita contactos (BAN71).
    pub contactos_vision: BTreeSet<(u32, u32)>,
    /// Los grupos de héroes con sus invitaciones y solicitudes (Grupos_Y_Chat §3).
    pub grupos: crate::grupos::EstadoGrupos,
    pub generaciones: Generaciones,
    pub cola: Cola<Carga>,
    /// De cada actor, sus últimas `peticion_id` aceptadas en orden de llegada, con la versión que produjeron (a lo sumo `Reglas::limite_idempotencia`).
    vistos: BTreeMap<String, VecDeque<Recordada>>,
}

impl Estado {
    pub fn nuevo(reglas: Reglas, mundo_hash: String, semilla: u64, ahora: Instante) -> Self {
        let mut comercio = EstadoComercio::default();
        comercio.mercenarios.mercado = comercio::mercenarios::MercadoMercenario::nuevo(&reglas.economia.comercio.mercenarios, ahora);
        let tecnologia = tecnologia::EstadoTecnologia::nuevo(&reglas.economia.tecnologia, ahora);
        let recurrentes = crate::recurrentes::EstadoRecurrentes::nuevo(reglas.economia.recurrentes.clone(), ahora);
        let misiones = crate::misiones::EstadoMisiones { catalogo: reglas.economia.misiones.clone(), ..Default::default() };
        Self {
            reglas,
            id_partida: format!("{mundo_hash}:{semilla}"),
            semilla,
            hash_relieve: String::new(),
            mundo_hash,
            version: 0,
            ahora,
            factor_milesimas: 1000,
            pausado: false,
            rng: Rng::derivado(semilla, "nucleo"),
            siguiente_id: 1,
            ejercitos: BTreeMap::new(),
            asentamientos: BTreeMap::new(),
            parcelas_ocupadas: BTreeMap::new(),
            nodos_reclamados: BTreeMap::new(),
            yacimientos: BTreeMap::new(),
            contactos: BTreeSet::new(),
            comercio,
            militar: EstadoMilitar::default(),
            tecnologia,
            era_en: None,
            aedas: Vec::new(),
            residentes: tecnologia::Residentes::default(),
            residentes_citas: BTreeMap::new(),
            combate: EstadoCombate::default(),
            batallas: EstadoBatallas::default(),
            memoria: Memoria::default(),
            politica: politica::Politica::default(),
            fundacion: EstadoFundacion::default(),
            titulos_en: None,
            precios: None,
            precios_en: None,
            precios_rearmar: false,
            misiones,
            participacion: Default::default(),
            recurrentes,
            contratos: Default::default(),
            social: Default::default(),
            contactos_vision: BTreeSet::new(),
            grupos: Default::default(),
            generaciones: Generaciones::nuevas(),
            cola: Cola::nueva(),
            vistos: BTreeMap::new(),
        }
    }

    /// ¿Tiene la Facción **adoptada** esa tecnología (por su id de cadena)? Las de arranque las tiene toda Facción desde que nace (Tecnologia_Aedas §4.1: es lo que miran las cuatro puertas).
    pub fn tiene_tecnologia(&self, faccion: u32, tecnologia: &str) -> bool {
        let r = &self.reglas.economia.tecnologia;
        adopta(r, self.tecnologia.de(r, faccion).adoptadas, tecnologia)
    }

    /// La columna de un héroe: aquella en la que va o con la que entró de visita en un lugar ajeno (dentro, fuera del mapa).
    pub fn ejercito_de_heroe(&self, heroe: u64) -> Option<u64> {
        self.militar.heroes.get(&heroe)?.columna
    }

    /// La columna a la que va adjunta la caravana, si puede contestar a su llamada a casa: la caravana va `adjunta` y la columna no está apartada por una batalla.
    pub fn columna_de_llamada(&self, caravana: u64) -> Option<u64> {
        let k = self.comercio.caravana(caravana).filter(|k| k.estado == comercio::caravana::EstadoCaravana::Adjunta)?;
        self.ejercitos.iter().find(|(_, e)| e.caravanas_adjuntas.contains(&k.id) && !e.en_batalla).map(|(&id, _)| id)
    }

    /// La clase de la relación **activa** entre dos Facciones, en cualquier sentido (5D: la de `politica`, con su índice por par: O(log n)).
    pub fn relacion(&self, a: u32, b: u32) -> Option<Relacion> {
        self.politica.relaciones.activa_entre(a, b).map(|r| match r.tipo {
            TipoRelacion::Alianza => Relacion::Alianza,
            TipoRelacion::Vasallaje => Relacion::Vasallaje,
            TipoRelacion::Guerra => Relacion::Guerra,
        })
    }

    /// ¿Comercian las dos Facciones? Misma Facción, acuerdo comercial firmado, alianza o vasallaje (la regla de rutas, encargos y órdenes visibles de las plazas ajenas).
    pub fn comercian(&self, a: u32, b: u32) -> bool {
        self.politica.relaciones.comercian(a, b)
    }

    /// Cómo trata una plaza de la Facción `plaza` a alguien de la Facción `visitante` (sin Facción: neutral): alianza y vasallaje, en cualquier sentido, cuentan igual; la
    /// guerra es «enemiga».
    pub fn trato(&self, plaza: u32, visitante: Option<u32>) -> Trato {
        match visitante {
            Some(f) if f == plaza => Trato::Propia,
            Some(f) => match self.relacion(f, plaza) {
                Some(Relacion::Alianza | Relacion::Vasallaje) => Trato::Aliada,
                Some(Relacion::Guerra) => Trato::Enemiga,
                None => Trato::Neutral,
            },
            None => Trato::Neutral,
        }
    }

    /// ¿Defendería a una plaza de la Facción `plaza` quien es de la Facción `visitante` estando dentro? Solo la misma Facción, los aliados y los vasallos (y la señora)
    /// (neutrales y enemigos nunca, aunque estén dentro).
    pub fn defiende_a(&self, plaza: u32, visitante: Option<u32>) -> bool {
        matches!(self.trato(plaza, visitante), Trato::Propia | Trato::Aliada)
    }

    /// ¿Son aliadas? Solo la alianza: el vasallaje comparte visión pero no es lo que impide perseguir ni atacar (Movimiento_Ejercitos §7). Una columna sin Facción no tiene aliados.
    pub fn aliadas(&self, a: Option<u32>, b: Option<u32>) -> bool {
        a.zip(b).is_some_and(|(a, b)| self.relacion(a, b) == Some(Relacion::Alianza))
    }

    /// Versión que produjo una petición ya aceptada.
    pub fn visto(&self, actor: &str, peticion_id: &str) -> Option<u64> {
        self.vistos.get(actor)?.iter().find(|p| p.id == peticion_id).map(|p| p.version)
    }

    pub(crate) fn duplicada(&self, actor: &str, id: &str) -> Option<crate::comando::Respuesta> {
        let p = self.vistos.get(actor)?.iter().find(|p| p.id == id)?;
        let mut r = crate::comando::Respuesta::duplicada(p.version);
        r.tipo_creadas = p.tipo;
        r.creadas.clone_from(&p.creadas);
        Some(r)
    }

    pub(crate) fn recordar(&mut self, actor: &str, id: &str, version: u64, tipo: Option<crate::comando::TipoCreado>, creadas: Vec<u64>) {
        let suyas = self.vistos.entry(actor.to_owned()).or_default();
        suyas.push_back(Recordada { id: id.into(), version, tipo, creadas });
        while suyas.len() > self.reglas.limite_idempotencia {
            suyas.pop_front();
        }
    }

    pub(crate) fn cabecera(&self, w: &mut Escritor) {
        w.0.extend_from_slice(MAGIA);
        w.texto(&self.mundo_hash);
        let r = &self.reglas;
        w.u32(r.viveres_bajos_pct);
        w.u64(r.limite_idempotencia as u64);
        w.bool(r.batallas_en_unity);
        let t = &r.territorio;
        w.i64(t.radio_inicial);
        w.u32(t.techos.len() as u32);
        t.techos.iter().for_each(|&x| w.i64(x));
        w.i64(t.crecimiento_por_edificio);
        w.i64(t.separacion_plazas);
        w.i64(t.exclusion_campamento);
        w.i64(t.distancia_nodo);
        w.texto(r.economia.huella());
        w.u64(self.semilla);
        w.texto(&self.id_partida);
        w.texto(&self.hash_relieve);
    }

    /// Estado canónico en bytes: orden fijo (ejércitos por id, cola por `(instante, prioridad, secuencia)`), solo eventos
    /// vigentes (los invalidados que aún no salieron de la cola no son estado: depende de cuándo se descartaron).
    pub fn serializar(&self) -> Vec<u8> {
        let mut w = Escritor::default();
        self.cabecera(&mut w);
        w.u64(self.version);
        w.i64(self.ahora);
        w.u32(self.factor_milesimas);
        w.bool(self.pausado);
        w.u64(self.rng.estado());
        w.u64(self.siguiente_id);

        w.u64(self.ejercitos.len() as u64);
        for e in self.ejercitos.values() {
            codec_columna::escribir(&mut w, e);
        }

        w.u64(self.asentamientos.len() as u64);
        for a in self.asentamientos.values() {
            w.u64(a.id);
            w.u32(a.faccion);
            w.punto(a.posicion);
            w.i64(a.fundado_en);
            w.i64(a.radio);
            w.u32(a.parcelas.len() as u32);
            a.parcelas.iter().for_each(|&p| w.u32(p));
            w.u64(a.version);
            codec_economia::escribir(&mut w, &a.economia);
            codec_ciudad::escribir(&mut w, a.urbe.ciudad());
            w.opt_i64(a.protegida_hasta);
            w.opt_i64(a.conquistada_hasta);
            w.opt_i64(a.ocupada_hasta);
            w.opt_u64(a.puerta.cerrada_a.map(|g| u64::from(g.bits())));
            w.u64(a.puerta.vetados.len() as u64);
            a.puerta.vetados.iter().for_each(|&h| w.u64(h));
            politica::CARGOS.iter().for_each(|&c| w.opt_u64(a.cargos.titular(c)));
            w.texto(&a.nombre);
            w.opt_u64(a.capital_de.map(u64::from));
            w.i64(a.de_la_faccion_desde);
            w.i64(a.resto_tributo);
            w.bool(a.permite_reabastecer_aliados);
            w.bool(a.almacen_cerrado_a_ciudadanos);
            w.bool(a.reclutamiento_cerrado_a_ciudadanos);
            w.u64(a.fundadores.len() as u64);
            a.fundadores.iter().for_each(|&h| w.u64(h));
            let Forja { aliados, neutrales, enemigos, fondo } = &a.forja;
            for g in [aliados, neutrales, enemigos] {
                w.bool(g.abierta);
                w.u32(g.recargo_pct);
            }
            w.i64(*fondo);
            w.u8(a.estilo.era);
            w.u8(a.estilo.grado);
        }
        w.u64(self.yacimientos.len() as u64);
        for (&nodo, st) in &self.yacimientos {
            w.u32(nodo);
            w.i64(st.stock);
            w.opt_i64(st.vacio_desde);
        }
        w.u64(self.contactos.len() as u64);
        for &(a, b) in &self.contactos {
            w.u64(a);
            w.u64(b);
        }
        codec_comercio::escribir(&mut w, &self.comercio);
        codec_militar::escribir(&mut w, &self.militar);
        codec_combate::escribir(&mut w, &self.combate);
        codec_batallas::escribir(&mut w, &self.batallas);
        memoria::escribir(&mut w, &self.memoria);
        codec_politica::escribir(&mut w, &self.politica);
        estado_fundacion::escribir(&mut w, &self.fundacion);
        w.opt_i64(self.titulos_en);
        codec_tecnologia::escribir(&mut w, &self.tecnologia);
        w.opt_i64(self.era_en);
        codec_tecnologia::escribir_aedas(&mut w, &self.aedas);
        codec_tecnologia::escribir_residentes(&mut w, &self.residentes, &self.residentes_citas);
        w.opt_i64(self.precios_en);
        w.u8(u8::from(self.precios_rearmar));
        match &self.precios {
            None => w.u8(0),
            Some(tabla) => {
                w.u8(1);
                let filas: Vec<_> = tabla.iter().collect();
                w.u64(filas.len() as u64);
                for (r, p) in filas {
                    w.u8(codec_economia::recurso_a_u8(r));
                    w.i64(p);
                }
            }
        }
        let forzadas: Vec<u64> = self.ejercitos.values().filter(|e| e.columna.forzada).map(|e| e.id).collect();
        w.u64(forzadas.len() as u64);
        for id in forzadas {
            w.u64(id);
        }
        crate::misiones::escribir(&mut w, &self.misiones);
        crate::participacion::escribir(&mut w, &self.participacion);
        crate::recurrentes::escribir(&mut w, &self.recurrentes);
        crate::codec_contratos::escribir(&mut w, &self.contratos);
        w.u64(self.contactos_vision.len() as u64);
        for &(a, b) in &self.contactos_vision {
            w.u32(a);
            w.u32(b);
        }
        crate::grupos::escribir(&mut w, &self.grupos);
        crate::social::escribir(&mut w, &self.social);

        let gens = self.generaciones.volcar();
        w.u64(gens.len() as u64);
        for (id, g) in gens {
            w.u64(id);
            w.u32(g);
        }

        let eventos: Vec<_> = self.cola.volcar().into_iter().filter(|e| self.generaciones.es_vigente(e.clave)).collect();
        w.u64(self.cola.siguiente_secuencia());
        w.u64(eventos.len() as u64);
        for e in &eventos {
            w.i64(e.instante);
            w.u8(e.prioridad);
            w.u64(e.secuencia);
            w.u64(e.clave.entidad);
            w.u32(e.clave.generacion);
            match &e.carga {
                Carga::Llegada => w.u8(0),
                Carga::Umbral(v) => {
                    w.u8(1);
                    w.i64(*v);
                }
                Carga::Minuto => w.u8(3),
                Carga::FinDeObras => w.u8(11),
                Carga::CaducaPolitica => w.u8(12),
                Carga::Comercio { suceso, aplazos } => {
                    w.u8(4);
                    w.u8(suceso.a_u8());
                    w.u8(*aplazos);
                }
                Carga::Reputacion(c) => {
                    w.u8(5);
                    w.u8(c.a_u8());
                }
                Carga::SalidaDelMundo => w.u8(6),
                Carga::Militar(s) => {
                    w.u8(7);
                    s.escribir(&mut w);
                }
                Carga::Encuentro { otra, otra_generacion } => {
                    w.u8(8);
                    w.u64(*otra);
                    w.u32(*otra_generacion);
                }
                Carga::Combate(s) => {
                    w.u8(9);
                    s.escribir(&mut w);
                }
                Carga::Batalla(s) => {
                    w.u8(10);
                    s.escribir(&mut w);
                }
                Carga::Fundacion(s) => w.u8(match s {
                    SucesoFundacion::Caduca => 13,
                    SucesoFundacion::Llega => 14,
                }),
                Carga::Titulos => w.u8(15),
                Carga::Precios => w.u8(23),
                Carga::Tablon => w.u8(24),
                Carga::Era => w.u8(16),
                Carga::Tecnologia(SucesoTecnologia::Conocimiento) => w.u8(17),
                Carga::Tecnologia(SucesoTecnologia::Campamento) => w.u8(18),
                Carga::Aeda => w.u8(19),
                Carga::Residentes => w.u8(22),
                Carga::Contrato(c) => {
                    w.u8(25);
                    w.u8(match c {
                        SucesoContrato::Vence => 0,
                        SucesoContrato::VenceOrden => 1,
                        SucesoContrato::Leal => 2,
                        SucesoContrato::VenceCesion => 3,
                        SucesoContrato::Aviso => 4,
                        SucesoContrato::Volver => 5,
                        SucesoContrato::Conducta => 6,
                        SucesoContrato::Seguir => 7,
                        SucesoContrato::VenceEleccion => 8,
                    });
                }
                Carga::Externa { generador, tipo, a, b } => {
                    w.u8(2);
                    w.u16(*generador);
                    w.u16(*tipo);
                    w.u64(*a);
                    w.u64(*b);
                }
            }
        }

        w.u64(self.vistos.len() as u64);
        for (actor, suyas) in &self.vistos {
            w.texto(actor);
            w.u64(suyas.len() as u64);
            for p in suyas { p.escribir(&mut w); }
        }
        w.0
    }

    pub fn hash(&self) -> [u8; 32] {
        Sha256::digest(self.serializar()).into()
    }

    fn leer_cabecera(r: &mut Lector<'_>, reglas: &Reglas, mundo_hash: &str, inicio: Instante) -> Result<Self, ErrorFormato> {
        // La cabecera es de 5 bytes (`BAN92`). Solo se lee el formato vigente: una partida de un formato anterior no se migra (la partida es nueva).
        let (magia, formato) = (r.magia()?, r.u8()?);
        if magia != MAGIA[..4] || formato != MAGIA[4] {
            return Err(ErrorFormato(if magia.starts_with(b"BAN") { "foto de un formato que no es el vigente (BAN92): ya no se admite, se requiere partida nueva" } else { "no es un estado del núcleo" }));
        }
        if r.texto()? != mundo_hash {
            return Err(ErrorFormato("la partida es de otro mundo (hash del artefacto distinto)"));
        }
        let guardadas = Reglas {
            viveres_bajos_pct: r.u32()?,
            limite_idempotencia: r.u64()? as usize,
            batallas_en_unity: r.bool()?,
            territorio: {
                let radio_inicial = r.i64()?;
                let mut techos = Vec::new();
                for _ in 0..r.u32()? {
                    techos.push(r.i64()?);
                }
                let (crecimiento_por_edificio, separacion_plazas, exclusion_campamento, distancia_nodo) = (r.i64()?, r.i64()?, r.i64()?, r.i64()?);
                ReglasTerritorio { radio_inicial, techos, crecimiento_por_edificio, separacion_plazas, exclusion_campamento, distancia_nodo }
            },
            economia: {
                let huella = r.texto()?;
                if huella != reglas.economia.huella() {
                    return Err(ErrorFormato("las reglas de economía de la partida no son las del documento incrustado (huella distinta)"));
                }
                reglas.economia.clone()
            },
        };
        if guardadas.batallas_en_unity != reglas.batallas_en_unity {
            return Err(ErrorFormato(if guardadas.batallas_en_unity {
                "la partida se creó con las batallas en Unity y se arranca con números (BRONZEAGE_BATALLAS_EN_UNITY): es una regla de la partida, no se cambia"
            } else {
                "la partida se creó con las batallas con números y se arranca en Unity (BRONZEAGE_BATALLAS_EN_UNITY): es una regla de la partida, no se cambia"
            }));
        }
        if &guardadas != reglas {
            return Err(ErrorFormato("las reglas de la partida no coinciden con las pedidas"));
        }
        let mut s = Estado::nuevo(guardadas, mundo_hash.to_owned(), r.u64()?, inicio);
        s.id_partida = r.texto()?;
        s.hash_relieve = r.texto()?;
        Ok(s)
    }

    pub(crate) fn desde_inicio(bytes: &[u8], reglas: &Reglas, mundo_hash: &str, inicio: Instante) -> Result<Self, ErrorFormato> {
        if !bytes.starts_with(MAGIA) {
            return Err(ErrorFormato("registro sin cabecera BAN92: se requiere partida nueva"));
        }
        let mut r = Lector::nuevo(bytes);
        let s = Self::leer_cabecera(&mut r, reglas, mundo_hash, inicio)?;
        if r.i64()? != inicio {
            return Err(ErrorFormato("instante inicial distinto"));
        }
        r.fin()?;
        Ok(s)
    }

    /// Inversa de [`Estado::serializar`]. Falla si las reglas o el mundo de la foto no son los que se piden.
    pub fn deserializar(bytes: &[u8], reglas: &Reglas, mundo_hash: &str) -> Result<Estado, ErrorFormato> {
        let mut r = Lector::nuevo(bytes);
        let mut s = Self::leer_cabecera(&mut r, reglas, mundo_hash, 0)?;
        s.version = r.u64()?;
        s.ahora = r.i64()?;
        s.factor_milesimas = r.u32()?;
        s.pausado = r.bool()?;
        s.rng = Rng::nuevo(r.u64()?);
        s.siguiente_id = r.u64()?;

        for _ in 0..r.cuenta()? {
            let e = codec_columna::leer(&mut r)?;
            s.ejercitos.insert(e.id, e);
        }

        for _ in 0..r.cuenta()? {
            let (id, faccion, posicion, fundado_en) = (r.u64()?, r.u32()?, r.punto()?, r.i64()?);
            let radio = r.i64()?;
            let mut parcelas = BTreeSet::new();
            for _ in 0..r.u32()? {
                let p = r.u32()?;
                s.parcelas_ocupadas.insert(p, id);
                parcelas.insert(p);
            }
            let version = r.u64()?;
            let economia = codec_economia::leer(&mut r)?;
            let urbe = Urbe::desde_ciudad(codec_ciudad::leer(&mut r, asentamiento::recintos::proyeccion(&economia.recintos))?);
            let (protegida_hasta, conquistada_hasta, ocupada_hasta) = (r.opt_i64()?, r.opt_i64()?, r.opt_i64()?);
            let cerrada_a = r.opt_u64()?.map(|b| politica::Grupos::desde_bits(b as u8));
            let mut vetados = BTreeSet::new();
            for _ in 0..r.cuenta()? {
                vetados.insert(r.u64()?);
            }
            let puerta = Puerta { cerrada_a, vetados };
            let mut cargos = Cargos::default();
            for c in politica::CARGOS {
                cargos.fijar(c, r.opt_u64()?);
            }
            let (nombre, capital_de, de_la_faccion_desde) = (r.texto()?, r.opt_u64()?.map(|f| f as u32), r.i64()?);
            let (resto_tributo, permite_reabastecer_aliados) = (r.i64()?, r.bool()?);
            let (almacen_cerrado_a_ciudadanos, reclutamiento_cerrado_a_ciudadanos) = (r.bool()?, r.bool()?);
            let fundadores = (0..r.cuenta()?).map(|_| r.u64()).collect::<Result<Vec<_>, _>>()?;
            let mut apertura = || -> Result<AperturaForja, ErrorFormato> { Ok(AperturaForja { abierta: r.bool()?, recargo_pct: r.u32()? }) };
            let (aliados, neutrales, enemigos) = (apertura()?, apertura()?, apertura()?);
            let forja = Forja { aliados, neutrales, enemigos, fondo: r.i64()? };
            let estilo = tecnologia::estilo::Estilo { era: r.u8()?, grado: r.u8()? };
            if !estilo.valido(&reglas.economia.tecnologia) {
                return Err(ErrorFormato("estilo de época de una plaza imposible"));
            }
            for n in economia.pueblos.iter().filter_map(|p| p.nodo()) {
                s.nodos_reclamados.insert(n, id);
            }
            s.asentamientos.insert(id, Asentamiento { id, faccion, posicion, fundado_en, radio, parcelas, version, economia, urbe, protegida_hasta, conquistada_hasta, ocupada_hasta, puerta, cargos, nombre, capital_de, de_la_faccion_desde, resto_tributo, permite_reabastecer_aliados, almacen_cerrado_a_ciudadanos, reclutamiento_cerrado_a_ciudadanos, fundadores, forja, estilo });
        }
        for _ in 0..r.cuenta()? {
            let nodo = r.u32()?;
            s.yacimientos.insert(nodo, StockNodo { stock: r.i64()?, vacio_desde: r.opt_i64()? });
        }
        for _ in 0..r.cuenta()? {
            s.contactos.insert((r.u64()?, r.u64()?));
        }
        s.comercio = codec_comercio::leer(&mut r, &s.reglas.economia.comercio)?;
        s.militar = codec_militar::leer(&mut r)?;
        s.combate = codec_combate::leer(&mut r)?;
        s.batallas = codec_batallas::leer(&mut r)?;
        s.memoria = memoria::leer(&mut r)?;
        s.politica = codec_politica::leer(&mut r)?;
        s.fundacion = estado_fundacion::leer(&mut r)?;
        s.titulos_en = r.opt_i64()?;
        s.tecnologia = codec_tecnologia::leer(&mut r)?;
        s.era_en = r.opt_i64()?;
        s.aedas = codec_tecnologia::leer_aedas(&mut r)?;
        (s.residentes, s.residentes_citas) = codec_tecnologia::leer_residentes(&mut r)?;
        s.precios_en = r.opt_i64()?;
        s.precios_rearmar = r.u8()? != 0;
        s.precios = match r.u8()? {
            0 => None,
            1 => {
                let mut filas = std::collections::BTreeMap::new();
                for _ in 0..r.cuenta()? {
                    filas.insert(codec_economia::recurso_de_u8(r.u8()?)?, r.i64()?);
                }
                Some(comercio::precio::TablaPrecios::desde(filas))
            }
            _ => return Err(ErrorFormato("tabla de precios mal formada")),
        };
        for _ in 0..r.cuenta()? {
            let id = r.u64()?;
            s.ejercitos.get_mut(&id).ok_or(ErrorFormato("marcha forzada de una columna que no está"))?.columna.forzada = true;
        }
        s.misiones = crate::misiones::leer(&mut r, &s.reglas.economia.militar)?;
        s.participacion = crate::participacion::leer(&mut r)?;
        s.recurrentes = crate::recurrentes::leer(&mut r, &s.reglas.economia.militar)?;
        s.contratos = crate::codec_contratos::leer(&mut r)?;
        for _ in 0..r.cuenta()? {
            s.contactos_vision.insert((r.u32()?, r.u32()?));
        }
        s.grupos = crate::grupos::leer(&mut r)?;
        s.social = crate::social::leer(&mut r)?;

        let mut gens = Vec::new();
        for _ in 0..r.cuenta()? {
            gens.push((r.u64()?, r.u32()?));
        }
        s.generaciones = Generaciones::restaurar(gens);

        let siguiente_secuencia = r.u64()?;
        let mut eventos = Vec::new();
        for _ in 0..r.cuenta()? {
            let (instante, prioridad, secuencia) = (r.i64()?, r.u8()?, r.u64()?);
            let clave = Clave { entidad: r.u64()?, generacion: r.u32()? };
            let carga = match r.u8()? {
                0 => Carga::Llegada,
                1 => Carga::Umbral(r.i64()?),
                3 => Carga::Minuto,
                11 => Carga::FinDeObras,
                12 => Carga::CaducaPolitica,
                4 => Carga::Comercio { suceso: SucesoComercio::de_u8(r.u8()?).ok_or(ErrorFormato("suceso de comercio desconocido"))?, aplazos: r.u8()? },
                5 => Carga::Reputacion(CitaReputacion::de_u8(r.u8()?).ok_or(ErrorFormato("cita de reputación desconocida"))?),
                6 => Carga::SalidaDelMundo,
                7 => Carga::Militar(SucesoMilitar::leer(&mut r)?),
                8 => Carga::Encuentro { otra: r.u64()?, otra_generacion: r.u32()? },
                9 => Carga::Combate(SucesoCombate::leer(&mut r)?),
                10 => Carga::Batalla(SucesoBatalla::leer(&mut r)?),
                13 => Carga::Fundacion(SucesoFundacion::Caduca),
                14 => Carga::Fundacion(SucesoFundacion::Llega),
                15 => Carga::Titulos,
                23 => Carga::Precios,
                24 => Carga::Tablon,
                16 => Carga::Era,
                17 => Carga::Tecnologia(SucesoTecnologia::Conocimiento),
                18 => Carga::Tecnologia(SucesoTecnologia::Campamento),
                19 => Carga::Aeda,
                22 => Carga::Residentes,
                25 => Carga::Contrato(match r.u8()? {
                    0 => SucesoContrato::Vence,
                    1 => SucesoContrato::VenceOrden,
                    2 => SucesoContrato::Leal,
                    3 => SucesoContrato::VenceCesion,
                    4 => SucesoContrato::Aviso,
                    5 => SucesoContrato::Volver,
                    6 => SucesoContrato::Conducta,
                    7 => SucesoContrato::Seguir,
                    8 => SucesoContrato::VenceEleccion,
                    _ => return Err(ErrorFormato("plazo de contrato desconocido")),
                }),
                2 => Carga::Externa { generador: r.u16()?, tipo: r.u16()?, a: r.u64()?, b: r.u64()? },
                _ => return Err(ErrorFormato("tipo de carga desconocido")),
            };
            eventos.push(Evento { instante, prioridad, secuencia, clave, carga });
        }
        s.cola = Cola::restaurar(eventos, siguiente_secuencia);

        for _ in 0..r.cuenta()? {
            let actor = r.texto()?;
            for _ in 0..r.cuenta()? {
                let p = Recordada::leer(&mut r)?;
                s.recordar(&actor, &p.id, p.version, p.tipo, p.creadas);
            }
        }
        r.fin()?;
        Ok(s)
    }
}

#[derive(Clone)]
struct Recordada {
    id: String,
    version: u64,
    tipo: Option<crate::comando::TipoCreado>,
    creadas: Vec<u64>,
}

impl Recordada {
    fn escribir(&self, w: &mut Escritor) {
        use crate::comando::TipoCreado::*;
        w.texto(&self.id);
        w.u64(self.version);
        match self.tipo {
            None => w.u8(0),
            Some(Ejercito) => w.u8(1),
            Some(Asentamiento) => w.u8(2),
            Some(Heroe) => w.u8(3),
            Some(Escuadra) => w.u8(4),
            Some(Caravana) => w.u8(5),
            Some(Convocatoria) => w.u8(6),
            Some(CampamentoBandidos) => w.u8(7),
            Some(Acuerdo) => w.u8(8),
            Some(OrdenMercado) => w.u8(9),
            Some(Pueblo) => w.u8(10),
            Some(Avanzada) => w.u8(11),
            Some(Loadout) => w.u8(12),
            Some(Parcela) => w.u8(13),
            Some(Edificio { plaza }) => { w.u8(14); w.u64(plaza); }
            Some(Recinto { plaza }) => { w.u8(15); w.u64(plaza); }
            Some(Incorporacion { batalla }) => { w.u8(16); w.u64(batalla); }
            Some(Mirada) => w.u8(17),
            Some(Faccion) => w.u8(18),
            Some(Propuesta) => w.u8(19),
            Some(Aeda) => w.u8(20),
        }
        if self.tipo.is_some() {
            w.u64(self.creadas.len() as u64);
            for &id in &self.creadas { w.u64(id); }
        }
    }

    fn leer(r: &mut Lector) -> Result<Self, ErrorFormato> {
        use crate::comando::TipoCreado::*;
        let (id, version) = (r.texto()?, r.u64()?);
        let tipo = match r.u8()? {
            0 => None,
            1 => Some(Ejercito),
            2 => Some(Asentamiento),
            3 => Some(Heroe),
            4 => Some(Escuadra),
            5 => Some(Caravana),
            6 => Some(Convocatoria),
            7 => Some(CampamentoBandidos),
            8 => Some(Acuerdo),
            9 => Some(OrdenMercado),
            10 => Some(Pueblo),
            11 => Some(Avanzada),
            12 => Some(Loadout),
            13 => Some(Parcela),
            14 => Some(Edificio { plaza: r.u64()? }),
            15 => Some(Recinto { plaza: r.u64()? }),
            16 => Some(Incorporacion { batalla: r.u64()? }),
            17 => Some(Mirada),
            18 => Some(Faccion),
            19 => Some(Propuesta),
            20 => Some(Aeda),
            _ => return Err(ErrorFormato("tipo de creación desconocido")),
        };
        let mut creadas = Vec::new();
        if tipo.is_some() {
            for _ in 0..r.cuenta()? { creadas.push(r.u64()?); }
        }
        Ok(Self { id, version, tipo, creadas })
    }
}

# Diplomacia y Facciones

> **Mercenarios por contrato (2026-11-01, en Rust; [`Mercenarios_Por_Contrato.md`](Mercenarios_Por_Contrato.md) §2 y §11).** La ciudadanía puede llevar una **marca**, `temporal` o `permanente` (`politica::Marca`, en `Faccion::marcas`): la del mercenario contratado (que crea y mueve el motor, sin cuenta). Un marcado nunca es Rey (la sucesión y el caso «Facción sin nadie» lo saltan), no recibe la Embajada ni ningún cargo local y no deja la Facción por su cuenta: `DejarFaccion`, el trono, la Embajada y los cargos le dan `mercenario.marcado`. Sale cuando acaba su contrato. El contrato del mercenario cuelga de una plaza (la del cargo local que lo firmó o la de residencia del Rey o el Embajador que lo firmó; el permanente, la de su residencia) y el tope de permanentes sigue siendo por Facción. Hay una tercera marca, `sequito` (el mercenario personal de un miembro, [`Mercenarios_Por_Contrato.md`](Mercenarios_Por_Contrato.md) §3.4): no cuenta como miembro (`sin_marca`), no tiene cargos ni es Rey y sigue a su comandante si este cambia de Facción. El directorio de Facciones cuenta solo a los ciudadanos **sin** marca (`sin_marca`), y si se va el último sin marca todos los contratos caen y queda el caso de siempre de «Facción sin nadie». **Vetos** (§4.3): la excepción a «a un residente no se le veta» es el permanente: vetarlo en la plaza donde reside le quita esa residencia y lo devuelve a su campamento base sin perder el contrato.

## 1. Alcance y fuentes

Cubre la **Facción como entidad** (crearla, entrar, salir, cargos, nivel, reputación, sigilo, capital), la **residencia** del héroe, la **puerta** de una plaza (quién entra), las **relaciones
entre Facciones** (alianza, vasallaje y su tributo, guerra y paz, rebelión, la Liga y el Gran Rey), la **anexión** y la **fusión** (y el traslado de todo lo que colgaba de una Facción que
desaparece), la **derrota** y los **títulos** de prestigio.

- **Reescrito el 2026-10-13** para el mundo reactivo: lo que corría «cada tick» (reputación, tributo, títulos, liberación de vasallos) pasa a ritmos y a reevaluaciones por dependencia ([`Reloj_Y_Eventos.md`](Reloj_Y_Eventos.md)), y la guerra incorpora la regla nueva de que **toda agresión entre Facciones exige guerra o la declara** (§5.4). El «cómo funcionaba» está en `typescript-final:Docs/Mechanics/Diplomacia_Facciones.md`.
- **Verificado contra:** `71d5758` (2026-10-11).
- **Implementado en Rust (2026-10-24, 5A): las reglas puras** en `crates/politica` (sin núcleo todavía: las órdenes siguen dando `orden.no_disponible` hasta 5B-5F). Módulos: `faccion` (§3.1-§3.4), `nivel` (§3.5), `cargos` y `residencia` (§3.4, §4.1-§4.2), `capital` (§3.7), `sigilo` (§3.8), `puerta` (§4.3), `relaciones` (§5.2-§5.9), `propuestas` (§2.4, §5.3, §6.1-§6.2), `tributo` (§5.6), `liga` (§5.7), `titulos` (§7), `traslado` (§6.3) y `autorizacion` (los predicados de `Proyecciones_Y_Autorizacion.md` §4.3 y §5.2). Aplican las decisiones del autor del 2026-10-24 (Q1-Q8, `Sistema5_Contraste_y_Plan.md` (retirado el 2026-11-23; sigue en git)) y la economía entera (C3b): el tributo paga unidades enteras con resto oculto. La reputación sigue en `comercio::reputacion`: `politica` devuelve sus `Suceso`s.
- **Correcciones de 5B (decisiones del autor del 2026-10-24, en Rust):** **5B-1** quien deja su residencia (por cualquiera de las tres órdenes) o su Facción estando dentro de la plaza que deja **sigue dentro como visitante** si la puerta le admite, con su carro y sus víveres; sus escuadras (su campamento) y su almacén personal pasan **sin viaje** a la residencia nueva, porque viven con ella. Si dejó la Facción y la puerta ya no le admite (de la plaza, o del pueblo o la avanzada donde esté), sale expulsado al mapa **solo** —sin tropa— con su carro (`heroe.expulsado`, motivo `puerta_cerrada`). **5B-4** al dejar la residencia y al dejar la Facción, la residencia nueva es el campamento de mercenarios más cercano **a la plaza que deja** (no a donde está). **5B-6** pedir el ingreso, o que lo acepten, yendo en un ejército (aunque sea solo, o en uno en preparación) se rechaza como dejarla (`faccion.en_ejercito`); denegarlo, no. **5B-10** nadie se muda **desde** una plaza en batalla (las tres órdenes de residencia y dejar la Facción dan `batalla.bloqueado`), igual que nadie se muda a una. Desde el 2026-11-29 (decisión del autor) tampoco quien tiene **tropa en una batalla** —la guarnición de una avanzada atacada, la escolta cedida de una caravana en batalla—, aunque él no combata ni su plaza esté en batalla (`escuadra.en_batalla`): se mudaría con ella y la sacaría de la batalla sin perder nada; y el fin forzoso del contrato de un mercenario se aplaza igual mientras su tropa combate (Mercenarios_Por_Contrato §7). Código en `crates/nucleo/src/nucleo/ciudadania.rs` y `dentro.rs` (`echar_si_ya_no_entra`); pruebas en `crates/nucleo/tests/politica.rs` y `batallas.rs` (`nadie_se_muda_de_una_plaza_en_batalla_aunque_ya_este_fuera`).
- **Implementado en Rust (2026-10-24, 5C): la experiencia y el nivel, la capital, la derrota y el nombre de las plazas** (`crates/nucleo/src/nucleo/experiencia.rs`, foto `BAN29`). **§3.5:** la experiencia se da en el instante de cada hecho (`faccion.experiencia` con `motivo` —1 trueque, 2 combate, 3 batalla de Unity, 4 edificio, 5 conquista, 6 ascenso, 7 fundación, 8 bandidos, 9 misión (Misiones §4)—, `cantidad` y el total; `faccion.nivel_subio` si cruza un umbral): combate con números **digno** en columna contra columna y asedio (los del TypeScript), a la Facción de cada héroe que combatió; batalla de Unity, por héroe que participó y sin filtro; conquista; campamento de bandidos destruido, por campamento; edificio completado; ascenso (30 × el nivel); fundación salvo la primera; trueque entre Facciones distintas. El nivel ya no se guarda: `Nucleo::nivel_de_faccion` lo deriva y lo leen el cap de fundación y el cupo de nivel (`politica::nivel::{cap_fundacion, cupo_nivel}`, un solo bloque cada uno, en este documento), los huecos de políticas y la Gran Fundición; `FijarNivelFaccion` (administración) fija la experiencia al umbral y crea la Facción vacía si no existe. **§3.7:** `designar_capital` (137, el Rey) con sus rechazos `capital.*`; la marca vive en la plaza (`Asentamiento::capital_de`) y sobrevive a la conquista sin valer; la capital efectiva se calcula en el paso de minuto de cada plaza entre las de su Facción (índice `plazas_por_faccion`, derivado) y da `es_capital`, la distancia a la capital (que sube el mantenimiento: `Economia_Construccion.md` §10.1) y la Gran Fundición única. **§8:** `derrotadaPor` al caer la última plaza (conquista, por números o por Unity: la Facción conquistadora; ruina: nadie) y se borra al fundar. El nombre de las plazas, en `Fundacion_Y_Refundacion.md` §8.
- **Implementado en Rust (2026-10-24, 5D): las relaciones entre Facciones** (`crates/nucleo/src/nucleo/diplomacia.rs`, foto `BAN32`). Las relaciones dejan el mapa de pares del andamiaje y viven en `Estado::politica` (§2.3: dirección, estado, fechas, tributo, quién la rompió y quién ofreció la paz; las rotas se conservan), con ids del contador común (`rel-N`; las propuestas, `prop-N`). Órdenes 144-152, mapeadas al contrato: `proponer_relacion`, `responder_relacion`, `retirar_relacion` (§5.3, con caducidad al mirarla y sin eventos en la cola), `declarar_guerra` (§5.4, con el arrastre por vasallaje), `proponer_paz`, `romper_relacion`, `rebelion_vasallo` (§5.5, la rebelión expira sin penalizar los trueques activos entre plazas de las dos), `admitir_otras_facciones` (lo lee el reparto de las batallas: `rey_admite_otras`) y `alternar_reabastecer_aliados` (`Asentamiento::permite_reabastecer_aliados`: repostar y `cargarCaravana` en una plaza aliada o vasalla que lo permite, Movimiento_Ejercitos §8). `atacar` con `declaraGuerra` declara con la misma regla: con arrastre, la traición contra una aliada (Q2) y el rechazo `combate.vasallaje` contra la propia señora o vasalla; sin `declaraGuerra`, `guerra.confirmar` lleva el arrastre en su detalle. El **tributo** se paga en el paso de minuto de cada plaza vasalla, tras comer su guarnición (Q3, 5A-2; resto oculto en `Asentamiento::resto_tributo`; un `diplomacia.tributo_pagado` por plaza que paga). El **desarme del señor** y la **vasalla conquistada** ocurren en el instante en que una Facción pierde su última plaza (conquista o ruina), y también al aceptar una vasalla sin plazas otra señora (§12). La **reputación**: los `Suceso`s de `politica` (romper una alianza, liberar a la vasalla, la rebelión, la traición, la guerra tras romper, defender o no al vasallo con números —columna, caravana, asedio, pueblo, avanzada— y en Unity) en el instante del hecho, y las alianzas activas de cada Facción en el ritmo de su reputación al cambiar. `FijarRelacion` (administración, decisión 9) rompe la activa del par y crea la pedida, con `a` señora o declarante, sin propuesta, arrastre ni reputación. Proyección: `RelacionPolitica` entera (activa) en `FACCION` de las dos, en `VISTA` de todos (son públicas) y en `ADMIN`; al romperse sale (`QUITA`). Hechos: los doce `diplomacia.*` de las relaciones, `faccion.admision_en_ataques` y `logistica.reabastecer_aliados`; `diplomacia.guerra_declarada` sustituye a `faccion.guerra_declarada` (con `arrastradas` y `traicion`) y `faccion.relacion` se retira. Pruebas: `crates/nucleo/tests/diplomacia.rs`. Las propuestas no se proyectan todavía (5H: viajan en `creadas` y en sus hechos).
- **Implementado en Rust (2026-10-25, 5F): la anexión, la fusión, el traslado, la Liga, el Gran Rey y los títulos** (`crates/nucleo/src/nucleo/traslado.rs` y `titulos.rs`, foto `BAN33`; `BAN34` al integrar 5E). Órdenes 168-173 (5E tomó del 158 al 160), mapeadas al contrato: `proponer_anexion`, `responder_anexion`, `retirar_anexion` (§6.1: la autoridad diplomática de la absorbente propone y retira, el Rey de la absorbida contesta) y `proponer_fusion`, `responder_fusion`, `retirar_fusion` (§6.2: el Rey de A propone y retira, el de B contesta), con la caducidad al mirarlas, la revalidación al aceptar y `diplomacia.batalla_abierta` si alguna de las dos ataca o defiende una batalla activa **o algún héroe de las dos combate en una, como bando o incorporado** (5F-3, decisión del autor del 2026-10-25). **El traslado** (§6.3) aplica en la misma transición el plan de `politica::traslado` y todo lo demás: las plazas con todo lo que cuelga de ellas (cargos locales, guarnición, residentes, flota, pueblos, avanzadas), sin la marca de capital del origen ni el resto de su tributo; en la anexión, las plazas son del destino **desde ese instante** (5C-1: la capital del destino no cambia) y en la fusión conservan su antigüedad (Doc 2.6: la capital de C sin designar es la plaza más antigua); después la ciudadanía (cada ciudadano del origen, en su orden, al final de los del destino; su copia, su columna si va solo y la demanda de bandidos de su campamento): primero las plazas, para que quien reside en una conserve sus cargos locales (5E: los pierde quien deja de ser de la Facción dueña de su plaza, y aquí la plaza se va con él); las columnas, las convocatorias, las Caravanas de Fundación y las rutas de la red; la memoria de la niebla (se funde al cerrar la versión, tras grabar lo que vieron los ojos del origen: lo explorado por unión, las fichas y los Informes con los del destino delante y sin los de sitios ya propios, las Miradas al destino); la reputación y las tecnologías del andamiaje del origen se pierden (en la fusión C nace con la mayor reputación y la unión de las tecnologías); una Facción derrotada que recibe plazas deja de estarlo (§2.1); quien queda dentro de un lugar que ya no le admite sale al mapa con lo suyo (`heroe.expulsado` con el motivo `cambia_de_dueno` de la conquista: 5F-9, decisión del autor del 2026-10-25). **Q5:** los trueques en curso siguen (van entre plazas) y los que quedan dentro de la misma Facción no mueven la reputación al cumplirse o vencer. **Los títulos** (§7) se recalculan en un plazo global de la cola cada `TITULOS.cadenciaMinutos` (bloque nuevo) que arma lo que pasa en el mundo, y se narran (`titulo.nace`, `titulo.cambia_manos`, públicos); viajan a la `VISTA` de todos y a `ADMIN` (`Clase::Titulo`). La Liga y el Gran Rey se derivan bajo demanda (`Nucleo::ligas`). La crónica canta la anexión, la fusión y los títulos. Pruebas: `crates/nucleo/tests/anexion_fusion.rs`.
- **Implementado en Rust (2026-10-24, 5B): la Facción como entidad, la ciudadanía y la residencia en el núcleo** (`crates/nucleo/src/nucleo/ciudadania.rs`, estado `Estado::politica`, foto `BAN28`). Órdenes 128-136: `CrearFaccion`, `SolicitarIngreso`, `ResponderSolicitud`, `DejarFaccion`, `AsignarRey`, `AsignarEmbajador` (§3.1-§3.4), `CambiarResidencia`, `ResidirEnCampamento` y `DejarResidencia` con su cooldown (§4.1-§4.2), mapeadas al contrato. La Facción guarda sus ciudadanos en orden de ingreso y `HeroeNucleo::faccion` es su copia; ganar o perder la ciudadanía da la Facción a la columna de quien va solo y funde lo explorado sin bandera (§4.3). Dejar la Facción yendo en un ejército se rechaza siempre (Q7, 5A-4; también en un ejército en preparación); quien deja su plaza por dejar la Facción o por `dejarResidencia` pasa al campamento de mercenarios más cercano **a la plaza que deja** (decisión 10 y 5B-4). Quien deja su casa estando dentro de ella sigue dentro de visita si la puerta le admite, y su tropa y su almacén personal pasan sin viaje a la casa nueva (5B-1; ver la nota de las correcciones de 5B, abajo). Al fundar, los ciudadanos de la Facción de la columna (hasta `FUNDACION.maxJugadoresFundacionGrupal`) pasan a residir en la plaza, sin estampar el cooldown (`fundacion.sin_fundadores` si no hay ninguno). La administración opera sobre las mismas reglas (decisión 9): `FijarFaccionDeHeroe` quita o da la ciudadanía con la sucesión (la Facción que nombra y no existe nace vacía, «Facción N», y quien entra es su Rey), `CrearEjercito` hace ciudadano a su héroe de campo, `FijarResidencia` es la reubicación forzosa. Los cargos locales, los vetos y la puerta por grupos son de 5E; el nivel por experiencia, la capital y la derrota, de 5C; las relaciones reales, de 5D (el estado ya guarda sus almacenes, vacíos).
- **Implementado en Rust (2026-11-19, Víctor): cancelar la solicitud y el enfriamiento de ingreso** (`crates/politica/src/faccion.rs`, `crates/nucleo/src/nucleo/ciudadania.rs`; politica 0.8.0, nucleo 0.52.0, contrato 0.31.0). Orden `CancelarSolicitud` (238; `cancelar_solicitud`, campo 203) para el solicitante, con el hecho `faccion.solicitud_cancelada` (`CiudadaniaCambiada`, `como = "cancelada"`). El enfriamiento que estampa `dejarFaccion` ya no bloquea crear Facción: bloquea pedir el ingreso en cualquiera, también la que se deja, durante `CIUDADANIA.cooldownIngresoFaccionHoras` (24; antes `cooldownCreacionFaccionDias`, 7). Rechazo `faccion.cooldown_ingreso` en lugar de `faccion.cooldown_creacion`. El batch político crea la Facción de sus disidentes sin esperar (§3.1, §3.2).
- **Implementado en Rust (2026-10-25, 5H): la política en el contrato** (`Proyecciones_Y_Autorizacion.md`, nota de 5H; foto `BAN35`). Las propuestas (§2.4) viajan a `FACCION` de las dos Facciones y a `ADMIN` con `propuesta_por` = **el héroe que la hizo** (5A-7, decidido en 5H: este documento y el TypeScript lo dicen así; la Facción que propone es la `a` de su clase); la Liga (§5.7) viaja en cada Facción miembro (`Faccion.liga`, con su Gran Rey); la forma pública de las demás Facciones, en `VISTA`; la ciudadanía y las solicitudes propias, en el `Heroe`; los fundadores de cada plaza (§4.1, `Asentamiento::fundadores`: dejan de serlo al mudarse y la conquista los borra); ocho hechos tipados de la política. El alias `FijarAcceso` se retiró (5E-12).
- **Implementado en Rust (2026-10-25, 5I): el batch político** (`batch politica`, `crates/batch/src/simmil/pol.rs`; plan, «Avance de 5I»). Bots de diplomacia que solo dan órdenes del contrato juegan todo este documento sobre el núcleo real (crear, ingresar, mudarse, cargos, puerta y vetos, alianzas, vasallajes con tributo, guerras con arrastre, traición, paz, ruptura, rebelión, capital, anexión, fusión, secesión, refundación y títulos) y comprueban en cada observación: ciudadanía única y la misma en el héroe y en la Facción, Rey entre los ciudadanos, cargos locales de residentes, una relación activa por par y una señora por vasalla, el arrastre de cada guerra (el de `guerra.confirmar`), el tributo (§5.6), que la reputación solo se mueva con sus sucesos (§3.6), que la anexión y la fusión no pierdan ni dupliquen nada (§6.3), que ningún id de Facción se reutilice y que la experiencia no baje. Ninguna regla de este documento cambió. Las preguntas de calibración (P1-P9, la distancia a la capital entre ellas) están en `crates/batch/decisiones/politica.json`; las decisiones del autor (P1-P10), en `Consideraciones/Politica_Tecnologia_Decisiones.md`.
- **Fuentes:** `engine/faccion.ts`, `engine/cargos.ts`, `engine/pertenencia.ts`, `engine/capital.ts`, `engine/sigilo.ts`, `engine/reputacion.ts`, `engine/diplomacia.ts`, `engine/liga.ts`, `engine/anexion.ts`,
  `engine/fusion.ts`, `engine/trasladoDeFaccion.ts`, `engine/titulos.ts`, `engine/mercenarios.ts` (residir en un campamento), `engine/ubicacion.ts` (cruzar la puerta), `session/comandos/{crearFaccion,
  ingresoEnFaccion,dejarFaccion,cargos,diplomacia,anexion,fusion,presencia}.ts`, `session/comandos/autorizacion.ts`.
- **Canon:** [`Docs/Game/2_Sistema_Politico_Facciones_y_Cargos.md`](../Game/2_Sistema_Politico_Facciones_y_Cargos.md) (y Doc 0 para el glosario, Doc 1.10.5 para la puerta).
- **No está aquí:** las consecuencias militares de una guerra o de una alianza (aliados no se atacan, repostar, refugio: → [`Combate.md`](Combate.md) y [`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md)); la visión
  compartida de aliados y vasallos (→ [`Niebla_De_Guerra.md`](Niebla_De_Guerra.md)); la experiencia que sube el nivel de Facción (los eventos que la dan están en cada sistema; la curva y las cifras, en
  el bloque `NIVEL_FACCION` de §3.5); el desalojo de residentes al conquistar una plaza (→ `Combate.md`); el Rey y la Aeda/épica (→ [`Tecnologia_Aedas.md`](Tecnologia_Aedas.md)); el generador aleatorio (**nada de esto lo consume**).

## 2. Modelo de datos

### 2.1 `Faccion` (`estado.facciones`)

| Campo | Significado |
|---|---|
| `id`, `nombre` | `faccion-custom-{n}` al crearla un jugador; `faccion-fusion-{instante}-{A}-{B}` si nace de una fusión. El nombre no se repite (sin mirar mayúsculas) al **crearla**. |
| `sigilo` | Identificador heráldico (§3.8). Se elige al crear y **no cambia nunca**. |
| `reyId`, `embajadorId` | Cargos de Facción. `reyId = null` solo si no queda ningún ciudadano. |
| `capitalDesignadaEn?` | Cuándo designó el Rey su capital (cooldown, §3.7). |
| `experiencia`, `nivel` | Experiencia monótona y nivel derivado (§3.5). |
| `prestigio` | Prestigio acumulado de la Facción (tanda 69, §3.5b): entero que solo sube, desde 0. Público. Con él sale el tope de alianzas (`tope_alianzas` en el contrato). |
| `ciudadanosIds` | Ciudadanos, en **orden de ingreso** (el fundador primero): de ahí sale la sucesión del trono. |
| `solicitudesIds?` | Héroes que han pedido entrar. |
| `reputacion` | −100..+100. |
| `derrotadaPor?` | Presente solo mientras no tiene ningún asentamiento (§8). `null` = nadie (su última plaza colapsó). |
| `admiteOtrasEnAtaques?` | Ajuste permanente del Rey (→ `Combate.md`). |

### 2.2 Lo que cuelga de otras entidades

- `Asentamiento.heroesFundadoresIds` + `casasCompradas` — residentes de esa plaza (las dos vías son equivalentes: `esResidente`). `cargos` (`gobernadorId`, `tesoreroId`, `generalId`, `maestroObrasId`,
  `maestroCaravanasId`), `vetadosIds?`, `puertaCerradaA?`, `capitalDeFaccionId?` (la marca de la capital designada).
- `CampamentoMercenarios.residentesIds` — residentes de un campamento (de cualquier Facción).
- Estado: `relaciones`, `propuestasRelacion`, `propuestasAnexion`, `propuestasFusion`, `salidasFaccionPorHeroe[heroeId]` (cuándo dejó su última Facción), `cambiosResidenciaPorHeroe[heroeId]` (último
  cambio de residencia), `titulos`.
- **Se reside en un solo sitio:** una plaza **o** un campamento, nunca los dos.

### 2.3 `RelacionPolitica` (`estado.relaciones`)

`{id, tipo: 'vasallaje'|'alianza'|'guerra', faccionAId, faccionBId, tributo?, creadoEn, estado: 'activa'|'rota', pazPropuestaPor?, rotaPor?, rotaEn?, sinRebelionHasta?}`. `rotaPor`/`rotaEn` los escribe `romper_lazo` (§5.4); `sinRebelionHasta`, el vasallaje por asalto (§5.5b). En un vasallaje **A es la señora y B la vasalla**; en una guerra, **A
es quien la declaró**; la alianza es simétrica. Una relación rota no se borra. Ids: `vasallaje-{A}-{B}-{n}`, `alianza-{A}-{B}-{n}`, `guerra-{atacante}-{objetivo}-{n}`.

El **acuerdo comercial** (Rust, 2026-12-11, §5.10) **no es una `RelacionPolitica`**: no ocupa la «relación activa del par» y convive con la alianza y el vasallaje. Se guarda aparte, por par: `Relaciones.acuerdos: (A, B) → desde cuándo`, que viaja en la foto (`BAN77`) y en el contrato como `Faccion.acuerdos_comerciales` (`{ faccion_id, desde_ms }`, campo 28, público).

### 2.4 Propuestas

Todas llevan `creadaEn`, `expiraEn` y `propuestaPor` (el héroe que la hizo; en el contrato, `Propuesta.propuesta_por` = `heroe-N`, 5H):
- `PropuestaRelacion {id, tipo: 'alianza'|'vasallaje', faccionAId, faccionBId, tributo?}` — A ofrece, el Rey de B contesta.
- `PropuestaRelacion` de acuerdo comercial (Rust, 2026-12-11; `Clase::Comercio { a, b }`; en el contrato, una `PropuestaRelacion` con `tipo = RELACION_COMERCIO` y sin tributo) — A ofrece, el Rey de B contesta; caduca como la de relación (`RELACION_PROPUESTA.caducidadDias`).
- `PropuestaAnexion {id, absorbenteId, absorbidaId}` — la absorbente es quien propone.
- `PropuestaFusion {id, faccionAId, faccionBId, nuevoNombre, nuevoReyId}` — fija ya el nombre y el Rey de C.

Una propuesta **vigente** es la que cumple `ahora < expiraEn`. Entre dos Facciones hay **una sola pendiente de cada clase, en cualquier sentido** (la de acuerdo comercial es una clase aparte de la de alianza o vasallaje).

## 3. La Facción

### 3.1 Crear (`crearFaccion`)

Validaciones, en este orden: nombre no vacío (tras recortar) · nombre no usado por otra (comparación sin mayúsculas) · si trae sigilo, del catálogo y no idéntico a otro (§3.8) · el actor **no es ciudadano de
ninguna** (1 héroe, 1 Facción). Haber dejado otra hace poco **no** lo impide (decisión del autor, 2026-11-19: el enfriamiento de la salida es del ingreso, §3.2; hasta entonces bloqueaba crear durante 7 días), y una solicitud abierta tampoco: se borra al crear. Resultado: la Facción nace con el
actor como **primer ciudadano y primer Rey** (`nivel 1`, `experiencia 0`, `reputacion 0`, sin Embajador), sin sus solicitudes en otras; lo que anduvo sin bandera (`exploracionPersonal`) pasa a su memoria, y
su columna toma la Facción si va solo o solo con los mercenarios a su mando (lo mismo en cualquier otro cambio de Facción del héroe). Sin sigilo dado se le asigna `sigiloLibre(faccionId, ocupados)`.

### 3.2 Entrar (`solicitarIngreso`, `cancelarSolicitud`, `responderSolicitud`)

- **Pedir:** el actor no es ciudadano de ninguna ni va en un ejército (aunque sea solo, o en uno en preparación: 5B-6, 2026-10-24); entra en `solicitudesIds` de esa Facción (pedir dos veces es pedir lo mismo). Puede pedir a **varias** a la vez. **Enfriamiento de ingreso** (decisión del autor, 2026-11-19): si dejó una Facción hace menos de `CIUDADANIA.cooldownIngresoFaccionHoras` horas (24), no pide el ingreso en **ninguna**, tampoco en la que acaba de dejar (`faccion.cooldown_ingreso`; `salidasFaccionPorHeroe`, que solo escribe `dejarFaccion`). Es lo que impide salir de una y entrar en otra al momento; crear una nueva sí puede (§3.1).
- **Cancelar** (`cancelarSolicitud(faccionId)`, decisión del autor, 2026-11-19): el propio solicitante retira su solicitud de esa Facción; las que tenga en otras siguen. Sin más condiciones (también yendo en un ejército, como denegarla; combatiendo, el candado de la batalla la para como a cualquier orden). Si no la tiene, `faccion.no_ha_pedido`. Hecho `faccion.solicitud_cancelada` (`faccion`, `heroe`), que oyen él y la Facción. Prueba: `crear_pedir_responder_nombrar_y_dejar_la_faccion_con_la_sucesion_del_trono` (`tests/politica.rs`) y `el_solicitante_cancela_su_solicitud_y_las_demas_siguen` (`crates/politica`).
- **Puerta y rango** (§3.4b): con la puerta abierta se entra al momento y con la cerrada no se puede pedir; quien entra así, o aceptado, es Recluta.
- **Responder:** el **Rey**, el **Embajador** o un **Gobernador** de esa Facción. **Aceptar** (el héroe no es ya ciudadano de otra ni va en un ejército: 5B-6; denegar sí se puede): lo añade al final de `ciudadanosIds` y lo quita de **todas** las listas de solicitantes (si la Facción se había quedado sin nadie, **pasa a ser su Rey**: 5A-8, 2026-10-24; vale para cualquier vía de dar la ciudadanía, también la de la administración); su exploración personal
  se funde en la memoria de la Facción y su columna la toma. **Denegar:** solo lo quita de esa lista. Aceptar no da residencia: para vivir en una plaza se muda (§4.2).
- **Bots con bots y jugadores con jugadores** (decisión del autor del 2026-11-01, en Rust). Una Facción es **de bots** si su Rey es un héroe con controlador bot (sin Rey, no lo es; el héroe de campo de `CrearEjercito`, andamiaje de administración con controlador bot, no cuenta como bot; `Nucleo::es_faccion_de_bots`, y `es_bot` en `Faccion` y en `FaccionDelDirectorio`). Un héroe humano no pide el ingreso en una Facción de bots (`faccion.de_bots`) y un héroe bot no lo pide en una cuyo Rey no es bot (`faccion.no_es_de_bots`); aceptar una solicitud mira lo mismo en ese instante, así que un Rey bot nunca acepta a un jugador aunque la solicitud fuera de antes (denegarla sí se puede). La administración (`FijarFaccionDeHeroe`) no lo mira. El controlador del héroe lo pone la cuenta (Proyecciones §4); que un bot sea «libre» (crea Facciones y funda) o «mercenario» (se ofrece en su campamento, entrada 48) lo decide su cerebro, no el motor (decisión del autor del mismo día). Prueba: `bots_con_bots_y_jugadores_con_jugadores_la_faccion_es_de_bots_si_su_rey_lo_es` (`tests/politica.rs`).
- **Las solicitudes no caducan**; al ganar la ciudadanía en una Facción (crearla o ser aceptado) se borran de todas las listas (`sinSolicitudesDe`; `sinSolicitudesCaducadas` era la red de seguridad del tick).

### 3.3 Salir (`dejarFaccion`)

**La Facción que se queda vacía y sin nada se borra** (decisión del autor del 2026-11-29): si al irse el último ciudadano no le quedan plazas, relaciones activas ni acuerdos comerciales (2026-12-11, §5.10), desaparece con su tablón, su reputación, sus tecnologías, su memoria de la niebla y las propuestas que la nombran (`faccion.disuelta { faccion }`); su id no se vuelve a dar (`mayorDesaparecida`) y su nombre queda libre. Sin eso, crear y dejar Facciones las acumulaba para siempre, cada una con su tablón renovándose cada día. La que conserva una plaza o alguna relación sigue existiendo sin nadie, y quien entra después es su Rey (5A-8). Cuenta igual cuando los últimos en irse son mercenarios: sus contratos caen al irse el último ciudadano sin marca y, con el último, la Facción se borra. Al borrarse **devuelve sus Caravanas de Fundación** (sin ciudadanos que cobren, lo que costaron se pierde): si quedara alguna con su bandera, atacarla la haría renacer al declararle la guerra (revisión del motor del 2026-11-29).

Sin parámetros: solo la propia. `quitarCiudadania`: lo quita de `ciudadanosIds`; si era el **Rey**, el trono pasa al primer **Miembro** sin marca de `ciudadanosIds` y, solo sin ellos, al primer Recluta, que asciende (`null` si no queda nadie); el Embajador se vacía si era el que
se iba **o** si es el nuevo Rey. Además, si reside en una plaza, **deja la residencia** y sus cargos locales y la guarnición (§4.2); si reside en un campamento, sigue allí. Estampa `salidasFaccionPorHeroe` (el enfriamiento de ingreso, §3.2). Su columna
(si va solo) queda sin Facción. No cuenta para el cooldown de residencia. Quien deja la residencia al irse pasa al **campamento de mercenarios más cercano a la plaza que deja** (§4.2, Doc 0, 5B-4), con sus escuadras y su almacén personal, sin viaje; si estaba dentro sigue de visita, y si la puerta ya no le admite sin la Facción sale expulsado al mapa solo, con su carro (5B-1; vale en cualquier lugar donde esté —plaza, pueblo o avanzada—, no solo la plaza que deja, 5C-10, 2026-10-24) (el TypeScript lo dejaba sin residencia: divergencia, decisión 10 del plan del sistema 5). **Q7 (decisión del autor, 2026-10-24):** dejar la Facción yendo en un ejército **se rechaza siempre**, también si el ejército es de un solo héroe (5A-4, 2026-10-24), en una formación que aún no es de tres (2026-11-29: cuenta como un ejército en preparación; si no, al deshacerse, la columna del que se fue nacía con la Facción que dejó y declaraba guerras en su nombre) y en una convocatoria con otros héroes: primero se separa o lo deshace entrando en una plaza o campamento, y si es el Líder, cede antes el mando (un ejército es siempre de una sola Facción).

### 3.4 Cargos

- **Rey** (`asignarRey`): el designado ha de ser ciudadano. La primera asignación (sin Rey) la puede hacer cualquier ciudadano; con Rey, solo él traspasa el cargo. No hay votación.
- **Embajador** (`asignarEmbajador`): lo designa el Rey, que debe existir; el designado es ciudadano (puede ser el propio Rey).
- **Cargos locales** (`asignarCargoLocal`): el designado es ciudadano de la Facción dueña. El **Gobernador** lo designa **el Rey** (no exige que esté presente). Los otros cuatro (`tesorero`, `general`,
  `maestroObras`, `maestroCaravanas`: este da, cambia y cancela los encargos de las caravanas de su plaza y no tiene huecos de políticas) los designa el **Gobernador vigente**, residente y **presente** en la plaza, y solo si ya hay Gobernador. Un héroe puede ocupar varios cargos. **El designado ha de residir en la plaza** (decisión **Q4** del autor, 2026-10-24: un cargo que no puede ejercerse ni se vacía
  nunca sería un hueco; el TypeScript no lo miraba). El cargo se vacía al dejar de residir.
- **`admitirOtrasFacciones`:** el Rey fija `admiteOtrasEnAtaques`. Es la regla de **asedios (también quién entra en el campamento de cerco, [`Cerco.md`](Cerco.md)), saqueo de pueblos y aldeas y avanzadas** (decisiones de Víctor, segunda ronda, 2026-12-11): al bando atacante solo se unen la Facción atacante y sus amigas (la misma, aliadas, vasallas, su señora y las otras vasallas de su señora), salvo que su Rey admita otras, y entonces se une también quien no sea amigo del defensor. El defensor no cambia. Antes la opción no tenía efecto y se unía cualquiera que no fuera amigo del defensor ([`Combate.md`](Combate.md), [`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md) §7.1).
- Un cargo local se vacía al dejar el héroe su residencia en esa plaza (§4.2); un cargo de Facción, al irse el héroe de la Facción.

> **Implementado en Rust (2026-10-25, 5E):** `AsignarCargoLocal { heroe, asentamiento, cargo, designado }` (158, `asignar_cargo_local`; `nucleo/cargos.rs`) con `politica::cargos::asignar_cargo_local`:
> el Gobernador lo designa el Rey de la Facción dueña sin estar presente; los otros cinco, el Gobernador residente y dentro, y solo con Gobernador (`cargo.sin_gobernador`); el designado es ciudadano de la
> Facción dueña (`cargo.no_ciudadano`) y reside en la plaza (`cargo.no_reside`, Q4); ya titular, `sin_cambios`; sustituye al anterior. Hecho `cargo.local_asignado` (`heroe`, `asentamiento`, `faccion` y el
> `cargo` como texto). Los cargos viven en la plaza (`Asentamiento::cargos`, foto **`BAN33`**) y se vacían al dejar de residir (toda mudanza pasa por `mudar_de_residencia`: las tres órdenes de residencia, dejar
> la Facción, la reubicación por ruina, el desalojo y `FijarResidencia`), al dejar de ser de la Facción dueña aunque no se mude (`FijarFaccionDeHeroe`) y en la conquista (todos). **Desde el 2026-12-11 la plaza
> nace sin Gobernador** (antes el Líder de la columna lo era de oficio, 5E-3; Víctor lo quitó: `Fundacion_Y_Refundacion.md` §5.6, implementado en Rust el 2026-12-11): solo lo nombra el Rey con `asignar_cargo_local`. Viajan en el interior de la plaza (`ASENTAMIENTO`, `Asentamiento.cargos`) y en la ficha de las plazas propias (`FACCION`) y en `ADMIN`.

### 3.4b Rangos, puerta de la Facción y echar

> **Implementado en Rust (2026-12-24, rediseño del 23-12).** `crates/politica/src/faccion.rs` y `crates/nucleo/src/nucleo/ciudadania.rs`.

**Rangos** (`Rango`: Recluta, Miembro, Embajador, Rey). Es Recluta quien está en `Faccion.reclutas`; `MiembroFaccion` lleva el rango. Quien entra por solicitud o por puerta abierta es Recluta; la administración (`FijarFaccionDeHeroe`) da de alta como Miembro; la anexión, la fusión y el traslado conservan el rango. Los marcados (mercenarios) no tienen rango.

- Un **Recluta** no saca del almacén de una ciudad ni funda para la Facción (`faccion.recluta`, también cargando o creando caravanas), no recibe cargos ni la embajada ni el trono mientras haya un Miembro, y no da la orden que empieza una guerra (`combate.recluta`, mira al Líder de la columna). En guerra ataca como los demás. Repostar víveres no lo mira. El Recluta sí recluta tropa aunque la pague el almacén de la plaza (no crea ni amplía caravanas).
- **Ascender** (`AscenderRecluta`): el Rey, el Embajador y, a los que residen en su ciudad, su Gobernador (`faccion.ascenso`). No se degrada.
- **Echar** (`ExpulsarDeFaccion`; decisión del autor, 2026-12-24): el Rey, a cualquiera menos a sí mismo; el Embajador, solo a Reclutas; un Gobernador, solo a Reclutas que residen en su ciudad. Al echado le pasa lo mismo que a quien se va (§3.3), con sus 24 horas de espera; si va en un ejército, sale de él (salvo con una batalla abierta, o si va solo con caravanas adjuntas o la de Fundación). Hecho `faccion.expulsado`.
- **Puerta de la Facción** (`FijarPuertaDeFaccion`, solo el Rey): `abierta`, `con_permiso` o `cerrada`. Abierta: `solicitar_ingreso` entra al momento, como Recluta, con todas las comprobaciones de §3.2. Cerrada: `faccion.puerta_cerrada`. Hecho `faccion.puerta_cambiada`. No es la puerta de una ciudad (§4.3).
- **Qué buscan** (`FijarBuscaDeFaccion`): una frase con el tope `textoJugadorMaximo` (`faccion.busca_larga`, `faccion.busca_control`), en el directorio (`FaccionDelDirectorio.busca`).

Pruebas: `un_recluta_no_funda_ni_ataca_sin_guerra_una_caravana_neutral_y_en_guerra_la_ataca` (`tests/combate.rs`), `un_recluta_no_crea_ni_equipa_ni_carga_caravanas_ni_compra_la_de_refundacion_y_un_miembro_si` (`tests/a_mano.rs`), `el_trono_pasa_al_primer_miembro_por_ingreso_y_solo_sin_ellos_a_un_recluta` (`crates/politica`).

### 3.4c Relevo de cargos y abandono

> **Implementado en Rust (2026-12-24, rediseño del 23-12).** `crates/nucleo/src/nucleo/ausencia.rs`. Cifras en `CIUDADANIA` (§4).

- **Cargos de ciudad:** a las `relevoCargosHoras` (5 días) sin conectarse, cada cargo pasa al residente que sea Miembro o más, sin marca, conectado en los últimos 5 días y con más Participación en esa ciudad. Si no hay, queda vacante.
- **Rey:** a las `relevoReyHoras` (10 días), el trono pasa al Embajador y, si no cumple, al Miembro con más Participación en la Facción (decisión del autor, 2026-12-24). Si nadie cumple, el Rey sigue. Hecho `cargo.relevo`.
- **Abandono:** con ciudades y sin ningún ciudadano sin marca conectado durante `abandonoHoras` (10 días), cada ciudad pierde un nivel, y otro cada `abandonoPasoHoras` (24 h); la de nivel 1 cae en ruinas (motivo `abandonada`), esperando a que acabe una batalla abierta. Faltando `abandonoAvisoHoras` (48 h) se avisa (`faccion.abandono_aviso`). Desde el primer nivel perdido, sus ciudades no funcionan para la tierra ni ven. Una sola conexión para la cuenta; los niveles perdidos no vuelven solos.

Pruebas (`ausencia.rs`): `a_los_cinco_dias_releva_el_miembro_con_mas_participacion_nunca_un_recluta_y_si_no_hay_queda_vacante`, `el_rey_ausente_diez_dias_deja_el_trono_al_embajador_o_al_de_mas_participacion`, `sin_nadie_conectado_diez_dias_cada_ciudad_pierde_un_nivel_al_dia_hasta_las_ruinas`, `una_conexion_para_la_cuenta_del_abandono_y_la_ciudad_se_queda_como_este`.

### 3.5 Nivel de Facción y cupos

```
calcularNivelFaccion = 1 + (cuántos umbrales de NIVEL_FACCION.xpParaNivel han alcanzado ya `experiencia`, en orden), con tope nivelMaximo
```

`experiencia` solo sube (`aplicarAjustesExperiencia` ignora lo ≤ 0). Quien da la experiencia (`aplicarExperiencia`) sube el nivel **en el mismo momento** (evento `faccion.nivel_subio`); el resto se recalcula al ocurrir el hecho
(construcción, ascensos). El nivel de una Facción que nace de una fusión se calcula al nacer. Qué hecho da experiencia lo cuenta cada sistema; la cuantía es el bloque `NIVEL_FACCION` de abajo (cifras de
`typescript-final:src/constants.ts`, `NIVEL_FACCION`, las del canon Doc 2.2.1): `combate` por héroe participante y solo si el combate es digno (`ratioCombateDigno`; en Unity sin filtro), **sea cual sea el objetivo** con números (5C-3: también saquear un pueblo, atacar una avanzada y asaltar una caravana; una batalla de Unity contra bandidos no da la de combate, solo la de bandidos, 5C-4),
`edificioCompletado` por edificio, `conquista` por plaza conquistada, `ascensoPorNivel` × el nivel alcanzado, `fundacion` por plaza fundada que no sea la primera de la Facción, `primerTratoDelDia` a cada
una de las dos Facciones en su primer trato del día (mundo) con una orden servida de 100 de oro o más (`valorMinimoPrimerTratoOro`, `Comercio_Caravanas.md`), y `bandidos` por campamento destruido (no por héroe) dividido por el nivel de la Facción y 0 desde `nivelSinXpBandidos` (también los interiores y los de descontento). Las batallas contra los rebeldes (intento de ocupación, lucha por una estructura ocupada, levantamiento y retoma; [`Orden_Publico.md`](Orden_Publico.md) §8 a §10) dan **solo experiencia**, también con números: la de `combate` por héroe de la Facción que participó (`faccion.experiencia` con `motivo` 3), defienda o ataque y sin filtro de dignidad; sin la de conquista.
- **Cap de fundación** (`calcularCapFundacion(nivel)`) = `CAP_FUNDACION_POR_NIVEL[min(10, nivel) − 1]`.
- **Cupo de asentamientos en nivel 2 o 3** (`calcularCupoNivel(nivel, objetivo)`) = `CUPO_NIVEL_ASENTAMIENTO.maxNivel2|maxNivel3[min(10, nivel) − 1]`. **`maxNivel2` = `[1,1,2,2,3,3,3,4,4,5]`** (decisión del autor del 2026-10-25, calibración del batch político P4: unos dos tercios de las plazas que la Facción puede fundar, `CAP_FUNDACION_POR_NIVEL`; antes `[1,1,1,1,2,2,2,3,3,3]`); `maxNivel3` no cambia. **Niveles 4 y 5 (decisión del autor del 2026-11-04):** `maxNivel4` = `[0,0,0,0,1,1,2,2,3,3]` y `maxNivel5` = `[0,0,0,0,0,0,0,1,1,1]` (placeholder): como mucho tres plazas en el nivel 4 y una en el 5; antes esos niveles no tenían cupo y subir de 3 a 4 dejaba libre el puesto del 3 sin gastar ninguno. El cupo se mira al pedir la subida (Economia_Construccion §11.2) y al **recuperar** un nivel perdido por el mantenimiento (§10.2): una plaza degradada sube su nivel operativo solo si su Facción tiene cupo libre en el nivel siguiente; sin él se queda donde está, y la racha sana sigue contando (2026-11-04: antes recuperaba sin mirarlo y podía pasar del cupo).
- **La Facción propia los lleva** (2026-11-04, para su ventana): `Faccion.cap_fundacion` (`cap`, `plazas`, `caravanas`: lo que lo gasta) y `Faccion.cupos_de_nivel` (por nivel 2 a 5: `cupo` y `ocupadas`), solo en `FACCION` y en `ADMIN`. `Nucleo::cupos_de_faccion` los calcula; la Facción se toca cuando cambia el nivel actual de una de sus plazas, empieza o acaba una obra de subida, nace o se quita una Caravana de Fundación suya, o sube su nivel. Una plaza **tomada** por los rebeldes ocupa su puesto con el nivel que tenía al quedar tomada (`Tomada.nivel_reservado`), aunque se deteriore: otra plaza de la Facción no puede ocuparlo ([`Orden_Publico.md`](Orden_Publico.md) §10.3).
- **Máximo de miembros** (entrada 82, decisión del autor del 2026-12-02): `MAXIMO_MIEMBROS_POR_NIVEL[min(10, nivel) − 1]` (30, 30, 45, 60, 75, 80, 85, 90, 95, 100). Cuentan los ciudadanos **sin marca** (los mercenarios con contrato no ocupan plaza de jugador). Con la Facción en el máximo se rechaza con `faccion.llena` pedir el ingreso (`SolicitarIngreso`) y aceptar una solicitud que se pidió cuando aún había sitio (`politica::faccion::Faccion::llena`; esa solicitud sigue en la lista y se puede aceptar al subir de nivel o al quedar un hueco); denegarla no se mira. También se rechaza, con el mismo código, **proponer y aceptar una anexión o una fusión** si los ciudadanos sin marca de las dos juntas pasan del máximo de la Facción que queda: la absorbente en la anexión y, en la fusión, la que nace con la experiencia mayor de las dos (`propuestas::exigir_que_caben`; la propuesta que ya no cabe al aceptar sigue vigente). No se expulsa a nadie: una Facción que baja de nivel, o a la que la administración metió más, se queda como está y no admite más ingresos. Vale igual para las Facciones de bots. **La administración no lo mira:** crear una Facción, `FijarFaccionDeHeroe` y `CrearEjercito` meten sin comprobar el máximo.
- **Tope de permanentes**: `TOPE_PERMANENTES.base + ⌊(máximo de miembros − miembrosBase) × porMiembroSobreBase⌋` (15, 15, 22, 30, 37, 40, 42, 45, 47, 50; `politica::nivel::maximo_permanentes`). Lo aplica la firma de un permanente (`Mercenarios_Por_Contrato.md` §11, `mercenario.tope_permanentes`).
- **La Facción propia lleva su capacidad** (`FACCION` y `ADMIN`; ausente en la forma pública): `Faccion.capacidad` (`miembros` y `miembros_maximo`, `permanentes` y `permanentes_maximo`). El directorio público dice `ciudadanos_maximo`, el máximo de su nivel.

> **Implementado en Rust (2026-10-24, 5A, reglas puras):** `crates/politica::nivel`. La experiencia se guarda en **milésimas** (2,5 no cabe en un entero): `xp_de(Hecho)` da la de cada
> hecho (bandidos: `1000 / nivel`, redondeado hacia abajo), `nivel(experiencia)` cuenta los umbrales alcanzados con tope `nivelMaximo` y `Facciones::aplicar_experiencia` ignora lo ≤ 0 y devuelve el
> nivel nuevo si sube (el núcleo emite `faccion.nivel_subio`). `cap_fundacion` y `cupo_nivel` leen los bloques de este documento.

<!-- parametros:NIVEL_FACCION -->
```json
{
  "nivelMaximo": 10,
  "xpParaNivel": [100, 180, 300, 480, 760, 1200, 1900, 3000, 4800],
  "xp": {
    "combate": 2.5,
    "edificioCompletado": 1,
    "conquista": 10,
    "ascensoPorNivel": 30,
    "fundacion": 20,
    "primerTratoDelDia": 2,
    "bandidos": 1
  },
  "nivelSinXpBandidos": 5,
  "ratioCombateDigno": 0.5
}
```
<!-- /parametros -->

<!-- parametros:PRESTIGIO -->
```json
{
  "victoria": 5,
  "conquista": 50,
  "fundacion": 20,
  "ascensoPorNivel": 10,
  "comercio": 2,
  "comercioCadaUnidades": 500,
  "alianzas": {
    "base": 1,
    "unaMasCada": 100
  },
  "estatuas": [200, 500, 1000],
  "maravilla": 2000
}
```
<!-- /parametros -->

### 3.5b Prestigio de la Facción

> **Implementado en Rust (2026-11-08, tanda 69):** `crates/nucleo/src/nucleo/prestigio.rs` (`Nucleo::dar_prestigio`, `prestigio_por_victoria`, `prestigio_para_obras`), `crates/politica/src/{faccion,datos,propuestas}.rs` (`Facciones::sumar_prestigio`, `ReglasPrestigio::tope_de_alianzas`, `exigir_tope_de_alianzas`) y `crates/asentamiento/src/obras.rs` (la Maravilla y la estatua). Cifras: el bloque `PRESTIGIO` de arriba. Pruebas: `crates/nucleo/tests/prestigio.rs`.

El prestigio es un entero **de la Facción** (`Faccion.prestigio`, en la foto desde `BAN59`): **se acumula y ni se gasta ni se pierde** (lo ≤ 0 se ignora y una Facción que no existe no gana nada). Cada hecho lo suma en el instante en que ocurre y emite `faccion.prestigio` con `ganado`, `total` y `motivo`:

| Motivo | Hecho | Cuantía (`PRESTIGIO`) |
|---|---|---|
| 1 | **Victoria** contra héroes de otra Facción, en un combate con números o en una batalla de Unity: **una vez por combate y Facción ganadora** (no por héroe), con los mismos combates y héroes que dan monedas (Combate §4.2). Contra bandidos, o entre héroes de la misma Facción, nada | `victoria` (5) |
| 2 | **Conquista** de una plaza, a la Facción conquistadora | `conquista` (50) |
| 3 | **Fundación** de una plaza (también la primera de la Facción, a diferencia de la experiencia) | `fundacion` (20) |
| 4 | **Subida de nivel** de una plaza | `ascensoPorNivel` × el nivel nuevo (10 × 3 = 30 al llegar al 3) |
| 5 | **Comercio entre Facciones distintas**: **lo que se sirve de una orden de mercado** en una plaza de otra Facción, a la que toma y a la dueña de la plaza (vale la del héroe en persona y la de una caravana con encargo). Desde el 2026-11-29 (decisión del autor) va **por cantidad**: `comercio` por cada `comercioCadaUnidades` (500, un carro lleno) servidas en la toma, hacia abajo; servir entera una orden de 50.000 u da 200 a cada una. Antes era una vez por toma, y partir una orden en tomas de una unidad lo multiplicaba | `comercio` (2) × unidades / 500 por toma |

Lo que lo usa son **umbrales**, sin gastarlo:

- **Alianzas activas a la vez:** `alianzas.base` (1) y **una más por cada `alianzas.unaMasCada` (100)** de prestigio: `tope = 1 + ⌊prestigio / 100⌋`. Se mira en **las dos** Facciones, contando las alianzas activas que ya tienen, **al proponer y al aceptar** una alianza (`diplomacia.tope_alianzas`; un rechazo no consume la propuesta). El vasallaje no cuenta. Antes de la tanda 69 no había tope.
- **Estatuas** de la capital (`estatuas`: 200, 500 y 1.000): tantas estatuas como umbrales alcanzados, contando las hechas y las que están en obra (Economia_Construccion §6.4). Son decorativas.
- **Maravilla** (`maravilla`, 2.000): el umbral de prestigio **sustituye a la Era** (`ordenEraMinimo` desaparece del catálogo, y con él `obra.era_insuficiente`); además sigue pidiendo el nivel 5 de la plaza.

### 3.6 Reputación

Cada Facción lleva un número −100..+100 (`ajustarReputacion` lo recorta). La reputación es un **ritmo** (no se barre cada minuto):
```
si rep > 0 : rep = max(0, rep − decaimientoPorMinuto) ; si rep < 0 : rep = min(0, rep + decaimientoPorMinuto)
rep += (nº de alianzas activas en las que está) × bonusPorMinutoAlianzaActiva ; recortado a [−100, 100]
```
Qué la mueve (cifras en `REPUTACION`, bloque en `Comercio_Caravanas.md` §13): el primer trato del día entre dos Facciones con una orden servida de 100 de oro o más (+3 a cada una; decisión del autor, 2026-12-24) · un ataque sin guerra a una columna neutral (−2, `penalizacionAtaqueSinGuerra`, §5.4) · romper una alianza (− a quien rompe) · liberar a un vasallo voluntariamente (+ a la
señora) · rebelión de un vasallo (− a la señora) · atacar a un aliado (−, en `Combate.md`) · no presentarse al asalto de un cerco propio (− `CERCO.noPresentarseReputacion`, [`Cerco.md`](Cerco.md)) · **defender a un vasallo** (§5.9) · **declarar la guerra tras romper una alianza** (§5.4). Qué cambia según ella: proponer una alianza exige `reputacion ≥ umbralBajoParaEmbajador`; el recargo de comisión
(`Comercio_Caravanas.md` §3.3) y del reclutamiento en campamentos (`REPUTACION.factorComisionPorReputacionBaja`, con `reputacion ≤ umbralBajoParaComision`; en las entregas solo se paga en la caravana de una ciudad conquistada, pendiente de salir o en ruta hacia otra ciudad del antiguo dueño); la llegada de Aedas residentes (`Tecnologia_Aedas.md`).

### 3.7 Capital (`designarCapital`)

El Rey designa una plaza **propia con Palacio activo** que no sea ya la capital. Si había una capital **designada vigente** (es de la Facción y conserva un Palacio activo), hay que esperar `CAPITAL.cooldownDias` días
desde `capitalDesignadaEn`; si se perdió, no hay cooldown. Con alguna plaza propia cercada no se designa (`cerco.capital_cercada`, 2026-12-22). Efecto: `capitalDesignadaEn = ahora`; solo esa plaza lleva `capitalDeFaccionId = faccionId` (se quita de las demás). **La capital efectiva**
(`encontrarCapital`): la designada vigente, o si no, el asentamiento vivo que lleva **más tiempo en la Facción** (5C-1, decisión del autor del 2026-10-24: desde que es suyo, no desde su fundación; a igual instante, el id menor). Conquistar una plaza más antigua que las propias **no cambia la capital**: es del conquistador desde la conquista. Una plaza **tomada por los rebeldes** ([`Orden_Publico.md`](Orden_Publico.md) §10.2) no hace de capital mientras lo esté: la capital efectiva se busca entre las demás (y con ella van la tesorería, el tributo, la distancia del mantenimiento y la Gran Fundición) y vuelve sola al retomarla, porque la marca y la antigüedad se conservan; si están todas tomadas, vale la regla de siempre. Una plaza tomada no se designa (`orden.plaza_tomada`).

> **Correcciones del autor a 5C (2026-10-24, en Rust):** cada plaza guarda `de_la_faccion_desde` (al fundarla, su fundación; al conquistarla, el instante de la conquista; foto `BAN32`), y es lo que mira `politica::capital::efectiva` (`PlazaDeCapital::desde`). La escala de la distancia a la capital (`escalaDistancia`, entonces 80 u) se calibra en 5I (5C-2): **300 u** desde el 2026-10-25 (P1, `Economia_Construccion.md` §10.1). Prueba: `tests/caravanas.rs::la_conquista_pasa_la_flota_hace_volver_a_las_que_iban_y_destruye_la_aparcada` (la capital de quien conquista sigue siendo la suya).

### 3.8 Sigilo

Ocho campos: `formaId`, `campoId`, `emblemaId`, `orlaId`, `colorPrimarioId`, `colorSecundarioId`, `colorEmblemaId`, `colorOrlaId`, todos de `CATALOGO_SIGILO` (el catálogo de formas, campos, emblemas, orlas y
colores está en `constants.ts`, `version` incluida). **Vale** si es del catálogo y `colorPrimarioId ≠ colorSecundarioId`. **Duplicado** = igual a otro en todos los campos (el color de la orla solo cuenta si hay orla);
los parecidos se permiten. `sigiloLibre(semilla, ocupados)`: toma `hash32(semilla)` (FNV-1a de 32 bits sobre los códigos del texto) como índice en el espacio de combinaciones (formas × campos × emblemas × orlas ×
k·(k−1)·k·k colores) y prueba `+1` hasta dar con uno libre; desmezcla el número por restos sucesivos en el orden forma, campo, emblema, orla, color primario, secundario (saltando el primario), color del emblema,
color de la orla.

`reservados` son los sigilos del servidor, que ninguna Facción puede elegir (sus emblemas no están en `emblemas`): `neutro` (quien no tiene Facción), `bandidos` y `mercenarios`. En Rust (`politica::sigilo::Catalogo`, 2026-11-15) se leen del bloque y los usa el ticket de batalla: el estandarte de los bandidos de un campamento es `bandidos` y el de un bando o un participante sin Facción, `neutro` ([`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md) §3.2).

Versión 5 (decisión del autor, 2026-12-26): de 56 a 82 emblemas y de 12 a 48 colores, en ocho familias de seis, de claro a oscuro. Ningún id anterior desaparece, así que los sigilos ya elegidos siguen valiendo; el ocre es algo más tostado para distinguirse del oro.

<!-- parametros:CATALOGO_SIGILO -->
```json
{
  "version": 5,
  "formas": [
    "clasico",
    "aspis",
    "ocho",
    "rombo",
    "ovalo",
    "torre"
  ],
  "campos": [
    "liso",
    "partido",
    "cortado",
    "cuartelado",
    "bandado",
    "palado",
    "jefe",
    "cruz",
    "aspa",
    "chevron",
    "bordura",
    "losanjado",
    "bandas",
    "zigzag",
    "ondas",
    "greca",
    "rombos",
    "radiante"
  ],
  "orlas": [
    "ninguna",
    "lisa",
    "greca",
    "cuerda",
    "puntos",
    "dentada"
  ],
  "emblemas": [
    "toro",
    "minotauro",
    "leon",
    "grifo",
    "caballo",
    "jabali",
    "cabra",
    "serpiente",
    "pulpo",
    "delfin",
    "espiral",
    "doble_hacha",
    "cuernos_consagracion",
    "carro",
    "aguila",
    "ciervo",
    "rayo",
    "sol",
    "estrella_ocho",
    "roseta",
    "creciente",
    "disco_alado",
    "escorpion",
    "carnero",
    "galera",
    "murex",
    "cedro",
    "palma",
    "ancora",
    "anfora",
    "halcon",
    "uraeus",
    "escarabajo",
    "anj",
    "ojo_udyat",
    "loto",
    "papiro",
    "esfinge",
    "corona_doble",
    "obelisco",
    "piramide",
    "columna",
    "templo",
    "trirreme",
    "casco_corintio",
    "aspis",
    "lechuza",
    "maza",
    "lambda",
    "olivo",
    "corona_laurel",
    "trigo",
    "lanza",
    "espada",
    "arco",
    "tridente",
    "leon_mascara",
    "puerta_leones",
    "leon_ataque",
    "leon_espirales",
    "hidra",
    "centauro",
    "esfinge_griega",
    "caballo_troya",
    "toro_embiste",
    "oso",
    "elefante",
    "camello",
    "tortuga",
    "cangrejo",
    "abeja",
    "cuervo",
    "cisne",
    "gallo",
    "ciervo_entero",
    "dragon_marino",
    "lira",
    "laberinto",
    "vid",
    "roble",
    "llama",
    "hachas_cruzadas"
  ],
  "colores": [
    {
      "id": "rosa",
      "nombre": "Rosa",
      "hex": "#f0a3b5"
    },
    {
      "id": "coral",
      "nombre": "Coral",
      "hex": "#f07a63"
    },
    {
      "id": "carmin",
      "nombre": "Carmín",
      "hex": "#dc3350"
    },
    {
      "id": "rojo",
      "nombre": "Rojo",
      "hex": "#b3261e"
    },
    {
      "id": "granate",
      "nombre": "Granate",
      "hex": "#6e1423"
    },
    {
      "id": "vino",
      "nombre": "Vino",
      "hex": "#460a20"
    },
    {
      "id": "melocoton",
      "nombre": "Melocotón",
      "hex": "#f6ab7c"
    },
    {
      "id": "naranja",
      "nombre": "Naranja",
      "hex": "#e0661a"
    },
    {
      "id": "terracota",
      "nombre": "Terracota",
      "hex": "#b9593a"
    },
    {
      "id": "bronce",
      "nombre": "Bronce",
      "hex": "#a06c3c"
    },
    {
      "id": "marron",
      "nombre": "Marrón",
      "hex": "#6d4426"
    },
    {
      "id": "chocolate",
      "nombre": "Chocolate",
      "hex": "#402a10"
    },
    {
      "id": "limon",
      "nombre": "Limón",
      "hex": "#f6ec7a"
    },
    {
      "id": "arena",
      "nombre": "Arena",
      "hex": "#e2d08c"
    },
    {
      "id": "azafran",
      "nombre": "Azafrán",
      "hex": "#f7c81e"
    },
    {
      "id": "oro",
      "nombre": "Oro",
      "hex": "#c9a227"
    },
    {
      "id": "ocre",
      "nombre": "Ocre",
      "hex": "#cf8620"
    },
    {
      "id": "mostaza",
      "nombre": "Mostaza",
      "hex": "#877300"
    },
    {
      "id": "lima",
      "nombre": "Lima",
      "hex": "#a5cf3f"
    },
    {
      "id": "salvia",
      "nombre": "Salvia",
      "hex": "#9db78a"
    },
    {
      "id": "hierba",
      "nombre": "Hierba",
      "hex": "#55a83a"
    },
    {
      "id": "verde",
      "nombre": "Verde",
      "hex": "#2e7d32"
    },
    {
      "id": "oliva",
      "nombre": "Oliva",
      "hex": "#5f6f22"
    },
    {
      "id": "bosque",
      "nombre": "Bosque",
      "hex": "#173f22"
    },
    {
      "id": "aguamarina",
      "nombre": "Aguamarina",
      "hex": "#93e0d2"
    },
    {
      "id": "cardenillo",
      "nombre": "Cardenillo",
      "hex": "#5fb795"
    },
    {
      "id": "turquesa",
      "nombre": "Turquesa",
      "hex": "#1b9aa6"
    },
    {
      "id": "jade",
      "nombre": "Jade",
      "hex": "#12a07a"
    },
    {
      "id": "esmeralda",
      "nombre": "Esmeralda",
      "hex": "#0f5c4c"
    },
    {
      "id": "petroleo",
      "nombre": "Petróleo",
      "hex": "#0d4152"
    },
    {
      "id": "hielo",
      "nombre": "Hielo",
      "hex": "#c3def5"
    },
    {
      "id": "celeste",
      "nombre": "Celeste",
      "hex": "#74b6e8"
    },
    {
      "id": "cobalto",
      "nombre": "Cobalto",
      "hex": "#2f73e0"
    },
    {
      "id": "acero",
      "nombre": "Acero",
      "hex": "#567a9e"
    },
    {
      "id": "azul",
      "nombre": "Azul lapislázuli",
      "hex": "#1f4e9c"
    },
    {
      "id": "azul_noche",
      "nombre": "Azul noche",
      "hex": "#14224a"
    },
    {
      "id": "malva",
      "nombre": "Malva",
      "hex": "#d59fd8"
    },
    {
      "id": "lila",
      "nombre": "Lila",
      "hex": "#a184d6"
    },
    {
      "id": "magenta",
      "nombre": "Magenta",
      "hex": "#c0307f"
    },
    {
      "id": "violeta",
      "nombre": "Violeta",
      "hex": "#6f42b8"
    },
    {
      "id": "purpura",
      "nombre": "Púrpura de Tiro",
      "hex": "#6a1b6e"
    },
    {
      "id": "ciruela",
      "nombre": "Ciruela",
      "hex": "#38123f"
    },
    {
      "id": "blanco",
      "nombre": "Blanco",
      "hex": "#f4efe4"
    },
    {
      "id": "hueso",
      "nombre": "Hueso",
      "hex": "#cdc2b6"
    },
    {
      "id": "plata",
      "nombre": "Plata",
      "hex": "#aab4bd"
    },
    {
      "id": "gris",
      "nombre": "Gris",
      "hex": "#7a7a78"
    },
    {
      "id": "plomo",
      "nombre": "Plomo",
      "hex": "#464a50"
    },
    {
      "id": "negro",
      "nombre": "Negro",
      "hex": "#1c1b1a"
    }
  ],
  "reservados": {
    "neutro": {
      "formaId": "clasico",
      "campoId": "liso",
      "emblemaId": "sin_bandera",
      "colorPrimarioId": "gris",
      "colorSecundarioId": "blanco",
      "colorEmblemaId": "blanco",
      "orlaId": "ninguna",
      "colorOrlaId": "gris"
    },
    "bandidos": {
      "formaId": "clasico",
      "campoId": "liso",
      "emblemaId": "bandidos",
      "colorPrimarioId": "negro",
      "colorSecundarioId": "rojo",
      "colorEmblemaId": "blanco",
      "orlaId": "ninguna",
      "colorOrlaId": "rojo"
    },
    "mercenarios": {
      "formaId": "clasico",
      "campoId": "liso",
      "emblemaId": "mercenarios",
      "colorPrimarioId": "marron",
      "colorSecundarioId": "ocre",
      "colorEmblemaId": "blanco",
      "orlaId": "ninguna",
      "colorOrlaId": "ocre"
    }
  }
}
```
<!-- /parametros -->

## 4. Residencia, campamento y puerta

### 4.1 Reglas generales
- **Cooldown de residencia:** `cambiarResidencia`, `dejarResidencia` y `residirEnCampamento` exigen que hayan pasado `CIUDADANIA.cooldownCambioResidenciaMinutos` minutos desde el último (`cambiosResidenciaPorHeroe`); el primero
  es libre y la reubicación forzosa (conquista, ruina) **no cuenta**.
  > **Implementado en Rust (2026-12-11, Víctor): la mudanza al fundar sí cuenta.** Quien se muda a la plaza que se funda (quien dijo sí al aviso, o vivía en un campamento) lo hace aunque esté dentro del cooldown y **abre uno nuevo** (`residencia_cambiada_en`); ver `Fundacion_Y_Refundacion.md` §5.6.
- Cada uno actúa solo sobre sí mismo (`heroeId` = el actor).
- El almacén personal **viaja con el héroe** al cambiar de base (→ `Movimiento_Ejercitos.md` §3).

### 4.2 Las cuatro vías
- **`cambiarResidencia(destino)`:** solo a una plaza de **su propia Facción** (ciudadano), a la que aún no reside y que no lo ha vetado. Atómico: deja la plaza anterior (si había una) con sus cargos locales,
  toma la nueva (`casasCompradas`), deja el campamento donde viviera, suelta la guarnición y estampa el cooldown. Su campamento (escuadras) se traslada sin más, porque viven en el héroe. Es la única puerta a
  vivir en una plaza que no sea fundarla.
- **`dejarResidencia`:** libera la vivienda y los cargos locales; el héroe pasa **en el acto** al campamento de mercenarios **más cercano a la plaza que deja** (5B-4, 2026-10-24; el TypeScript miraba dónde estaba el héroe; empate: id menor). Estampa cooldown.
- **Quien se muda estando dentro de la casa que deja** (5B-1, 2026-10-24): su campamento y su almacén personal pasan sin viaje a la casa nueva y él **sigue dentro de visita** si la puerta le admite; solo quien deja además la Facción puede quedarse fuera de la puerta, y entonces sale expulsado al mapa solo, con su carro. **No se muda nadie de una plaza en batalla** (5B-10): ni hacia ella ni desde ella; ni nadie con tropa en una batalla (2026-11-29).
- **`residirEnCampamento(id)`:** cualquier héroe, de cualquier Facción y aunque la suya tenga plazas; deja la plaza (con sus cargos) o el campamento anterior. Estampa cooldown. Sin límite de residentes.
- **Reubicación forzosa:** al arruinarse una plaza (`reubicarResidentesDeRuina`): a la plaza de su Facción más cercana a la ruina si queda alguna (pasan a residir ahí) y, si no, al campamento más cercano. El hecho `heroe.reubicado` (`heroe`, `ruina`, `alMapa` y, si pasa a otra plaza, `destino`) lo oye la Facción de la plaza que le acoge (paridad, 2026-10-27); quien acaba en un campamento solo lo ve en su héroe. No mira ningún cupo: la residencia de héroes no tiene tope de viviendas. Al
  conquistarla, → `Combate.md` (desalojo).

### 4.3 La puerta (`puedeEntrarEn`, `grupoDePuerta`)

`grupoDePuerta(relaciones, faccionDelJugador, faccionDelAsentamiento)`: la misma → `propia`; **alianza o vasallaje activos, en cualquier sentido** → `aliados`; **guerra activa** → `enemigos`; el resto → `neutrales`.
`puedeEntrarEn(plaza, heroeId, faccionDelHeroe, relaciones)`, por capas:
1. **Un residente entra siempre.** 2. Un **vetado** no entra. 3. Si no, entra si el grupo no está en `puertaCerradaA` (por defecto, `PUERTA.cerradaAPorDefecto`: neutrales y enemigos); la propia Facción nunca se bloquea.
`fijarPuerta(plaza, cerradaA[])` sustituye el conjunto de grupos cerrados (`neutrales`, `aliados`, `enemigos`, `aedas`; sin repetidos) y no caduca; lo hace el **Gobernador** residente y presente **o el Rey de la
Facción dueña** (no tiene que estar presente), y manda el último. `vetarJugador(plaza, vetado, vetar)`: añade o quita de `vetadosIds` (ordenado); solo el Gobernador residente y presente; **a un residente no se le
veta** (salvo a un mercenario permanente, que vuelve a su campamento base: `Mercenarios_Por_Contrato.md` §11). El grupo `aedas` lo usa `Tecnologia_Aedas.md`.

`cruzarLaPuerta` (entrar): solo en columna personal, a ≤ `MOVIMIENTO.radioPuerta` y con `puedeEntrarEn`; en la propia residencia la columna se disuelve (tropa al campamento; el carro se queda con el héroe, desde el
2026-10-22), en otra entra con todo y queda dentro. Detalle en `Movimiento_Ejercitos.md`.

> **Implementado en Rust (2026-10-22, entrar con todo): la puerta provisional.** Hasta el sistema político (5) no existen `fijarPuerta`, los vetos ni los grupos `aedas`. En su lugar `FijarAcceso { asentamiento, aliados, neutrales, enemigos }` (117) deja que quien manda en la plaza ([`Proyecciones_Y_Autorizacion.md`](Proyecciones_Y_Autorizacion.md) §5.1) decida por **relación** (las de `FijarRelacion`: alianza o vasallaje → `aliados`; guerra → `enemigos`; el resto, y quien no tiene Facción, → `neutrales`) quién puede entrar; la misma Facción y los residentes pasan siempre. **Por defecto entran todos menos los enemigos** (la decisión del autor del 2026-10-22; el `PUERTA.cerradaAPorDefecto` del bloque, neutrales y enemigos, es del sistema político y no se aplica todavía). Los pueblos extractores y las avanzadas heredan el acceso de su plaza madre (`puede_entrar_en_pueblo`, `puede_entrar_en_avanzada`; se entra en ellos con `EntrarEnPueblo` y `EntrarEnAvanzada`, 2026-10-22). **Cerrar la puerta echa al mapa, al instante y con todo lo suyo, a quien ya está dentro y ya no puede entrar** (de la plaza y de sus pueblos y avanzadas; la misma Facción y los residentes no se expulsan nunca). Ver [`Presencia_Y_Convocatoria.md`](Presencia_Y_Convocatoria.md).

> **Decisión Q1 del autor (2026-10-24) e implementado en Rust (5A, reglas puras):** la puerta es la de esta sección: por grupos con `aedas`, vetos del Gobernador, **por defecto cerrada a neutrales y
> enemigos** (`PUERTA.cerradaAPorDefecto`) y **cerrar o vetar expulsa** a quien ya no puede entrar. `crates/politica::puerta` (`Puerta::puede_entrar` por capas, `fijar`, `vetar`, `expulsados`,
> `admite_aedas`). El núcleo sigue con `FijarAcceso` hasta 5E, que lo sustituye por `FijarPuerta` y `VetarJugador`.

> **Implementado en Rust (2026-10-25, 5E):** la puerta de esta sección en el núcleo (`Asentamiento::puerta`, `politica::puerta::Puerta`, foto **`BAN33`**; `nucleo/cargos.rs`). `FijarPuerta { heroe,
> asentamiento, cerrada_a }` (159, `fijar_puerta`) la da el Gobernador residente y dentro o el Rey de la Facción dueña sin estar presente; `VetarJugador { heroe, asentamiento, vetado, vetar }` (160,
> `vetar_jugador`), solo el Gobernador (`puerta.residente` a un residente); sin cambio, `sin_cambios`. Cerrar o vetar saca al mapa, al instante y con todo lo suyo, a quien está dentro de la plaza, de sus
> pueblos o de sus avanzadas y ya no puede entrar; con un pueblo o una avanzada de la plaza en batalla, un jugador no la toca (`batalla.bloqueado`). La conquista la devuelve a la de por defecto (y
> borra los vetos). Hechos `asentamiento.puerta_fijada` (`cerrada_a`, la lista de grupos) y `asentamiento.veto` (`heroe`, `vetado`). `FijarAcceso` (117) quedó en el núcleo como alias (cerraba los
> grupos que iban a `false`; los Aedas, como estaban) hasta 5H, que lo retiró (2026-10-25, 5E-12). Un vetado de la Facción dueña tampoco repone en la plaza (`puedeReclutarEn`). El grupo `aedas` se guarda y se proyecta; quien lo mira es el
> sistema 6.

<!-- parametros:CIUDADANIA -->
```json
{
  "cooldownIngresoFaccionHoras": 24,
  "cooldownCambioResidenciaMinutos": 120,
  "textoJugadorMaximo": 120,
  "relevoCargosHoras": 120,
  "relevoReyHoras": 240,
  "abandonoHoras": 240,
  "abandonoAvisoHoras": 48,
  "abandonoPasoHoras": 24
}
```
<!-- /parametros -->

<!-- parametros:CAPITAL -->
```json
{
  "cooldownDias": 14
}
```
<!-- /parametros -->

<!-- parametros:CAP_FUNDACION_POR_NIVEL -->
```json
[
  1,
  2,
  3,
  3,
  4,
  5,
  5,
  6,
  6,
  7
]
```
<!-- /parametros -->

<!-- parametros:MAXIMO_MIEMBROS_POR_NIVEL -->
```json
[
  30,
  30,
  45,
  60,
  75,
  80,
  85,
  90,
  95,
  100
]
```
<!-- /parametros -->

<!-- parametros:TOPE_PERMANENTES -->
```json
{
  "base": 15,
  "miembrosBase": 30,
  "porMiembroSobreBase": 0.5
}
```
<!-- /parametros -->

<!-- parametros:CUPO_NIVEL_ASENTAMIENTO -->
```json
{
  "maxNivel2": [
    1,
    1,
    2,
    2,
    3,
    3,
    3,
    4,
    4,
    5
  ],
  "maxNivel3": [
    0,
    0,
    1,
    1,
    1,
    2,
    2,
    2,
    2,
    3
  ],
  "maxNivel4": [
    0,
    0,
    0,
    0,
    1,
    1,
    2,
    2,
    3,
    3
  ],
  "maxNivel5": [
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    1,
    1,
    1
  ]
}
```
<!-- /parametros -->

<!-- parametros:PUERTA -->
```json
{
  "cerradaAPorDefecto": [
    "neutrales",
    "enemigos"
  ]
}
```
<!-- /parametros -->

## 5. Relaciones entre Facciones

### 5.1 Quién puede hacer qué (autorización)
«Autoridad diplomática» = ciudadano de esa Facción y **Rey o Embajador** suyo.
| Comando | Quién |
|---|---|
| `proponerRelacion`, `proponerAcuerdoComercial`, `declararGuerra`, `proponerAnexion` | autoridad diplomática de `faccionAId` (quien propone o declara) |
| `responderRelacion` (también la propuesta de acuerdo comercial) | **Rey** de `faccionBId` de la propuesta |
| `romperAcuerdoComercial` | autoridad diplomática de `faccionAId` (quien rompe) |
| `retirarRelacion` (también la de acuerdo comercial), `retirarAnexion` | autoridad diplomática de la Facción que propuso |
| `romperRelacion` | autoridad diplomática de `iniciadorFaccionId` |
| `proponerPaz` | autoridad diplomática de `faccionId` (la que ofrece) |
| `rebelionVasallo` | autoridad diplomática de la **vasalla** (`faccionBId` de la relación) |
| `responderAnexion` | Rey de la absorbida |
| `proponerFusion`, `retirarFusion` | Rey de A; `responderFusion`: Rey de B |
| `asignarRey` | cualquier ciudadano si no hay Rey; si lo hay, solo él |
| `asignarEmbajador`, `designarCapital`, `admitirOtrasFacciones`, `asignarCargoLocal('gobernador')` | Rey |
| `asignarCargoLocal` (resto) | Gobernador residente y presente |
| `responderSolicitud` | Rey, Embajador o Gobernador |
| `ascenderRecluta`, `expulsarDeFaccion` | §3.4b |
| `fijarPuertaDeFaccion` | Rey |
| `crearFaccion`, `solicitarIngreso`, `dejarFaccion` | cualquier héroe (las reglas las comprueba el comando) |
| `cancelarSolicitud` | el solicitante (solo la suya) |

### 5.2 Validar un par (`validarPar`)
Distintas, las dos existen y **no hay entre ellas ninguna relación activa de ninguna clase** (la guerra cuenta). Por eso para declarar guerra a una aliada, a una señora o a una vasalla hay que romper antes la relación.

### 5.3 Alianza y vasallaje: propuesta y respuesta
- **Proponer** (`proponerRelacionPendiente`): `exigirRelacionPosible` + no hay otra propuesta vigente del par. Condiciones de `exigirRelacionPosible`: par válido; las dos tienen **Rey**; **vasallaje:** ninguna de las
  dos es ya vasalla de una tercera (basta con que lo sea cualquiera de las dos); **alianza:** `puedeProponerAlianza(A)` (reputación de A ≥ `REPUTACION.umbralBajoParaEmbajador`; la de B no se mira). **Una alianza pide además el tope de alianzas (tanda 69, §3.5b):** ni A ni B han de tener ya todas las alianzas activas que les deja su prestigio (`diplomacia.tope_alianzas`; el vasallaje no cuenta ni se topa). Crea la propuesta
  (`expiraEn = ahora + RELACION_PROPUESTA.caducidadDias` días); en vasallaje lleva `tributo {recurso (por defecto trigo), cantidadPorMinuto (por defecto 0)}`. Se rechaza con `diplomacia.tributo_invalido` un tributo negativo y una alianza que lleve tributo.
  La lista se **poda de caducadas al añadir**: no hay barrido en el tick.
- **Responder:** debe estar vigente (si no existe o caducó, se rechaza con su código). **Rechazar:** la quita. **Aceptar:** vuelve a mirar `exigirRelacionPosible`, **el tope de alianzas** (solo si es una alianza, §3.5b) y que **ninguna de las dos tenga una batalla
  abierta**; entonces nace la relación (`activa`, `creadoEn = ahora`) y se quita la propuesta.
- **Retirar:** la autoridad de la que ofreció, mientras nadie contestó.

### 5.4 Guerra y paz (`declararGuerra`, `proponerPaz`)
**Toda agresión contra lo que es de una ciudad o de la Facción exige guerra o la declara** (decidido el 2026-10-11, Doc 2.4.1; acotado el 2026-12-23): atacar una caravana, saquear un pueblo, atacar una avanzada, atacar un ejército con caravanas adjuntas o con la de Fundación, o plantar un cerco a una plaza (2026-12-22). Si no hay guerra con el dueño del objetivo, `atacar` sin la confirmación `declaraGuerra: true` se rechaza con un `detalleError` que enumera las consecuencias; con ella, **declara la guerra** (cualquier Miembro o más, no solo el Rey o el Embajador; un Recluta, `combate.recluta`) y la guerra se arrastra por vasallaje como siempre. **El cerco declara la guerra** (2026-12-22): `plantar_cerco` pide `declaraGuerra` (`guerra.confirmar`) como `atacar` y declara con su arrastre; también lo hace la orden de administración que abre un asalto. `atacar` contra una plaza se rechaza (`cerco.hace_falta`). **No se cerca a la propia Facción, a aliadas, a la señora, a vasallas ni a otras vasallas de la misma señora** (`cerco.amigos`): con el cerco no hay traición que rompa la alianza. La salida contra un campamento de cerco es un `atacar` y sigue la regla de la guerra. Excepción: unirse como atacante a un asedio que abrió otro, siendo neutral y admitido por el Rey de la Facción atacante, no la declara. El comando `declararGuerra` (Rey o Embajador) sigue existiendo. Lo mismo vale para atacar un pueblo o una atalaya **ocupados por los rebeldes** de otra Facción (el objetivo es su dueña: con las comprobaciones de siempre y, si no hay guerra, con `declaraGuerra: true`; [`Orden_Publico.md`](Orden_Publico.md) §8.4) y para cercar una plaza **tomada** (§10.7); lo que se une a la lucha contra los rebeldes de una estructura ocupada o a una retoma son héroes de la dueña y sus aliadas, y no declara nada.
**Atacar a jugadores sin guerra** (implementado en Rust, 2026-12-24, rediseño del 23-12): una columna o un ejército **sin caravanas** de una Facción neutral (sin relación) se ataca sin guerra ni confirmación, también un Recluta; quita 2 de reputación (`penalizacionAtaqueSinGuerra`) al abrirse la batalla, gane o pierda, con números o en Unity. El acuerdo comercial sigue. Aliadas, señora y vasalla, como siempre. Pruebas: `atacar_una_columna_neutral_no_crea_guerra_y_quita_dos_de_reputacion`, `una_columna_neutral_con_caravana_adjunta_pide_confirmacion` (`tests/combate.rs`).
**Atacar a un aliado es una traición** (decisión **Q2** del autor, 2026-10-24): `atacar` con `declaraGuerra: true` contra una Facción con la que hay una **alianza** activa rompe la alianza en el acto (`rotaPor` = el atacante), le cuesta `penalizacionAtacarAliado` (−25, en lugar de los −12 de romperla, y **solo eso**: no suma los −15 de la guerra tras romper por la alianza que rompe en ese instante, 5A-1) y declara la guerra con su arrastre. Deja `rotaPor`/`rotaEn`, así que volver a declararle la guerra dentro de la ventana, tras una paz, sí cobra los −15. Con un vasallaje entre las dos se sigue rechazando (la vasalla se rebela, la señora libera). `declararGuerra` contra una aliada sigue exigiendo romper antes.
Al declarar, si `atacante` rompió una alianza con `objetivo` (`rotaPor`) hace menos de `ventanaGuerraTrasRomperAlianzaDias` días (`rotaEn`), pierde `penalizacionGuerraTrasRomperAlianza` de reputación
(`ajustesPorGuerraTrasRomper`, que aplica el comando). **Lazo roto** (`romper_lazo`, 2026-12-22): anotan `rotaPor`/`rotaEn` romper una alianza (quien la rompe, también al atacar a un aliado), liberar a una vasalla (la señora) y rebelarse (la vasalla). Las que acaban por anexión, fusión, derrota o por hacerse vasalla en un asalto, no. Además de la penalización por guerra tras romper (solo alianzas), la marca pesa en el turno de los cercos: si la atacante rompió un lazo con la defensora dentro de `CERCO.lazoRotoMinutos` (`lazo_roto_por`), su cerco va detrás de todos los demás aspirantes ([`Cerco.md`](Cerco.md)).
**La guerra sostiene el cerco** (2026-12-22): la paz, una alianza o un vasallaje entre atacante y defensora levantan el cerco sin castigo, en el paso de minuto de la plaza (`reconciliar_cercos`). No se devuelve el coste ni el almacén del campamento. Un cerco con su asalto ya abierto no se toca hasta que acabe.

```
declarar(atacante, objetivo):  validarPar(atacante, objetivo)
    señor  = (el señor activo del objetivo, si es vasallo)  si no  el objetivo
    bando  = { señor, objetivo } ∪ { vasallos activos del señor }
    para cada id de bando, distinto del atacante :  nace una guerra atacante→id  salvo que ya haya una relación activa
                                                      del atacante con id  (el objetivo directo se incluye siempre: si la tiene, falló validarPar)
```
Queda **una `RelacionPolitica` por Facción alcanzada**, todas con el mismo contador. No hay condición previa (ni frontera, ni casus belli, ni batalla). 
**Paz:** por cada relación-guerra; la primera Facción en ofrecerla deja `pazPropuestaPor`; cuando la ofrece la **otra**, la guerra pasa a `rota` (`firmada`). La misma Facción no puede ofrecerla dos veces. Una guerra
**no** se rompe con `romperRelacion`.

### 5.5 Romper
- **`romperRelacion(relacionId, iniciador)`:** una guerra, no. **Alianza:** la rompe cualquiera de las dos; `penalizacionRomperAlianza` a quien rompe. **Vasallaje:** solo la señora (`bonusLiberarVasalloVoluntario` a ella);
  la vasalla solo puede rebelarse, y no mientras dure `sin_rebelion_hasta` (§5.5b). La relación pasa a `rota`. Romper o rebelarse sobre una relación **ya rota** se rechaza (5A-6, 2026-10-24; el TypeScript no lo miraba y volvía a cobrar la reputación).
- **`rebelionVasallo(relacionId)`:** la vasalla; el vasallaje pasa a `rota`; `penalizacionRebelionParaSenora` a la señora;
  y la vasalla **declara guerra a la señora** (con el arrastre de §5.4: a sus demás vasallos también). Evento `diplomacia.rebelion_vasallo`.
- **Señor desarmado** (`liberarVasallosDeSenoresDesarmados`, **al perder la señora su última plaza**, antes del tributo): todo vasallaje activo cuya señora **no tiene ningún asentamiento** pasa a `rota`, sin reputación ni guerra; evento
  `diplomacia.vasallo_liberado`. Ocurre en el instante de la caída de la última plaza.
- **Vasalla conquistada por un tercero** (`pasarVasallasConquistadas`, **al quedarse la vasalla sin plazas**, justo después del desarme del señor y antes del tributo; decidido el 2026-10-12): para todo vasallaje activo
  cuya vasalla **no tiene ninguna plaza** y cuyo `derrotadaPor` es otra Facción existente que **no es la señora**: el vasallaje pasa a `rota`, nace `vasallaje-{conquistador}-{vasalla}-c{instante}`
  con el **mismo tributo**, y **cualquier relación activa** entre vasalla y conquistador (la guerra, o la que hubiera) pasa a `rota`, para que nunca queden dos activas en el par (5A-3, 2026-10-24; el TypeScript solo acababa las guerras). Sin reputación. Evento `diplomacia.vasallo_conquistado`. Ocurre en el instante en que cae su
  última plaza, justo después del desarme del señor. Con alguna plaza, por ruina (`derrotadaPor = null`) o si la conquistó la propia señora, no cambia nada.

### 5.5b Vasallaje por asalto (2026-12-22)
Uno de los tres finales de un asalto ganado (`ElegirFinDeCerco` con `fin: Vasalla`; los finales y quién elige, en [`Cerco.md`](Cerco.md)). No pasa por las propuestas de §5.3 ni mira la reputación ni el tope de alianzas.
- Pide haber ganado la **capital** de la defensora (`capital_de`, §3.7; decisión del autor, 2026-12-23): con otra ciudad se rechaza (`cerco.no_es_la_capital`).
- Si la defensora ya es vasalla de alguien, se rechaza (`cerco.vasallaje_imposible`).
- El tributo lo pone quien gana. Negativo: `cantidad_no_positiva`. Por encima de `CERCO.tributoMaximo` veces la producción por minuto de las plazas de la defensora: `cerco.tributo_excesivo`. Sin tributo, el de por defecto.
- Se acaba la relación activa del par (la guerra) y nace el vasallaje atacante (señora) → defensora.
- `sin_rebelion_hasta = ahora + CERCO.sinRebelionMinutos`: hasta entonces `rebelionVasallo` se rechaza (`cerco.sin_rebelion_aun`).

### 5.6 Tributo (`avanzarTributos`, como flujo continuo)
**Se paga en el paso de minuto de cada plaza vasalla** (decisión **Q3** del autor, 2026-10-24): sin eventos nuevos en la cola, y en **enteros con resto oculto** (C3b): cada plaza acumula su parte en un resto oculto y paga las unidades enteras, sin pasar de su stock; lo que no paga en ese minuto se pierde (no es deuda). **Lo que no cabe en el almacén de la capital se paga igual y se pierde** (5A-2, 2026-10-24, como el TypeScript). `cantidadPorMinuto` va en milésimas (contrato `Tributo`). Lo que sigue describe la regla de reparto y de tope.
Por cada vasallaje activo con tributo (decidido el 2026-10-11): el pactado `cantidadPorMinuto` se **reparte a partes iguales entre todos los asentamientos de la vasalla**; cada uno paga `min(su stock del recurso, su parte)` (si es > 0) y todo se suma al almacén de la **capital de la señora** (`encontrarCapital`, §3.7; topado por capacidad: el exceso se pierde). Un evento `diplomacia.tributo_pagado` por plaza que paga (`señoraId` = la capital). Sin capital o sin plazas de la vasalla, no hay pago. Una plaza vasalla **tomada** por los rebeldes no paga mientras lo esté ([`Orden_Publico.md`](Orden_Publico.md) §10.2); su parte no pasa a las demás.

### 5.7 Liga y Gran Rey (`computeLigas`)
No se guarda. Componentes conexas del grafo de relaciones **activas de alianza y de vasallaje** con ≥ 2 Facciones: **la guerra no une** (decisión del autor del 2026-11-11; antes contaba cualquier tipo, la guerra incluida). Dos Facciones en guerra pueden estar en la misma Liga solo si las une otro camino de alianzas o vasallajes (`politica::liga::une`; una guerra que nace o acaba no marca ninguna Liga). `tieneVasallaje`: hay un vasallaje activo dentro. **Gran Rey:** la Facción señora de la
Liga que **nunca es vasalla** dentro de esa misma Liga (la primera que cumple).

### 5.8 Predicados de relación (en `pertenencia.ts`)
`estanAliadas` (alianza activa), `estanEnGuerra` (guerra activa), `compartenVision` (alianza **o** vasallaje, cualquier sentido), `grupoDePuerta` (§4.3) y, en Rust (2026-12-11), `comercian` (misma Facción, acuerdo comercial firmado, alianza o vasallaje; §5.10).

<!-- parametros:RELACION_PROPUESTA -->
```json
{
  "caducidadDias": 3
}
```
<!-- /parametros -->

### 5.9 Defender al vasallo (`conReputacionDeVasallos`, al aplicar el resultado de una batalla)
```
vasalla = bando defensor.faccionId   (si no hay Facción, nada)
para cada señora con un vasallaje activo sobre vasalla:
    presente = algún héroe de la señora en el bando defensor, con participo = true en el resultado
    presente  y gana el defensor : reputación(señora) += bonusDefenderVasallo
    !presente y gana el atacante : reputación(señora) += penalizacionNoDefenderVasallo
    en cualquier otro caso       : nada
```
Vale para cualquier batalla cuyo defensor sea de la vasalla (plaza —asalto o salida de un cerco—, caravana, y lo que venga), por las dos vías: la batalla de Unity (`conReputacionDeVasallos`, con los héroes que participaron) y el combate con números (`atacar` contra una plaza, una columna o una caravana: `conDefensaDeVasallo` en `session/comandos/interaccion.ts`, con los héroes que defendieron). Las dos usan `ajustesPorDefensaDeVasallo` (`engine/reputacion.ts`). Con números, defienden una plaza sus residentes y, en el cupo que dejan, los héroes de la propia Facción o de una aliada que estén dentro (`Combate.md` §3.2): la señora está presente si tiene un héroe dentro de la plaza de su vasalla; si no, aparece ausente y paga la penalización cuando la plaza cae.

### 5.10 Acuerdo comercial (Rust, 2026-12-11; diseño de comercio y caravanas §4, decisión del autor)

> **Implementado en Rust (2026-12-11).** `crates/politica/src/{relaciones,propuestas,traslado}.rs` y `crates/nucleo/src/nucleo/diplomacia.rs`; órdenes del contrato `proponer_acuerdo_comercial` y `romper_acuerdo_comercial` (comandos extendidos 10 y 11); foto `BAN77`. Pruebas: `crates/politica` (`el_acuerdo_comercial_convive_con_la_alianza_y_no_se_firma_en_guerra`, `comercian_con_acuerdo_alianza_o_vasallaje_y_no_sin_nada_o_en_guerra`), `crates/nucleo/tests/diplomacia.rs`.

Un **pacto entre dos Facciones**, aparte de la alianza, el vasallaje y la guerra: **no ocupa la «una relación activa por par»** (§5.2) y convive con ellas. Es lo que abre el comercio con las plazas de la otra Facción (rutas y encargos, toma a distancia y ver sus órdenes en vivo: `Comercio_Caravanas.md` §5.8.8, §5.8.10, §8.4).

- **Proponer** (`ProponerAcuerdoComercial { heroe, a, b }`): autoridad diplomática de `a` (como la alianza). Condiciones (`exigir_acuerdo_posible`): par válido (distintas, existen), **sin guerra entre las dos** (`diplomacia.en_guerra`), **sin acuerdo ya firmado** (`diplomacia.ya_hay_acuerdo`), las dos con **Rey** (`diplomacia.sin_rey`) y sin otra propuesta de acuerdo pendiente del par (`diplomacia.ya_pendiente`). **Sin reputación, sin tope de alianzas**: son cosas de la alianza. Caduca a `RELACION_PROPUESTA.caducidadDias` como la de relación.
- **Responder / retirar:** con `ResponderRelacion` y `RetirarRelacion`, los mismos cargos y caminos que la alianza (el Rey de B contesta; la autoridad de A retira). **Aceptar** vuelve a mirar todo lo anterior y que ninguna de las dos tenga una batalla abierta (`diplomacia.batalla_abierta`); firma el acuerdo (`desde = ahora`) sin crear relación y sin tocar la reputación. Los hechos de proponer, aceptar, rechazar y retirar son los de siempre (`diplomacia.relacion_*`) con `tipo` 2.
- **No caduca.** Dura hasta que se rompe.
- **Romper** (`RomperAcuerdoComercial { heroe, a, b }`): autoridad diplomática de `a`; sin acuerdo firmado, `diplomacia.sin_acuerdo`. **Sin reputación** (no es una traición). Emite `diplomacia.acuerdo_roto` `{ faccionA, faccionB, faccion }` (`faccion` = quien lo rompió).
- **La alianza y el vasallaje lo traen por defecto**, sin firmar nada: `comercian(a, b)` es verdadero con misma Facción, acuerdo firmado, alianza activa o vasallaje activo. Si se rompe una alianza (o un vasallaje) pero se había **firmado el acuerdo aparte**, el acuerdo sigue; si solo lo traía la alianza, se acaba con ella.
- **No se firma en guerra; declarar la guerra lo rompe:** al nacer cada relación de una guerra (también las arrastradas, §5.4) se rompe el acuerdo del par y se descartan sus propuestas pendientes; el hecho `diplomacia.acuerdo_roto` va sin `faccion` (nadie lo rompió).
- **Anexión y fusión** (§6.3): los acuerdos firmados del origen se rompen y **no pasan al destino** (`diplomacia.acuerdo_roto` sin `faccion`); las propuestas que nombraban al origen se descartan como las demás. Una Facción con acuerdos firmados **no se disuelve** al quedarse sin ciudadanos y sin relaciones activas (§3.3).
- **Qué se ve:** `Faccion.acuerdos_comerciales` (público) y la `PropuestaRelacion` con `RELACION_COMERCIO`.

## 6. Anexión y fusión

### 6.1 Anexión (A absorbe a B)
- **Proponer** (`proponerAnexion`): Rey o Embajador de A, **también cuando la orden llega por la administración** (desde el 2026-12-21: la administración no se salta este cargo; un héroe sin él, `no_autorizado`). `exigirAnexionPosible`: distintas; existen; **B tiene Rey**; B **no es vasalla de una tercera** (si su señor es A, vale: el vasallaje termina con la anexión). Una
  sola pendiente del par en cualquier sentido. `expiraEn = ahora + ANEXION.caducidadDias`; `propuestaPor` = el actor.
- **Responder** (solo el Rey de B): rechazar la quita; aceptar vuelve a mirar `exigirAnexionPosible`, que quien la propuso **siga siendo Rey o Embajador de A** (desde el 2026-12-21; si no, `diplomacia.proponente_ya_no_es_rey` y la propuesta sigue pendiente hasta que caduque o se retire) y que **ninguna de las dos tenga batalla abierta** (que ataque o defienda una, o que algún héroe suyo combata en una, como bando o incorporado: 5F-3), y ejecuta `anexionar` → `trasladarFaccion(B → A)` (§6.3).
- **A conserva** nombre, Rey, Embajador, sigilo, reputación, experiencia y tecnología; de B se pierden sus cargos de Facción, sigilo, reputación, experiencia y tecnología. Evento público `diplomacia.anexion`.

### 6.2 Fusión (A y B se disuelven en C)
- **Proponer** (`proponerFusion`): el Rey de A, que fija `nuevoNombre` y `nuevoReyId`. `exigirFusionPosible`: distintas; existen; las dos tienen Rey; `nuevoReyId` es el Rey de A o el de B; nombre no vacío tras recortar;
  ninguna es vasalla de una tercera. **El nombre se revisa como en `crearFaccion`:** no vacío y no usado por otra Facción (sin mirar mayúsculas); las dos que se disuelven no cuentan, así que C puede quedarse con el nombre de una. `propuestaPor = a.reyId`.
- **Responder** (Rey de B): aceptar vuelve a mirar todo lo anterior, que `a.reyId` siga siendo `propuestaPor` y que no haya batalla abierta (como en la anexión, también un héroe de las dos incorporado: 5F-3).
- **Nace C:** `id = faccion-fusion-{instante}-{A}-{B}`, `nombre`, `sigilo` de A, `reyId = nuevoReyId`, `embajadorId = null`, `experiencia = max`, `reputacion = max` y `prestigio = max` de las dos (tanda 69), `nivel = calcularNivelFaccion`,
  `ciudadanosIds` vacío (luego se llenan), tecnología = **unión** (aparecidas y adoptadas; reveladas menos las ya aparecidas). **Capitales:** la marca de capital de cada plaza sale; solo la que tenía designada el Rey
  electo pasa a `C` (`capitalDeFaccionId = C`), tal cual, sin mirar si sigue vigente (5A-5: `capitalDesignada` ya ignora una marca sin Palacio activo); `capitalDesignadaEn` de C queda sin definir. Después `trasladarFaccion(A → C)` y `trasladarFaccion(B → C)`. El Rey que no lo es de C queda como ciudadano.

### 6.3 `trasladarFaccion(origen → destino)` (ruta única)
Todo lo que lleva el id de `origen` pasa a `destino`, en este orden de efectos:
- **Relaciones activas del origen:** un **vasallaje en el que el origen es señor** pasa a `destino` (misma vasalla, mismo tributo) **salvo** que la vasalla sea el propio destino o `destino` ya tenga una relación
  activa con ella (entonces queda `rota`). Todas las demás relaciones activas del origen (alianzas, guerras, vasallajes en que es vasalla) pasan a `rota`, **sin reputación**. Los **acuerdos comerciales** del origen (§5.10) se rompen también y no pasan al destino (`diplomacia.acuerdo_roto`).
- **Memoria:** la de `destino` y la del origen se funden (exploración por unión de bits; fichas e informes: gana la de `destino` si chocan, y se descartan las de plazas ya propias). La del origen se borra.
- **Tecnología:** se borra la del origen; `primeros[tec].faccionId` apunta a `destino` si era el origen.
- **Facciones:** el origen desaparece; `derrotadaPor` que apuntaba al origen apunta a `destino`, salvo la del propio destino, que deja de estar derrotada (no se está derrotada por una misma; desde el 2026-11-29: antes quedaba «derrotada por sí misma» y una relación posterior tumbaba el servidor); `destino.ciudadanosIds` = unión (sin repetir, el destino primero) y cada uno conserva su rango: el Recluta del origen sigue de Recluta (en la anexión y en la fusión).
- **Asentamientos, ejércitos, caravanas, rutas de la red, Aedas residentes, Miradas:** su `faccionId` pasa a `destino`. Las épicas cumplidas del origen se **suman** a las de `destino`.
- **Propuestas** (anexión, fusión, relación) que nombraban al origen se descartan; las que otros hacen a `destino` siguen.
- **No se tocan:** `solicitudesIds` del origen (desaparecen con él), `salidasFaccionPorHeroe`. La marca `capitalDeFaccionId` del origen **se borra** de sus plazas al pasar a `destino`.
- **Antigüedad de las plazas (5F):** en la anexión, las del origen son del destino desde el instante de la anexión (la capital efectiva del destino no cambia, como en una conquista: 5C-1); en la fusión conservan la suya, y la capital de C sin designar es la plaza más antigua de las dos (Doc 2.6).
- **Cercos (2026-12-22):** los que puso el origen pasan al destino como atacante. Si el destino no está en guerra con la defensora, se la declara (`trasladar`); si son amigas, el siguiente paso de minuto de la plaza lo levanta sin castigo. Si la trasladada es la defensora, la plaza pasa a ser del destino: se levantan los cercos de sus amigas; los demás siguen contra el destino, con la guerra declarada si no la había y con hora y aviso nuevos (`cerco.cambia_de_defensor`).
- **La puerta (5F):** tras el traslado, quien está dentro de una plaza, un pueblo o una avanzada que ya no le admite (un aliado del origen dentro de una plaza suya, o un ciudadano del origen dentro de la de una enemiga del destino) sale al mapa con lo suyo, como al cerrar la puerta, con el motivo `cambia_de_dueno` de la conquista (`heroe.expulsado`; 5F-9, decisión del autor del 2026-10-25).
- **Cargos locales (5E, al integrar con 5F):** van con la plaza. Quien reside en una plaza del origen pasa con ella al destino y conserva sus cargos; en Rust las plazas cambian de Facción **antes** que los ciudadanos, porque quien deja de ser de la Facción dueña de su plaza pierde sus cargos en ella (§3.4).
- **Gran Fundición (5F, `// DUDA:`):** si las dos tenían una, la Facción que queda tiene dos; ninguna regla dice que se pierda una (la regla «una por Facción» es de construir), y se quedan las dos.

<!-- parametros:ANEXION -->
```json
{
  "caducidadDias": 3
}
```
<!-- /parametros -->

<!-- parametros:FUSION -->
```json
{
  "caducidadDias": 3
}
```
<!-- /parametros -->

## 7. Títulos de prestigio (`calcularTitulos`, por reevaluación)

Se recalculan enteros cuando cambia lo que miran (Facciones, plazas, relaciones, héroes) y como muestreo de baja frecuencia, tras la reputación, y no dan ningún beneficio mecánico. Con ≥ 1 Facción:
- **Facción más grande:** más asentamientos; empate: mayor población total.
- **Mayor poder económico:** más oro sumando los almacenes de sus plazas.
- **Ejército más grande:** más soldados sumando los escuadrones de **todos sus ciudadanos**, estén donde estén.
- **Gran Rey:** la Facción cima de una Liga por vasallaje (§5.7), si la hay (la primera Liga que tenga).
- **Mecenas de los Aedas:** `valor = épicas cumplidas × 10 + Aedas residentes`; gana el mayor y solo existe si es > 0.
En cada caso desempata el **orden de la lista de Facciones** (el sort es estable). `narrarCambiosDeTitulo` compara con los de la evaluación anterior y emite `titulo.cambia_manos` (el poseedor cambió) o `titulo.nace`
(no existía un título de ese nombre antes), públicos, cantados por los Aedas; no emite nada cuando un título desaparece.

**Cadencia (5F, decisión 12 del plan del sistema 5; C15):** un solo plazo **global** en la cola (prioridad 10, `Reloj_Y_Eventos` §2), cada `TITULOS.cadenciaMinutos` de mundo, que se arma solo
cuando pasa algo en el mundo (una orden aceptada o un evento de la cola que no sea el propio plazo) y no hay otro pendiente: un mundo sin nada que se mueva no deja nada en la cola. Al vencer se
recalculan todos con lo que hay en ese instante y se narran los cambios contra los guardados (estado de la foto). La cifra es un placeholder.

**Margen del aspirante (decisión del autor del 2026-10-25, calibración del batch político P2):** un título con poseedor solo cambia de manos si la aspirante (la mejor de la medida) **supera a la
poseedora en un `TITULOS.margenAspirante` (5 %)**: `aspirante > poseedora × (1 + margen)` en la medida principal (asentamientos, oro, soldados, valor de mecenazgo); en la Facción más grande, a
igual número de asentamientos se compara la población con el mismo margen. Si no la supera, la poseedora lo conserva con su propio valor. La poseedora es la de la evaluación anterior (los títulos
guardados); si ya no existe, o el título nace, gana la mejor sin margen. El Gran Rey no lleva margen (lo da la Liga). Sin estado nuevo: se compara con lo guardado. Prueba:
`politica::titulos::pruebas::la_aspirante_tiene_que_superar_a_la_poseedora_en_un_cinco_por_ciento`.

<!-- parametros:TITULOS -->
```json
{
  "cadenciaMinutos": 10,
  "margenAspirante": 0.05
}
```
<!-- /parametros -->

## 8. Derrota (`registrarDerrota`)
Se llama al caer una plaza (conquista por asedio, batalla o ruina). Si la Facción **no conserva ninguna**, `derrotadaPor = ganadora` (o `null` si colapsó sola). Una Facción sin plazas **no desaparece**: sus héroes
siguen, residen en campamentos y puede volver a fundar (al fundar, `derrotadaPor` se borra). Un señor sin plazas libera a sus vasallos (§5.5). Una plaza **tomada** por los rebeldes sigue siendo de su Facción y cuenta como plaza suya (mantenimiento no cobra, pero a los 7 días tomada cae en ruinas); antes, solo la conquista de un enemigo se la quita ([`Orden_Publico.md`](Orden_Publico.md) §10).

## 9. Eventos y consumidores

| Evento | Quién lo emite |
|---|---|
| `faccion.creada`, `faccion.solicitud_ingreso`, `faccion.ciudadania_union`, `faccion.solicitud_denegada`, `faccion.solicitud_cancelada` (2026-11-19), `faccion.abandonada`, `faccion.disuelta` (2026-11-29, §3.3), `faccion.nivel_subio`, `faccion.capital_designada`, `faccion.admision_en_ataques`, `faccion.ascenso`, `faccion.expulsado`, `faccion.puerta_cambiada`, `faccion.abandono_aviso`, `cargo.relevo` (§3.4b, §3.4c) | comandos y citas |
| `faccion.prestigio` `{ faccion, ganado, total, motivo }` (`motivo`: 1 victoria, 2 conquista, 3 fundación, 4 ascenso, 5 comercio) | combates, batallas, conquistas, fundaciones, ascensos y órdenes de mercado (§3.5b) |
| `cargo.rey_asignado`, `cargo.embajador_asignado`, `cargo.local_asignado` | comandos |
| `ciudadania.residencia_cambiada`, `…_dejada`, `…_en_campamento` | comandos |
| `diplomacia.acuerdo_roto` `{ faccionA, faccionB, faccion? }` (2026-12-11, §5.10) | `romperAcuerdoComercial` (con `faccion` = quien rompe), declarar la guerra, anexión y fusión (sin `faccion`) |
| `diplomacia.relacion_propuesta`, `_aceptada`, `_rechazada`, `_retirada`, `relacion_rota`, `guerra_declarada`, `paz_propuesta`, `paz_firmada`, `rebelion_vasallo`, `vasallo_liberado`, `vasallo_conquistado`, `tributo_pagado` | comandos y tick |
| `diplomacia.anexion_propuesta/_rechazada/_retirada`, `diplomacia.anexion`, `diplomacia.fusion_propuesta/_rechazada/_retirada`, `diplomacia.fusion` | comandos |
| `asentamiento.puerta_fijada`, `asentamiento.veto` | comandos |
| `titulo.cambia_manos`, `titulo.nace` | tick |
La crónica de los Aedas canta la anexión, la fusión, la liberación de vasallos y los títulos (→ `Tecnologia_Aedas.md`).

## 10. Orden de los eventos del mismo instante
(Prioridades en [`Reloj_Y_Eventos.md`](Reloj_Y_Eventos.md) §2, prioridad 9.) Liberar vasallos de señores desarmados → tributo → experiencia de construcción y niveles → `avanzarReputacion` y `sinSolicitudesCaducadas` → reposición de mercados → títulos.

## 11. Invariantes

| Invariante | Test que lo vigila |
|---|---|
| Quien crea una Facción es su primer ciudadano y Rey; un héroe, una Facción; cooldown de creación (en Rust, desde el 2026-11-19, enfriamiento de ingreso: §3.2) | `comandosMembresiaFaccion.test.ts` |
| Pedir entra una vez en la lista; aceptar da ciudadanía y quita la solicitud; denegar solo la quita | `faccion.test.ts`, `comandosMembresiaFaccion.test.ts` |
| `cambiarResidencia`: deja la vieja, toma la nueva, traslada el campamento, solo en la propia Facción; cooldown | `faccion.test.ts`, `comandosResidencia.test.ts` |
| `dejarResidencia` y `dejarFaccion` liberan la casa y los cargos locales; el héroe sigue ciudadano o no | `comandosResidencia.test.ts` |
| Residir en un campamento y reubicar de una ruina | `residenciaMercenaria.test.ts` |
| Rey/Embajador/cargos locales: quién puede ser designado y en qué orden | `cargos.test.ts` |
| Capital: Palacio activo, marca única, cooldown, sin cooldown si se perdió | `capital.test.ts` |
| Sigilo: catálogo, duplicado exacto, `sigiloLibre` determinista | `sigilo.test.ts` |
| Puerta: grupos, capas (residente > veto > grupo), propia Facción nunca bloqueada | `puerta.test.ts` |
| Proponer y responder alianza/vasallaje, una sola pendiente, caducidad, revalidación | `comandosDiplomacia.test.ts` |
| El acuerdo comercial convive con la alianza, no se firma en guerra, la guerra y la anexión lo rompen, y `comercian` | `crates/politica/src/{relaciones,propuestas,traslado}.rs`, `crates/nucleo/tests/diplomacia.rs` |
| El prestigio solo sube y se gana por cada hecho; el tope de alianzas mira a las dos Facciones al proponer y al aceptar | `crates/politica/src/{faccion,propuestas}.rs`, `crates/nucleo/tests/prestigio.rs` |
| Eventos de diplomacia (guerra, paz, rebelión, tributo, liberación) | `eventosDominioDiplomacia.test.ts` |
| Anexión: propuesta, respuesta, traslado, relaciones, desarme del señor | `comandosAnexion.test.ts` |
| Fusión: propuesta, respuesta, qué hereda C, capital, relaciones | `comandosFusion.test.ts` |
| Derrota: solo se anota si no queda plaza | `derrotas.test.ts` |
| Vasalla conquistada por un tercero (traspaso, tributo, guerras, casos sin efecto) | `vasallaConquistada.test.ts` |
| Defender al vasallo (bonus, penalización, sin efecto; con números y en Unity) y guerra tras romper una alianza (ventana y quién paga) | `reputacionVasallos.test.ts`, `batallas.test.ts` |
| Títulos y experiencia | `eventosDominioTitulos.test.ts`, `experienciaFaccion.test.ts` |

## 12. Casos límite y decisiones que parecen raras
- **`derrotadaPor` no caduca mientras la Facción no tenga plaza:** si una vasalla ya conquistada, sin plazas, se hace vasalla de otra Facción distinta del conquistador, en la reevaluación siguiente pasa a ser vasalla del conquistador.
- **El señor «debe defender» solo como reputación** (decidido el 2026-10-12): no hay obligación en el motor; no defender cuesta reputación y es todo el castigo.
- **Una propuesta caducada no desaparece sola:** queda en la lista hasta que se añade otra del mismo tipo (que poda las caducadas) o se contesta; ya no se puede contestar ni cuenta como «pendiente».
- **Declarar guerra no arrastra a los aliados del bando contrario con los que ya hay relación:** solo se salta quien tiene una relación activa con el atacante; el objetivo directo, si la tiene, hace fallar todo.
- **El tributo se reparte entre todas las plazas de la vasalla:** una plaza sin stock no paga y las demás no cubren su parte; con `cantidadPorMinuto = 0` no pasa nada.
- **La alianza da reputación mínima:** el bonus por alianza (`bonusPorMinutoAlianzaActiva`) es menor que el decaimiento, así que por sí sola no sube una reputación por encima de ~0,05 (suman varias alianzas).
- **El Embajador designado puede ser el propio Rey**, y al irse el Rey el Embajador se vacía si el heredero era él mismo.
- **`asignarRey` con Rey ya presente** es un traspaso: el antiguo sigue siendo ciudadano; el Embajador no se toca.
- **La puerta cerrada a `aliados` cierra también a vasallos y señores** (el grupo los incluye).
- **Un veto no alcanza a un residente:** se rechaza al vetar, y si alguien vetado acaba residiendo (p. ej. reubicado desde una ruina, que no mira los vetos) entra siempre.

## 13. Divergencias
Anotadas en [`Divergencias.md`](Divergencias.md).

## Decisiones del autor del 2026-10-27 (paridad con TypeScript)

Confirmadas por el autor al repasar las dudas de la paridad (plan «Paridad con TypeScript: plan de tandas», D1-D16): describen lo que ya hace el motor y pasan a ser la regla.

- **D9:** la reputación es un ritmo continuo: con alianzas cuyo bonus no supera al decaimiento queda en **0**, sin el resto que dejaba el TypeScript.

## Catálogo de eventos

Los códigos de los hechos de dominio de este documento (4H T5, 2026-10-23; contrato 05 §8). La prueba `crates/nucleo/tests/catalogo.rs` lee el bloque de cada documento de `Docs/Mechanics` y exige que todo código que emite el núcleo esté en alguno, y que los que el núcleo aún no emite figuren como paridad pendiente en `Docs/Mecanicas a desarrollar.md`. `asentamiento.veto` y `cargo.local_asignado` se emiten desde 5E; los ocho de la anexión y la fusión y los dos de los títulos se emiten desde 5F (2026-10-25); los diez de 5B se emiten desde el 2026-10-24 (y `faccion.solicitud_cancelada` desde el 2026-11-19), `faccion.nivel_subio` y `faccion.capital_designada` desde 5C y los doce de las relaciones (`diplomacia.relacion_propuesta`, `_aceptada`, `_rechazada`, `_retirada`, `diplomacia.relacion_rota`, `diplomacia.guerra_declarada` —que sustituye a `faccion.guerra_declarada`—, `diplomacia.paz_propuesta`, `diplomacia.paz_firmada`, `diplomacia.rebelion_vasallo`, `diplomacia.vasallo_liberado`, `diplomacia.vasallo_conquistado`, `diplomacia.tributo_pagado`) y `faccion.admision_en_ataques` desde 5D (el mismo día).

<!-- eventos -->
```json
[
  "asentamiento.veto", "cargo.embajador_asignado", "cargo.local_asignado", "cargo.relevo", "cargo.rey_asignado", "faccion.abandono_aviso", "ciudadania.residencia_cambiada", "ciudadania.residencia_dejada",
  "ciudadania.residencia_en_campamento", "diplomacia.acuerdo_roto", "diplomacia.anexion", "diplomacia.anexion_propuesta", "diplomacia.anexion_rechazada", "diplomacia.anexion_retirada",
  "diplomacia.fusion", "diplomacia.fusion_propuesta", "diplomacia.fusion_rechazada", "diplomacia.fusion_retirada", "diplomacia.guerra_declarada", "diplomacia.paz_firmada",
  "diplomacia.paz_propuesta", "diplomacia.rebelion_vasallo", "diplomacia.relacion_aceptada", "diplomacia.relacion_propuesta", "diplomacia.relacion_rechazada",
  "diplomacia.relacion_retirada", "diplomacia.relacion_rota", "diplomacia.tributo_pagado", "diplomacia.vasallo_conquistado", "diplomacia.vasallo_liberado",
  "faccion.abandonada", "faccion.admision_en_ataques", "faccion.ascenso", "faccion.expulsado", "faccion.puerta_cambiada", "faccion.capital_designada", "faccion.ciudadania_union", "faccion.creada", "faccion.disuelta", "faccion.nivel_subio", "faccion.prestigio",
  "faccion.solicitud_cancelada", "faccion.solicitud_denegada", "faccion.solicitud_ingreso", "titulo.cambia_manos", "titulo.nace"
]
```
<!-- /eventos -->

# Fundación y refundación

> **Reescrito el 2026-10-13** para el mundo reactivo; distancias de fundación calibradas: separación mínima entre plazas **30** (**10** el 2026-11-04, **20** desde el 2026-11-05 y **60** desde el 2026-11-23, `FUNDACION.separacionPlazas`) y exclusión de **20** respecto a un campamento (Doc 1.8; **60** desde el 2026-11-23), y desde el 2026-11-23 a **12** o más de todo nodo de recurso (**10** desde el 2026-11-25) (`FUNDACION.distanciaMinimaANodo`). El «cómo funcionaba» está en `typescript-final:Docs/Mechanics/Fundacion_Y_Refundacion.md`.

## 1. Alcance y fuentes

Cubre la **Caravana de Fundación** —la única forma de fundar un asentamiento— desde que se prepara hasta que funda, se desarma o caduca, y la **refundación**: cómo una Facción que se quedó sin plazas compra esa caravana en un campamento de mercenarios con un fondo común.

- **Verificado contra:** `30c30cd` (2026-10-12).
- **Fuentes:** `engine/expansion.ts`, `engine/refundacion.ts`, `engine/nombresDeCiudades.ts`, `session/comandos/expansion.ts` (`lanzarCaravanaFundacion`, `desarmarCaravanaFundacion`, `fundar`), `session/comandos/mercenarios.ts` (`aportarARefundacion`, `retirarDeRefundacion`, `comprarCaravanaDeRefundacion`),
  `engine/settlement.ts` (`fundarAsentamiento`, `exigirPuertaDeFundacion`), `engine/faccion.ts` (`calcularCapFundacion`), `engine/asentamientoQuery.ts` (cooldown de caravanas).
- **Canon:** [`Docs/Game/1_Sistema_de_Mundo_y_Territorio.md`](../Game/1_Sistema_de_Mundo_y_Territorio.md) 1.2, 1.7, 1.8, 1.9b.
- **No está aquí** (está en su documento):
  - El **estado inicial del asentamiento** que nace (edificios, población, almacén, zona de influencia), la validación `fundarAsentamiento` y la viabilidad de un sitio → [`Economia_Construccion.md`](Economia_Construccion.md) §3.
  - **Enganchar** la caravana a una columna (`adjuntarCaravana`), soltarla, escoltarla y que `caravanasAlEntrar` la aparque → [`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md) §9.
  - El campamento de mercenarios donde se compra: su colocación → [`Generacion_Del_Mundo.md`](Generacion_Del_Mundo.md) §11; su mercado y sus residentes → [`Comercio_Caravanas.md`](Comercio_Caravanas.md) §9. El almacén personal → `Movimiento_Ejercitos.md` §3.
  - Interceptar la caravana de fundación → [`Combate.md`](Combate.md) §7.1. Las demás caravanas (`comercial`) → `Comercio_Caravanas.md`.

Corre por **eventos**: la caravana de fundación tiene un plan (vuelve sola, se desarma al llegar) y un evento de caducidad ([`Reloj_Y_Eventos.md`](Reloj_Y_Eventos.md)). Sin titular vuelve sola a su origen, si sigue siendo de su Facción: si se conquistó, la caravana se pierde (`fundacion.caravana_perdida`) y lo que costó no va al conquistador, ni al volver ni al desarmarla (desde el 2026-11-29); si una plaza anfitriona cae, las caravanas aparcadas en ella se destruyen (Doc 3.13.7).

## 2. Modelo de datos

La caravana de fundación es una `Caravana` de `tipo: 'construccion'`. Campos propios de esta mecánica:

| Campo | Significado |
|---|---|
| `id` | `caravana-fundacion-{origen}-{ids.siguiente()}` (el origen es una plaza o un campamento). |
| `faccionId` | **Su Facción**, siempre (D48): `faccionDeCaravana` usa este campo y, si falta, la Facción de la plaza de origen. |
| `origenAsentamientoId` | La plaza de origen; para la de un campamento lleva **el id del campamento** (y a la vez `origenCampamentoId`). |
| `origenCampamentoId?` | Solo la comprada en un campamento. |
| `contenido` | Lo que costó (el coste completo, o el de refundación): lo que se devuelve. |
| `titularId` | Quien la lleva y funda. Ver §4. |
| `caducaEn?` | Instante en que, suelta, caduca. |
| `aportes?` | Solo la de un campamento: `heroeId → recurso → cantidad` que puso cada aportante (para devolvérselo). |
| `estado`, `ruta`, `progreso`, `posicionActual` | `disponible` (parada) · `adjunta` (en una columna) · `retornando` (vuelve sola a su origen) · `aparcada` (dejada en una plaza con la orden de soltarla; desde el 2026-10-22 entrar con la columna ya no la aparca, entra con ella). |

**Fondo de refundación:** `CampamentoMercenarios.fondos`: `heroeId → recurso → cantidad`. Lo aportado por cada héroe en ese campamento.

> **Implementado en Rust (2026-10-24, 5G-b).** La Caravana de Fundación deja de ser la marca `caravana_fundacion` de la columna y es una entidad, `nucleo::CaravanaFundacion` en `Estado::fundacion` (`crates/nucleo/src/estado_fundacion.rs`, reglas en `nucleo/fundacion.rs`; foto **`BAN31`**, `BAN30` se rechaza): `{ id, faccion, titular, origen, posicion, contenido, aportes, situacion, caduca_en }`. El `id` sale del contador de las caravanas comerciales (en el contrato es `car-N`, una `Caravana` de tipo `CARAVANA_DE_FUNDACION`). `origen` es `Plaza(as)`, `Campamento(camp)` o `Ninguno` (la que da la administración con `DarCaravanaFundacion`, sin coste). `situacion` es `Disponible` (suelta y parada en su origen: es el único sitio donde está suelta), `Adjunta(ej)` o `Retornando(plan)`; el `aparcada` del TypeScript no existe (desde el 2026-10-22 entrar no aparca). El fondo es `EstadoFundacion::fondos: campamento → héroe → recurso → cantidad`, en unidades enteras. Sus dos plazos son eventos de la cola de prioridad 6 con la clave `entidad_fundacion(id)` (`Carga::Fundacion`: `Caduca` y `Llega`); cada cambio de situación sube su generación, así que a una caravana solo le queda en la cola el de la situación en que está y a la enganchada, ninguno.

## 3. El coste (`costoCaravanaFundacion`)

```
costo = FUNDACION.materialesIniciales                                     { madera, piedra, trigo, oro }
      + EDIFICIO_CATALOGO.granja.costo                                    (la granja inicial)
      + EDIFICIO_CATALOGO.vivienda.costo × FUNDACION.viviendasIniciales   (las viviendas iniciales)
      + madera += FUNDACION.costoMaderaExtraCaravana                      (fabricar la caravana en sí)
```

El Centro Urbano no cuesta nada. Con las cifras de hoy: `madera 290, piedra 60, trigo 10, oro 100` (desde el 2026-12-16, decisión del autor: más materiales iniciales y 6 viviendas iniciales en lugar de 3; antes `160, 20, 10, 100`).
**Coste de refundación** (`costoRefundacion`): cada recurso del coste normal × `MERCENARIOS.refundacion.porcentajeCoste` (0,4), **redondeado hacia arriba**, quitando los que quedan en 0 y los de `MERCENARIOS.refundacion.excluir`. Hoy: `madera 116, piedra 24, trigo 4` (antes del 2026-12-16, `64, 8, 4`).

> **Implementado en Rust (2026-11-08, tanda 69, T1):** **la refundación ya no pide oro.** `MERCENARIOS.refundacion.excluir` (`["oro"]`, en [`Campamentos_Mercenarios.md`](Campamentos_Mercenarios.md) §9) quita esos recursos del coste (`costo_refundacion`, `nucleo/fundacion.rs`; `excluidos_refundacion` en las reglas del comercio): 116 de madera, 24 de piedra y 4 de trigo desde el 2026-12-16 (antes 64, 8 y 4; y 40 hasta el 2026-12-05). El oro de los bandidos del anillo, que financiaba el fondo, ya no existe (su botín es madera, piedra, trigo y monedas: [`Combate.md`](Combate.md) §7.2). El coste de la fundación normal (`materialesIniciales`) no cambia.

> **Implementado en Rust (2026-10-24, 5G-b):** `Nucleo::costo_caravana_fundacion` y `Nucleo::costo_refundacion` (este, redondeado hacia arriba **a unidades enteras**, C3b). `FUNDACION.costoMaderaExtraCaravana` y `caducidadCaravanaHoras` los lee `asentamiento::Reglas`; `porcentajeCoste`, `comercio::ReglasMercenarios::porcentaje_refundacion`. La huella de las reglas no cambia (los bloques ya eran estos).

## 4. Lanzarla desde una plaza (`lanzarCaravanaFundacion`)

Comando `lanzarCaravanaFundacion { origenAsentamientoId }`; el **actor es el titular**. Condiciones, en este orden (`ExpansionInvalidaError`, salvo la primera, que es del comando):

1. El asentamiento existe y su Facción existe; el actor es un héroe.
2. El origen pertenece a la Facción.
3. El titular es **ciudadano** de la Facción.
4. **`nivelActual` ≥ 2** del origen (no el alcanzado: un origen degradado no puede lanzar).
5. **Cooldown de caravanas**: `ultimaCaravanaCreadaEn + CARAVANA_COOLDOWN.cooldownMinutos ≤ ahora`. El cooldown lo **comparte** con la caravana comercial; la de un campamento (§7) no lo toca.
6. **Cap de fundación**: `asentamientos efectivos < calcularCapFundacion(nivel de la Facción)`. Efectivos = plazas de la Facción **más** sus caravanas de fundación vivas: el cupo se **reserva al lanzar**, no al fundar. Cap por nivel: `CAP_FUNDACION_POR_NIVEL` (`calcularCapFundacion` toma el índice `min(largo, max(1, nivel)) − 1`).
7. El almacén del origen cubre `costoCaravanaFundacion()`.

Efecto: el almacén se descuenta, `origen.ultimaCaravanaCreadaEn = ahora`, y nace la caravana `disponible`, **sin destino**, parada en la plaza (`posicionActual = origen.posicion`), con `titularId`, `faccionId` y `caducaEn = ahora + 60 min × caducidadCaravanaHoras` (48 h). Evento `expansion.caravana_lanzada` a la plaza.

> **Implementado en Rust (2026-10-24, 5G-b):** `LanzarCaravanaFundacion { heroe, asentamiento }` (**156**; orden `lanzar_caravana_fundacion`, el héroe es el de la cuenta). Rechazos, en este orden: `asentamiento.desconocido`; `fundacion.no_ciudadano` (el titular no es ciudadano de la Facción de la plaza); `fundacion.no_resides` (reside en la plaza **y está dentro**: Proyecciones §5.2.4, `reside(A)`); `fundacion.nivel_insuficiente` (nivel operativo < 2); `caravana.en_cooldown` (`comercio.ultima_caravana` de la plaza, compartido con las comerciales: lanzar lo estampa); `fundacion.cap_alcanzado` (plazas + Caravanas de Fundación vivas de la Facción ≥ el cap de su nivel: el cupo se reserva al lanzar); `caravana.sin_recursos`. `creadas` lleva la caravana. Hecho `expansion.caravana_lanzada { caravana, heroe, faccion }`, de la plaza.

## 5. Fundar (`fundar`)

Un solo parámetro, opcional: el eje de la calle mayor (§5.7). Lo ejecuta el **titular**, con la caravana enganchada a su columna. Se funda **donde está la columna** (`columna.posicionActual`).

1. El actor es un héroe con columna (`sinColumna` si no); la columna lleva una caravana `construccion` con `titularId === actor` (y con `faccionId`); si no, `fundacion.sin_caravana`. Ha de ser además **Miembro**, no Recluta (`faccion.recluta`; 2026-12-24, rediseño del 23-12): lo mismo piden lanzar la caravana y comprar la de refundación.
2. **Fundadores** = el titular y los demás participantes de la columna, **solo los ciudadanos de la Facción de la caravana**, recortado a `FUNDACION.maxJugadoresFundacionGrupal` (5): unirse a la columna es el consentimiento (D12). Hace falta `exigirPuertaDeFundacion`: al menos `minFundadoresParaFaccionNueva` (1 hoy) fundadores; `exigeCiudadaniaPrevia` está desactivado, y el comando pasa `yaFueCiudadano = true`.
   > **Implementado en Rust (2026-10-25, 5E-3 y 5H), cambiado el 2026-12-11**: la plaza guarda sus fundadores (`Asentamiento::fundadores`, `heroesFundadoresIds`, foto `BAN35`, en el contrato `fundadores_ids`) y la conquista los borra. **Desde el 2026-12-11 «fundador» es solo un título**: mudarse ya no lo quita, y **el Líder ya no es Gobernador de oficio** (ni hay hecho `cargo.local_asignado` al fundar): la plaza nace sin Gobernador y solo lo nombra el Rey (§5.6).
   > **Implementado en Rust (2026-10-24, 5B)**: los fundadores son los participantes de la columna (el Líder primero) que son ciudadanos de su Facción, hasta `maxJugadoresFundacionGrupal`, y **pasan a residir en la plaza** al fundarla salvo lo dicho en §5.6 (dejan la plaza o el campamento donde vivieran; su campamento se traslada con ellos; desde el 2026-12-11 la mudanza **sí estampa** el cooldown de residencia). Sin ninguno, `fundacion.sin_fundadores`, después de `fundacion.sin_faccion` y antes de `fundacion.cap_alcanzado`. La columna sigue en el mapa, a la puerta: que se deshaga dentro (paso 5) es de 5G.
3. `fundarConCaravana` añade a lo de `fundarAsentamiento` ([`Economia_Construccion.md`](Economia_Construccion.md) §3: dentro del mapa, fuera de la tierra de cualquier Facción (también la propia) y sin pegarse a lo construido por otra, a `FUNDACION.separacionPlazas` (60) o más de toda plaza y a `FUNDACION.distanciaMinimaANodo` (10) o más de todo nodo, no agua ni celda no transitable ni pendiente de más de `FUNDACION.pendienteMaximaParaFundar` (0,3) ni bosque cerrado (la cima vale si no es empinada), tope de fundación) la exigencia de estar **a `MERCENARIOS.radioExclusionFundar` (60) o más de cualquier campamento** de mercenarios (estricto: a 60 exactos se funda).
   > **Implementado en Rust (2026-10-24, 5G-b)**: `fundar` gasta la Caravana de Fundación enganchada a la columna (la primera, si lleva varias; `fundacion.sin_caravana` si no lleva ninguna) y su hecho lleva `caravana`. Lo da el Líder de la columna (como antes): el titular va en ella mientras la lleva, por la regla de §7. El cap que mira es el de las plazas (la caravana ya ocupó el suyo al lanzarse).
   > **Implementado en Rust (2026-10-13)**: `Comando::Fundar` (`crates/nucleo/src/nucleo/zonas.rs`). Orden de las comprobaciones y códigos de rechazo: `fundacion.sin_caravana`, `fundacion.cap_alcanzado` (plazas de la Facción ≥ cap de su nivel), `fundacion.fuera_del_mapa`, `fundacion.sobre_agua`, `fundacion.no_transitable`, `fundacion.pendiente`, `fundacion.bosque_denso`, `fundacion.dentro_de_zona`, `fundacion.cerca_de_plaza`, `fundacion.cerca_de_campamento` y, desde el 2026-11-23, `fundacion.cerca_de_nodo`. Un rechazo no deja rastro.
   > **Implementado en Rust (2026-10-28, decisión del autor)**: **no se funda en bosque cerrado**: si la celda de la columna tiene una densidad de bosque de `FUNDACION.densidadBosqueMaximaParaFundar` (0,7) o más (la capa `densidad_bosque` del artefacto, 0-255: 179 o más), `fundacion.bosque_denso`, justo después de `fundacion.no_transitable`. Ese bosque se sigue cruzando (solo frena); en su orilla y en sus claros sí se funda. El aviso de viabilidad lo da en rojo con el mismo motivo (`territorio::Terreno::BosqueDenso`; `crates/nucleo/src/nucleo/zonas.rs`, `validar_fundacion`). Prueba: `nucleo/tests/territorio.rs::en_bosque_denso_no_se_funda`. Hasta que existan la economía y los héroes, la caravana la da la administración (`DarCaravanaFundacion`) y el nivel de Facción se fija a mano (`FijarNivelFaccion`); la columna del titular **no** se disuelve en la plaza (llega con las plazas habitadas).
   > **Implementado en Rust (2026-10-31, decisión del autor): se funda según la pendiente, no según la altura.** Desaparece `fundacion.sobre_cima`: en la cima se funda si la pendiente lo deja. Con más de `FUNDACION.pendienteMaximaParaFundar` (0,3 m/m, unos 17°) en el punto, `fundacion.pendiente`, justo después de `fundacion.no_transitable` y antes del bosque cerrado. La pendiente sale del raster de altura del artefacto, por diferencias centradas entre las celdas vecinas de 4 u (`mundo::Mundo::pendiente_en`); el aviso de viabilidad da el mismo motivo (`territorio::Terreno::Empinado`, `crates/nucleo/src/nucleo/zonas.rs`). El batch de población coloca sus plazas con la misma regla.
   > **Implementado en Rust (2026-11-18, decisión del autor): nada encima del río.** Tras la pendiente y el bosque cerrado, `fundacion.junto_al_rio` si el punto está a menos de la media anchura del cauce dibujado más `ORILLA_RIO.radio.plaza` del trazo de un río, o a menos de esa distancia de un lago o del mar. **Desde el 2026-12-24 son 1,35 u (101 m)**, lo justo para que el Centro Urbano y sus primeras casas queden en seco (decisión del autor: «quitar la limitación de fundar plazas junto a ríos o mar»; antes 8 u, para que la ciudad no tocara nunca el agua). La ciudad que nace a menos de 956 m del agua la tiene en cuenta al crecer y puede tender un puente ([`Trazado_Urbano.md`](Trazado_Urbano.md) §15). También en el aviso de viabilidad (`territorio::Terreno::JuntoAlRio`). Cifras y razón en [`Economia_Construccion.md`](Economia_Construccion.md) §14.3.
4. Nombre: `nombreDeCiudadLibre(nombres de las plazas existentes, id de la nueva)` (§8). Si no queda ninguno, la plaza se queda sin nombre.
   > **Implementado en Rust (2026-10-24, 5C)**: `politica::nombres::ciudad_libre` con la semilla `as-N` (el id del contrato de la plaza nueva); el nombre viaja en `fundacion.asentamiento_fundado` (`valores.nombre`) y en la ficha de la plaza. Fundar borra además la derrota de la Facción y da `NIVEL_FACCION.xp.fundacion` si ya tenía alguna plaza (Diplomacia_Facciones §3.5, §8).
5. **La caravana de fundación se gasta y la columna entra en la plaza que acaba de levantar** (decisión del autor del 2026-11-02, en el motor desde el 2026-11-11; `zonas::entrar_al_fundar`), como entraría a su puerta: una columna de un solo héroe entra como con `entrarEnAsentamiento`; un ejército o una columna con compañía se desarma y cada héroe entra como lo haría solo (como `guarnecer`). Los fundadores entran en su **residencia**: la tropa vuelve al campamento, los víveres al héroe y el **carro se queda con él** (se vacía a mano con `vaciarCarro`); un ejército que lleva caravanas adjuntas las conserva con su Líder. Quien no sea fundador entra de visita si la puerta le deja; si no, se queda fuera con su columna.
6. Los fundadores quedan dentro (`ubicacion: asentamiento`) y los que se mudan salen de cualquier campamento de mercenarios donde residieran (pasan a residir en la plaza nueva). Cada entrada emite `jugador.entra_en_asentamiento`.
7. **Nace protegida un día** (`protegidaHasta = fundadoEn + OCUPACION.proteccionMinutos`, como una plaza recién conquistada; Doc 1.2, 5.12.9; decisión del usuario del 2026-09-27 en el TypeScript, `settlement.ts`): mientras dure, no se puede plantar un cerco sobre ella (`combate.plaza_protegida`). No abre ventana de ocupación. Esta protección **no frena un levantamiento** (solo la de una conquista; [`Orden_Publico.md`](Orden_Publico.md) §9).
   > **Implementado en Rust (2026-10-24, calibración del sistema 4, M5)**: `zonas::fundar` llama a `proteger_al_fundar` (`nucleo/conquistas.rs`), que fija `protegida_hasta` y cita `SucesoCombate::FinProteccion` con la clave de `entidad_conquista(plaza)`: el mismo plazo y el mismo evento (`asentamiento.proteccion_terminada`) que tras una conquista; una conquista posterior sube la generación y descarta la cita. Sin cambio de foto (el campo ya existía). Prueba: `nucleo/tests/combate.rs::una_plaza_recien_fundada_nace_protegida_un_dia_y_luego_se_la_puede_asediar`.
   > **Implementado en Rust**: `zonas::fundar_ya` llama también a `fundacionales_de` (`nucleo/bandidos.rs`): la plaza recién fundada recibe hasta 3 campamentos de bandidos fundacionales de nivel 1 **en su tierra**, uno por sector (un sector sin sitio válido se queda sin él); no saquean hasta 24 h después de fundarse y no reaparecen al destruirlos ([`Orden_Publico.md`](Orden_Publico.md) §6.1). No se crean al avisar de la mudanza (§5.6), solo al fundar de verdad.
8. Eventos: `fundacion.asentamiento_fundado { asentamientoId, faccionId, caravanaId, posicion, heroesIds, nombre? }` y los de `fundarAsentamiento` (p. ej. experiencia de Facción: la fundación da `NIVEL_FACCION.xp.fundacion` solo si la Facción ya tenía alguna plaza).

### 5.6 Fundar con aviso de mudanza (decisión del autor, Víctor, 2026-12-11)

Fundar ya no muda a los fundadores a ciegas ni hace Gobernador al Líder.

1. Al dar la orden se calculan los fundadores y se valida todo como siempre. Si **algún fundador reside en una plaza**, la fundación **no se hace aún**: queda **pendiente 60 s** sobre la columna (`EstadoFundacion::pendientes`), hecho `fundacion.mudanza_pendiente`. Cada fundador que reside en una plaza recibe la pregunta «¿te mudas a la plaza nueva?» y la contesta con `responder_mudanza_al_fundar { heroe_id, mudarse }` (la da la cuenta del héroe; contestar lo mismo otra vez es `sin_cambios`; sin pregunta, `fundacion.sin_pendiente`). Los que residen en un **campamento** o en ningún sitio se mudan **sin preguntar** (allí no hay cargos que perder). Si ninguno reside en una plaza, se funda al instante y se mudan todos. **Los mercenarios no entran en esto:** no se les pregunta, no hacen esperar y no se mudan.
2. Se funda **cuando todos han contestado o a los 60 s**; **quien no contesta, no se muda**. Mientras tanto **la columna está parada**: se detiene si marchaba y se rechazan (`fundacion.en_mudanza`) las órdenes que nombran la columna o que mueven o cambian a un héroe de ella (marchar, perseguir, entrar en un lugar, unirse, separarse, fundar otra vez, soltar o enganchar caravanas...). El **Líder** puede cancelar con `cancelar_fundacion_pendiente { heroe_id }` (hecho `fundacion.cancelada`; `columna.solo_el_lider` si no lo es): no se funda y no se gasta nada. Si al llegar el momento ya no se puede fundar (otro fundó cerca, cap alcanzado, la columna o la caravana ya no están, batalla...), no se funda y el hecho `fundacion.no_fundada` lleva el `motivo` (el código del rechazo).
3. Al fundar, quien dijo sí (y los de campamento) se muda con `mudar_de_residencia` **aunque esté dentro del enfriamiento de 2 horas** de residencia, y **la mudanza arranca un enfriamiento nuevo** (`residencia_cambiada_en`); al mudarse pierde sus cargos en la plaza vieja. Quien dijo no o no contestó **sigue siendo fundador** pero **no se muda**: conserva residencia y cargos, y entra en la plaza nueva de visita si la puerta le deja. La misión H18 (`fundaciones`) cuenta a todos los fundadores. **La plaza nace sin Gobernador.**
4. Proyección (contrato 0.58.0, foto `BAN79`): `Heroe.mudanza_al_fundar { ejercito_id, punto, vence_en_ms, ya_contestado? }` (campo 54, solo en el héroe propio) y `Ejercito.fundacion_pendiente_hasta_ms` (campo 26, solo en lo propio). Códigos de orden: `ResponderMudanzaAlFundar` (258, código extendido 206 subcódigo 58; orden 250) y `CancelarFundacionPendiente` (259, extendido 206 subcódigo 59; orden 251).

> **Implementado en Rust (2026-12-11)**: `crates/nucleo/src/nucleo/zonas.rs` (`fundar`, `preparar_fundacion`, `fundar_ya`, `responder_mudanza`, `cancelar_fundacion_pendiente`, `cerrar_fundacion_pendiente`), el candado `rechazo_por_fundacion_pendiente` (`nucleo/fundacion.rs`) y el plazo `SucesoMilitar::VenceMudanza`; estado en `estado_fundacion.rs` (`FundacionPendiente`). `mudar_de_residencia` ya no quita al héroe de los fundadores de su plaza vieja. Pruebas: `nucleo/tests/fundar_mudanza.rs`.

### 5.7 La calle mayor la elige quien funda (decisión del autor, Víctor, 2026-12-24 y 25)

`fundar` lleva `calle_mayor`: **de norte a sur** o **de este a oeste**. La calle mayor es la calle ancha de la ciudad, la que lleva las puertas y, con ellas, los asedios ([`Trazado_Urbano.md`](Trazado_Urbano.md) §5.3, [`Murallas.md`](Murallas.md) §3): elegir su eje es elegir por qué dos lados se entra a la ciudad y se la ataca. No se puede cambiar después.

- **Sin elegir** (`EJE_DE_CALLE_NO_ESPECIFICADO`), a suertes, como hasta ahora.
- **Junto al agua** (río, lago o mar a menos de 956 m, `Trazado_Urbano` §15) la fija el agua y la elección no cuenta; no es un rechazo.
- Si la fundación queda pendiente de las mudanzas (§5.6), la elección espera con ella (`FundacionPendiente::calle`).
- La ciudad no guarda el eje aparte: `Urbe::fundar` se queda con la primera semilla de la cadena de la plaza cuyo eje es el elegido (`trazado::Eje::de_secano`), así que la foto de la ciudad no cambia. Pruebas: `nucleo/tests/urbanismo.rs::quien_funda_elige_el_eje_de_la_calle_mayor` y `nucleo/tests/fundar_mudanza.rs::lo_pendiente_va_en_la_foto`.

## 6. Desarmarla a mano (`desarmarCaravanaFundacion`)

Solo su **titular** (el actor), y solo si es `construccion`, está **`disponible`** (suelta: no enganchada ni volviendo) y a `≤ MOVIMIENTO.radioPuerta` de la posición de su origen (plaza o campamento); si no, `ExpansionInvalidaError`. Devuelve el coste (§7.2) y elimina la caravana. Evento `expansion.caravana_desarmada`.
La restricción de la puerta existe para que desarmar no sea mover el coste de un sitio a otro sin recorrer el camino: lo que anda sola o caduca ya lo devuelve donde toca.

> **Implementado en Rust (2026-10-24, 5G-b):** `DesarmarCaravanaFundacion { heroe, caravana }` (**157**): `caravana.desconocida`, `fundacion.no_titular`, `caravana.no_disponible` (enganchada o volviendo). La suelta está siempre parada en su origen, así que la puerta no se mira aparte; como en el TypeScript, el titular no tiene que estar allí. Devuelve como §7.1 y emite `expansion.caravana_desarmada { caravana, heroe, faccion, devuelto }` (con `campamento` si es de uno).

### 6.1 Espera dentro y se la lleva el ejército que sale (decisión del autor del 2026-10-27)

> **Implementado en Rust el 2026-10-27.** Sustituye a lo de este documento que diga que la suelta está «en la puerta» o que solo la engancha su titular.

- **Espera dentro.** La caravana suelta (`Disponible`, `CARAVANA_DISPONIBLE` en el contrato) está **dentro** de su origen, la plaza o el campamento donde se lanzó o se compró, ligada a su Facción. No está en el mapa: no se ve en la `VISTA`, no se ataca ni se persigue. La ve su Facción en `FACCION` (con `origen_asentamiento_id` / `origen_campamento_id`).
- **Se la lleva el ejército que sale.** Cualquier ciudadano de su Facción que salga de ese lugar **como ejército** puede llevársela: campo `caravana_fundacion` de `MovilizarEjercito` y `SalirDelCampamento` (este, solo con política de unión: una columna personal no lleva caravanas, `columna.personal_sin_caravanas`) y de `PartirConvocatoria` (la lleva el ejército de la convocatoria). En el contrato es `caravana_fundacion_id` (`car-N`) de `movilizar_ejercito`, `salir_del_campamento` y `partir_convocatoria`.
  - Rechazos, antes de salir y sin rastro: `caravana.desconocida`; `caravana.faccion_ajena` (no es de la Facción del que sale o de la convocatoria); `fundacion.no_esta_aqui` (no espera dentro de ese lugar: es de otro, va enganchada o vuelve sola).
  - Hecho `ejercito.caravana_adjuntada { caravana, heroe }`. Deja de caducar y el ejército marcha a su velocidad (§7).
- **Titular.** El titular sigue siéndolo si va en el ejército que se la lleva; si no, lo pasa a ser quien sale (o el Líder que parte con la convocatoria). Lo mismo con `adjuntarCaravana` a la puerta: la engancha el Líder de cualquier ejército de su Facción y, si el titular no va en él, el Líder pasa a ser su titular (ya no se rechaza con `fundacion.no_titular`). Desarmarla (§6) sigue siendo de su titular.
- **Al volver sola, entra.** La que vuelve sola (§7) y llega a su origen **entra otra vez dentro** y espera, suelta, con la caducidad de 48 h de nuevo (hecho `fundacion.caravana_de_vuelta`); ya no se desarma al llegar. Si al llegar su origen ya no existe, se pierde como antes. La que caduca dentro se desarma y devuelve (§7.1).
- **En el mapa, detrás del ejército.** El `Ejercito` que la lleva trae `caravana_fundacion_id`, en lo propio y en lo ajeno avistado, para que el cliente la pinte pegada detrás.

## 7. El tiempo (`avanzarCaravanasDeFundacion`)

Sin ninguna caravana con titular, no hace nada. Para cada caravana con `titularId` (las demás pasan igual):

- **`adjunta`**: busca su columna. Se queda si **la columna existe, el titular va en ella y sigue siendo ciudadano** de la Facción. Si no (otro la lleva, el titular dejó la Facción o salió del mundo, la columna ya no existe): se **quita de la columna** y calcula la ruta de vuelta (`calcularRuta` desde donde está hasta su origen).
  Con ruta: pasa a `retornando` (`progreso 0`), evento `fundacion.caravana_vuelve`. Sin ruta o sin origen: se **pierde** (`fundacion.caravana_perdida`). Mientras vuelve, otro ciudadano puede **reclamarla** (`adjuntarCaravana`) y pasa a ser titular.
- **`retornando`**: avanza `CARAVANA_CATALOGO.construccion.velocidad` (10) por la ruta con `avanzarPosicionEnRuta`; al llegar (`progreso ≥ 1`) **se desarma y devuelve** (`fundacion.caravana_devuelta`).
- **`aparcada` sin `caducaEn`** (la dejó una columna dentro de una plaza; desde el 2026-10-22 guarnecer ya no la aparca, queda enganchada a la columna del Líder hasta que se suelte a mano): pasa a `disponible` y le empieza a correr `caducaEn = ahora + 48 h`.
- **`disponible` con `caducaEn` vencido** (`ahora ≥ caducaEn`): **caduca y devuelve**.
- Cualquier otra: sigue.

> **Implementado en Rust (2026-10-24, 5G-b), sin tick.** Lo que el TypeScript miraba en cada tick lo mira `Nucleo::vigilar_fundaciones` **al cerrar cada versión**, y solo para las caravanas enganchadas cuya columna o cuyo titular tocó la transición (lo único que puede cambiar la respuesta): si la columna ya no existe, el titular no va en ella o ya no es ciudadano de su Facción, se suelta y vuelve sola desde donde estaba la columna (`fundacion.caravana_vuelve { caravana, heroe, faccion, llegaEn }`), con un plan por el A\* sin red a `CARAVANA_CATALOGO.construccion.velocidad` (10 u/min) y la cita `Llega` a su fin. Ya a la puerta de su origen, llega en el acto. Sin camino por tierra o sin origen, se pierde (`fundacion.caravana_perdida`). La suelta caduca con la cita `Caduca` a las 48 h. Al fundirse dos columnas, la caravana sigue con su titular en la que queda; un ejército que entra en un lugar con ella sigue siendo ejército (como con las comerciales). **La de la administración** (`origen = Ninguno`) es andamiaje: va con su columna sea quien sea su titular y solo se pierde si la columna desaparece (así `fundacion.sin_fundadores` sigue pudiendo probarse). Enganchar es `adjuntarCaravana` con su id (`AdjuntarCaravana`, 39): un ejército (`columna.personal_sin_caravanas`) de su Facción (`caravana.faccion_ajena`) en el que va su titular (`fundacion.no_titular`), a la puerta de donde está (`caravana.fuera_de_la_puerta`), suelta (`caravana.estado_invalido`); deja de caducar. Reclamarla es `reclamarCaravana` (Movimiento_Ejercitos §9).

> **Decisiones del autor sobre las dudas de 5G-b (2026-10-24), implementadas en `tanda-5g-b2`:**
> - **Soltarla (5G-b-4).** `soltarCaravana` (142) con la Caravana de Fundación vale **solo dentro de su origen**: el héroe que la orden nombra está dentro de la plaza o del campamento de origen con la columna que la lleva (entró con ella). Queda `Disponible` en la puerta de su origen y vuelve a caducar a las 48 h; en cualquier otro sitio, `caravana.soltar_solo_dentro`. Entrar con ella en su plaza de origen la suelta sola (playtest del 2026-12-07, como la comercial vuelve a su flota); el residente que entra en su residencia con una de otro origen conserva la columna dentro para llevarla y, al soltarla, la columna se deshace. Hecho `ejercito.caravana_soltada { caravana, heroe }`. Prueba: `nucleo/tests/fundacion.rs::decision_5gb4_*`.
> - **En el mapa (5G-b-5).** La que vuelve sola está en la rejilla de encuentros (`Cosa::Fundacion`, clave `entidad_fundacion`: `caravana.encuentro` con las columnas enemigas; se reconstruye al abrir el núcleo), se puede perseguir (`perseguir` con `car-N`, como una caravana comercial; adjunta, se rechaza con `persecucion.caravana_adjunta`: se persigue a su columna) y se ve en la `VISTA` ajena como cualquier caravana avistada (tipo, Facción, posición, tramo visible y recursos sin cantidades). Se intercepta con `atacar` contra ella (Combate §7.1): defensa de los carreteros (`defensaBaseCaravana`), aguante en la zona de su dueño o de un aliado. Regla (decisión del autor del 2026-10-24): sin carros, en **disputa** el atacante que gana se la lleva entera (la caravana se pierde, `fundacion.caravana_perdida { interceptada: 1 }`, y él carga lo que costó hasta donde le quepa) y la que cae, si salió de una plaza, le resta orden público como caravana destruida ([`Orden_Publico.md`](Orden_Publico.md) §2); en **aguante** pierde el 70 % de lo que lleva, redondeado hacia abajo (también de los aportes, por orden de héroe), y sigue volviendo con el 30 % (`Nucleo::caer_fundacion`). **Con servidores de batalla** abre una batalla de caravana en Unity, como las comerciales: el ticket lleva un solo carro, `car-N:0`, con lo que costó, y los carreteros de defensa; la batalla la deja quieta donde está (fuera de la rejilla) y, si sigue, retoma la vuelta al acabar; el resultado aplica el mismo reparto (no mira `carros_perdidos`). Sin servidores se resuelve con números: hecho `combate.caravana_interceptada` / `combate.caravana_resiste`. Pruebas: `decision_5gb5_*` (números) y, en `tests/batalla_unity.rs`, `la_caravana_de_fundacion_que_vuelve_sola_se_intercepta_en_una_batalla_de_unity_y_en_disputa_se_la_llevan_entera`.
> - **Paridad con el TypeScript (P2, 2026-10-27).** La columna que la lleva marcha como mucho a `CARAVANA_CATALOGO.construccion.velocidad` (10 u/min: entra en el mínimo de `velocidad_de_columna` como una caravana adjunta) y recompone su marcha al engancharla, soltarla, al reclamarla y al perderla. **Los bandidos la atacan** (Combate §7.2; el saqueo de [`Orden_Publico.md`](Orden_Publico.md) §7 no la roba por porcentaje): la que vuelve sola, con los carreteros (`defensaBaseCaravana`); la adjunta, en el saqueo de su columna (desde el 2026-11-06: combate con bajas, y si gana la columna el campamento cae; Combate §7.2). Si gana el bandido se la llevan entera, como en una disputa (`bandidos.caravana_interceptada`, `fundacion.caravana_perdida { interceptada: 1 }`, cuenta en `CaravanasDestruidasOCapturadas`); si no, `bandidos.caravana_escapa`. Con servidores de batalla y héroes sanos en la columna, la adjunta se juega su carro en la batalla de saqueo, también si va sola (decisión de Víctor, 2026-12-13); la que vuelve sola va siempre con números. Pruebas: `p2_*` de `tests/fundacion.rs`.
> - **En una batalla de caravana (diseño de las batallas de caravana, Víctor, 2026-12-11).** La de fundación es la que decide qué batalla es: **ejército contra ejército con la de fundación en cualquiera de los dos** es una batalla de caravana (antes, campo abierto), con todas las caravanas de los dos bandos, cada una del lado de su ejército; y el saqueo de bandidos con servidores se abre también con solo la de fundación adjunta (los héroes sanos de la columna defienden). La de fundación es una caravana de **un carro**: si el otro bando se lo queda (`objetivos`), la caravana **deja de existir, también en aguante** (sin el 70 % ni el 30 % que se salva) y su carro pasa, **con los materiales dentro**, como un carro más (básico, con buey) a la caravana nueva del bando que la gana, igual que uno comercial robado; los materiales **no** van a la carga del ejército ni se pierde nada por no caber (decisiones de Víctor, segunda ronda, 2026-12-11; antes iban «hasta donde quepa» al carro del ejército). Si ese bando no tiene ejército que la reciba, la caravana nueva queda parada en la plaza de origen de su Facción, y si la Facción no tiene plazas se destruye (atajo: no se admite un campamento de mercenarios como origen). Se emite `fundacion.caravana_perdida { interceptada: 1 }`. Los bandidos que la ganan la destruyen. Con números, la columna derrotada en un encuentro entre ejércitos que lleva la de fundación la pierde entera, sin botín. Quien lleva la de fundación no se une a una batalla de caravana (`batalla.lleva_caravanas`). Ver [`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md), «Batallas de caravana».
> - **Destruida con su plaza (5G-b-11).** Al caer una plaza (conquista o ruina, `cerrar_comercio`), la Caravana de Fundación suelta en ella se destruye y lo que costó se pierde (`fundacion.caravana_perdida { plaza }`), como las caravanas aparcadas (canon 3.13.7). Prueba: `decision_5gb11_*`.
> - Aceptadas tal como estaban: 1 (enganchar con el titular dentro), 2 (la de la administración va con su columna), 3 (funda el Líder), 6 (desarmar sin estar en el origen), 8 (reclamar a `radioEncuentro`), 9 (`fundar` no deshace la columna: fila de paridad) y 10 (contador de ids compartido).

### 7.1 Devolver (`devolverCaravana`)

- Si **no tiene origen en pie** (la plaza ya no existe; no aplica a un campamento) → se pierde, con evento `fundacion.caravana_perdida`.
- **La de una plaza**: el `contenido` íntegro al almacén del origen, recurso a recurso con `agregarRecurso` (**hasta donde quepa**: lo que excede la capacidad se pierde).
- **La de un campamento** (`origenCampamentoId`): `devolverAportes`: **al fondo de ese campamento, a nombre de cada aportante** según `aportes`. Lo de quien ya no es ciudadano de esa Facción **se pierde**. Nada llega a nadie por arte de magia: cada uno lo retira en persona (§9).

> **Implementado en Rust (2026-10-24, 5G-b):** `fundacion.caravana_devuelta { caravana, heroe, faccion, devuelto }` (con `campamento` si es de uno): `devuelto` es lo que entró de verdad (en una plaza, hasta el hueco de cada recurso; en un campamento, lo de los aportantes que siguen siendo ciudadanos).

## 8. Nombre de la ciudad (`nombreDeCiudadLibre`)

Lista fija `NOMBRES_DE_CIUDADES` (159 hoy) de ciudades de la Edad del Bronce. Se normalizan (sin tildes, minúsculas) para comparar con los nombres ya usados; entre los libres se elige el índice `hash(semilla) mod libres.length`, con `semilla` = el id de la plaza nueva y `hash` = **FNV-1a de 32 bits** sobre los códigos de carácter (`h = 0x811c9dc5`; por carácter `h ^= c; h = imul(h, 0x01000193)`; resultado `h >>> 0`).
No gasta el azar de la partida. Sin libres → `undefined`. Es presentación: el nombre no cambia lo que hace la plaza.

> **Implementado en Rust (2026-10-24, 5C):** `crates/politica/src/nombres.rs` (la lista de 159, la normalización sin tildes ni mayúsculas y FNV-1a de 32 bits sobre UTF-16, el `sigilo::hash32` de la Facción), con las pruebas de `nombresDeCiudades.test.ts`. `renombrarAsentamiento` (Economia_Construccion §12): `RenombrarAsentamiento` (138), lo da quien reside en la plaza (desde el 2026-12-07, solo su Gobernador; el nombre es único entre plazas y pueblos: Economia_Construccion §12 y §14).

## 9. Refundar desde un campamento

Solo una Facción **sin ninguna plaza**; quien conserva alguna expande con la caravana de plaza (§4).

### 9.1 El fondo (`aportarARefundacion`, `retirarDeRefundacion`)

El héroe debe estar **en el campamento**: dentro, o con su columna a la puerta (`campamentoDondeEsta`; si no, `campamento.lejos`). Comandos `{ recurso, cantidad, lado }` con `lado ∈ almacen | carro`:

- **Aportar**: el actor es ciudadano de una Facción; esa Facción no tiene asentamientos; cantidad > 0. `lado = almacen` exige **residir en ese campamento** (el almacén personal vive donde se reside); `lado = carro` es el carro que el héroe lleva **donde está** (pedido del autor del 2026-11-02, Rust: antes solo valía el de la columna en la puerta): **a la puerta**, el de su columna, y hay que ser su **Líder**; **dentro**, el carro que lleva aquí (`a_mano::carro_dentro`, como en una plaza, Movimiento_Ejercitos §9.1): la columna con la que entró o, si reside en el campamento, la columna que guardó o el carro del héroe (`CAPACIDAD_CARRO`). Se mueve `min(cantidad, disponible)` (rechaza si es 0) del almacén personal o del carro a `fondos[heroe][recurso]`. Evento `mercenarios.fondo_refundacion` (`sentido: aporta`).
- **Retirar** lo propio: cantidad > 0; mismo requisito de lado; se mueve `min(cantidad, aportado, sitio)` (sitio = `ALMACEN_PERSONAL.capacidad − total` del almacén personal, o `capacidadCargaDe(columna) − lo que ya lleva` en el carro; el del héroe sin columna, `CAPACIDAD_CARRO`). `sentido: retira`. **El oro es un recurso más**. Se puede retirar mientras no se gaste.
- **Fondo de la Facción** (`fondoDeFaccion`): suma de `fondos` de los héroes que **son ciudadanos de esa Facción**, por recurso.

> **Implementado en Rust (2026-10-24, 5G-b):** `AportarARefundacion { heroe, recurso, cantidad, lado }` (**153**) y `RetirarDeRefundacion` (**154**), con `lado` `almacen | carro` (`LadoDelFondo`; otro valor, `orden.forma_invalida`). Rechazos: `campamento.fuera_de_la_puerta` (ni dentro ni con la columna a su puerta), `faccion.no_pertenece`, `refundacion.con_plazas` (solo al aportar), `cantidad.no_positiva` (menos de una unidad), `refundacion.no_resides` (el almacén con otra residencia), `heroe.sin_columna` (sin carro aquí, o sin columna a la puerta) y `columna.solo_el_lider` (el carro de la columna a la puerta); aportar, `almacen.sin_existencias` o `carro.no_lleva`; retirar, `refundacion.sin_aporte`, `almacen_personal.lleno` o `carro.no_cabe`. Se mueve en unidades enteras, redondeando hacia abajo. Hecho `mercenarios.fondo_refundacion { campamento, heroe, faccion, recurso, cantidad }` con `sentido` (`aporta | retira`) como texto. `Nucleo::fondo_de_faccion(campamento, faccion)`. El contrato lleva el fondo **por Facción** (`CampamentoMercenarios.fondos`, `f-N`): en `CAMPAMENTO` cada sesión ve **solo el de su propia Facción** (decisión del autor 5G-b-7, `interior::campamento_por_dentro` con el espectador); `ADMIN`, el de todas; la `VISTA`, ninguno.

### 9.2 Comprar la caravana (`comprarCaravanaDeRefundacion`)

El actor es ciudadano; la Facción no tiene plazas; **no tiene ya una caravana de fundación**; `calcularCapFundacion(nivel) ≥ 1`; y el fondo cubre `costoRefundacion()` (si no: «el fondo no cubre el coste: faltan …»). Se gasta recurso a recurso **sobre el mismo conjunto que cuenta el fondo**, recorriendo `faccion.ciudadanosIds` **en orden de ciudadanía** y tomando de cada uno lo que tenga hasta cubrir; lo que sobra de cada uno **se queda en el fondo**, y lo gastado a cada uno se anota en `aportes`.
Nace parada en el campamento (`origenCampamentoId = origenAsentamientoId = campamento.id`, `posicionActual = campamento.posicion`), **sin destino**, con el actor de titular, `contenido = costoRefundacion()` y `caducaEn = ahora + 48 h`. Evento `mercenarios.caravana_refundacion`. **No aplica el cooldown** de caravanas (no es de una plaza).
A partir de ahí es la misma entidad: se engancha, se funda con `fundar` (§5), se desarma (§6) o caduca (§7).

> **Implementado en Rust (2026-10-24, 5G-b):** `ComprarCaravanaDeRefundacion { heroe }` (**155**): `campamento.fuera_de_la_puerta`, `faccion.no_pertenece`, `refundacion.con_plazas`, `refundacion.ya_tiene_caravana`, `fundacion.cap_alcanzado` (cap < 1), `refundacion.fondo_corto` (dice cuánto falta; desde la fase 7 también en `RechazoOrden.detalle.faltan`, por recurso en milésimas). Se gasta de los ciudadanos **en orden de ingreso** (`Faccion::ciudadanos`); nace parada a la puerta del campamento, con titular, `aportes` y caducidad. No toca el cooldown. Hecho `mercenarios.caravana_refundacion { caravana, heroe, faccion, campamento }`. El ciclo entero (el botín de los bandidos del anillo, que solo cobran los héroes sin plaza, Cal-5; aportar; comprar; engancharla; fundar) lo prueba `nucleo/tests/fundacion.rs::una_faccion_sin_plazas_refunda_con_la_madera_la_piedra_y_el_trigo_de_los_bandidos_del_anillo`.

## 10. Parámetros

El bloque `FUNDACION` vive en [`Economia_Construccion.md`](Economia_Construccion.md) §14.3, que es el que lee el motor (`asentamiento::datos`); desde el 2026-11-11 es un solo bloque: la copia que había aquí no la leía nadie y se había quedado sin `separacionPlazas`.

El bloque `CAP_FUNDACION_POR_NIVEL` vive en [`Diplomacia_Facciones.md`](Diplomacia_Facciones.md) §3.5 (desde 5C, 2026-10-24, un solo bloque: `politica::nivel::cap_fundacion`).

<!-- parametros:CARAVANA_COOLDOWN -->
```json
{
  "cooldownMinutos": 10
}
```
<!-- /parametros -->

(`MERCENARIOS.refundacion.porcentajeCoste` y `radioExclusionFundar` están en el bloque `MERCENARIOS` de [`Tecnologia_Aedas.md`](Tecnologia_Aedas.md); `CARAVANA_CATALOGO.construccion` —capacidad 150, velocidad 10— en [`Comercio_Caravanas.md`](Comercio_Caravanas.md) §13.)

## 11. Invariantes

| Invariante | Test que lo vigila |
|---|---|
| Lanzar: nace sin destino, parada, con titular, Facción y caducidad; cobra el coste y arranca el cooldown; rechaza no ciudadano, nivel < 2, sin recursos, cooldown y cupo del Cap (que cuenta las ya lanzadas) | `engine/__tests__/caravanaFundacion.test.ts`, `session/__tests__/comandosExpansion.test.ts` |
| Desarmar: la de plaza devuelve íntegro; la de campamento, al fondo a nombre de cada aportante; solo suelta y en la puerta de su origen | `caravanaFundacion.test.ts`, `fundacionDesdePlaza.test.ts` |
| Con el tiempo: suelta caduca y devuelve; enganchada sin su titular se suelta y vuelve; al llegar se desarma; aparcada al guarnecer cuenta como suelta; sin origen se pierde | `caravanaFundacion.test.ts`, `fundacionCampamento.test.ts` |
| Fundar: no a menos de `radioExclusionFundar` de un campamento (cualquiera), sí a esa distancia; ni sin la caravana enganchada; ni en tierra con dueño; ni sobre cima | `caravanaFundacion.test.ts`, `fundacionDesdePlaza.test.ts`, `fundacion_terreno.test.ts` |
| Fundar: no a menos de `distanciaMinimaANodo` (10) de un nodo, sí a esa distancia (2026-11-23; 10 desde el 25) | `fundacion.rs::ningun_nodo_a_menos_de_doce` (territorio, con su propia cifra), `nucleo/tests/territorio.rs::no_se_funda_a_menos_de_diez_de_un_nodo` |
| La columna del titular funda en grupo con los ciudadanos que lleva, la caravana se gasta y todos residen en la plaza nueva | `fundacionCampamento.test.ts`, `fundacionDesdePlaza.test.ts` |
| Refundación: coste por porcentaje; el fondo suma a sus ciudadanos y no a otros; aportar desde almacén (residente) o carro (en la puerta); retirar; el oro vuelve como un recurso; rechazos (con plazas, no ciudadano, más de lo que hay) | `engine/__tests__/refundacion.test.ts` |
| Comprar: nace parada con titular y aportes, deja el sobrante; gasta lo mismo que cuenta (el aporte de quien se mudó se descuenta, el de otra Facción no se toca); rechaza fondo corto, Facción con plaza o con otra caravana | `refundacion.test.ts` |
| Nombres: son al menos cien, sin repetidos; el mismo id da el mismo nombre; nunca uno ya usado (con o sin tildes y mayúsculas); reparten por toda la lista | `engine/__tests__/nombresDeCiudades.test.ts` |

**Sin test propio:** el reclamo de la caravana que vuelve (`adjuntarCaravana` por otro ciudadano) fuera del flujo de campamento, la pérdida por falta de ruta de vuelta y el redondeo hacia arriba del coste de refundación.

## 12. Casos límite y decisiones que parecen raras

- **El cupo se reserva al lanzar**, no al fundar: una caravana en el camino ya ocupa un puesto del Cap, y una destruida lo libera.
- **El cooldown es de la plaza, y compartido con las caravanas comerciales**: lanzar una de fundación impide construir una comercial durante 10 minutos, y viceversa. Comprar una de refundación en un campamento no lo toca.
- **Devolver a una plaza llena pierde el exceso**: `agregarRecurso` topa por capacidad.
- **Quien deja la Facción pierde su aporte**: `devolverAportes` y `fondoDeFaccion` solo cuentan ciudadanos.
- **Gastar por orden de ciudadanía, no por quién aportó primero**: el fondo se consume de los ciudadanos en el orden de `faccion.ciudadanosIds`, hasta cubrir cada recurso.
- **El titular es único y no se cambia comprándola de nuevo**: cambia cuando otro ciudadano la reclama por el camino (mientras vuelve sola) o cuando se la lleva un ejército en el que no va su titular (§6.1).
- **Aparcada ≠ caducando** (la del TypeScript, que aparcaba al guarnecer; hoy se aparca solo a mano): la caravana que una columna deja aparcada empieza a caducar cuando el evento de aparcado la registra (entonces pasa a `disponible` con `caducaEn = ahora + 48 h`), no desde que se aparcó; hasta entonces no tiene `caducaEn`.
- **Sin camino de vuelta, se pierde**: no hay teletransporte; una isla o un enclave sin ruta pierde lo que costó la caravana.
- **Tierra con dueño** (2026-12-24, rediseño del 23-12): el punto no puede caer en la tierra de **ninguna** Facción, ni la propia, ni a menos de 19 u de algo construido por otra, ni a menos de 4 u de unas ruinas de avanzada ([`Economia_Construccion.md`](Economia_Construccion.md) §3). Sobre las ruinas de una ciudad sí se funda, si la tierra quedó libre.
- **`minFundadoresParaFaccionNueva` = 1 y `exigeCiudadaniaPrevia` = false** son configuración de las primeras pruebas; el comando pasa `yaFueCiudadano = true`, así que esa segunda exigencia nunca se evalúa hoy.

## 13. Divergencias

Ninguna abierta.

## Catálogo de eventos

Los códigos de los hechos de dominio de este documento (4H T5, 2026-10-23; contrato 05 §8). La prueba `crates/nucleo/tests/catalogo.rs` lee el bloque de cada documento de `Docs/Mechanics` y exige que todo código que emite el núcleo esté en alguno, y que los que el núcleo aún no emite figuren como paridad pendiente en `Docs/Mecanicas a desarrollar.md`. Desde 5G-b (2026-10-24) el núcleo los emite todos.

<!-- eventos -->
```json
[
  "expansion.caravana_desarmada", "expansion.caravana_lanzada", "fundacion.asentamiento_fundado", "fundacion.caravana_de_vuelta", "fundacion.caravana_devuelta", "fundacion.caravana_perdida",
  "fundacion.caravana_vuelve", "fundacion.cancelada", "fundacion.mudanza_pendiente", "fundacion.no_fundada", "mercenarios.caravana_refundacion", "mercenarios.fondo_refundacion"
]
```
<!-- /eventos -->

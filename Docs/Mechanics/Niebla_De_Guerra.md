# Niebla de guerra: vista, memoria e intel

Qué ve un jugador de lo ajeno, qué recuerda de lo que dejó de ver, cómo se guarda lo explorado y qué se puede comprar para ver más. Es la regla que decide **qué sale del servidor** hacia un cliente de jugador: lo que no se proyecta no se puede leer en un DevTools,
así que la proyección es una frontera de seguridad, no una capa de presentación.

- **Reescrito el 2026-10-13** para el mundo reactivo (sin tick: lo visible y lo explorado se **muestrean**, [`Reloj_Y_Eventos.md`](Reloj_Y_Eventos.md) §4) y la calibración de distancias. El «cómo funcionaba» por tick está en `typescript-final:Docs/Mechanics/Niebla_De_Guerra.md`.
- **Módulos:** `src/engine/exploracion.ts` (rejilla de lo explorado, `marcarVisto`, fusión, máscara proyectada), `src/engine/memoria.ts` (lo que cada Facción recuerda, `grabarLoVisto`), `src/engine/intel.ts` (Miradas e Informes),
  `src/engine/ubicacion.ts` (`grabarExploracionPersonal`, foto del interior), `src/engine/ejercitos.ts` (`alcanceDeVista`), `src/engine/pertenencia.ts` (`compartenVision`), `src/engine/alijos.ts`,
  `src/session/proyecciones/jugador.ts` (`proyectarParaJugador`: dónde se aplican todas las reglas), `src/session/comandos/intel.ts` (comprar), `src/session/comandos/ayudas.ts` (`conExploracionFundida`),
  `src/engine/trasladoDeFaccion.ts` (memoria al fusionar/anexar).
- **Canon:** Doc 5.12.7 (qué ve), 5.12.8 (qué recuerda), 5.12.10 (intel), 1.10 (el jugador en el mundo), 1.3 (exploración sin bandera). El documento de diseño que la precedió (`Consideraciones/Niebla_De_Guerra_Definicion.md`) se borró el 2026-10-11 al pasar todo aquí; sigue en el historial de git.
- **Fuera de alcance aquí:** la inspección de cerca (anillo de 8) → [`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md); la proyección de lo que es propio (almacén, cola, etc.) salvo en lo que afecta a la niebla; el terreno, que **lo tapa el cliente** con la máscara (el servidor solo dice qué se ha explorado); el cliente de administración no tapa nada.

> **Implementado en Rust (2026-10-23, fase 4H T3d): la memoria, los ojos, la vista con niebla y la intel de las tabernas** (foto `BAN23`). Resumen de lo que hace el núcleo; el detalle del contrato está en `Docs/Coordinacion/05_Contrato_de_Sesion.md` (§3, «La vista») y el plan con sus cifras en `4H_Contraste_y_Plan.md` (retirado el 2026-11-23; sigue en git) («Avance de T3d»).
> - **Memoria** (`nucleo::memoria::Memoria`, en el estado y en la foto): lo explorado por cada Facción y por cada héroe sin bandera (máscaras de bits de §2.1 con la celda del bloque `EXPLORACION`, 5 u: 534 × 400 celdas, 26,7 KB por máscara en el mapa real), la última ficha de cada **sitio** ajeno —plazas, pueblos y avanzadas, «como una ciudad»— con su Facción, sitio, nivel (la etapa de una avanzada; 0 en un pueblo), radio (solo de una plaza), **estado** (activo, en obra o en ruinas: `FichaConocida.estado`) y el instante en que se vio por última vez, las Miradas compradas y el último Informe de cada plaza. **Se recuerda todo lo que se vio** (decisión del autor, 2026-10-24; foto `BAN24`), también las ruinas de una ciudadela sin dueño (ficha de nadie: `faccion_id` vacío).
> - **Cuándo se graba (§4.1, la regla desde el 2026-10-23).** No en el muestreo de 250 ms sino **al cerrar cada versión, con lo que la transición tocó** (`nucleo/exploracion.rs`): una columna tocada (una orden, su llegada, un encuentro...) **barre su recorrido exacto** desde la última vez que grabó (su *vigía*: desde cuándo y con qué alcance) y graba en su Facción todo lo que alcanzó a ver por el camino, y la ficha de cada sitio ajeno con el **último instante** en que lo vio (calculado con enteros sobre el plan); lo que lleva andado sin tocarse no está aún en la memoria, pero la vista lo suma (es una función del plan) y es exactamente lo que se grabará. Los ojos fijos (una ciudad, `VISION.ciudad`; un pueblo o aldea, `VISION.pueblo`; una avanzada operativa, la cifra de su etapa (§3)) se graban al cambiar (nacer, crecer, cambiar de dueño, caer). Cuando cambia lo que se ve de un sitio (dueño, nivel o etapa, radio, estado, que exista), lo que cada ojo ajeno vio de él antes se graba con los datos de **antes**: ninguna ficha guarda lo que su Facción no llegó a ver. Así la memoria, el contador `version` y el hash son los mismos con sesiones y sin ellas, avanzando a trozos o de una vez, y no dependen de cada cuánto se muestree (los `Ajustes` no entran en el hash). El muestreo de 250 ms queda para la vista (lo que se ve ahora y el tramo ajeno).
> - **Olvido** (§4.1): la ficha y el Informe de un sitio que ya no existe se olvidan cuando un ojo propio vuelve a mirar su sitio después de su fecha (nunca porque lo mire un aliado, tampoco en la vista; 2026-12-22). Sin bandera (§4.2): una columna sin Facción graba en cada héroe sin Facción que va en ella (y en la Facción del que la tenga); al entrar en una Facción (hoy, `FijarFaccionDeHeroe`) lo suyo pasa a ella y se borra (§4.3). La visión prestada (aliados, Miradas) no explora ni deja fichas (§4.4).
> - **Vista** (`proyeccion::vista`, el ámbito `VISTA:f-N`; sin Facción, `VISTA:heroe-N` con la niebla personal): §5.3 y §5.4 completos salvo lo de abajo; la reconcilian el actor de sesiones tras cada reparto y en un muestreo de 250 ms de mundo, que no toca el estado. Lo ajeno visible se redacta (D15): la columna sin composición, carro, víveres ni Líder (pero con sus participantes, cada uno con su `HeroePublico` y lo que lleva —tipo de tropa (`tropa_id`, el id del catálogo; hasta el 2026-11-16 iba su nombre), cantidad y nivel de cada escuadra—, y desde el 2026-10-31 con `caravanas_adjuntas_ids`, las caravanas enganchadas, que viajan aparte como caravanas avistadas; decisión del autor: lo justo para dibujar a los héroes con sus tropas y sus carros detrás) y con solo el tramo del plan **al alcance de los ojos que la ven** (la unión de sus discos; decisión del autor, 2026-10-23, en vez del rectángulo de la vista) y dentro de un horizonte de 30 s, que el muestreo renueva cuando al cliente le quedan menos de 10 s (decisión 6), sin revelar nunca el destino; la caravana sin cantidades (`recursos_avistados`); la plaza como ficha con su zona recortada, sin la lista de edificios (solo `mercado_activo`, `tiene_muralla` y, desde el 2026-11-12, `armeria_activa`; la lista, desde dentro y en los informes); el pueblo y la avanzada sin almacén ni guarnición; el héroe con lo público (`escuadras_que_lleva`). Las columnas y caravanas que una batalla aparta no viajan: viaja la batalla (también al espectador que no es de ningún bando, resumida).
> - **Intel de la taberna** (§6): `ComprarMirada` y `ComprarInformePlaza` (comandos 126-127) con las reglas de §6.1-§6.2 y las cifras del bloque `INTEL` (enfriamiento por zona, cupo por taberna —plaza: `cupoMiradas` del nivel de su Taberna; campamento: `INTEL.campamento.cupoMiradas`—, precio por distancia a los ojos propios y por nivel, aviso `asentamiento.informe_pedido` sin firma a la plaza espiada). En una plaza las compra el Rey, el Embajador o el Gobernador, dentro de ella (`compraIntel`, desde 5E, 2026-10-25: la columna a la puerta ya no basta); de visita en un campamento se paga con el carro de la columna con que llegó. Desde la tanda 69, la taberna de una plaza vende además los **informes de región** (§6.3).
> - **Recortes que quedan** (fila «Contrato (4H)» de `Docs/Mecanicas a desarrollar.md`): ~~los alijos a la vista y los Aedas itinerantes~~ (6G, nota de abajo); `nombresDe*` no se proyectan. Desde la paridad P7 (2026-10-27) la `RedCaminos` lleva además `tramos`: sus aristas fundidas en polilíneas de un solo escalón (`tramosDeRed`, `comercio::red_caminos::tramos_de_red`; un cruce corta el tramo).

> **Implementado en Rust (2026-10-25, 6D): los Aedas itinerantes en la visión muestreada.** `GeneradorVision` los muestrea como móviles de nadie (`espacial::BANDERA_AEDAS`, ni de una Facción ni de las columnas sin Facción), por su plan si van de camino o fijos en su sitio (§5.4: «se ven como una columna ajena»); no tienen ojos y no entran en la rejilla de encuentros (no se les ataca ni intercepta). Su proyección en `VISTA` (`AedaItinerante`: id, posición, plaza) es de 6G.

> **Implementado en Rust (2026-10-25, 6G): los Aedas itinerantes y los alijos en las proyecciones.** **Aedas** (§5.4): en `VISTA`, los que se ven ahora (`Mirada::ve` de su posición, como una columna ajena), redactados a `posicion`, el **tramo visible de su plan** si van de camino (horizonte de 30 s, renovado por el muestreo cuando le quedan menos de 10 s) y `en_asentamiento_id` si están parados; nunca hasta cuándo se quedan, adónde van ni dónde estuvieron (`recientes`). Divergencia de documento: el TypeScript solo mandaba la posición; con ella, un Aeda que anda viajaría en cada muestreo, y con el tramo viaja una vez por tramo (duda para el autor del plan). Sin memoria: el que deja de verse sale con `QUITA`. **Alijos** (§5.4): en `HEROE` (no en `VISTA`, que es de la Facción), los que el héroe tiene a la vista si puede buscarlos (`Nucleo::alijos_a_la_vista`), renovados con el muestreo de la vista y tras cada reparto (tras una orden, al momento para quien la dio): `ACTUALIZA` al entrar en su alcance y `QUITA` al salir, al abrirlo o al dejar de poder buscar. Sin `VISTA` abierta no hay muestreo: se renuevan con lo que pase en el mundo.

> **Implementado en Rust (2026-10-24, fase 4H T7): lo que el núcleo ya sabía y la vista aún no llevaba.**
> - **Interior recordado (§4.5).** Al salir al mundo desde su plaza (`salirAlMundo` y, desde el 2026-10-27, `movilizarEjercito`) el héroe guarda la foto de su interior ya sin lo que se lleva: el almacén, la cola (lo que no está activo) y la guarnición, con su instante (`HeroeNucleo::plazas_recordadas`, en la foto `BAN25`). No se refresca dentro; la siguiente salida la sustituye. Viaja en su propio `Heroe.plazas_recordadas` (ámbito `HEROE`). DUDA: solo `salirAlMundo`, como el TypeScript; `movilizarEjercito`, que también sale de la residencia, no la toma.
> - **`detalleDeAvistados`.** Sus dos partes, cada una donde ya viaja su dueño: el interior recordado, en el `Heroe` (arriba); el **almacén** de una plaza propia a cuya puerta (`radioPuerta`) está la columna del héroe de la sesión, en la ficha de esa plaza en su `VISTA` (`Asentamiento.almacen`), que se renueva con cada paso de minuto mientras siga a la puerta.
> - **`territorioPorEjercito`** (§5.4). Cada columna propia de la `VISTA` lleva `Ejercito.territorio_faccion_id`: la Facción de la tierra en la que está su posición de ahora (de cualquier Facción, aunque su plaza no se vea; nunca qué plaza), o vacío en tierra de nadie (`Nucleo::faccion_del_suelo`). Entra en el sello de la columna: vuelve a viajar al cruzar una frontera, en el muestreo.
> - **`ZonaFaccion`.** El contorno de toda la tierra de la Facción (`territorio::Tierra::contorno_de_faccion`): lazos exteriores y huecos sobre el borde de las celdas, sin solapes entre sus ciudades, que se reparten la tierra ([`Economia_Construccion.md`](Economia_Construccion.md) §3.1; 2026-12-24, rediseño del 23-12).
> - **`RedCaminos` con escalón y rutas.** Cada arista visible lleva su escalón (0 sendero, 1 camino, 2 calzada: `escalonDePeso` de las rutas vigentes que la pisan) y viajan las rutas vigentes **de la propia Facción** (`ruta-<origen>-<destino>`, sus aristas y su último lanzamiento). DUDA: las rutas ajenas no viajan (dirían de dónde a dónde comercia otra Facción); el escalón de una arista sí cuenta todas.

> **Implementado en Rust (2026-10-20, fase 4C).** Los **informes de inspección** son del héroe (`Nucleo::informes_de_inspeccion`): uno por objetivo, `INSPECCION.informeMinutos` = 10 minutos, renovables al volver a mirar (`militar::inspeccion`); falta proyectarlos al cliente. La visión muestreada ya da a cada columna su alcance según la tropa en pie: 30 con soldados, 15 sin ellos (§3). Las ciudades, pueblos y avanzadas también son ojos (§3).

> **Mercenarios por contrato (2026-11-01, en Rust; [`Mercenarios_Por_Contrato.md`](Mercenarios_Por_Contrato.md) §10).** Excepción a la transferencia de §4.3: al firmar, la memoria personal del mercenario **no** pasa a la Facción ni se borra, y sigue creciendo con sus ojos (`Andante.marcados`); sus ojos alimentan también la memoria de la Facción mientras dura el contrato. Al irse no se lleva la de la Facción. Su `VISTA` es la personal (`Perspectiva::Heroe`).

## 1. Idea

**Ver algo es conocerlo.** Hay un solo mecanismo —lo que alcanzan tus ojos queda grabado— y de él salen los tres estados que ve el jugador:

| Estado | Qué ve | Cómo se deduce |
|---|---|---|
| **Nunca visto** | Nada (terreno tapado) | la celda no está en lo explorado |
| **Visto antes** | La última foto, con su fecha | está en lo explorado y, si es una plaza, tiene ficha en la memoria; no está en lo visible ahora |
| **Viéndolo** | La ficha **en vivo** | está en lo visible ahora |

Lo que se ve ahora **no se guarda**: se deriva en cada proyección de dónde están los ojos. La memoria **solo crece**; no caduca (el dato viejo se delata solo por su fecha).
La memoria es **de la Facción**, no del ciudadano: lo que explora uno lo saben todos los suyos. Quien aún no tiene bandera lleva la suya (§5.3).

## 2. Modelo de datos

```
Exploracion = string     hexadecimal, 1 bit por celda de la rejilla; '' = nada explorado
Rejilla     = { columnas = ceil(ancho / tamanoCelda), filas = ceil(alto / tamanoCelda), tamanoCelda }     ← se DERIVA de los límites del mapa en cada uso, nunca se guarda

MemoriaFaccion = {
  exploracion:   Exploracion
  asentamientos: Record<asentamientoId, FichaConocida>      última ficha de cada plaza AJENA vista
  informes?:     Record<asentamientoId, InformePlaza>       último informe comprado en una taberna
}
FichaConocida  = { asentamientoId, nombre?, faccionId, posicion, nivel, conocidoEn: Instante, zona? }
InformePlaza   = { asentamientoId, faccionId, nombre?, nivel, conocidoEn, posicion?, edificios[{tipo, posicion, estado, nivelInterno?, ambito?}], recintos[{nivel, celdas, avance}], guarnicion: Escuadron[], heroesIds }
MiradaIntel    = { id, faccionId, origenId, centro, radio, compradaEn, expiraEn, libreEn }
Heroe.exploracionPersonal?: Exploracion                     lo explorado SIN bandera
Heroe.plazasRecordadas?:    Record<asentamientoId, InteriorRecordado>   foto del interior de una plaza al salir: { vistoEn, almacen, cola (edificios en_cola/en_construccion), guarnicion }
Estado: memoriaPorFaccion: Record<faccionId, MemoriaFaccion>   (una Facción ausente no ha visto nada)    ·    miradasIntel: MiradaIntel[]
```

### 2.1 La rejilla de lo explorado

- La celda `(columna, fila)` ocupa `[columna·t, (columna+1)·t) × [fila·t, (fila+1)·t)`. Su **índice** es `fila · columnas + columna` y su **bit** es el `indice mod 8` del byte `indice div 8`, **contando desde el bit menos significativo**.
- Cada byte son **dos caracteres hex en minúscula, con ceros a la izquierda** (`byte.toString(16).padStart(2, '0')`), el byte 0 el primero. Hay `ceil(columnas · filas / 8)` bytes (800 para 80×80).
- Una cadena **más corta** que la rejilla significa «el resto, sin explorar» (se rellena con ceros al leer); una **más larga** se trunca al leer. Un carácter no hexadecimal se lee como 0.
- `estaExplorado(e, rejilla, punto)`: `false` fuera del mapa o si la cadena no llega a ese byte; si no, el bit.

### 2.2 Operaciones

```
marcarVisto(exploracion, rejilla, centro, radio):
    marcar SIEMPRE la celda que contiene el ojo (aunque el radio no alcance a su centro)
    para cada celda del rectángulo [floor((c−r)/t), floor((c+r)/t)] recortado a la rejilla:
        centroCelda = (col·t + t/2, fila·t + t/2);  si distancia² al ojo > radio²  → saltar
        marcar
    devuelve la MISMA cadena (idéntica por referencia) si no hubo ningún bit nuevo
fundirExploraciones(a, b) = OR dígito hex a dígito hex (la corta se completa con '0' por la derecha); si una es '' devuelve la otra
```

Una celda cuenta como vista cuando lo está **su centro** (la niebla se retira un poco más despacio de lo que en rigor se ve, nunca destapa terreno que nadie miró). Que devuelva la misma cadena sin novedad hace que un tick tranquilo no reescriba el estado.

### 2.3 La máscara que viaja (`NieblaProyectada`)

`{ tamanoCelda, columnas, filas, celdas, visibles }`: **dos** máscaras sobre la misma rejilla, más su geometría (el cliente no debe ir a buscarla a otro sitio: bastaría una versión desfasada para pintar la niebla corrida).
`celdas` = lo explorado alguna vez (incluye lo que se ve con ojos propios); `visibles` = lo que se ve ahora, que **puede incluir celdas que no están en `celdas`** (la visión prestada por aliados y Miradas no se explora, §4.4).

> **Implementado en Rust (2026-10-22, fase 4F).** `GeneradorVision` suma como ojo a cada avanzada **operativa** (`Observador::fijo` con `VISION.avanzada` de su etapa (§3), `distancia ≤ radio`, no estricto): una obra pendiente, unas ruinas o una avanzada destruida no ven. Por lo demás la visión es la de siempre (el único hecho que emite sigue siendo `vision.contacto`). Desde P3 (2026-10-27) una columna que entró con todo en un lugar (fuera del mapa: ningún héroe a bordo) **no es un ojo ni un móvil** del muestreo: ni ve ni la ven hasta que vuelve al mapa. Falta la memoria de las avanzadas ajenas «como una ciudad» y el resto de la proyección.

> **En el servidor desde el 2026-11-29** (revisión del motor, hallazgo 7, decisión del autor). Hasta entonces `GeneradorVision` solo corría en las pruebas y en la demo: el servidor no muestreaba nunca y ninguna Facción recibía `vision.contacto`. Ahora el servicio muestrea cada **250 ms de mundo** (`Ajustes::muestreo_ms`) con la visión registrada **antes** de repetir el registro al arrancar (`Nucleo::con_persistencia_y`), así que la repetición muestrea en los mismos instantes que el proceso vivo y deja la misma versión. Los pares `(Facción que ve, Facción vista)` que ya tuvieron su primer contacto están en el estado (`Estado::contactos_vision`, foto `BAN71`): un reinicio, tras una caída o tras una parada limpia, no repite ningún contacto. `vision.contacto` no entra en la crónica pública. Prueba: `crates/nucleo/tests/espacial.rs` (`un_reinicio_no_repite_los_primeros_contactos_y_deja_la_misma_version`).

> **Implementado en Rust (2026-12-21, fase 5 tanda 2, VIS-01).** El primer contacto lo da **toda la visión de la Facción**, no solo sus columnas: `GeneradorVision` suma como ojos las plazas, los pueblos, las avanzadas operativas y las Miradas activas de cada Facción, y comparte los ojos de los aliados (alianza o vasallaje, en cualquier dirección). Una Mirada caducada no registra contactos nuevos. La visión personal de grupo (`Grupos_Y_Chat` §4) no cuenta: no registra contactos para la Facción. Una columna sin Facción ni registra contactos ni es una Facción vista (2026-12-22). Sigue habiendo un solo aviso por par dirigido de Facciones (`faccionQueVe`, `faccionVista`). Pruebas: `crates/nucleo/tests/taberna.rs` y `grupos.rs` (`vis_01_*`).

## 3. Los ojos

> **Implementado en Rust (2026-12-24, rediseño del 23-12)**: visión fija, que no depende de la tierra ni del nivel de la ciudad (`crates/nucleo/src/espacial.rs::ojos_de_plaza`, bloque `VISION`).

| Ojo | Alcance | Notas |
|---|---|---|
| Una ciudad | `VISION.ciudad` (20), en todos los niveles | ni tomada ni abandonada |
| Un pueblo o aldea | `VISION.pueblo` (12) | activo, sin ocupar y sin un saqueo en las últimas 12 horas ([`Economia_Construccion.md`](Economia_Construccion.md) §14); no ve la caravana grande a distancia |
| Una **avanzada** (Doc 5.17) | `VISION.avanzada` por etapa: atalaya 24, fuerte 30, ciudadela 36 | operativa y sin ocupar ([`Orden_Publico.md`](Orden_Publico.md) §8.1); mejorándose ve como la etapa anterior; en ruinas no ve |
| Una columna **con soldados en pie** (`alcanceDeVista`) | `VISION.ejercito` | algún escuadrón de la columna con `cantidad > 0` |
| Una columna **sin soldados** (un jugador solo, o con tropa aniquilada) | `VISION.jugadorSolo` | un hombre solo no despliega batidores |
| Una Mirada comprada | `radio` de la Mirada, centrada en su punto | mientras `expiraEn > ahora` (§7) |
| Una caravana **grande** (para ser vista, no para ver) | `VISION.caravanaGrande.radio` | §6, «Caravanas» |

Una ciudad **tomada** o **abandonada** ([`Economia_Construccion.md`](Economia_Construccion.md) §11.5) no ve nada: ni ella, ni sus pueblos, ni sus avanzadas. Las ruinas sin dueño tampoco.

**La tierra propia queda explorada** en cuanto es de la Facción, sin que nadie la vea (`exploracion.rs`): al crecer la tierra, sus celdas pasan a la memoria. Explorada no es visible: un ajeno dentro de la provincia y fuera de todo ojo **no viaja**, ni en la vista ni en los hechos. Pruebas: `la_tierra_propia_queda_explorada_en_cuanto_es_tuya_sin_verla`, `una_columna_ajena_sin_ojos_no_viaja_en_la_vista`, `la_ciudad_ve_20_en_todos_los_niveles`, `un_pueblo_terminado_ve_12_y_uno_marcado_no`, `la_avanzada_ve_24_30_36_por_etapa_y_en_mejora_la_anterior`, `una_ciudad_tomada_no_ve_ni_sus_pueblos_ni_avanzadas` y `la_caravana_grande_no_se_ve_desde_un_pueblo_y_si_desde_una_avanzada` (`nucleo/exploracion.rs`).

`seVeAhora(punto)` = hay algún ojo de la tabla a una distancia `≤` su alcance (desigualdad **no estricta**).

## 4. Qué se graba y cuándo

### 4.1 Al cambiar el mundo (`grabarLoVisto`)

**Regla (decisión del autor, 2026-10-23):** lo explorado se graba **al cerrar cada versión del mundo, con lo que la transición tocó**, y no en un muestreo: una columna tocada (una orden, su llegada, un encuentro...) **barre su recorrido exacto** desde la última vez que grabó y graba todo lo que alcanzó a ver por el camino, y la ficha de cada sitio ajeno con el **último instante** en que lo vio; los ojos fijos (plaza, avanzada) se graban al cambiar, y un sitio que cambia se graba o se olvida en la memoria de **todo** ojo fijo que lo ve. Lo que una columna lleva andado sin tocarse aún no está grabado, pero la vista lo suma (es una función de su plan) y es exactamente lo que se grabará. Así lo explorado no depende de cada cuánto se mire. El **alcance** con que se barre lo andado es el que la columna tenía al empezar a grabar (su *vigía*): si pierde los soldados sin que nada la toque, sigue grabando 30 hasta el próximo cambio. Lo que el núcleo recuerda de cada ojo y de cada sitio al cerrar la última versión no se persiste (entre versiones es lo mismo que dice el estado): se rehace de él al arrancar o recuperar, y sin artefacto de mundo (sin rejilla de memoria) no se graba nada. *(El motor TypeScript lo hacía en cada muestreo de visión de 250 ms con las posiciones de ese instante; el pseudocódigo de abajo es el suyo y la regla de lo que se graba es la misma.)* Los hechos con efecto de juego (alcanzar una puerta, interceptar) son eventos exactos y no dependen de esto.

```
para cada Facción con algún ojo propio (sus ciudades, pueblos y avanzadas + sus columnas con faccionId == la suya):
    exploracion = marcarVisto de cada ojo (plaza o columna)                       ← NO entran los ojos aliados ni las Miradas
    para cada plaza AJENA (faccionId distinto) dentro del alcance de ALGÚN ojo propio:
        asentamientos[a.id] = { id, nombre, faccionId, posicion, nivel, conocidoEn: instante, zona }           ← el contorno que se vio   ← sobrescribe la anterior
    si no hubo novedad y la Facción ya tenía registro, se devuelve la misma memoria (un tick tranquilo no reescribe el estado)
```

**El nombre de la plaza** (Rust, 2026-11-10, pedido del autor): la ficha guarda el nombre que la plaza tenía **cuando se vio** (`DatosSitio.nombre`, en la foto) y la `VISTA` lo manda en `FichaConocida.nombre` (campo 2) con las `asentamientosConocidos`; hasta entonces viajaba vacío y el cliente solo podía enseñar el id. Si la plaza se renombra, la ficha conserva el nombre viejo hasta que se la vuelve a ver. Los pueblos y las avanzadas no tienen nombre: el campo va ausente.

**Se olvida lo de una plaza que ya no existe** (decidido el 2026-10-11): si la plaza de una ficha o de un informe ya no está entre los asentamientos del mundo **y** su sitio cae en el alcance de algún ojo propio, la ficha y el informe se borran de la memoria (el informe usa su `posicion`, o la de la ficha si es un informe anterior a ese campo). Mientras el sitio no se vuelve a ver, la foto vieja se queda. Una plaza que sigue en pie —aunque haya cambiado de dueño— nunca se olvida: su ficha se actualiza.

Una Facción **sin ojos** (sin plazas, avanzadas ni columnas) no graba nada. Los **pueblos extractores** y las **avanzadas** ajenas se recuerdan como una ciudad (y aportan visión propia a su dueño, §3), **con su nivel o etapa y su estado tal como estaban cuando se vieron** (decisión del autor, 2026-10-24): *activo*; *en obra* (un pueblo que espera materiales o se levanta, una avanzada que se levanta, se mejora o se repara: la obra gana a las ruinas); *en ruinas* (una avanzada arruinada). Las **ruinas de una ciudadela sin dueño** también se recuerdan, como ficha de nadie. Lo que cambia después no se sabe hasta que se vuelve a ver. Las plazas **propias** no entran en `asentamientos` (viajan completas o como avistadas). Una columna **huérfana** (`faccionId == ''`) no graba como columna de ninguna Facción: lo que explora lo marca cada héroe suyo por separado (§4.2), en la rejilla de lo explorado de **su** Facción si la tiene; las fichas de los sitios que ve no se graban.

### 4.2 Sin bandera (`grabarExploracionPersonal`, en el mismo muestreo)

Para cada héroe en una columna cuya `faccionId == ''`: lo que barre la columna (su recorrido, con `alcanceDeVista(columna)`) se marca en la rejilla de lo explorado **de su Facción** si la tiene, y si no en su `exploracionPersonal` (`nucleo/exploracion.rs`).

### 4.3 Fusiones

- `conExploracionFundida(estado, heroeId, faccionId)`: al **fundar** o **entrar** en una Facción, `memoria.exploracion ← fundir(memoria.exploracion, héroe.exploracionPersonal)` y se **borra** `exploracionPersonal`. Sin nada que fundir, no cambia nada.
- `trasladarFaccion(origen → destino)` (anexión y fusión de Facciones): `exploracion` = OR de las dos; `asentamientos` e `informes` = unión (gana la del destino en conflicto) **menos las plazas de cualquiera de las dos Facciones** (ya no son ajenas); la memoria del origen desaparece.

### 4.4 Lo que NO se graba

- **La visión prestada** (aliados, señor y vasallo; Miradas): solo cuenta para lo **visible ahora**, nunca para `celdas` ni para las fichas. Si la relación se rompe o la Mirada caduca, desaparece en la proyección siguiente y no queda «último conocido».
- Los ejércitos, las caravanas y los campamentos de bandidos: no tienen memoria (una foto vieja mentiría sobre dónde están ahora).

### 4.5 Foto del interior de una plaza

Al **salir al mundo** o **movilizar un ejército** desde una plaza (`salirAlMundo`, `movilizarEjercito`; la segunda desde el 2026-10-27, decisión del autor: el TypeScript solo la tomaba en la primera) se guarda en el héroe, **ya sin la tropa ni la carga que se lleva**, `plazasRecordadas[plazaId] = { vistoEn, almacen, cola = edificios en_cola/en_construccion, guarnicion }`. No se refresca mientras se está dentro (se ve lo vivo).
Lo `activo` no entra: es público y viaja vivo en la ficha.

## 5. La proyección de jugador (`proyectarParaJugador`)

### 5.1 Quién es «propio»

- `faccionId` = la Facción de la que el héroe es ciudadano (`null` si ninguna).
- `asentamientosPropios` = plazas de esa Facción.
- `ejercitosPropios` = columnas de **su Facción**, **o** en las que **va dentro** (`participantes`), **o** en las que **lleva una escuadra suya** (un huérfano conserva sus escuadras). Sin bandera, es lo que le permite ver su propia columna.
- `dentroDe` = la plaza propia donde está el héroe (`ubicacion.tipo == 'asentamiento'`; sin registro, `ubicacionDeducida`: la columna gana a la residencia).

### 5.2 Visión compartida y Miradas

`faccionesQueComparten` = Facciones con una relación `activa` de **alianza o vasallaje** con la propia (cualquier dirección) — `compartenVision`. Sus plazas y columnas se suman a los **ojos** («ojosAsent», «ojosEjercito») para lo visible ahora.
`miradasVistas` = Miradas activas (`expiraEn > ahora`) de la Facción y de las que comparten visión.

> **Implementado en Rust (2026-12-16): los ojos del grupo** ([`Grupos_Y_Chat.md`](Grupos_Y_Chat.md) §4.3). Un héroe con grupo mira con `Perspectiva::Grupo { faccion, heroe }`: la Mirada de siempre de su base (la de su Facción o, sin bandera, la del héroe) **más, como ojos, las columnas de sus compañeros** (`ejercito_de_heroe`, solo en el mapa: ni las plazas ni lo demás de su Facción). Funcionan como la visión compartida de una alianza: valen para lo **visible ahora** y **no exploran, no dejan fichas ni informes y no olvidan**. La columna del compañero se ve como cualquier columna **ajena**: dónde está, no qué lleva. El id del ámbito no cambia (`VISTA:f-N` o `VISTA:heroe-N`); al entrar o salir del grupo el servidor manda `Revocado` y una `Foto` nueva de ese mismo ámbito. Se calcula **una Mirada por héroe con grupo** (atajo; se mejora si pesa).

### 5.3 La máscara (`nieblaDe`)

```
visibles = marcarVisto de: ciudades, pueblos y avanzadas propias + aliadas (§3), columnas propias + aliadas (alcanceDeVista), Miradas vistas
celdas   = exploradoDelJugador  ∪  marcarVisto de: ciudades, pueblos y avanzadas propias, columnas propias          ← los ojos aliados y las Miradas NO entran
exploradoDelJugador = fundir( memoria.exploracion de su Facción, héroe.exploracionPersonal )
```

Unir lo grabado con lo que se ve ahora **no es redundante**: entre un comando y el siguiente tick, lo recién visto (p. ej. una plaza recién fundada) todavía no está en la memoria; sin la unión, el cliente pintaría niebla encima de lo que el jugador acaba de hacer.

### 5.4 Regla de cada cosa del mundo

| Cosa | Se proyecta si… | Qué viaja | Memoria |
|---|---|---|---|
| **Plaza en la que estás** (propia) | siempre | la plaza **completa** (`asentamientos`) | – |
| **Resto de plazas** (propias o ajenas) | `seVeAhora(a.posicion)` y no es `dentroDe` → `asentamientosAvistados` | id, nombre, `faccionId`, posición, `nivel`, **zona** (los lazos de su tierra, §3.1 de Economía), `tieneMuralla` (sí o no, sin detalle: un recinto comprometido cuenta; 2026-11-07), `mercadoActivo` (sí o no; desde el 2026-11-07 sin la lista de edificios, que viaja con el héroe dentro y en los informes); si es **propia**: `cargos` y, con una columna tuya a la puerta, el `almacen`; `interiorRecordado` si el héroe tiene foto; a quien la **cerca**, además sus `decisiones` | las ajenas no vistas ahora salen de `memoria.asentamientos` como `asentamientosConocidos` (la ficha con su `conocidoEn`) |
| **Ejércitos ajenos** | `seVeAhora(posición)` ∧ no está en una batalla activa ∧ está en el mapa (la que entró con todo en un lugar no se ve ni ve, §2.3; en la VISTA desde el 2026-11-29) | id, `tipo`, `faccionId`, **tramo del plan al alcance de tus ojos (la unión de sus discos, no el rectángulo de la vista) y con horizonte corto (unos 30 s), renovado**, nº de participantes (rombos), `heroeIds`, `enFormacion`; `teSigue` solo si persigue a una columna **tuya** | ninguna |
| **Caravanas ajenas** | no es propia ni tiene destino propio (la que vuelve a casa no tiene destino: lleva en `destino` la plaza de la que viene, que no la hace propia; 2026-11-29), `estado` distinto de `disponible` y de `esperando` (la que espera está dentro de su plaza), y `seVeAhora` **o** «llama la atención» | id, tramo de su plan al alcance de los ojos (horizonte corto; si solo «llama la atención», al de sus 60 u), `faccionId` (de su plaza de origen, si existe), `escoltada` (adjunta a un ejército o con escolta cedida; la adjunta se ve donde va su columna, con el tramo del plan de esta, y deja de verse cuando la columna entra en un lugar), `recursos` (**nombres, sin cantidades**, ordenados) | ninguna |
| **Campamentos de bandidos** | `seVeAhora(posición)` | tal cual, con su `nivel` y su `origen` (fundacional y de descontento llevan su plaza en `asentamiento_id`; [`Orden_Publico.md`](Orden_Publico.md) §6) | ninguna (aparecen y desaparecen) |
| **Campamentos de mercenarios** | **explorado** su sitio (`celdas`) o es su casa/donde está dentro | tal cual, **salvo quién está dentro** (presentes y residentes), que es de lo de dentro como el tablón (decisión del autor del 2026-11-29) | por exploración |
| **Caminos** (red comercial) | **explorado**: se proyecta cada arista con algún extremo en `celdas`, fusionadas en tramos (polilíneas de un mismo escalón) | `{id: 'tramo-i', escalon 0/1/2, puntos}` | por exploración |
| **Alijos** | el héroe puede buscarlos (de una Facción **sin asentamientos**, o sin Facción) y su columna está a `≤ VISION.jugadorSolo` (15) del alijo y no lo ha abierto | los alijos a la vista | – |
| **Aedas itinerantes** | `seVeAhora(posición)` | id, posición, `enAsentamientoId` (en Rust, 6G: y el tramo visible de su plan, como una columna ajena) | ninguna |
| **Batallas activas** | el héroe combate en ella **o** `seVeAhora(batalla.punto)` | `batallaVisible`: id, estado, contexto, punto, bandos (Facción, nº de héroes, capacidad), `ladoPropio` | – |
| **Héroes ajenos** | van en una columna propia o avistada, o están dentro de la plaza en que estás | solo su parte pública (`HeroePublico`: nombre, clase, Facción, la tropa de cada escuadra que lleva, equipo); de los de tu Facción, además su nivel, si está herido, cuántos y de qué nivel en cada escuadra, su marca y su ficha de mercenario (2026-12-14: del de otra Facción, eso solo con el informe de inspección) | – |
| **Territorio bajo tus columnas** | siempre, por cada columna propia | `territorioPorEjercito[ejercitoId] = faccionId` de la zona (de **todas** las Facciones) que contiene la columna; nunca qué plaza | – |
| **Mercados** | de las plazas propias, todo; de una plaza ajena en la que está el héroe (dentro), o en la que una caravana de tu Facción está `esperando` en su destino (Comercio_Caravanas §5.8.8), o que cae en una región de la que tu Facción tiene un **informe de órdenes vigente** (§6.3), o cuya Facción **comercia** con la tuya (acuerdo comercial, alianza o vasallaje; en vivo, 2026-12-11; Comercio_Caravanas §8.4), solo las órdenes `activa`; en los cuatro casos con cualquier rectángulo de vista | órdenes | – |
| **Informes de inspección** | los del héroe no caducados (`INSPECCION.informeMinutos`) | tal cual | – |
| **Informes de plaza** | los de la memoria de su Facción | tal cual (con `conocidoEn`) | memoria |
| **Informes de región** | los que su Facción compró y aún no puede repetir (§6.3) | solo en `FACCION` (la propia): región, tipo, cuándo se compró, cuándo caduca el de órdenes y cuándo se puede volver a comprar; la forma pública de la Facción los lleva vacíos | memoria (cuándo se compró) |

Reglas transversales:

- **Orden público** ([`Orden_Publico.md`](Orden_Publico.md) §5, §8.5 y §10.8). Del orden de una plaza ajena no viaja nada. Sí viaja, a todo el que ve la plaza (`plaza_avistada`, la ficha y desde dentro): que está **tomada** (`Asentamiento.tomada`: `desde_ms` y `nivel`) y que tiene un **levantamiento convocado** (`Asentamiento.levantamiento`, sin la hora). La **hora** del levantamiento (`batalla_en_ms`), `retomada_hasta_ms`, `poblacion_minima` y `proximo_deterioro_ms` solo los ve la Facción dueña (la plaza propia, dentro o vista desde fuera por `FACCION`); `orden_publico` es interior. El **incidente** (resistencia u ocupación, con su gravedad y el nivel de la plaza) de un pueblo, una aldea o una atalaya ajenos viaja con la entidad a quien la ve. Las **batallas** de saqueo, intento de ocupación, «Recuperar», levantamiento y retoma son batallas activas como las demás: las ve quien combate en ellas o tiene su punto a la vista.
- **Lo que se ve gana a lo que se recuerda**: una plaza aparece en `asentamientosAvistados` **o** en `asentamientosConocidos`, nunca en las dos (y las `conocidas` excluyen `dentroDe`).
- **Una plaza ajena nunca revela** almacén, escuadras, colas, cargos ni decisiones de la ciudad (salvo al que la cerca o la inspecciona), ni en vivo ni recordada; sus edificios en obra y sus murallas, solo a quien está dentro (abajo). De su muralla, desde fuera, solo **si la tiene** (`tiene_muralla`, decisión del autor del 2026-11-07: verdadero en cuanto hay algún recinto comprometido o en pie, aunque no tenga aún ninguna celda levantada); el nivel, el avance y las celdas (`recintos`) son de dentro y del informe de inspección. De sus edificios, desde fuera, solo **si tiene Mercado activo** (`mercado_activo`, decisión del autor del 2026-11-07) y **si tiene Armería activa** (`armeria_activa`, decisión del autor del 2026-11-12, que cambia la del 2026-11-07: hasta entonces, desde fuera solo se veían el Mercado y la muralla); la lista `edificios` viaja únicamente con el héroe dentro y en los informes (estos, solo los `activo`). Al héroe dentro, desde el 2026-11-11 (decisión del autor del 2026-11-02: ve lo que vería con sus ojos), le llegan los edificios que están en el suelo —en pie, en obra o dañados en la cola, la ruina de una conquista— con su obra, su mejora y su daño, y los `recintos` con su anillo, su avance y su mejora; ni la cola, ni la prioridad, ni la pausa, ni la fuente, ni la cita de la próxima celda (`vista::plaza_desde_dentro`, `se_ve_desde_dentro`). Desde el 2026-11-12 le llega también su forja (la apertura y el recargo de cada grupo de fuera y el fondo) y los metales de su Armería (`forja` y `metales_armeria`, [`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md) §4.6).
- **Caravana «grande»** (`esCaravanaGrande`: comercial con ≥ `VISION.caravanaGrande.carros` carros con animal) llama la atención si está `preparando` o `en_transito` y hay un ojo **propio, aliado o prestado** a `≤ VISION.caravanaGrande.radio` de ella: una plaza o columna propia, una plaza o columna de una Facción que comparte visión, o el centro de una Mirada (aunque no entre en la vista normal). Una que vuelve vacía o va enganchada a una columna no llama la atención por sí misma.
- **Lo propio viaja entero; lo ajeno, solo el tramo que se ve.** El plan completo de una columna ajena revelaría su destino (intención), así que se manda únicamente el tramo al alcance de los ojos que la ven y con horizonte corto, renovado. De lo propio viaja el plan completo una sola vez y un cambio de plan llega como plan nuevo que empieza donde está la columna.
- **Bordes del alcance y del horizonte (2026-12-21).** El tramo visible y la fecha de `ultima_vez` se calculan sobre el segmento original del plan, milisegundo a milisegundo y sin redondear la posición: ni la tangencia ni el corte del horizonte se corren un milisegundo. Un salto instantáneo del plan no se ve ni se explora en el espacio intermedio, y el tramo visible acaba el milisegundo antes de un salto.
- El jugador **ve siempre por donde ha andado él**: su `exploracionPersonal` se funde con la memoria de la Facción en la máscara.
- Un jugador sin Facción nunca tiene `memoria`: se usa `MEMORIA_VACIA`.

### 5.5 Eventos (audiencia)

`eventosVisiblesParaJugador`: a un jugador le llegan los eventos **sin plaza** (globales), los de **una plaza propia** (`asentamientoId` de su Facción) y los que **nombran a su héroe** (`heroesNombrados`). El historial completo no viaja en las lecturas de estado: se pide con un cursor (`desde` = última versión vista).

> **Implementado en Rust (2026-10-23, 4H T5).** Un hecho no revela lo que la niebla oculta: los «sin plaza» que nombran a alguien (una columna que llega, una marcha con su destino, un héroe que se desconecta) los oyen solo los nombrados, no todo el mundo; los de todos son solo los públicos (la crónica, la reposición de los mercados). `vision.contacto` lo oye la Facción que ve (`faccionQueVe`), no la vista; un hecho de batalla lo oye también quien tiene la batalla en su `VISTA`. Comprar una Mirada no emite hecho (§6.1: no avisa a nadie). Detalle: contrato 05 §8.

## 6. Intel: lo que se compra en la taberna

Dos productos, **exactos en el instante de la compra** (sin ruido ni datos falsos):

### 6.1 Mirada (`comprarMirada`)

```
validar:  centro dentro del mapa [0,ancho]×[0,alto];  cupo > 0
vigentes  = Miradas con libreEn > ahora;   propias = las de mi Facción
si (Miradas ACTIVAS —expiraEn > ahora— de MI Facción con el mismo origenId) ≥ cupo → error «ya tiene abiertas todas las Miradas que admite»
si alguna Mirada propia vigente tiene el centro a < INTEL.mirada.radio del nuevo → error «se ha mirado hace poco» (enfriamiento por zona)
expiraEn = ahora + duracionMinutos;   libreEn = expiraEn + cooldownMinutos;   radio = INTEL.mirada.radio
precio  = ceil( oroBase + oroPorUnidad × distancia mínima del centro a mis ojos propios )     ← ojos propios: la taberna donde compro, mis plazas y mis columnas
```

- Resultado: la lista de Miradas del servidor **sin las ya enfriadas** más la nueva. **No avisa a nadie** y **no deja memoria**: mientras `expiraEn > ahora` suma a «lo visible ahora» de la Facción y de sus aliados.
- Cupo: taberna de plaza → `cupoMiradas` del nivel interno (1/2/3); taberna de campamento → `INTEL.campamento.cupoMiradas` por Facción y campamento. La compra la hace el Rey, el Embajador o el Gobernador **presente** en la plaza (se paga del almacén de esa plaza) o cualquier héroe con Facción presente en el campamento (se paga con su oro del almacén personal del residente o del carro del visitante).

### 6.2 Informe de plaza (`comprarInformePlaza`)

```
validar:  no es de mi Facción;  la Facción CONOCE la plaza (tiene ficha en la memoria  ∨  su posición cae en una Mirada activa mía);
          no hay un informe de esa plaza con conocidoEn + informe.cooldownMinutos > ahora
precio  = informe.oroPorNivel × nivel de la plaza
informe = { edificios sin los en_cola, recintos {nivel, celdas, avance}, guarnición, heroesIds }, fechado ahora      ← nunca almacén, colas ni cargos
efecto:  memoria[mi Facción].informes[plaza] = informe;  evento asentamiento.informe_pedido a la plaza espiada, sin decir quién
```

### 6.3 Informe de región (`comprarInformeRegion`)

> **Implementado en Rust (2026-11-08, tanda 69):** la orden `comprar_informe_region` (`asentamiento_id`, `tipo`: `plazas` | `ordenes`; orden 185 → `ComprarInformeRegion`, comando 215) en `nucleo/taberna.rs`. Solo en la **taberna de una plaza** (no en la de un campamento). Cifras: el bloque `INTEL.region` de §7 (`oro` 60, `cooldownMinutos` 360, `caducidadMinutos` 200).

Un tercer producto de la taberna de una plaza: la información de **toda la región del relieve del generador** (Altiplano interior, Estepa abierta…) donde está esa plaza (`Geografia::region_en`, `nucleo/zonas.rs`; la región de la plaza es la de su posición, y sin mundo o fuera del mapa se rechaza con `mundo.no_cargado`). Dos tipos:

```
validar:  como comprarInformePlaza sobre la taberna: héroe de una Facción, dentro de una plaza de su Facción con Taberna activa, Rey, Embajador o Gobernador (compraIntel);  no hace falta conocer ninguna plaza
          no hay un informe del mismo tipo de la misma región comprado por mi Facción con comprado + region.cooldownMinutos > ahora
precio  = region.oro      ← fijo (decisión del autor, 2026-11-08): no depende del nivel de la plaza ni de lo que haya en la región; lo paga el almacén de la plaza
entran  = las plazas de la región que NO son de mi Facción ni de una Facción en guerra con ella (sí las aliadas, las vasallas, las de otras Facciones en paz y las de bots)
plazas  : graba en la memoria de mi Facción la ficha actual de cada plaza que entra (nombre, Facción, posición, nivel), fechada ahora, como si las viera;  no avisa a nadie
ordenes : no graba nada; apunta la compra y la VISTA enseña las órdenes de mercado activas de las plazas que entran mientras comprado + region.caducidadMinutos > ahora
efecto:  memoria.informes_region[(mi Facción, región, tipo)] = ahora
```

- **Enfriamiento por Facción, región y tipo**: el de `plazas` y el de `ordenes` de la misma región se piden por separado. Al comprar se quitan de la memoria los informes cuyo enfriamiento ya pasó.
- **El de órdenes caduca a los 200 minutos**; el de plazas no caduca (graba fichas, que son memoria, §1). Los dos se pueden volver a comprar a los 360.
- **Qué se ve con el de órdenes**: la `VISTA` lleva las órdenes activas de cada plaza que entra, estén o no en el rectángulo y sin héroe ni caravana dentro (la misma regla que dentro y que con la caravana `esperando`, §5.4). Las plazas se miran en cada proyección, así que una que cambia de Facción o entra en guerra con la tuya deja de enseñarlas. El informe es **solo para ver** (2026-12-11): **tomar a distancia** desde el Mercado de una plaza propia exige un **acuerdo comercial** (o alianza o vasallaje) con la Facción de la plaza y se comprueba contra la orden real (`Comercio_Caravanas.md` §5.8.10). Con acuerdo, las órdenes de sus plazas se ven en vivo sin informe (`Comercio_Caravanas.md` §8.4).
- **Qué viaja**: los informes comprados van en la Facción propia (`Faccion.informes_region`, campo 26; `InformeRegion { region, tipo, comprado_en_ms, caduca_en_ms (solo el de órdenes), libre_en_ms }`), también en `ADMIN`; la forma pública de la Facción los lleva vacíos. Siguen en la lista hasta la próxima compra, aunque ya hayan caducado o pasado su enfriamiento. La foto guarda `(Facción, región, tipo, comprado_en)`.
- **Rechazos, por este orden**: los de la compra en una taberna de plaza (`intel.sin_faccion`, `intel.plaza_ajena`, `no_autorizado`, `intel.no_presente`, `intel.sin_taberna`), `mundo.no_cargado`, `intel.informe_reciente` (el enfriamiento de ese tipo de esa región) e `intel.sin_oro`. No hay evento ni aviso a nadie.

### 6.4 Rumores (`comprarRumor`)

> **Implementado en Rust (2026-11-10, decisión del autor):** la orden `comprar_rumor` (`origen { tipo: asentamiento | campamento, id }`, `tipo`: `vetas_estano`; orden 190 → `ComprarRumor`, comando 220) en `nucleo/taberna.rs`. Cifras: `INTEL.rumores.vetasEstano` de §7 (`oro` 80, `radio` 10).

Un cuarto producto, el espacio de **rumores**, en la taberna de una plaza **y** en la de un campamento de mercenarios. Por ahora hay uno, el de las **vetas de estaño**:

```
validar:  la compra en la taberna, como comprarMirada (§6.1): en una plaza de mi Facción con Taberna activa, dentro y Rey, Embajador o Gobernador (paga el almacén de la plaza);
          o en un campamento, cualquier héroe con Facción dentro o a su puerta (paga su oro: el almacén personal si reside allí, si no el carro de su columna)
region  = la región del relieve donde está la taberna (Geografia::region_en; sin mundo o fuera del mapa → mundo.no_cargado)
nuevos  = los yacimientos de estaño (nodos `minaEstano` del mapa) de esa región cuyo sitio mi Facción aún no tiene explorado
si nuevos está vacío → rumor.sin_novedad, sin cobrar
precio  = rumores.vetasEstano.oro      ← fijo
efecto:  para cada yacimiento nuevo, memoria.exploracion[mi Facción] marca explorado el disco de radio rumores.vetasEstano.radio alrededor del yacimiento
```

- **Explorado, no visto**: el rumor deja el terreno como si una columna lo hubiera andado (§2.1), así que el yacimiento aparece en el mapa de la Facción con lo que hay alrededor, pero no se graba ninguna ficha ni se ve lo que pase allí después. No avisa a nadie ni tiene evento; la Facción cambia (su máscara de exploración viaja en la `VISTA`).
- **Cuántos yacimientos**: todos los de la región que falten, en una sola compra. Una región sin estaño, o con todo su estaño ya explorado, rechaza la compra sin cobrar.
- **Rechazos, por este orden**: los de la compra en la taberna (de plaza: `intel.sin_faccion`, `intel.plaza_ajena`, `no_autorizado`, `intel.no_presente`, `intel.sin_taberna`; de campamento: `intel.sin_faccion`, `campamento.desconocido`, `intel.no_presente`, `heroe.sin_columna`), `mundo.no_cargado`, `rumor.sin_novedad` e `intel.sin_oro`.

## 7. Parámetros

**Los bloques son los valores vigentes** (reescritos el 2026-10-19, decisión del autor para el sistema 4). Respecto al motor TypeScript cambian, tras la calibración (Calibracion_Distancias_Definicion §4.4-§4.5 y Guerra_Logistica):

| Parámetro | Motor TypeScript | Vigente (en el bloque) |
|---|---|---|
| `VISION.ejercito` | 150 | **30** |
| `VISION.jugadorSolo` | 80 | **15** |
| Visión de una ciudad (`VISION.ciudad`) | su zona + 60 | **20** |
| `VISION.caravanaGrande.radio` | 300 | **60** |
| Visión de una avanzada (`VISION.avanzada`) | — | **24 / 30 / 36** por etapa |
| `EXPLORACION.tamanoCelda` | 25 | **5** (~27 KB por Facción sobre 2.667 × 2.000; en Rust, 534 × 400 celdas = 26.700 bytes) |
| `INTEL.mirada.radio` | 150 | **30** |
| `INTEL.mirada.oroPorUnidad` | 0,1 | **0,5** (mismo precio por viaje) |

<!-- parametros:VISION -->
```json
{
  "ejercito": 30,
  "jugadorSolo": 15,
  "ciudad": 20,
  "pueblo": 12,
  "avanzada": { "atalaya": 24, "fuerte": 30, "ciudadela": 36 },
  "caravanaGrande": {
    "carros": 3,
    "radio": 60
  }
}
```
<!-- /parametros -->

<!-- parametros:EXPLORACION -->
```json
{
  "tamanoCelda": 5
}
```
<!-- /parametros -->

<!-- parametros:INTEL -->
```json
{
  "mirada": {
    "radio": 30,
    "duracionMinutos": 120,
    "oroBase": 40,
    "oroPorUnidad": 0.5,
    "cooldownMinutos": 120
  },
  "informe": {
    "oroPorNivel": 60,
    "cooldownMinutos": 360
  },
  "campamento": {
    "cupoMiradas": 1
  },
  "region": {
    "oro": 60,
    "cooldownMinutos": 360,
    "caducidadMinutos": 200
  },
  "rumores": {
    "vetasEstano": {
      "oro": 80,
      "radio": 10
    }
  }
}
```
<!-- /parametros -->

<!-- parametros:INSPECCION -->
```json
{
  "informeMinutos": 10
}
```
<!-- /parametros -->

## 8. Invariantes

| Invariante | Dónde se vigila |
|---|---|
| Una plaza rival fuera del alcance de todo ojo propio (§3) **no aparece** en la proyección, ni redactada | `proyecciones/__tests__/jugador.test.ts` |
| Lo proyectado de un rival **nunca** incluye almacén, escuadras, edificios en obra ni colas (se comprueba por `Object.keys`: un campo nuevo rompe el test) | ídem |
| Una plaza vista y además recordada aparece **una sola vez**, como vista | ídem |
| La foto congelada **no cambia** cuando cambia la plaza real; solo al volver a verla | `engine/__tests__/memoria.test.ts` |
| Una Facción sin registro proyecta listas vacías y exploración vacía, nunca `undefined` | `jugador.test.ts` |
| Lo que entra en alcance y vuelve a salir sigue proyectándose como recordado | `memoria.test.ts` |
| La exploración solo crece | `exploracion.test.ts`, `session/__tests__/memoriaNiebla.test.ts` |
| La zona de una plaza avistada es la silueta real del motor | `jugador.test.ts` |
| `territorioPorEjercito` acierta aunque la ciudad que manda en esa tierra no se vea | ídem |
| Un camino entero en tierra sin explorar no viaja; uno que cruza lo explorado viaja entero | ídem |
| Un campamento de bandidos en un rincón explorado pero no visible ahora no viaja | ídem |
| La visión compartida entra en `visibles` y en los `*Avistados`, **nunca** en `celdas` ni en las fichas; al romperse la relación desaparece | `jugador.test.ts` |

## 9. Casos límite y decisiones que parecen raras

- **Una celda se marca por su centro**, salvo la del propio ojo, que se marca siempre.
- **Una plaza destruida se olvida al volver a ver el sitio** (§4.1), no antes: hasta entonces su foto sigue en la memoria. Una plaza **anexada o fusionada** se limpia de la memoria de la Facción resultante (§4.3).
- **Una plaza conquistada conserva su ficha vieja** (Facción y nivel de antes) hasta que se vuelva a ver.
- **Lo explorado por la visión prestada no se graba**, pero un Informe sí se puede comprar de una plaza que solo se vio en una Mirada.
- **El Informe de región de plazas da a conocer plazas que nunca se vieron**: sus fichas pasan a la memoria (con la fecha de la compra), así que sirven para comprar luego su Informe de plaza (§6.2, que pide conocer la plaza). No marca nada como explorado.
- **El mismo alcance para ver y para grabar**: el de la tabla de §3, que no crece con el nivel de la ciudad ni con su tierra.
- **Una columna sin soldados en pie ve `jugadorSolo`**, aunque tenga escuadras con `cantidad` 0.
- **Un héroe huérfano** ve en vivo con su columna pero no graba en ninguna Facción: lo que ve queda en su `exploracionPersonal`.
- **El terreno lo tapa el cliente**, no el servidor: el servidor solo manda las máscaras.
- **El interior recordado** solo viaja con una plaza avistada, y las propias siempre lo están (son ojos de sí mismas).

## 10. Divergencias

Ninguna abierta.

## Decisiones del autor del 2026-10-27 (paridad con TypeScript)

Confirmadas por el autor al repasar las dudas de la paridad (plan «Paridad con TypeScript: plan de tandas», D1-D16): describen lo que ya hace el motor y pasan a ser la regla.

- **D8:** una caravana grande llama la atención a **60 unidades** (`VISION.caravanaGrande.radio` vigente, no las 300 del bloque antiguo), y solo mientras se prepara o va en tránsito (la que vuelve, no).
- **Dudas abiertas (cerradas el 2026-10-27):** `movilizarEjercito` también guarda el interior recordado (§4.5), como `salirAlMundo`; el héroe ajeno que se ve (`HeroePublico`) lleva su Facción (`faccion_id`), que es pública. El resto de las dudas de la vista quedan como están (`Proyecciones_Y_Autorizacion.md`, «Decisiones del autor del 2026-10-27»).

## Catálogo de eventos

Los códigos de los hechos de dominio de este documento (4H T5, 2026-10-23; contrato 05 §8). La prueba `crates/nucleo/tests/catalogo.rs` lee el bloque de cada documento de `Docs/Mechanics` y exige que todo código que emite el núcleo esté en alguno, y que los que el núcleo aún no emite figuren como paridad pendiente en `Docs/Mecanicas a desarrollar.md`. El núcleo los emite todos.

<!-- eventos -->
```json
[
  "asentamiento.informe_pedido", "vision.contacto"
]
```
<!-- /eventos -->

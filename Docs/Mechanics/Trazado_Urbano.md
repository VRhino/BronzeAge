# Trazado urbano — la Vista de Asentamiento

> **Reescrito el 2026-10-13**: el **servidor calcula el trazado** de cada asentamiento una vez, con este algoritmo, y lo entrega; Unity solo lo dibuja (decisión del usuario). El espacio local de la ciudad y el mapa del mundo son **dos espacios separados, sin conversión entre ellos** (Doc 1.0a; la escala de transición `ESCALA` se borró). Los algoritmos de este documento no cambian. El «cómo funcionaba» está en `typescript-final:Docs/Mechanics/Trazado_Urbano.md`.

> **Implementado en Rust (2026-10-18).** La geometría es el crate `crates/trazado` (reglas puras en enteros; `LAYOUT_VERSION` = 7 desde el 2026-11-08, no 2: `pseudoAleatorio` con `sin` se sustituyó por un hash entero, así que **no reproduce el trazado de TypeScript**). **Versión 4 (2026-10-23, decisiones del autor tras el laboratorio del trazado):** las reglas de colocación vuelven a ser las del TypeScript en lo que la versión 3 había cambiado: **sin disco urbano para anclas ni satélites** (§6.5, §7.2: solo los genéricos lo miran), el núcleo de un ancla se barre con **su círculo** (§6.5), un ancla queda **llena en cuanto no cabe la huella pedida** (§7.1), la Granja que crece busca sitio **sin su suelo pero conservando su camino** (§6.7) y **el ancla nace al proponer** (§7.1, ver «Cuándo se coloca»). No se adoptan (decisión del autor): la semilla fuera de la separación del ancla nueva ni `continuaFila` con calles. La muralla conserva el orden del Rust ([`Murallas.md`](Murallas.md) §3). Su integración en el núcleo:
>
> - `crates/nucleo/src/urbanismo.rs`: la tabla tipo → huella y categoría (las huellas salen de los bloques `EDIFICIO_TAMANO_POR_DEFECTO`, `EDIFICIO_TAMANO`, `PUESTO_MERCADO_FORMA` y `MERCADO_PUESTOS_POR_NIVEL` de este documento, incrustado con `include_str!`, y del `tamano` de cada nivel de la Granja en `EDIFICIO_CATALOGO`; **esos bloques entran en la huella de las reglas de las fotos**; la categoría de cada tipo es §6.1), la `Urbe` de cada plaza (la `Ciudad` más el caché de consultas) y `SitiosUrbe`. Cada plaza del núcleo lleva su `Urbe` (`nucleo::Asentamiento.urbe`); `Nucleo::ciudad(id)` y `Nucleo::vista_ciudad(id)` la entregan para pintar (piezas con su rectángulo en unidades locales, calles y caminos).
> - `crates/nucleo/src/codec_ciudad.rs`: serialización para el hash y las fotos (formato de la ciudad introducido en `BAN4` y vigente en `BAN5`: semilla, `Parametros`, piezas en su orden de construcción y recintos; suelo y red se derivan al leer). Una foto con otra `LAYOUT_VERSION` se rechaza.
> - `crates/asentamiento`: el trait `Sitios` coloca (`proponer`, `tomar(id, …)`, `puestos_de_mercado`, `hueco_al_mejorar`, `reubicar`) y recibe un `Urbano` (nivel, nivel operativo, edificios completados, perfil de la ordenanza, id siguiente). Las anclas de saturación y los puestos del Mercado entran en la economía como edificios activos y gratuitos (`Evento::EdificioGratuito`, cuentan a la mitad en el mantenimiento, no agrandan la zona ni la ciudad).
> - **Semilla** de cada ciudad: `hash(semilla del núcleo, "ciudad", [id de la plaza])`. **Perfil**: el de la ordenanza activa (`Politicas::perfil_trazado`) o, si no hay, el de la tradición de la plaza; solo afecta a lo que se coloca después. **Radio de la ciudad**: `radio_ciudad` con los edificios que pasaron por la cola y el nivel alcanzado; la zona del mapa es otro espacio y crece por su regla.
> - **Cuándo se coloca**: al *comprometer* el proyecto (al encolar, manual o automático), no al completarlo; quitarlo de la cola libera su sitio. **El ancla, en cambio, nace al proponer** (`Urbe::proponer`, como `asegurarAnclaPara` del TypeScript; decisión del autor, 2026-10-23): si el barrio no tiene ancla con hueco y el nivel operativo es ≥ 2, el trazado la crea al preguntar por sitio, con el id siguiente de la plaza, y **la economía la da de alta en ese momento como edificio gratuito** (`Sitios::proponer` la devuelve y `Asentamiento::proponer` la registra), así que se queda —con sus marcas de «llena»— aunque el proyecto no llegue a comprometerse y toda pieza de la ciudad sigue teniendo su edificio. La orden manual comprueba los recursos antes de preguntar por sitio: un rechazo no deja ancla. Si entre la pregunta y el compromiso otro proyecto de la misma pasada llenó el ancla, `tomar` la crea entonces, como antes. Un proyecto que se queda sin sitio entre la pregunta y el compromiso (otro de la misma pasada se lo llevó) no se cobra ni se compromete. Los puestos del Mercado nacen al completarse y al mejorar a cada nivel; la Granja se muda al terminar su mejora y, si no hay hueco, la mejora espera conservando su cuadrilla (la mejora manual lo comprueba antes).
> - **Caché**: cada `Urbe` guarda «¿cabe este tipo?» y «¿cabe esta mejora?» con lo único de lo que depende (revisión de la ciudad, radio, id siguiente y gate donde se crean anclas, perfil); no entra en el hash ni en las fotos y no cambia ningún resultado.
> - **Pueblos extractores** (2026-10-19, fase 3C): su planta es `urbanismo::planta_de_pueblo(reglas, semilla, id, extractor)`, una función pura del id que no se guarda (el extractor como ancla en el origen, `PUEBLOS_EXTRACTORES.casasDeLaPlanta` casas —6—, el almacén y el corral, con el radio que necesiten sus piezas: se traza desde 8 u. locales, crece de `RADIO_CIUDAD.crecimientoPorEdificio` en `crecimientoPorEdificio` si alguna no cabe, y la vista lleva el disco que las contiene todas; decisión del autor, 2026-10-23. En el mapa del mundo el pueblo sigue ocupando 0,2); el pueblo no tiene pieza en la ciudad de su madre ni pasa por la cola (`Economia_Construccion.md` §14).
- **Recintos de muralla** (2026-10-22, fase de Murallas, paso 1): el **trazo** vive en el mismo crate, módulo `trazado::muralla` (`trazar_recinto`, `interior_de`, `contiene_a`, `edificios_extramuros`, `marcar_torres`; ver [`Murallas.md`](Murallas.md) §3 y la nota de implementación al final). El anillo se calcula sobre la red de la ciudad **sin recintos** y sobre la misma ventana de ±96 celdas (se rechaza si no cabe). Desde la segunda tanda el núcleo traza y compromete recintos y `Urbe::set_recintos` recibe una proyección derivada de los recintos de la economía (`codec_ciudad` ya no los persiste). Desde la tercera, la colocación se prueba con recintos reales (`crates/nucleo/tests/murallas_asedio.rs`: los edificios nuevos no pisan el anillo, levantado o no, y con el anillo completo los urbanos caen intramuros) y `VistaCiudad.murallas` es el dibujo (§10). El batch de población sigue sin ciudad (todo cabe). La única `DUDA` abierta del trazado es la de la Granja inicial que no cupiera al fundar (`crates/nucleo/src/urbanismo.rs`, `crates/trazado/src/fundacion.rs`; inalcanzable en una ciudad vacía, pendiente de confirmar por el autor); las demás se cerraron el 2026-10-23 (`Consideraciones/Dudas_Del_Codigo_Decisiones.md`).

Cómo se decide **dónde va cada edificio** de un asentamiento y por dónde pasan sus calles. Es una geometría pura sobre una rejilla, determinista y sin
estado propio: lo único que se guarda de ella son las posiciones de los edificios (y los recintos, ver [`Murallas.md`](Murallas.md)).

- **Verificado contra:** `e18c0b4` (2026-10-09).
- **Módulo:** `src/engine/trazado.ts` (≈2.400 líneas). Lo usan `engine/construction.ts` (auto-construcción, construcción manual, `asegurarAnclaPara`), `engine/settlement.ts`
  (fundación) y `engine/muralla.ts` (comparte el vocabulario de celdas).
- **Diseño e historia:** el documento largo de diseño (`Vista_Asentamiento_Trazado_Urbano.md`, modelo de *aristas* ya retirado) se borró el 2026-10-12; la descripción vigente es este documento.
  Esta es la descripción vigente.

## 1. Los tres pilares

1. **La rejilla manda.** Todo (edificios, calles, murallas) son **celdas cuadradas** de una rejilla local. Una calle **ocupa suelo**: es una celda más. (Hasta la Etapa 6
   corrían sobre aristas y eran gratis, lo que producía calles de ancho cero.)
2. **La red de calles es derivada, no persistida.** Se reconstruye siempre desde `edificios` (en su orden de construcción) y `recintos`. Mismo input → misma red.
3. **Nada se pre-genera.** Al fundar solo existe el anillo de calle que rodea al Centro Urbano. Todo lo demás aparece cuando un edificio concreto lo necesita.

Las manzanas no existen como dato: son el espacio que queda encerrado cuando las calles cierran un ciclo.

## 2. Modelo de datos

### 2.1 Espacios y escala

- **Espacio local** de cada asentamiento: plano, centrado en el Centro Urbano, `(0,0)` = su centro. Unidades «locales».
- **Celda** = `REJILLA_ASENTAMIENTO.tamanoCelda` = **3 unidades locales** de lado. Una calle mide una celda (`TRAZADO.anchoCalle = 1`).
- `radioMapa = 220` es solo presentación (zoom del lienzo); no interviene en ninguna decisión.
- `LAYOUT_VERSION = 7` (2 en el TypeScript; ver la nota de implementación; **la 7, de la tanda 69 (2026-11-08), endereza el muro alrededor de cada puerta de la muralla**, [`Murallas.md`](Murallas.md) §3; el valor que usa el motor es la constante de `crates/trazado/src/tipos.rs`, y el bloque `LAYOUT_VERSION` de abajo lo repite): revisión de la geometría. **Un snapshot de otra revisión se rechaza al cargar** (`cargarPartida`), porque las huellas y la red se *derivan* de las tablas y se
  reinterpretarían en silencio. Se sube al cambiar cualquier huella, el tamaño de celda, `FONDO_MANZANA` o una constante de `TRAZADO` que mueva lo ya colocado.
- El espacio local de la ciudad y el mapa del mundo son **espacios separados**: la ciudad no se mide contra el exterior (decidido el 2026-10-17; `ESCALA` y `radioUrbanoDe` se borraron). Su tamaño es **propio e interno**: `radioCiudad`, en unidades locales, nace en `RADIO_CIUDAD.inicial` (30), crece `RADIO_CIUDAD.crecimientoPorEdificio` (5) por edificio completado y topa en `RADIO_CIUDAD.maximoPorNivel` (60 / 90 / 120 / 150 / 180 para los niveles 1-5; bloque en §12). No se deriva del radio de la zona de influencia ni de ninguna cifra del mapa; los valores son los de siempre, así que el trazado no cambia.
  **Qué edificios cuentan** (decisión del autor, 2026-10-23): solo los que pasaron por la cola y están activos (los mismos que agrandan la zona del mapa); ni los de la fundación (la ciudad nace con su radio inicial, sin salto) ni los gratuitos (anclas y puestos del Mercado, que nacen sin obra). El tope por nivel usa el nivel **alcanzado**, como la zona; el gate de las anclas, el operativo (`nivelActual`, Economia_Construccion §6.2).

### 2.2 Celda, rectángulo y posición

- `Celda = { col, row }` (enteros; `+row` es el sur).
- `Edificio.posicion` es el **centro** del rectángulo que ocupa, en unidades locales. Con `T = 3`:
  - `posicion = ((minCol + ancho/2)·T, (minRow + alto/2)·T)`
  - `minCol = round(posicion.x / T − ancho/2)`, `minRow = round(posicion.y / T − alto/2)` (inversa exacta para lados pares e impares).
- `rotado = true` intercambia `ancho` y `alto` de la huella.
- El Centro Urbano mide **4×4** (lado par, para que su centro caiga en un vértice y pueda ser `(0,0)`) y ocupa las columnas −2..1 y las filas −2..1.
- Claves de conjunto: texto `"col,row"` en la mayor parte; en las rutas calientes de `muralla.ts` y del BFS, enteros `(col+32768)·65536 + (row+32768)`.

### 2.3 Campos de `Edificio` que intervienen

| Campo | Significado en el trazado |
|---|---|
| `tipo` | decide huella, categoría y por qué rama de colocación pasa |
| `posicion` | centro del rectángulo (arriba) |
| `nivelInterno` | solo cambia la huella en `granja` (progresión) y `puestoMercado` (identifica la **forma**, no el nivel) |
| `rotado` | huella girada |
| `ambito` | `'asentamiento'` (por defecto; participa de la rejilla) o `'mapa'` (minas, cantera: no participan) |
| `anclaLlena` | (anclas) su núcleo ya no admite más satélites; se quita al liberarse sitio (§14) |
| `semillaSaturada` | (anclas) sus 5 ranuras de crecimiento se agotaron; se quita al liberarse sitio (§14) |

El **orden del array `edificios` es significativo**: es el orden de construcción, solo se hace `push`/`map`, nunca se reordena, y la red de calles se reconstruye recorriéndolo.

### 2.4 Huellas

`tamanoEdificio(tipo, nivelInterno)`:
- `granja` → `EDIFICIO_CATALOGO.granja.niveles[nivelInterno ?? 1].tamano` (2×2, 2×3, 4×3, 6×6 en los niveles 1-4).
- `puestoMercado` → `PUESTO_MERCADO_FORMA[nivelInterno ?? 1]`.
- cualquier otro → `EDIFICIO_TAMANO[tipo]`, y si no está en la tabla `EDIFICIO_TAMANO_POR_DEFECTO` (1×1: vivienda, leñera, minas, gran fundición, maravilla).

<!-- parametros:EDIFICIO_TAMANO_POR_DEFECTO -->
```json
{
  "ancho": 1,
  "alto": 1
}
```
<!-- /parametros -->

<!-- parametros:EDIFICIO_TAMANO -->
```json
{
  "centroUrbano": {
    "ancho": 4,
    "alto": 4
  },
  "carpinteria": {
    "ancho": 4,
    "alto": 2
  },
  "fundicion": {
    "ancho": 2,
    "alto": 2
  },
  "curtiduria": {
    "ancho": 2,
    "alto": 2
  },
  "armeria": {
    "ancho": 2,
    "alto": 3
  },
  "barracon": {
    "ancho": 2,
    "alto": 2
  },
  "galeriaDeTiro": {
    "ancho": 2,
    "alto": 4
  },
  "caballerizas": {
    "ancho": 3,
    "alto": 2
  },
  "salaConsejo": {
    "ancho": 3,
    "alto": 3
  },
  "taberna": {
    "ancho": 2,
    "alto": 2
  },
  "mercado": {
    "ancho": 3,
    "alto": 2
  },
  "albergueCaravanas": {
    "ancho": 2,
    "alto": 3
  },
  "molino": {
    "ancho": 2,
    "alto": 2
  },
  "horno": {
    "ancho": 2,
    "alto": 1
  },
  "quesera": {
    "ancho": 2,
    "alto": 1
  },
  "bodega": {
    "ancho": 2,
    "alto": 2
  },
  "prensa": {
    "ancho": 2,
    "alto": 1
  },
  "palacio": {
    "ancho": 4,
    "alto": 4
  },
  "corral": {
    "ancho": 4,
    "alto": 3
  },
  "almacen": {
    "ancho": 2,
    "alto": 1
  },
  "granero": {
    "ancho": 4,
    "alto": 2
  },
  "plaza": {
    "ancho": 2,
    "alto": 2
  },
  "plazaDeArmas": {
    "ancho": 2,
    "alto": 2
  },
  "patioDeGremios": {
    "ancho": 2,
    "alto": 2
  },
  "pozo": {
    "ancho": 1,
    "alto": 1
  },
  "parque": {
    "ancho": 3,
    "alto": 2
  }
}
```
<!-- /parametros -->

<!-- parametros:PUESTO_MERCADO_FORMA -->
```json
{
  "1": {
    "ancho": 1,
    "alto": 2
  },
  "2": {
    "ancho": 1,
    "alto": 3
  },
  "3": {
    "ancho": 1,
    "alto": 1
  }
}
```
<!-- /parametros -->

<!-- parametros:MERCADO_PUESTOS_POR_NIVEL -->
```json
{
  "1": [
    1,
    1,
    2,
    2,
    3
  ],
  "2": [
    1,
    1,
    2,
    2,
    3,
    3,
    3
  ],
  "3": [
    1,
    2,
    2,
    3
  ]
}
```
<!-- /parametros -->

`MERCADO_PUESTOS_POR_NIVEL[n]` son las **formas** de los puestos que se añaden al *alcanzar* el nivel interno `n` de Mercado (acumulativo): la zona queda en 6, 13 y 17 piezas contando el propio Mercado.

## 3. Determinismo

Nada del trazado puede usar un generador aleatorio global. Toda variación por asentamiento sale de su `id`:

```
hashTexto(texto)      = FNV-1a de 32 bits sobre los charCode UTF-16:  h = 2166136261; por cada c: h ^= c; h = (h × 16777619) mod 2³²   (resultado sin signo)
pseudoAleatorio(n)    = x − floor(x)  con  x = sin(n × 12.9898) × 43758.5453          → [0,1)
```

> **Aviso de portabilidad:** `pseudoAleatorio` depende de que `sin` de doble precisión dé el mismo resultado al bit en el otro lenguaje. Las bibliotecas matemáticas pueden diferir en el último bit, y
> este valor decide desempates y orientaciones. Al migrar, o se reproduce `sin` de V8 exactamente, o se sustituye por otro generador **y se acepta que las ciudades ya guardadas cambian**
> (lo cubriría un `LAYOUT_VERSION` nuevo).

> **En Rust (`LAYOUT_VERSION` 3 en adelante):** `pseudoAleatorio` no existe. Cada tirada es un hash entero de (semilla, sal, enteros): FNV-1a de 64 bits con la mezcla final de SplitMix64, y `floor(pa × n)` es `(hash × n) >> 64`. El giro de las ranuras de un ancla usa una tabla entera de senos (×1.000 por grado), no `sin`. Todo depende solo de enteros, así que no hay paridad con el trazado de TypeScript.

Las sales de texto que se hashean (con `${id}` = id del asentamiento):

| Sal | Resultado |
|---|---|
| `${id}-largo-fila` | ancho de manzana: `largoFilaMin + floor(pa × (largoFilaMax − largoFilaMin + 1))` → 4..8 |
| `${id}-desfase-manzana` | desfase del retículo: `floor(pa × maxFila)` |
| `${id}-rotacion-eje` | giro del eje de ranuras: `pa × PASO_RANURA` (entre 0 y 72°) |
| `${id}-perfil-trazado` | perfil por tradición: `PERFILES_TRAZADO[floor(pa × 4)]` |
| `${semilla.id}-${idNuevaAncla}-orientacion-ancla` | orientación de un ancla no cuadrada (`pa < 0.5` → normal primero) |
| `${semilla.id}-ranura-${i}` | barajado de las 5 ranuras (Fisher–Yates descendente, `j = floor(pa × (i+1))`) |
| `${col},${row},${rotado}` | desempate final de un candidato (`semillaCandidato`) |
| `${idAncla}` (`tipoAnclaParaCategoria`) | tipo de ancla de saturación: `opciones[floor(pa × n)]` |

## 4. El suelo ocupado

`ocupadasConRed(edificios, red, recintos, excluirId?)` es el único punto por el que pasa toda colocación. Una celda está **ocupada** si es:

1. una celda de un edificio interno (excepto `excluirId`),
2. una celda de **calle** o de **camino** de la red,
3. una celda de **muro o torre** de cualquier recinto, **levantada o no** (basta con que el recinto esté comprometido). Las **puertas no ocupan**: son transitables.

**La explanada de las puertas** (decisión del autor, 2026-12-24): delante de cada celda de puerta de cualquier recinto comprometido, por el lado de fuera, un cuadrado de `EXPLANADA_DE_PUERTA` (5) celdas de lado (68 × 68 m) centrado en ella. No cuenta como ocupada, así que calles y caminos la cruzan, pero **ningún edificio se coloca en ella**, tampoco las granjas, las anclas ni el que se muda al crecer (`rect_libre`). Lo que ya estaba construido al trazar la muralla se queda. Es una constante de `crates/trazado/src/tipos.rs`; no cambia cómo se rehace una ciudad guardada, así que no sube `LAYOUT_VERSION`.

Hay una sola definición a propósito: tener dos (una para anclas, otra para la colocación real) ya causó un bloqueo en el que la ciudad dejó de construir viviendas para siempre.

## 5. La red de calles

`redDeCalles(id, edificios, recintos)` devuelve `{ calles, caminos }` (conjuntos de celdas). **Calle** = urbana, forma manzanas. **Camino** = rural, solo conecta granjas y corrales. Se memoiza por contenido
(§9), pero conceptualmente es la función pura de abajo.

### 5.1 Algoritmo `calcularRedDeCalles`

```
entrada: id, edificios (orden de construcción), recintos
si no hay Centro Urbano → red vacía

ocupadas := celdas de TODOS los edificios internos            (desde el principio, no paso a paso)
          ∪ celdas de muro y torre de los recintos            (las puertas NO)

añadirConectadas( anillo(CU), ocupadas, red, calles )         // semilla: el perímetro del Centro Urbano

maxFila  := largoMaxFila(id)                                  // 4..8
desfase  := floor(pa(hash(id+"-desfase-manzana")) × maxFila)
pasoCol  := maxFila + anchoCalle                               // manzana + su calle
pasoFila := FONDO_MANZANA + anchoCalle                         // 2 + 1 = 3

para cada edificio e (en orden, saltando el Centro Urbano):
    rect := rectángulo de e
    destino := (e es granja|corral) ? caminos : calles
    si NO tieneFrenteDeCalle(rect):                            // ninguna celda ortogonal adyacente es red (calle o camino)
        corredor := corredorHastaLaRed(rect, ocupadas, red, sin tope)   // los topes solo deciden dónde se coloca una pieza (§6 y §7), no si conserva su calle
        si corredor ≠ null: añadir todas sus celdas a destino
    si e ∈ ANCLAS_REALES: añadirConectadas( anillo(rect), …, calles )
    si e es de afueras: continuar                              // un camino rural no forma manzanas
    franja := celdas del retículo pegadas a e (ver abajo)
    añadirConectadas( franja, ocupadas, red, calles )
```

**Retículo blando** (la franja): para `g` de 0 a `anchoCalle−1`:
- lado izquierdo: si `esBordeDeManzana(minCol−1−g, pasoCol, desfase)` → las celdas `(minCol−1−g, minRow..minRow+alto−1)`;
- lado derecho: si `esBordeDeManzana(minCol+ancho+g, …)` → `(minCol+ancho+g, cada fila del rect)`;
- arriba: si `esBordeDeManzana(minRow−1−g, pasoFila, desfase)` → `(cada col del rect, minRow−1−g)`;
- abajo: si `esBordeDeManzana(minRow+alto+g, …)` → `(cada col del rect, minRow+alto+g)`.

con `esBordeDeManzana(i, paso, desfase) = ((i − desfase) mod paso) == 0` (módulo siempre no negativo). El criterio es **posicional** (no depende del orden de construcción): se probó por largo de hilera y por
módulos y salían transversales amontonadas o ausentes.

**Primitivas:**

- `anillo(rect)`: las celdas del anillo de una celda de grosor que rodea el rectángulo, **con las cuatro esquinas**.
- `adyacentes(rect)`: lo mismo **sin las esquinas** (por una diagonal no se sale).
- `tieneFrenteDeCalle(rect)`: alguna celda de `adyacentes(rect)` está en `calles ∪ caminos`.
- `añadirConectadas(candidatas, ocupadas, red, destino)`: de las candidatas, descarta las ocupadas y las que ya son red; las que quedan se añaden **solo si se conectan** a la red existente,
  directamente (una vecina ortogonal está en la red) o a través de otras del mismo grupo (flood fill 4-conexo). Con la red completamente vacía todas las libres son semilla (caso raíz: el anillo del
  Centro Urbano). Un tramo huérfano **no se añade**: no hay islas.
- `corredorHastaLaRed(rect, ocupadas, red, cap)`: BFS 4-conexo sobre celdas libres. Arranca en las celdas de `adyacentes(rect)` (en ese orden fijo, paso 1), vecinos en el orden **arriba, derecha, abajo,
  izquierda**; nunca atraviesa el propio rectángulo; una celda es meta cuando alguna vecina ortogonal está en la red. Devuelve el camino de longitud mínima (de la meta hacia atrás) o `null` si no hay dentro de
  `cap` pasos. **El orden de arranque y de vecinos fija el corredor y, con él, la red entera.**

### 5.2 Notas

- Las celdas de calle nunca pisan un edificio: cada añadido comprueba `ocupadas`. Un anillo o una franja pueden salir incompletos, y es correcto (un edificio grande desvía la calle).
- `ocupadas` lleva a **todos** los edificios desde el principio y no solo a los ya procesados: un corredor es un camino físico por la ciudad *tal como es ahora*. Antes llevaba solo los anteriores y un corredor
  recalculado podía atravesar un edificio posterior.
- Quitar una pieza no deja a otra sin calle: si su salida era la calle de la que se va, al rehacer la red se le abre un corredor nuevo, por largo que sea (desde el 2026-12-22; antes se rendía al pasar de `capCorredorUrbano`).
- Las **puertas de las murallas no se siembran como calle**: son huecos que se convierten en calle solos, cuando el replay estira un corredor a través de ellos. **Salvo la red que cada recinto conserva en sus puertas** (`LAYOUT_VERSION` 5, decisión del autor del 2026-10-24, calibración del sistema 4, Murallas M1): al trazar el recinto se congela, por cada puerta, la puerta y el tramo de la red de antes del muro que la toca a cada lado sin cruzar el anillo —fuera, el camino de la Granja o la calle del arrabal; dentro, la calle que llega— (`Recinto::red_de_puertas`, con su clase de calle o camino) y la pieza de mayor id que había (`tras_pieza`). Al rehacer la red se siembra **en el punto de la historia en que se trazó**: tras procesar las piezas de id hasta `tras_pieza` y antes de la primera posterior (así colocar una pieza nueva da la misma red que reconstruir la ciudad entera), y **conectada**: entra con `añadirConectadas`, que solo acepta lo que toca la red, y si ningún tramo la toca cada puerta se une a ella con el corredor más corto por suelo libre (sin cap, dentro de la ventana). No hay islas, que es lo que vio el TypeScript al sembrar solo las puertas. Con esto la Granja conserva su camino y la ciudad puede crecer por fuera del muro (prueba `crates/trazado/tests/muralla.rs::con_la_empalizada_temprana_la_granja_conserva_su_camino_y_la_ciudad_crece_por_fuera`). La puerta de cada cruce es además la que de verdad cruza: ver [`Murallas.md`](Murallas.md) §3 (`reabrirCortes`). **`LAYOUT_VERSION` 6** (calibración 2, Cal-6, decisión del autor del 2026-10-24): ningún anillo tiene más de 4 puertas; el tramo a cada lado de un cruce **cortado** también se conserva (sin la celda, que es muro) y, si no toca la red, se une a ella por el corredor más corto por suelo libre: la calle de fuera **rodea el muro hasta la puerta más cercana** ([`Murallas.md`](Murallas.md) §3, `limitarPuertas`).
- Una celda que es calle no se dibuja también como camino (`rectangulosDeRed`: «la calle manda»).

## 6. Colocación: ¿dónde va un edificio nuevo?

`sitiosParaTipo(asentamiento, edificios, tipo, nivelInterno?, perfil)` devuelve la **lista ordenada** de sitios posibles `{ punto, rotado }`; el mejor es el primero (`sitioParaTipo`). Vacía = no cabe.
El resultado depende solo de `(id, edificios, recintos con su avance, radioCiudad, tipo, nivelInterno, perfil)`.

El **perfil** efectivo es el de la política activa, si la hay, y si no `perfilPorTradicion(id)` (§8).

### 6.1 Despacho por tipo (en este orden)

1. **Afueras** (`granja`, `corral`) → §6.3.
2. **Genéricos** (`palacio`, `almacen`, `granero`, `lenera`, `taberna`, `salaConsejo`) → §6.4.
3. Sin categoría (`CATEGORIA_POR_TIPO[tipo]` ausente) → **lista vacía**.
4. **Ancla primaria de su categoría** (`mercado`) → nace por el árbol de anclas (§7.2): un único sitio, el de `crearAnclaNueva`.
5. **Satélites** (vivienda, fundición, curtiduría, armería, gran fundición, maravilla, y en Rust el molino, el horno, la quesera, la bodega y la prensa, barracón, galería de tiro, caballerizas, carpintería, puestos de mercado, Albergue de caravanas) → §6.5.

`CATEGORIA_POR_TIPO`: `residencial` (vivienda y, en Rust, la `estatua`) · `industria` (fundición, curtiduría, armería, gran fundición, maravilla y, en Rust, el `molino`, el `horno`, la `quesera`, la `bodega` y la `prensa`) · `militar` (barracón, galería de tiro, caballerizas, carpintería) · `mercado` (mercado, albergueCaravanas,
puestoMercado) · `almacenaje` (almacén, granero, leñera, corral).

### 6.2 El barrido de candidatos (`candidatosLibres`)

Parámetros: `referencia` (rectángulo contra el que se miden radio y distancia; `ORIGEN_RECT` = el origen), `radioUrbano` (unidades locales), `tamano`, `ocupadas`, `red`, `distanciaMinima`, `rotado`, `capCorredor`.

```
centro  := centro de referencia;  maxCeldas := ceil(radioUrbano / T) + 1
para col, row en [centro±maxCeldas]:
    centroCandidato := ((col + ancho/2)·T, (row + alto/2)·T)
    si distancia(centroCandidato, centro) > radioUrbano → descartar
    si distanciaMinima > 0 y distanciaBordeAlCentro(rect, centro) < distanciaMinima → descartar   // se mide el BORDE de la huella, no su centro
    si el rectángulo contiene alguna celda ocupada → descartar                                       // tabla de sumas acumuladas 2D
    coste := costeDesdeLaRed(rect)                                                                    // ver abajo
    si coste = null → descartar                                                                       // GATE DURO: un sitio sin salida a la calle no es un sitio
    nivel := coste = 0 ? (continuaFila(rect) ? 0 : 1)
                       : (hay una celda ocupada pegada al rectángulo ? 2 : 3)
    emitir { min, punto, nivel, rotado }
```

- **`costeDesdeLaRed(rect)`**: 0 si alguna celda de `adyacentes(rect)` ya es red; si no, el menor número de celdas libres que hay que abrir para llegar a la red (campo de distancias de un único BFS
  multiorigen desde las celdas libres que tocan la red, distancia 1, propagado hasta `capCorredor`); `null` si es inalcanzable dentro del cap.
- **`continuaFila(rect)`**: alguna celda de red en `adyacentes(rect)` tiene, entre sus otras vecinas ortogonales (fuera del candidato), una celda ocupada (otro edificio da a la misma calle).
- **Niveles:** 0 continúa una fila · 1 da a calle · 2 pared con pared con algo · 3 suelto (habrá que estirar la red). Menor es mejor.
- Con `permitirRotacion` y huella no cuadrada, se barre también la huella girada y se unen los dos conjuntos. Nunca rota: `granja`. `puestoMercado` sí puede.

### 6.3 Afueras (granja, corral)

- `radioMaximoAfueras = max(radioUrbano, radioAfuerasMin + anchoBandaAfueras) + mediaDiagonal(huella)` (unidades locales). Nunca menos que `60 + 36`: el campo está **fuera** de la zona de influencia.
- Veto: ninguna celda de la huella a menos de `radioAfuerasMin` (60 u.l. = 20 celdas) del centro. Se mide contra el borde de la huella.
- `capCorredor = capCorredorAfueras` (200). Sus conexiones son **caminos**.
- Orden: **el más lejano al origen primero** (`porDistanciaAlOrigen(…, masLejos = true)`); empate por `semillaCandidato`. Así las granjas acompañan el borde de la ciudad.

### 6.4 Genéricos (palacio, almacén, granero, leñera, taberna, Sala del Consejo)

> **Implementado en Rust (2026-11-08, tanda 69; molino y horno, 2026-11-10):** el **molino** y el **horno**, la quesera, la bodega y la prensa son satélites del barrio de la industria (`crates/nucleo/src/urbanismo.rs`), y la estatua, del barrio residencial. El molino y el horno se levantan desde el nivel 1 de la plaza, así que el barrio de la industria crea su ancla (el patio de gremios) **desde el nivel 1** (`NECESIDADES.nivelGateAnclasIndustria`, Economia_Construccion §14.2; autor, 2026-11-10); los demás barrios siguen esperando a `NIVEL_GATE_ANCLAS` (2). **Desde el 2026-12-16 el barrio militar también abre en el nivel 1** (`NECESIDADES.nivelGateAnclasMilitar`), porque el barracón y la galería de tiro se construyen desde la plaza 1: el primero que se propone crea la plaza de armas. Prueba: `el_gate_de_anclas_los_barrios_de_la_industria_y_militar_nacen_ya_en_el_1` (`crates/nucleo/tests/urbanismo.rs`). Hasta el 2026-11-10 el molino y el horno iban sueltos, como genéricos: los que ya estaban puestos no se mueven. Las huellas están en `EDIFICIO_TAMANO` (molino 2×2, horno 2×1, quesera 2×1, bodega 2×2, prensa 2×1); la estatua usa `EDIFICIO_TAMANO_POR_DEFECTO` (1×1). Sin cambios de algoritmo.

Sin ancla ni barrio: todos los candidatos del radio urbano con `distanciaMinima = 0`, ordenados **del más cercano al origen** (desempate `semillaCandidato`), y después la preferencia intramuros (§6.6).

### 6.5 Satélites: atracción dura a un ancla

1. Se elige la ancla: la **más cercana al origen** (por distancia de su `posicion`) entre las instancias de los tipos de ancla de la categoría (`tiposAnclaDe`: la primaria, si hay, y las de saturación) que no estén `anclaLlena`.
   Si no hay ninguna → lista vacía (quien llama debió garantizarla antes, §7.1).
2. `celdasAfines` = celdas de los edificios **afines** al tipo (mismo tipo, o misma categoría), excluida el ancla.
3. `sitiosPorAtraccionDura(ancla, tamano, ocupadas, red, permitirRotacion, celdasAfines, perfil)`:
   - `rectConAnillo` = rectángulo del ancla ensanchado `anchoCalle` celdas por cada lado (su anillo de calle).
   - Se barren candidatos alrededor del ancla (radio de escaneo = `FONDO_MANZANA + max(lado ancla) + max(lado satélite)` celdas, `distanciaMinima = 0`).
   - `hueco` = `gapCeldas(candidato, rectConAnillo)` (Chebyshev entre bordes; 0 si se tocan o solapan).
   - **Núcleo:** solo valen los candidatos con `hueco ≤ FONDO_MANZANA` (= 2): el anillo de calle más dos hileras de satélites espalda con espalda.
   - Se ordenan **lexicográficamente** por el orden del perfil (§8) sobre estas claves (si ganan al ser menores, `hueco`, `nivel`, `centro`; si al ser mayores, `borde`, `bordeAfin`) y de último `semillaCandidato`:
     - `hueco`: celdas hasta el ancla. · `nivel`: el de §6.2. · `borde`: `bordeCompartido` con `rectConAnillo` (largo de lado compartido; 0 si solo se tocan en diagonal; solo discrimina con hueco 0).
     - `bordeAfin`: celdas de `celdasAfines` ortogonalmente adyacentes al perímetro del candidato. · `centro`: distancia del punto al origen.
   - Vacío = el núcleo está geométricamente lleno.
   - *En Rust (versión 4):* el radio de escaneo es un **círculo** centro a centro con el ancla desnuda (`(FONDO_MANZANA + max(lado ancla) + max(lado satélite)) × T`), y el satélite **no** se limita al disco urbano (`radioCiudad`): crece con su ancla.
4. Preferencia intramuros (§6.6).

El **mercado** y sus **puestos** son un caso de §6.5 con ancla = `mercado`: los puestos comparten categoría con él y se agrupan a su alrededor sin ninguna regla extra.

### 6.6 Preferencia intramuros

Si hay un **recinto exterior completo** (`integridad ≥ 1`, recorriendo desde el último), los candidatos **urbanos** (todo salvo granja y corral) cuya huella queda entera dentro de su interior van antes que los demás. Es una **partición estable**
(el orden que traían no se toca dentro de cada grupo) y no un criterio más del orden lexicográfico, para no romper los perfiles. El interior es la inundación 4-conexa desde una celda del Centro Urbano que no cruza ninguna celda del
anillo (puertas incluidas). Sin recinto completo, no hace nada.

### 6.7 Reubicación de un edificio que crece (`reubicarPorTamano`)

Hoy solo la granja al mejorar. Se busca un sitio para la huella nueva con el suelo ocupado **sin el propio edificio** (`sueloOcupado(…, excluirId)`): se libera solo su suelo y la red se queda la que da **con** él, así que su camino sigue sirviendo de frente (en Rust desde la versión 4), con las reglas de afueras si procede. Entre los candidatos:
1. los que **no acercan** su borde interior al centro respecto al actual, y de ellos el **más cercano a la posición actual**;
2. si ninguno cumple, el más cercano a la posición actual (la mejora manda sobre la dirección);
3. `null` solo si no cabe en ningún sitio (entonces la mejora no se aplica).

## 7. Las anclas

### 7.1 Qué son y cómo se garantizan

Una **ancla** es un edificio que da frente de calle a sus satélites: siembra el anillo completo de calle a su alrededor (§5.1).

- `ANCLA_PRIMARIA_POR_CATEGORIA`: `residencial → centroUrbano`, `mercado → mercado`.
- `ANCLA_SATURACION_POR_CATEGORIA`: `residencial → [plaza, pozo, parque]`, `militar → [plazaDeArmas]`, `industria → [patioDeGremios]`.
- `ANCLAS_REALES` = la unión de las dos tablas. Los marcadores no se construyen ni cuestan: nacen «gratis» sin pasar por la cola.

`asegurarAnclaPara(asentamiento, edificios, tipo, nextId)` (en `construction.ts`) corre **antes** de pedir sitio para un edificio con categoría:

```
categoria := CATEGORIA_POR_TIPO[tipo]; si no hay → nada
(instancia, llenas) := anclaActivaParaCategoria(...)       // recorre las instancias no llenas de más cerca a más lejos del origen y
                                                           // prueba sitiosPorAtraccionDura; la primera con hueco gana; las que se
                                                           // prueban y no sirven se devuelven como "recién llenas"
marcar anclaLlena = true en las llenas
si instancia ≠ null → fin
si nivelActual < NIVEL_GATE_ANCLAS (= 2) → fin                // en Rust, para la industria, `nivelGateAnclasIndustria` (= 1; 2026-11-10), y para el barrio militar, `nivelGateAnclasMilitar` (= 1; 2026-12-16)
tipoAncla := tipoAnclaParaCategoria(categoria, idNuevo)    // sorteo determinista entre las de saturación; null para mercado
resultado := crearAnclaNueva(...)                           // §7.2
si null → fin
marcar semillaSaturada = true en las recién saturadas
GATE de utilidad: si sitiosPorAtraccionDura(nuevaAncla, …) está vacío → NO se añade el ancla (se conservan las semillas saturadas) y se reintenta en la siguiente reevaluación
si no → añadir la nueva ancla
```

### 7.2 El árbol único de anclas (`crearAnclaNueva`)

Todas las anclas, de cualquier tipo, forman **un solo árbol** que crece desde el Centro Urbano.

```
semilla := semillaActiva(edificios, excluidas)   // el ancla real no semillaSaturada y no excluida más cercana al origen
mientras haya semilla:
    otras := rectángulos de las demás anclas reales
    direcciones := 5 ranuras equidistantes (72°), la primera hacia el norte (−y) más la rotación del asentamiento, barajadas por semilla
    libres := las que no tienen ya un ancla encima (ranuraOcupada); usadas := el resto
    para cada dirección en libres ++ usadas:
        para cada orientación del ancla (normal/girada, orden sembrado):
            rect := huecoEnDireccion(centro de la semilla, dirección, tamano, ocupadas, otras)
            si rect ≠ null Y (tiene frente de calle O hay corredor hasta la red dentro de capCorredorUrbano):
                devolver { nuevaAncla en el centro de rect, rotado }
    excluidas += semilla; semilla := semillaActiva(...)
devolver null
```

- `huecoEnDireccion`: prueba radios de `radioInicialRanura() = separacionMinimaAnclas` (6) a `radioMaximoRanura() = 3 × separacionMinimaAnclas` (18) celdas, de `FONDO_MANZANA` en `FONDO_MANZANA`; el rectángulo centrado en
  `origen + dirección × radio × T` debe estar libre y a `gapCeldas ≥ separacionSeguridadAnclas` (3, **piso duro**) de **todas** las demás anclas. **Sin disco urbano**: el árbol de anclas crece por sus ranuras, no por el `radioCiudad` (la versión 3 del Rust lo limitaba; la 4 vuelve a esto).
- `ranuraOcupada(centroSemilla, dirección, otras)`: hay un ancla a una distancia entre `radioInicialRanura − 2` y `radioMaximoRanura + 2` celdas y con un ángulo a menos de `0,55 × media ranura` de la dirección.
- Un ancla recién creada con el **mercado** como tipo usa este mismo camino (es su propia ancla primaria).

## 8. Perfiles de trazado

El perfil es una **permutación del orden de desempate** de los satélites, no una plantilla: las reglas son las mismas, cambia cuál criterio manda.

| Perfil | Orden de las claves |
|---|---|
| `nucleos` (histórico, por defecto) | hueco, nivel, borde, bordeAfin, centro |
| `caminera` | nivel, hueco, borde, bordeAfin, centro |
| `compacta` | centro, hueco, nivel, borde, bordeAfin |
| `gremial` | bordeAfin, hueco, nivel, borde, centro |

Precedencia (el `TRAZADO.perfilForzado` del laboratorio del TypeScript se quitó el 2026-11-11: el motor no lo leía): perfil de la política activa (`perfilTrazadoDePolitica`; hoy «Postura Defensiva» → `compacta`) > `perfilPorTradicion(id)`.
Un quinto perfil («palatina», dominado por `borde`) se descartó: `borde` solo tiene señal con hueco 0 y salía idéntico a `nucleos`.

## 9. Cachés (no cambian ningún resultado)

Dos cachés LRU de 512 entradas (`Map`, se reinserta al acertar y se desaloja la primera):

- **Red de calles**, clave = `id` + por cada edificio `tipo:x,y:nivelInterno:rotado:ambito` + por cada recinto sus celdas `col,row,clase`. **No** incluye `estado` ni `completaEn`.
- **Sitios**, clave = la anterior + por recinto `id:nivel:avance:mejorandoA` + `radioCiudad` + `tipo` + `nivelInterno` + `perfil`. Incluye `avance` porque la preferencia intramuros solo se aplica con el recinto completo.

La clave es el contenido exacto, no un hash: una colisión daría una red equivocada en silencio. Ante la duda, la clave incluye de más (cuesta aciertos) y nunca de menos (daría una respuesta errónea).

## 10. Salida de dibujo

`trazadoParaAsentamiento` devuelve para el cliente, en coordenadas locales (el cliente no ve celdas): `calles` y `caminos` (rectángulos), `huellas` por id, y `murallas`.

**En Rust** (`VistaCiudad`, 2026-10-22, murallas tercera tanda) `murallas` es una lista de `RecintoVista { id, nivel, mejorando_a, muros, torres, puertas, planificadas }`, del más interior al más exterior: `nivel` es el del anillo **en pie** (una mejora en curso solo se anuncia en `mejorando_a`), `muros`, `torres` y `puertas` son las celdas ya levantadas fusionadas por clase en rectángulos (`fusionar_celdas`) y `planificadas` las que faltan por levantar, de cualquier clase (ocupan suelo igual, pero no defienden). Las recibe `Urbe::vista(radio, recintos)` de la economía de la plaza, no de la ciudad (que solo guarda la proyección).
`fusionarCeldas` agrupa cada fila en tiradas horizontales (una avenida de 20 celdas viaja como un rectángulo): ordena filas y columnas de menor a mayor y cada tirada es `{ x: inicio·T, y: row·T, ancho: n·T, alto: T }`.

## 11. Fundación

`edificiosIniciales`: el Centro Urbano en `(0,0)`; `FUNDACION.viviendasIniciales` (6 desde el 2026-12-16; antes 3) viviendas colocadas con `sitioEnBarrio` (cada una ve las anteriores); la granja inicial con `sitioEnBarrio` (si no cabe, **no se coloca** (decisión del autor, 2026-10-27; el TypeScript la dejaba caer al origen, encima del Centro Urbano): nunca se solapan piezas); contexto de colocación `{ id, radioCiudad: RADIO_CIUDAD.inicial }`.

## 12. Parámetros

<!-- parametros:REJILLA_ASENTAMIENTO -->
```json
{
  "tamanoCelda": 3,
  "radioMapa": 220
}
```
<!-- /parametros -->

<!-- parametros:RADIO_CIUDAD -->
```json
{
  "inicial": 30,
  "crecimientoPorEdificio": 5,
  "maximoPorNivel": [60, 90, 120, 150, 180]
}
```
<!-- /parametros -->

<!-- parametros:LAYOUT_VERSION -->
```json
7
```
<!-- /parametros -->

<!-- parametros:TRAZADO -->
```json
{
  "largoFilaMin": 4,
  "largoFilaMax": 8,
  "radioAfuerasMin": 60,
  "anchoBandaAfueras": 36,
  "separacionMinimaAnclas": 6,
  "separacionSeguridadAnclas": 3,
  "anchoCalle": 1,
  "capCorredorUrbano": 12,
  "capCorredorAfueras": 200
}
```
<!-- /parametros -->

<!-- parametros:PERFILES_TRAZADO -->
```json
[
  "nucleos",
  "caminera",
  "compacta",
  "gremial"
]
```
<!-- /parametros -->

`TRAZADO.radioAfuerasMin` y `anchoBandaAfueras` están en **unidades locales** (no en celdas); el resto de distancias de este bloque, en celdas. `FONDO_MANZANA = 2` y `NIVEL_GATE_ANCLAS = 2` son constantes locales de
`trazado.ts` y `construction.ts`, no están en `constants.ts`.

## 13. Invariantes

| Invariante | Dónde se vigila |
|---|---|
| Un edificio nunca ocupa una celda de otro, de calle, de camino ni de muro/torre | `ocupadasConRed` + `candidatosLibres` |
| Nada nuevo se construye en la explanada de una puerta, y la ciudad sigue conectada y con salida | `crates/trazado/tests/muralla.rs` (`nada_nuevo_se_construye_en_la_explanada_de_una_puerta`) |
| Todo sitio válido tiene salida a la red dentro del cap (gate duro) | `escalaRejilla.test.ts`, `trazado*.test.ts` |
| La red es un único componente conexo (sin islas de calle) | `añadirConectadas`; tests de conectividad |
| Mismo input → misma red y mismo orden de sitios | caché y tests de determinismo |
| La separación mínima entre anclas reales es `separacionSeguridadAnclas` (borde a borde) | `huecoEnDireccion` |
| Un recinto cerrado no parte la red: las puertas la mantienen conexa | `muralla.test.ts` |
| El área encerrada por un recinto nunca decrece al ampliar | [`Murallas.md`](Murallas.md) §8 |

## 14. Decisiones que parecen raras

- **Las anclas tienen un anillo de calle**, así que un satélite nunca *toca* al ancla: el hueco se mide contra el ancla *con su anillo*. Medir contra el ancla desnuda hacía imposible `hueco 0`.
- **`anclaLlena` y `semillaSaturada` duran hasta que se libera sitio** (decisión del autor, 2026-12-22; antes eran permanentes). Al quitar un edificio, mudar uno que crece o abandonar una muralla sin cerrar se borran las marcas de todas las anclas de la ciudad, y la siguiente colocación vuelve a mirar desde la más cercana al origen. Un ancla se marca llena **en cuanto no cabe en su núcleo la huella que se pide** (`anclaActivaParaCategoria`; en Rust desde la versión 4, que antes esperaba a que no cupiera ni una celda): un edificio grande puede así cerrar un núcleo que aún admitiría uno pequeño, y el siguiente pequeño irá a otra ancla.
- **Solo los genéricos viven dentro del disco urbano.** Las anclas y sus satélites no lo miran (§6.5, §7.2): la ciudad crece por su árbol de anclas y el `radioCiudad` limita lo que se coloca suelto.
- **`nextId()` se consume por candidato propuesto** en la auto-construcción, aunque luego no se comprometa; por eso la búsqueda de sitio no puede filtrarse por «¿puedo pagarlo?» sin cambiar el comportamiento.
- **Una granja envuelta por la ciudad** queda intramuros: ya no son las afueras (ver [`Murallas.md`](Murallas.md) §3).

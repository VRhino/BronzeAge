# Trazado urbano — la Vista de Asentamiento

> **Reescrito el 2026-10-13**: el **servidor calcula el trazado** de cada asentamiento una vez, con este algoritmo, y lo entrega; Unity solo lo dibuja (decisión del usuario). El espacio local de la ciudad y el mapa del mundo son **dos espacios separados, sin conversión entre ellos** (Doc 1.0a; la escala de transición `ESCALA` se borró). Los algoritmos de este documento no cambian. El «cómo funcionaba» está en `typescript-final:Docs/Mechanics/Trazado_Urbano.md`.

> **Implementado en Rust (2026-10-18).** La geometría es el crate `crates/trazado` (reglas puras en enteros; `LAYOUT_VERSION` = 9 desde el 2026-12-25, no 2: `pseudoAleatorio` con `sin` se sustituyó por un hash entero, así que **no reproduce el trazado de TypeScript**). De la versión 4 (2026-10-23, decisiones del autor tras el laboratorio del trazado) siguen vigentes: **sin disco urbano para anclas ni satélites** (§6.5, §7.2), el núcleo de un ancla se barre con **su círculo** (§6.5) y la Granja que crece busca sitio **sin su suelo pero conservando su camino** (§6.7). La muralla conserva el orden del Rust ([`Murallas.md`](Murallas.md) §3). Su integración en el núcleo:
>
> - `crates/nucleo/src/urbanismo.rs`: la tabla tipo → huella y categoría (las huellas salen de los bloques `EDIFICIO_TAMANO_POR_DEFECTO`, `EDIFICIO_TAMANO`, `PUESTO_MERCADO_FORMA` y `MERCADO_PUESTOS_POR_NIVEL` de este documento, incrustado con `include_str!`, y del `tamano` de cada nivel de la Granja en `EDIFICIO_CATALOGO`; **esos bloques entran en la huella de las reglas de las fotos**; la categoría de cada tipo es §6.1), la `Urbe` de cada plaza (la `Ciudad` más el caché de consultas) y `SitiosUrbe`. Cada plaza del núcleo lleva su `Urbe` (`nucleo::Asentamiento.urbe`); `Nucleo::ciudad(id)` y `Nucleo::vista_ciudad(id)` la entregan para pintar (piezas con su rectángulo en unidades locales, calles y caminos).
> - `crates/nucleo/src/codec_ciudad.rs`: serialización para el hash y las fotos (formato de la ciudad introducido en `BAN4` y vigente en `BAN5`: semilla, `Parametros`, piezas en su orden de construcción, desde `BAN99` cada una con su frente, y el agua del sitio con su puente; recintos, suelo y red se derivan al leer). Una foto con otra `LAYOUT_VERSION` se rechaza.
> - `crates/asentamiento`: el trait `Sitios` coloca (`proponer`, `tomar(id, …)`, `puestos_de_mercado`, `hueco_al_mejorar`, `reubicar`) y recibe un `Urbano` (nivel, nivel operativo, edificios completados, perfil de la decisión de nivel 1). Las anclas de saturación y los puestos del Mercado entran en la economía como edificios activos y gratuitos (`Evento::EdificioGratuito`, cuentan a la mitad en el mantenimiento, no agrandan la zona ni la ciudad).
> - **Semilla** de cada ciudad: `hash(semilla del núcleo, "ciudad", [id de la plaza])`. **Perfil**: el de la decisión de nivel 1 de la ciudad (`Decisiones::perfil_trazado`; 2026-12-24, rediseño del 23-12) o, mientras no la haya elegido, el de la tradición de la plaza; solo afecta a lo que se coloca después. **Radio de la ciudad**: `radio_ciudad` con los edificios que pasaron por la cola y el nivel alcanzado; la zona del mapa es otro espacio y crece por su regla.
> - **Cuándo se coloca**: al *comprometer* el proyecto (al encolar, manual o automático), no al completarlo; quitarlo de la cola libera su sitio. **El ancla nace con el edificio que la pide**, en `tomar` (desde el 2026-12-24; antes nacía al preguntar por sitio), con el id siguiente de la plaza, y la economía la da de alta entonces como edificio gratuito. Preguntar no cambia la ciudad. Un proyecto que se queda sin sitio entre la pregunta y el compromiso (otro de la misma pasada se lo llevó) no se cobra ni se compromete. Los puestos del Mercado nacen al completarse y al mejorar a cada nivel; la Granja se muda al terminar su mejora y, si no hay hueco, la mejora espera conservando su cuadrilla (la mejora manual lo comprueba antes).
> - **Caché**: cada `Urbe` guarda «¿cabe este tipo?» y «¿cabe esta mejora?» con lo único de lo que depende (revisión de la ciudad, radio, gate de las anclas y perfil); no entra en el hash ni en las fotos y no cambia ningún resultado.
> - **Pueblos extractores** (2026-10-19, fase 3C): su planta es `urbanismo::planta_de_pueblo(reglas, semilla, id, extractor)`, una función pura del id que no se guarda (el extractor como ancla en el origen, `PUEBLOS_EXTRACTORES.casasDeLaPlanta` casas —6—, el almacén y el corral, con el radio que necesiten sus piezas: se traza desde 8 u. locales, crece de `RADIO_CIUDAD.crecimientoPorEdificio` en `crecimientoPorEdificio` si alguna no cabe, y la vista lleva el disco que las contiene todas; decisión del autor, 2026-10-23. En el mapa del mundo el pueblo sigue ocupando 0,2); el pueblo no tiene pieza en la ciudad de su madre ni pasa por la cola (`Economia_Construccion.md` §14).
- **Recintos de muralla** (2026-10-22, fase de Murallas, paso 1): el **trazo** vive en el mismo crate, módulo `trazado::muralla` (`trazar_recinto`, `interior_de`, `edificios_extramuros`, `marcar_torres`; ver [`Murallas.md`](Murallas.md) §3 y la nota de implementación al final). El anillo se calcula sobre la red de la ciudad **sin recintos** y sobre la misma ventana de ±96 celdas (se rechaza si no cabe). Desde la segunda tanda el núcleo traza y compromete recintos y `Urbe::set_recintos` recibe una proyección derivada de los recintos de la economía (`codec_ciudad` ya no los persiste). Desde la tercera, la colocación se prueba con recintos reales (`crates/nucleo/tests/murallas_asedio.rs`: los edificios nuevos no pisan el anillo, levantado o no, y con el anillo completo las casas caen intramuros) y `VistaCiudad.murallas` es el dibujo (§10). El batch de población sigue sin ciudad (todo cabe). La única `DUDA` abierta del trazado es la de la Granja inicial que no cupiera al fundar (`crates/nucleo/src/urbanismo.rs`, `crates/trazado/src/fundacion.rs`; inalcanzable en una ciudad vacía, pendiente de confirmar por el autor); las demás se cerraron el 2026-10-23 (`Consideraciones/Dudas_Del_Codigo_Decisiones.md`).

> **Versión 8 (2026-12-24, rehecho con el autor tras ver las ciudades en plano y en 3D).** Cambian las reglas de sitio, no el modelo: el barrio se busca dentro de la muralla antes que fuera (§6.5), las anclas prueban todas las semillas y se quedan con la mejor (§7.2), el Centro Urbano tiene un lado cívico con su plaza (§6.4), el mercado guarda su suelo (§6.6), hay **calle mayor** (§5.3), los almacenes van con los talleres, el **frente** de cada edificio lo decide el motor y nunca es un lado corto (§6.8), y la ciudad **conoce el río y el mar** que tiene al lado y puede tender un puente (§15). Pide partida nueva.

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
- `LAYOUT_VERSION = 9` (2 en el TypeScript; ver la nota de implementación; la 7, de la tanda 69 (2026-11-08), enderezó el muro alrededor de cada puerta, [`Murallas.md`](Murallas.md) §3, y **la 8 (2026-12-24) son las reglas de sitio de hoy**, y la 9 (2026-12-25) ensancha los quiebros de la calle mayor, §5.3; el valor que usa el motor es la constante de `crates/trazado/src/tipos.rs`, y el bloque `LAYOUT_VERSION` de abajo lo repite): revisión de la geometría. **Un snapshot de otra revisión se rechaza al cargar** (`cargarPartida`), porque las huellas y la red se *derivan* de las tablas y se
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
| `frente` | el lado que da a la calle (§6.8) |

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
3. una celda de **muro o torre** de cualquier recinto, **levantada o no** (basta con que el recinto esté comprometido). Las **puertas no ocupan**: son transitables,
4. una celda de **agua**, salvo las del puente cuando está hecho (§15).

Aparte está el suelo **reservado**: ningún edificio nace en él, pero las calles sí lo pisan. Son las dos celdas de orilla y la playa (§15), la celda pegada a cada lado del muro y la explanada de fuera de cada puerta (`explanadaDePuerta`, 5 celdas = 68 m de fondo y de ancho; [`Murallas.md`](Murallas.md) §3), y el suelo guardado para otra categoría (§6.6).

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

### 5.3 La calle mayor

Toda ciudad fundada con mundo tiene una **calle mayor** de 2 celdas (27 m) que sale del Centro Urbano por dos lados opuestos, los que no son el cívico ni el de enfrente: va **de norte a sur o de este a oeste**. **Lo elige quien funda** (decisión del autor, 2026-12-25; [`Fundacion_Y_Refundacion.md`](Fundacion_Y_Refundacion.md) §5.7) y, si no elige, sale de la semilla. Junto al agua (§15) no se elige: uno de los dos ramales va hacia ella. Su trazado depende solo de la semilla: `largoCalleMayor` (60) celdas por ramal, con un quiebro de 1 a 3 celdas cada 8 a 14, el primero entre 4 y 8 celdas del centro, y sin alejarse más de 4 de su eje. **También en el quiebro mide 2 celdas**: el paso de lado ocupa la fila de antes y la de después (2026-12-25; antes ocupaba una y la calle se quedaba en 14 m); **no quiebra a menos de 6 celdas del agua**, para que el puente salga recto. Junto a un río sin puente posible, o al mar, hay un **tercer ramal**, por el lado de enfrente del cívico, que corre a lo largo de la orilla y dobla tierra adentro si se la encuentra.

Se siembra como **camino** justo después del anillo del Centro Urbano, así que ocupa suelo desde la fundación y la ciudad crece a sus lados. En una muralla es donde se prefieren las puertas ([`Murallas.md`](Murallas.md) §3). Código: `Ciudad::calle_mayor` (`crates/trazado/src/avenidas.rs`). Los pueblos no tienen calle mayor.

## 6. Colocación: ¿dónde va un edificio nuevo?

`Ciudad::proponer(pedido, id_ancla, opciones de ancla)` (`crates/trazado/src/barrios.rs`) devuelve **un** sitio, y el ancla nueva que lo acompaña si hace falta una; vacío = no cabe. No cambia nada: quien construye llama a `construir`, que coloca lo propuesto. El resultado depende solo de la ciudad (semilla, piezas en su orden, recintos y agua), el pedido y el perfil.

El **perfil** efectivo es el de la decisión de nivel 1 de la ciudad, si la ha elegido, y si no el de su tradición (§8).

### 6.1 Despacho por categoría

| Categoría | Tipos | Dónde va |
|---|---|---|
| `Afueras` | granja, corral | §6.3 |
| `Civico` | palacio, Sala del Consejo, taberna, tesoro | el lado cívico (§6.4); sin sitio en él, por cercanía al centro |
| `Residencial` | vivienda, estatua | barrio de casas (§6.5) |
| `Industria` | talleres (fundición, curtiduría, armería, gran fundición, molino, horno, quesera, bodega, prensa), maravilla y **almacén, granero y leñera** (decisión del autor, 2026-12-24) | barrio de talleres (§6.5) |
| `Militar` | barracón, galería de tiro, caballerizas, carpintería | barrio de cuarteles (§6.5) |
| `Mercado` | mercado (ancla primaria), puestos, albergue de caravanas | §6.6 |
| ninguna | minas y cantera (van al mapa), **puente** (§15) | no ocupan la rejilla |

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

- **`costeDesdeLaRed(rect)`** (desde la versión 8 mira solo las celdas pegadas a un **lado largo** de la huella; en una cuadrada, a cualquiera): 0 si alguna ya es red; si no, el menor número de celdas libres que hay que abrir para llegar a la red (campo de distancias de un único BFS
  multiorigen desde las celdas libres que tocan la red, distancia 1, propagado hasta `capCorredor`); `null` si es inalcanzable dentro del cap.
- **`continuaFila(rect)`**: alguna celda de red en `adyacentes(rect)` tiene, entre sus otras vecinas ortogonales (fuera del candidato), una celda ocupada (otro edificio da a la misma calle).
- **Niveles:** 0 continúa una fila · 1 da a calle · 2 pared con pared con algo · 3 suelto (habrá que estirar la red). Menor es mejor.
- Con `permitirRotacion` y huella no cuadrada, se barre también la huella girada y se unen los dos conjuntos. Nunca rota: `granja`. `puestoMercado` sí puede.

### 6.3 Afueras (granja, corral)

- `radioMaximoAfueras = max(radioUrbano, radioAfuerasMin + anchoBandaAfueras) + mediaDiagonal(huella)` (unidades locales). Nunca menos que `60 + 36`: el campo está **fuera** de la zona de influencia.
- Veto: ninguna celda de la huella a menos de `radioAfuerasMin` (60 u.l. = 20 celdas) del centro. Se mide contra el borde de la huella.
- `capCorredor = capCorredorAfueras` (200). Sus conexiones son **caminos**.
- Orden: **el más lejano al origen primero** (`porDistanciaAlOrigen(…, masLejos = true)`); empate por `semillaCandidato`. Así las granjas acompañan el borde de la ciudad.

### 6.4 El lado cívico

Uno de los cuatro lados del Centro Urbano, sorteado por semilla entre los que dejan libre el eje elegido para la calle mayor (junto al agua, el más seco de los dos que miran a lo largo de la orilla), es el **cívico**: una banda de 14 × 8 celdas con la **plaza mayor** de 6 × 3 pegada al Centro Urbano, que es calle. La calle mayor no sale por él.

- Palacio, Sala del Consejo, taberna y tesoro se ponen en esa banda, con calle, lo más pegados posible a la plaza y dejando siempre sitio para el palacio (4 × 4) mientras no esté.
- La banda está **reservada** a lo cívico hasta que haya cuatro edificios cívicos.
- Si uno no cabe, va al sitio libre más cercano al centro dentro del `radioCiudad`, primero dentro de la muralla.

### 6.5 Los barrios: casas, talleres y cuarteles

Cada barrio vive alrededor de sus **anclas** (§7): para las casas, el Centro Urbano y sus plazas, pozos y parques; para los talleres, los patios de gremios; para los cuarteles, las plazas de armas. Una **hilera** es la distancia, en celdas, entre el edificio y el anillo de calle del ancla. Las dos primeras (`FONDO_MANZANA`) son el **núcleo** del barrio. El sitio sale del primer paso que lo dé:

```
1. el núcleo de un ancla que ya hay, dentro de la muralla
2. (solo con muralla) un ancla nueva dentro de la muralla, primero en la orilla del Centro Urbano
3. las hileras 3 a 5 (hilerasMaximas) de un ancla que ya hay, dentro de la muralla y solo si dan a una calle hecha
4. (solo con muralla) el núcleo de un ancla que ya hay, fuera
5. un ancla nueva donde sea, primero en la orilla del Centro Urbano
6. las hileras 3 a 5 de un ancla que ya hay, donde sea
```

- «Dentro de la muralla» = la huella entera en el interior del recinto cerrado más nuevo. Sin ninguno cerrado, todo vale como dentro y los pasos 2 y 4 no cuentan. Por eso la ciudad **se llena antes de salirse**, y lo que ya no cabe forma arrabal; un barrio que no tiene sitio dentro (los talleres de una empalizada pequeña) nace fuera entero, y la siguiente ampliación lo recoge.
- Las anclas se recorren de la que más conviene al perfil a la que menos (§8, `lejania`), y dentro de cada una los sitios van en el orden de claves del perfil (§8): `hueco` (hilera), `nivel` (§6.2), `borde` (lado compartido con el anillo del ancla), `bordeAfin` (celdas pegadas a edificios de su categoría) y `centro` (distancia al origen), y al final un desempate por semilla.
- El barrido de un ancla es un círculo alrededor de ella; el barrio **no** se limita al `radioCiudad`: crece con sus anclas.
- Sin muralla o con ella, solo hay ancla nueva si el nivel operativo llega a su gate (§7.1).

### 6.6 El mercado

- El **mercado** es su propia ancla y nace por el mismo árbol (§7.2): cerca de la calle mayor (a 4 celdas o menos) y en la orilla del Centro Urbano si puede ser, con el 80 % de las cuatro hileras de alrededor libres; si no, se conforma con el 50, el 25 y lo que haya.
- **Guarda su suelo:** mientras no tenga sus 18 piezas (el mercado, 16 puestos y el albergue), las `reservaDelMercado` (3) celdas de alrededor son solo suyas. Así no se pierde ningún puesto al subir de nivel.
- Puestos y albergue usan los pasos de §6.5 con el mercado como ancla y hasta 14 hileras.

### 6.7 Reubicación de un edificio que crece (`reubicarPorTamano`)

Hoy solo la granja al mejorar. Se busca un sitio para la huella nueva con el suelo ocupado **sin el propio edificio** (`sueloOcupado(…, excluirId)`): se libera solo su suelo y la red se queda la que da **con** él, así que su camino sigue sirviendo de frente (en Rust desde la versión 4), con las reglas de afueras si procede. Entre los candidatos:
1. los que **no acercan** su borde interior al centro respecto al actual, y de ellos el **más cercano a la posición actual**;
2. si ninguno cumple, el más cercano a la posición actual (la mejora manda sobre la dirección);
3. `null` solo si no cabe en ningún sitio (entonces la mejora no se aplica).

### 6.8 El frente

El motor decide **a qué lado mira cada edificio** (`Pieza::frente`: norte, este, sur u oeste) y lo manda (`Edificio.frente`, y en el ticket de batalla `EdificioEnBatalla.frente`); el cliente ya no lo adivina. Es el lado con más celdas de calle entre sus **lados largos** (los cuatro, si es cuadrado) y, a igualdad, el que salga por semilla; el Centro Urbano mira a su plaza mayor. **No cambia mientras siga teniendo calle en ese lado**, así que una casa no se gira porque le abran otra al costado. Como un sitio solo vale si la calle llega a un lado largo (§6.2), un edificio alargado nunca queda con la fachada a un callejón.

## 7. Las anclas

### 7.1 Qué son y cómo se garantizan

Una **ancla** es un edificio que da frente de calle a sus satélites: siembra el anillo completo de calle a su alrededor (§5.1).

- Residencial: el Centro Urbano es la primera; después, `plaza` (2 × 2), `pozo` (1 × 1) o `parque` (3 × 2). Cada tipo tiene **un solo tamaño**: la variedad la da la mezcla (decisión del autor, 2026-12-24).
- Industria: `patioDeGremios`. Militar: `plazaDeArmas`. Mercado: el propio `mercado`.
- No se construyen ni cuestan: nacen «gratis» con el primer edificio de su barrio (`Evento::EdificioGratuito`), en la misma orden que lo coloca. **Preguntar si algo cabe no crea nada** (hasta la versión 7, preguntar podía dejar un ancla puesta).
- Gate por nivel **operativo**: casas desde el 2 (`NECESIDADES.nivelGateAnclas`), talleres desde el 1 (`nivelGateAnclasIndustria`) y cuarteles desde el 1 (`nivelGateAnclasMilitar`).
- Un ancla nueva solo vale si el edificio que la pide cabe en su núcleo.

### 7.2 El árbol de anclas (`rama`)

Todas las anclas forman **un solo árbol** que crece desde el Centro Urbano. Para poner una nueva:

1. **Tipo.** Se sortea por semilla y número de anclas entre los de su categoría; si ese no cabe en ningún sitio, se prueba el siguiente.
2. **Ranuras.** De cada ancla que ya hay salen cinco direcciones a 72°, giradas por semilla. En cada una se prueba de 6 a 18 celdas (`separacionMinimaAnclas` y el triple) y vale el primer punto que cumple todo esto:
   - la huella libre, a `separacionSeguridadAnclas` (4; una más con el perfil `nucleos`) o más de todas las demás anclas, con calle o con corredor hasta ella;
   - al menos el `porcentajeLibreDelNucleo` (50 %) del suelo de su barrio libre: tres celdas alrededor, dos en un pozo. Así un ancla no nace en un rincón donde no le caben casas.
3. **Elección.** Con el perfil `nucleos`, la primera ranura válida del ancla más cercana. Con los demás, la mejor de todas según el perfil (§8).

No hay disco urbano para las anclas, ni marcas de «llena» o «saturada»: cada consulta vuelve a mirar la ciudad como está.

## 8. Perfiles de trazado

El perfil es una **permutación del orden de desempate** de los satélites, no una plantilla: las reglas son las mismas, cambia cuál criterio manda.

| Perfil | Orden de las claves |
|---|---|
| `nucleos` (histórico, por defecto) | hueco, nivel, borde, bordeAfin, centro |
| `caminera` | nivel, hueco, borde, bordeAfin, centro |
| `compacta` | centro, hueco, nivel, borde, bordeAfin |
| `gremial` | bordeAfin, hueco, nivel, borde, centro |

Desde la versión 8 el perfil decide también **hacia dónde crece la ciudad**, con la medida (`lejania`) que ordena las anclas y las ranuras:

| Perfil | Medida | Forma que sale (nivel 5, 160 ciudades) |
|---|---|---|
| `nucleos` («Plazas mayores») | distancia al centro, y la primera ranura que valga: barrios más sueltos | largo entre ancho 1,2 |
| `caminera` | pesa casi el doble alejarse de la calle mayor que seguirla | 1,9: alargada a lo largo de la calle |
| `compacta` | distancia al centro y la mejor ranura | 1,1: redonda |
| `gremial` | distancia en cuadro; talleres y cuarteles salen antes de un ancla de su oficio | 1,1: barrios de oficio juntos |

Junto al mar la medida se estira a lo largo de la costa: la ciudad crece por la orilla.

Precedencia (el `TRAZADO.perfilForzado` del laboratorio del TypeScript se quitó el 2026-11-11: el motor no lo leía): perfil de la decisión de nivel 1 (`perfilTrazado` del bloque `DECISIONES_DE_CIUDAD`, [`Economia_Construccion.md`](Economia_Construccion.md) §12: `compacta`, `nucleos`, `gremial` o `caminera`) > `perfilPorTradicion(id)`.
Un quinto perfil («palatina», dominado por `borde`) se descartó: `borde` solo tiene señal con hueco 0 y salía idéntico a `nucleos`.

## 9. Caché (no cambia ningún resultado)

`Urbe` guarda, por tipo, la última respuesta a «¿cabe?» y a «¿cabe esta mejora?», con lo único de lo que depende: la revisión de la ciudad (sube al colocar, quitar, mover, cambiar un recinto o abrir el puente), el radio, si el gate de sus anclas está abierto y el perfil. No entra en el hash ni en las fotos.

## 10. Salida de dibujo

`trazadoParaAsentamiento` devuelve para el cliente, en coordenadas locales (el cliente no ve celdas): `calles`, `caminos` y, desde el 2026-12-24, `agua` (rectángulos; en `TrazadoUrbano`), `huellas` por id con su `frente`, y `murallas`. Las calles y los caminos que caen sobre el agua son el puente.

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
9
```
<!-- /parametros -->

<!-- parametros:TRAZADO -->
```json
{
  "largoFilaMin": 4,
  "largoFilaMax": 8,
  "radioAfuerasMin": 115,
  "anchoBandaAfueras": 36,
  "separacionMinimaAnclas": 6,
  "separacionSeguridadAnclas": 4,
  "porcentajeLibreDelNucleo": 50,
  "hilerasMaximas": 5,
  "reservaDelMercado": 3,
  "largoCalleMayor": 60,
  "largoMaximoDePuente": 9,
  "explanadaDePuerta": 5,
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

`TRAZADO.radioAfuerasMin` y `anchoBandaAfueras` están en **unidades locales** (no en celdas); el resto de distancias de este bloque, en celdas. `FONDO_MANZANA = 2` es una constante del crate.

## 13. Invariantes

| Invariante | Dónde se vigila |
|---|---|
| Un edificio nunca ocupa una celda de otro, de calle, de camino ni de muro/torre | `ocupadasConRed` + `candidatosLibres` |
| Todo sitio válido tiene salida a la red dentro del cap (gate duro) | `escalaRejilla.test.ts`, `trazado*.test.ts` |
| La red es un único componente conexo (sin islas de calle) | `añadirConectadas`; tests de conectividad |
| Mismo input → misma red y mismo orden de sitios | caché y tests de determinismo |
| La separación mínima entre anclas reales es `separacionSeguridadAnclas` (borde a borde) | `rama` |
| Ningún edificio alargado da a la calle solo por un lado corto | `tests/trazado.rs` |
| Ningún edificio ni muro pisa el agua | `tests/trazado.rs`, `tests/muralla.rs` |
| Un recinto cerrado no parte la red: las puertas la mantienen conexa | `muralla.test.ts` |
| El área encerrada por un recinto nunca decrece al ampliar | [`Murallas.md`](Murallas.md) §8 |

## 14. Decisiones que parecen raras

- **Las anclas tienen un anillo de calle**, así que un satélite nunca *toca* al ancla: el hueco se mide contra el ancla *con su anillo*. Medir contra el ancla desnuda hacía imposible `hueco 0`.
- **Casi nada mira el disco urbano.** Las anclas y sus barrios crecen por su árbol (§6.5, §7.2); el `radioCiudad` limita las afueras, lo cívico que no cupo en su lado y desde cuándo se puede levantar el puente (§15).
- **Una granja envuelta por la ciudad** queda intramuros: ya no son las afueras (ver [`Murallas.md`](Murallas.md) §3).

## 15. El río y el mar

Desde el 2026-12-24 una plaza se puede fundar junto a un río o al mar ([`Fundacion_Y_Refundacion.md`](Fundacion_Y_Refundacion.md)), y su ciudad los tiene en cuenta. **Es la única relación entre el espacio de la ciudad y el del mapa:** al fundar, el motor mira qué celdas de la ventana mojan a la escala de las batallas (una celda = 13,65 m, 1 u de mapa = 75 m) y lo guarda con la ciudad para siempre. Si el agua más cercana está a más de 70 celdas (956 m), la ciudad es de secano. Es **mar** si el punto mojado más cercano no es de un río y 60 m más allá sigue habiendo mar. Código: `nucleo/agua.rs` (`agua_del_sitio`) y `crates/trazado/src/agua.rs`.

**Qué cambia en la ciudad**

- Nada se construye en el agua ni en las **dos celdas de orilla** (27 m; `ORILLA_LIBRE`, en `agua.rs`): entre el agua y el primer edificio queda siempre ese paso libre, por el que sí van calles, caminos y el puente (decisión del autor, 2026-12-25; hasta entonces era una celda, y la orilla dibujada, de 8 a 14 m, se la comía). Una ciudad anterior conserva los edificios que tuviera en la segunda celda; los nuevos ya la respetan. En la costa se guarda además una **playa** de 13 × 3 celdas frente al centro (para cuando haya barcos; hoy no hace nada).
- El `radioCiudad` crece lo necesario para tener **la misma tierra** que una ciudad de secano, contando solo su orilla hasta que haya puente.
- El lado cívico mira a lo largo de la orilla (§6.4), la calle mayor va del agua hacia tierra adentro (§5.3) y las anclas nuevas prueban primero la orilla del Centro Urbano (§6.5).
- El agua **cierra la muralla**: no hay muro en la orilla ([`Murallas.md`](Murallas.md) §3).

**El puente**

- Es un edificio más (`puente`, uno por ciudad; coste y nivel en `EDIFICIO_CATALOGO`: desde el **nivel 3**), pero **no ocupa sitio**: es la calle mayor cuando cruza el agua.
- Solo puede haberlo si el ramal de la calle mayor que va al río lo cruza en `largoMaximoDePuente` (9) celdas o menos (**123 m**) y sale a la otra orilla. Se sabe desde la fundación. No hay puentes sobre el mar ni sobre un lago sin otra orilla.
- Se puede encargar cuando el `radioCiudad` llega a la cabeza de este lado. Antes, o sin puente posible, la orden se rechaza por falta de sitio.
- Al terminar la obra las celdas del puente pasan a ser calle, la otra orilla cuenta como suelo de la ciudad y la muralla puede llevar una puerta al otro lado.
- Quién lo cruza en el mapa, [`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md) §4 y [`Comercio_Caravanas.md`](Comercio_Caravanas.md) §7. **Un puente arrasado no se cruza** hasta repararlo; el trazado de la ciudad no cambia mientras.

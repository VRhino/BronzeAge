# Contrato de mundo: artefacto, paquete de relieve y paquete de Unity

> **Estado (2026-10-13): diseño cerrado de la fase 2, sin código.** Esquema: [`proto/bronzeage/v1/world.proto`](../../proto/bronzeage/v1/world.proto).
> Resuelve P2 y P6 de [`Reconstruccion_Definicion.md`](../../Consideraciones/Reconstruccion_Definicion.md): hay un solo generador, el regional,
> y servidor y Unity comparten el mismo mundo por hash. **Sustituye a BA-003** (frontera de worldgen) y a lo que BA-005 decía de la escala del mundo.

## 1. Qué es

El mundo se produce **fuera de línea** por el generador regional (TypeScript, de Codex; D3) y es un **artefacto inmutable**:

- se identifica por el **hash** (sha256 del contenido canónico) y por la versión del formato;
- el servidor lo **carga** y no genera nada desde una semilla (adiós a regenerar el mapa al cargar una partida);
- Unity recibe un **paquete derivado** del mismo artefacto, a escala ×12, en sectores, identificado por su propio hash y por el hash del que deriva;
- si el hash que el cliente tiene no es el vigente, **no puede entrar**: el servidor decide, Unity representa.

Está en **unidades estratégicas** (2.667 × 2.000, en milésimas). El factor 12 solo vive en el paquete de Unity.

## 2. Contenido del artefacto (`ArtefactoDeMundo`)

| Capa | Forma | Para qué |
|---|---|---|
| `altura` | raster u16 | relieve; coste de movimiento y altura del terreno en Unity |
| `terreno` | raster u8 (`ClaseTerreno`) | agua, costa, llano, colina, montaña, cima |
| `fertilidad`, `humedad` | raster u8 | cultivos, bioma |
| `fertilidad_vid`, `fertilidad_oliva` | raster u8 | fertilidad de la vid (laderas soleadas y secas: pendiente suave a media, humedad baja a media; 0 en el agua y en las cumbres) y de la oliva (tierra baja, cerca de la costa, humedad baja a media; 0 en el agua). Cifras en `generador/src/config.ts` (`CULTIVOS`); no consumen azar |
| `fertilidad_cebada`, `fertilidad_sesamo` | raster u8 | fertilidad de la cebada y del sésamo (2026-11-09): la del trigo (`fertilidad`) en la tierra húmeda (humedad de 0,55 a 0,65) y, la cebada, alta (altura de 0,45 a 0,48 en adelante) y el sésamo, baja (por debajo de esa rampa, en todo el mapa); 0 en el agua. Cifras en `generador/src/config.ts` (`CULTIVOS`); no consumen azar |
| `region` | raster u8 | `id` de la región del relieve del generador en el centro de la celda (`regionEn`); sus nombres, en `regiones` |
| `regiones` | vectorial (`RegionDeMundo`) | las regiones del relieve con su `id` y su nombre («Altiplano interior», «Estepa abierta»...) |
| `densidad_bosque` | raster u8 | campo continuo; coste de movimiento por bosque |
| `anillos` | raster u8 (`Anillo`) | foco (hasta 150), frontera (150-250) y tierra lejana (>250), por distancia al campamento más cercano |
| `transitable` | raster en bits | lo que se puede pisar; **autoridad única** de transitabilidad |
| `coste` | raster u16 | coste de movimiento en el centro de la celda, en milésimas (1000 = llano, 0 = no transitable); opcional: sin ella el servidor no suaviza las rutas, y los enganches y la recta directa cuestan como llano |
| `rios` | vectorial | cauces, vados |
| `bosques` | vectorial (`ZonaBosque`) | masas explotables con id y área (pocos grandes, muchos medianos y pequeños) |
| `parcelas` | vectorial (`ParcelaBosque`) | **cupos de explotación** de cada masa: puntos fijos separados `2·rp`, con su densidad. Al cargar, el servidor exige que su bosque exista y que el centro esté dentro del mapa y en una celda con bosque; que la celda sea de su propia masa lo comprueba el generador. Una Leñera (que se construye en la ciudad) ocupa una parcela dentro de la zona de su asentamiento |
| `nodos` | vectorial (`NodoRecurso`) | yacimientos con cantidad inicial y anillo; estaño y oro por gradiente. Sin ganado desde el 2026-10-27: sale de los rebaños de las aldeas agrícolas |
| `vetas` | vectorial (`Veta`) | distritos mineros de estaño (y oro), con su campamento de bandidos y su alijo lejano |
| `campamentos` | vectorial | campamentos de mercenarios: centros de los focos, a 600 unos de otros |
| `bandidos_iniciales`, `alijos` | vectorial | colocados por el generador, no por el motor |
| `navegacion` | grafo | espaciado 4 unidades (una arista por celda vecina del raster; desde el 2026-10-30, antes 8), vados cada ~100: **la única autoridad de rutas** |

**Reglas de generación** (las del canon 1.9c; el generador las cumple y el contrato las comprueba al cargar):

1. Primero se colocan los campamentos de mercenarios (aptos: fértiles y conectados; separación 600; margen de borde 60), luego los campos de distancia y los anillos, luego el bosque y los recursos, luego las vetas.
2. **Estaño y oro por gradiente**: 5 % en el foco (muestra en el borde; el oro con un tercio de cantidad y el estaño entera desde el 2026-11-10), 25 % en la frontera (aislados) y 70 % en la tierra lejana (vetas de 3 a 6 nodos de estaño y 0 a 2 de oro en un radio de 20-30; como mucho 2 vetas por región del relieve regional, decisión del autor del 2026-11-01), con cuotas por anillo que suman **exactamente** el total (en proporción a la tierra firme).
3. Los bosques son una mezcla: pocos grandes (radio 40-80) en la frontera y muchos pequeños (radio 4-20) dentro de los focos. Cada masa lleva su rejilla de **parcelas** (`rp` = 4, separación ≥ 8).
4. Las posiciones salen de datos versionados y reproducibles: nada se mueve a mano después.
5. **Decidido el 2026-10-13** (cierra O1 y O2): el gradiente de metales y las parcelas de explotación (Doc 1.9c; la cuota del 50 % por asentamiento se quitó el 2026-11-06). Las cifras (`rp`, reparto) viven en el archivo común de datos de juego y se calibran en la fase 6.

## 3. Validaciones al cargar (servidor)

Hash del contenido = `Manifiesto.hash`; cada capa con su sha256 (también `region`, `fertilidad_vid`, `fertilidad_oliva`, `fertilidad_cebada` y `fertilidad_sesamo`, obligatorias); todo id de `region` es el de una región de `regiones`; tamaño = 2.667 × 2.000; origen y destino de toda arista del grafo
transitables o en el punto de un vado (a `mundo::RADIO_VADO`, 0,75 u, desde el 2026-11-18); si trae la capa `coste`, mayor que 0 justo en las celdas transitables; todo nodo, campamento y alijo en tierra transitable; cuotas por anillo exactas; parcelas dentro de su masa y a ≥ 2·`rp` unas de otras; ningún
yacimiento dentro de agua. Un artefacto que no pasa **no se carga**.

## 4. El paquete de Unity (`PaqueteUnity`)

- Terreno a ×12 en **sectores** (`SectorUnity{id, rectangulo, archivo, sha256}`), cargables por separado.
- Es **derivado**, no una segunda fuente: no se edita a mano; se regenera con el mismo generador a partir del artefacto.
- Unity **no calcula rutas** (U1): pinta los planes que manda el servidor sobre ese terreno. La navegación local de Unity no decide
  ninguna ruta del mundo.
- El terreno de una batalla sale del artefacto (`BattleMapReference.mapa_id` = hash, `centro`).
- La altura del terreno sale del paquete de relieve (§8), el mismo que usa el cliente de jugador.

## 5. Qué cambia respecto a BA-003 y BA-005

- BA-003 pedía una frontera «semilla → mundo»; ahora la frontera es el artefacto: no hay semilla en el contrato.
- La escala: mapa 2.667 × 2.000 (×12 en Unity), ciudad un 80 % más pequeña, zonas 6-30 (`Calibracion_Distancias_Definicion` y canon 1.0a-1.2).
- El trazado urbano lo calcula el **servidor** y viaja por la sesión (unidades locales; 200 por unidad de mapa); Unity solo lo dibuja
  (decisión del usuario, 2026-10-13). Desde 4H (2026-10-22) viaja en `Asentamiento.trazado` (`TrazadoUrbano`: radio, calles, caminos, `layout_version` y `unidades_por_celda`), con la huella
  de cada edificio en `Edificio.ancho`/`alto` y los recintos de muralla en `Asentamiento.recintos`. Desde 4H T3c (2026-10-23) lo manda la sesión de verdad: el ámbito `ASENTAMIENTO` lleva la plaza con su `trazado` (`TrazadoUrbano` de `Nucleo::vista_ciudad`, que se vuelve a mandar —con el resto del cambio parcial, solo si cambió— cuando la ciudad crece), la posición y la huella de cada edificio (`Edificio.posicion` = centro de su huella en milésimas de unidad local, `ancho`/`alto` en unidades locales) y los recintos con su anillo entero y su avance (`VistaCiudad.murallas`, que es una derivada de ellos: las celdas en pie son las `avance` primeras).

## 6. Pruebas

El generador y el servidor comparten un fichero dorado: un mundo pequeño con su hash y el resultado esperado de las validaciones.
Unity carga el mismo fichero y comprueba que el paquete derivado coincide en hash con el declarado.

## 7. Formato del artefacto (implementado 2026-10-13)

Escritor: `generador/src/artefacto.ts`. Cargador y validador del servidor: `crates/mundo` (`Mundo::cargar`). Un artefacto real (semilla 42) ocupa
unos 16 MB desde el grafo de 4 u (antes, unos 5,6 MB) y pasa todas las validaciones; la herramienta `cargo run -p mundo --example validar -- <archivo>` lo comprueba.

- **Unidades:** milésimas de unidad estratégica (`round(u · 1000 / 12)` desde las del generador).
- **Rasters:** celda de 4 unidades estratégicas (667 × 500 en el mundo real), filas de norte a sur, valor del centro de la celda. La última columna (y fila) solo vale hasta el ancho (y alto) real: fuera de él el servidor no da altura, terreno ni paso, y rechaza los elementos que caigan ahí. `altura` u16 LE;
  `terreno`, `fertilidad`, `fertilidad_vid`, `fertilidad_oliva`, `fertilidad_cebada`, `fertilidad_sesamo`, `region`, `humedad`, `densidad_bosque`, `anillos` u8; `transitable` en bits (celda `i` → byte `i>>3`, bit `i&7`, LSB primero); `coste` u16 LE en milésimas (1000 = llano, 0 = no transitable). Todos con zstd.
- **Hash:** sha256 hexadecimal de la serialización Protobuf del artefacto con `manifiesto.hash = ""`. Cada capa lleva el sha256 de sus bytes comprimidos.
- **Coherencia con el raster:** la transitabilidad es la del raster. Grafo, recursos, campamentos, bandidos y alijos se ajustan al centro de una celda transitable
  antes de escribirse; el campo `anillo` de cada elemento conserva el del punto original.
- **Rendimiento del generador:** un minuto por mundo (semilla 42, 2026-10-30, con el relieve a escala de pantalla y el grafo de 4 u: relieve 38 s, que incluye la rejilla de celdas y la conexión medida en ella; campamentos, metales y parcelas 4 s; recursos 3 s; coste por celda 9 s; grafo 1 s; artefacto 8 s; total 61 s); era de unos 15 minutos. El relieve regional se evalúa una sola vez por centro de celda del artefacto y las optimizaciones no cambian ni un bit del resultado (mismos hashes en las semillas 1, 7 y 42). Es una herramienta fuera de línea.
- **Ríos y vados (2026-10-13):** los ríos cortan el paso salvo en los vados. El trazo del río se marca como barrera en la rejilla de transitabilidad (celdas de 4 u): **solo las celdas que pisa**, recorridas de lado a lado (donde el trazo pasa en diagonal de una celda a otra se marca también una de las dos de al lado, así que ninguna arista diagonal del grafo lo cruza por una esquina), y cada vado abre un hueco de 100 unidades del generador de radio. Hasta el 2026-11-03 el trazo se engrosaba una celda a cada lado y la franja prohibida medía unas 12 u frente a un río dibujado de 1,5 u; con el cauce de una celda (decisión del autor) mide 4 u, 8 u donde va en diagonal, y se llega a la orilla. Siempre hay al menos un vado por río y luego uno cada 100 estratégicas (`generador/src/vados.ts`). En la semilla 42 (2026-10-30, relieve nuevo y grafo de 4 u): 116 vados; el grafo tiene 201.434 nodos, 775.346 aristas y 303 componentes, con el 99,23 % en la mayor y los 8 campamentos dentro de ella (16 de los 7.360 recursos quedan fuera, en bolsas entre ríos sin vado). Antes, con el grafo de 8 u: 52.914 nodos y 19 componentes. Con la región alpina, el bosque en manchas y las costas nuevas (2026-11-01, hash `e5c637d4…`): 198.637 nodos, 759.197 aristas y 345 componentes, el 99,00 % en la mayor con los 8 campamentos; 29 de los 8.672 recursos quedan fuera. Con el cauce de una celda (2026-11-03, versión `regional-18-costas-2+estrategico-3+cauce-1`, hash `2be5dcc9…`): 201.989 nodos, 772.625 aristas (6.163 de vado) y 341 componentes, el 99,03 % en la mayor con los 8 campamentos; 14 de los 8.672 recursos quedan fuera. Con la piedra más separada (2026-11-06, versión `regional-19-costas-2+estrategico-3+cauce-1`, hash `da9cc6de…`) el grafo no cambia; 13 de los 4.986 recursos quedan fuera.
- **El vado es un punto (2026-11-18, decisión del autor; versión `regional-20-costas-2+estrategico-3+cauce-2`):** el cauce va cerrado entero, también en los vados, que ya no abren un hueco de celdas. Cada vado es un **nodo más del grafo, justo en su punto** (ids después de los de la retícula, en el orden de los ríos y de sus vados), enlazado por aristas `vado` con los nodos más cercanos de cada orilla: hasta 3 por lado a 1,5 espaciados (6 u) o menos, 2,5 si un lado se queda sin ninguno, sin volver a cortar ningún río y pisando a lo largo solo lo que se pisa sin contar los ríos (`enlazarVados`, `generador/src/vados.ts`). Así toda ruta que cruza el río pasa exactamente por el punto del vado, y una columna parada en él (`mundo::RADIO_VADO`, 0,75 u, es lo que se pisa alrededor del punto: `Mundo::pisable_en`) está en el camino de quien cruce, a menos del radio de encuentro. Hasta entonces cada vado abría todas las celdas en 100 unidades del generador (unas 8 u) y se cruzaba por cualquier sitio de una franja de 16 u. El nodo del vado está en una celda no transitable: la validación lo admite por estar en el punto de un vado. En la semilla 42 (hash `a98e65c7…`): 116 vados con 349 aristas de vado (antes 6.163); 23 vados se quedan sin alguna de sus dos orillas (casi todos en gargantas sin orilla que se pise, que ya no servían antes); 201.602 nodos, 770.134 aristas y 355 componentes, el 99,02 % en la mayor con los 8 campamentos; 12 de los 4.986 recursos quedan fuera.
- **Grafo de 4 u (2026-10-30, decisión del autor con la mesa de escalas 3D):** los nodos son los centros de las celdas transitables del raster y el coste de una arista es la media del de sus dos extremos, que es la capa `coste` (con un espaciado de una celda, el punto medio cae en el borde y no añade nada). Así el A* y el suavizado del servidor miden con lo mismo.
- **Pendiente:** hierro en las vetas, vados elegidos por geografía (hoy equiespaciados a lo largo del río) y los recursos que quedan en bolsas entre ríos sin vado.

## 8. El paquete de relieve (`PaqueteRelieve`, 2026-10-30)

Los rasters del artefacto van cada 4 u, y el relieve que se eligió con la mesa de escalas 3D tiene formas de pocas unidades: con 4 u
las crestas pierden hasta 112 m y las lomas desaparecen. Los clientes 3D dibujan el terreno con este paquete, que lleva la altura cada
**0,5 u**, la de la mesa. Lo decidió el autor el 2026-10-30, frente a que el cliente recalculara el relieve con la receta del generador:
así hay una sola fuente (también para Unity) y lo que se ve sale de la misma ejecución que la transitabilidad del servidor.

- **Qué lleva:** la altura en los vértices de una rejilla de 0,5 u de todo el mapa (5.335 × 4.001 muestras), con el mismo valor que el
  raster `altura` (u16, 0..65535), y un bit de agua por muestra (mar y lagos). Los ríos no van: son los del artefacto.
- **Teselas de 64 u** (42 × 32): cada una guarda 129 × 129 muestras y comparte su última fila y su última columna con la vecina, así
  que se monta sin mirar a las de al lado. Lo que pasa del borde del mapa repite la muestra del borde. Cada tesela va comprimida por
  separado, para que el cliente abra solo las que rodean al héroe.
- **Compresión:** cada altura se guarda como su diferencia, módulo 2^16, con la predicción izquierda + arriba − diagonal (solo la izquierda
  en la primera fila y solo la de arriba en la primera columna) y la tesela va con zstd. El agua, en bits con zstd, y vacía si la tesela no
  tiene agua. La semilla 42 ocupa **8,6 MB**.
- **Hash:** sha256 de la serialización con `hash = ""`, como el artefacto. `hash_artefacto` es el del artefacto del que sale.
- **Dónde va:** aparte del artefacto, en `relieve-<hash del artefacto>.bin` junto a él. El servidor no lo usa: al arrancar lo valida
  (`mundo::validar_relieve`: hash, que sea del artefacto vigente, dimensiones del mapa y que cada tesela descomprima a su tamaño) y lo
  sirve tal cual en `GET /v1/mundo/<hash>/relieve`. Si falta o no vale, arranca igual y no lo anuncia.
- **Cuántas veces viaja:** una por mundo, como el artefacto. La `Bienvenida` lo anuncia en `InfoMundo.url_relieve` y `hash_relieve`
  (contrato 05); el cliente lo guarda por hash (en el navegador, en IndexedDB) y, si ya tiene ese hash, no lo baja. Las teselas son para
  la memoria del cliente, no para la red: con el fichero en disco, solo descomprime y sube a la GPU las cercanas.
- **Generación:** `generador/src/paqueteRelieve.ts` (formato) y `relieveFino.ts` (los hilos: cada hilo pide la siguiente tesela; el
  resultado no depende del reparto). `scripts/generar-mundo.ts` lo escribe tras el artefacto: 61 s con 4 hilos en la semilla 42. La
  ventana de la mesa sale idéntica, muestra a muestra.

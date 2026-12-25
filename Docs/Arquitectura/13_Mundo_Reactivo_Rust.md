# Mundo reactivo en Rust: un mundo con reloj propio, sin tick

> **Estado (2026-10-12): diseño del núcleo de la reconstrucción, ACORDADA.** El servidor se reconstruye entero en Rust
> sobre este modelo, sin fases ni convivencia con el servidor TypeScript, sobre `main` de
> `BronzeAgeFase0`. Problemas, decisiones y orden: [`Consideraciones/Reconstruccion_Definicion.md`](../../Consideraciones/Reconstruccion_Definicion.md).
> Qué cambia para los clientes: [`typescript-final:Docs/Coordinacion/04_Migracion_Mundo_Reactivo.md`](../Coordinacion/04_Migracion_Mundo_Reactivo.md).
>
> **Estado (2026-10-26):** el núcleo (fase 5) y las reglas de los seis sistemas (fase 6) están hechos sobre este diseño, en la rama `claude/lucid-curran-6d6ffa`; ver `Handoff_Fase6.md` (retirado el 2026-11-23; sigue en git), la entrada a la fase 7.
>
> Origen: conversación con el usuario (sesión «Cliente jugador», 2026-10-11) tras medir el movimiento del mapa con
> el contrato 03. Con un tick de 500 ms (valor de prueba) basta interpolar un tick por detrás; con el tick real de
> **un minuto** eso sería ver la propia columna con más de un minuto de retraso, y extrapolar falla al salir, al
> cambiar de rumbo y al cambiar de terreno. La raíz no está en el cliente: el servidor solo conoce posiciones
> discretas, una por tick.

## 1. La idea central: el mundo no se actualiza, se describe

Cada cosa guarda su estado **como una función del tiempo** y el servidor solo trabaja cuando algo cambia de verdad:
una orden, una llegada, un encuentro, un almacén que se llena, una despensa que se vacía. Entre esos momentos no hay
nada que calcular. El cliente recibe la función (el plan), no muestras sueltas, y la pinta a los fps de su pantalla.

Separación limpia:

- **Gestión del mundo** (servidor): reloj de mundo real, cola de eventos, reglas. Sin fps.
- **Presentación** (cliente): `requestAnimationFrame` al ritmo del monitor, evaluando planes y ritmos en local.

## 2. Modelo de tiempo: simulación por eventos discretos

- **Reloj de mundo** = reloj de pared × factor (×1 en producción, ×N en pruebas). No hay tick global. (La economía de cada plaza sí da un paso de un minuto por diseño, con los fines de obra, mejora, ascenso y política en su instante exacto: §2.1 y [`Economia_Por_Minuto_Definicion.md`](../../Consideraciones/Economia_Por_Minuto_Definicion.md).)
- **Cola de eventos** con instante absoluto (montículo o rueda de temporizadores jerárquica). Cada evento lleva la
  **generación** de su entidad: si la entidad cambia de plan, sube la generación y los eventos viejos se descartan
  al salir de la cola (invalidación perezosa, sin buscar ni borrar).
- **Orden total y determinista:** los eventos se aplican por `(instante, prioridad, secuencia)`; a igual entrada, igual mundo.

### 2.1 Estado analítico

| Cosa | Se guarda | Se calcula al vuelo | Eventos que programa |
|---|---|---|---|
| Columna, caravana, Aeda | **plan**: vértices de la ruta con el instante de paso por cada uno | `posición(t)` interpolando el plan | llegada, fin de víveres, cambio de plan |
| Almacén y producción de una plaza | cantidad tras el **último paso de un minuto** de la plaza (corregido el 2026-10-22: la economía va por minuto por diseño, no por ritmos continuos) | el valor guardado, sin extrapolar; el cliente muestra escalones con la tendencia «+N/min» | — (el paso de minuto, `Carga::Minuto`, es recurrente por plaza) |
| Obra, mejora, ascenso, política | instante de fin | progreso = (t − inicio) / duración | **cita propia** en su instante exacto (`FinDeObras`, `CaducaPolitica`); la obra a mano arranca al clic |
| Población de una plaza | habitantes **enteros** por clase y un resto oculto, tras el último paso de minuto | los enteros | — |
| Moral, reputación | valor en t₀ y ritmo | `valor₀ + ritmo·(t − t₀)` | umbrales |
| Mirada de taberna, propuesta, veto | instante de caducidad | — | caduca |

### 2.2 Planes de movimiento calculados de una vez

La velocidad depende del terreno, el bosque y los caminos (`engine/movimiento.ts` hoy: avance = velocidad /
(coste del punto × factor de camino)), y todo eso se conoce a lo largo de la ruta. Al dar la orden, la ruta se parte
donde cambia el coste y se calcula el instante de paso por cada vértice: **la columna sabe a qué hora pasa por cada
punto desde que sale.** El plan solo se rehace por un hecho: la orden cambia, la tropa muere (cambia la velocidad
mínima), se construye un camino en el trayecto, se engancha una caravana, empieza una batalla.

Consecuencias: «llega a las 14:32» es exacto; el cliente pinta sin estimar; una columna en marcha no cuesta nada
mientras anda (ni CPU ni red).

## 3. Lo continuo que interactúa: encuentros y visión

Es lo difícil de un mundo sin tick. Dos niveles:

- **Lo que cambia el juego** (encuentros, emboscadas, llegar a la puerta de una plaza, interceptar una caravana):
  **exacto, con eventos.** Dos planes lineales por tramos se acercan a distancia `r` en un instante que sale de una
  cuadrática por par de tramos solapados en el tiempo. Para no comparar todo con todo, cada tramo se apunta en una
  **rejilla espacio-temporal** (celda × ventana de tiempo) y solo se cruzan los candidatos que comparten celda. Al
  cambiar un plan se quitan sus apuntes, se meten los nuevos y se recalculan solo esos pares.
  - **Persecución:** el servidor conoce el plan de la presa, calcula el punto de intercepción y lo recalcula cuando
    la presa cambia de plan (un evento, no un sondeo).
- **Lo informativo** (qué ve cada Facción, la niebla explorada, la memoria de plazas): **muestreado en paralelo**,
  p. ej. cada 250 ms, sobre la misma rejilla. Unos 10.000 móviles por unas 100-300 claves de visión son milisegundos
  en un pool de hilos; no hace falta el instante exacto en que algo entra en tu vista.

## 4. Hilos: un núcleo de un solo escritor y paralelismo alrededor

```text
          ┌─────────────── tokio (N hilos de E/S) ───────────────┐
clientes ─┤ WS/HTTP · auth · parseo y validación sin estado       │
          └───────────────┬──────────────────────▲───────────────┘
                 órdenes  │ (canal MPSC)          │ mensajes serializados (Bytes compartidos)
                          ▼                       │
   ┌──────────── NÚCLEO (1 hilo, determinista) ────────────────┐
   │ cola de eventos · aplica órdenes y eventos en (t, seq)     │
   │ arenas de entidades (slotmap) · sin locks                  │
   └───┬─────────────────┬──────────────────┬───────────────────┘
       │ peticiones      │ registro de      │ lote de cambios por intervalo
       ▼                 ▼ cambios          ▼
  rayon: rutas A*,   hilo de             rayon: visión por clave de Facción,
  combate,           persistencia        diffs por canal, serialización
  intercepciones     (log + fotos)       una vez por grupo → tokio
```

- **Por qué un solo hilo en el núcleo:** cada evento cuesta microsegundos; 1.000 jugadores dan del orden de cientos
  a pocos miles de eventos por segundo y un hilo aguanta del orden del millón. A cambio: sin locks, sin carreras,
  reproducible y depurable.
- **Lo caro, fuera y en paralelo:** rutas (A* sobre el grafo de navegación), visión, diffs y serialización por
  grupo, resolución de combate, persistencia. Lo que vuelve de un worker (p. ej. una ruta) entra al núcleo como un
  evento más **y se escribe en el log**, para que una reproducción no dependa de qué hilo terminó antes.
- **Implementado (2026-11-05, escalado; el reparto pasó a los repartidores el 2026-12-08, ver abajo):** el actor del núcleo corre en su propio hilo (fuera de los de tokio que
  atienden los sockets) y reparte la `VISTA` en paralelo con `rayon`: la `Mirada` de cada perspectiva y después cada
  sesión, cada una escribiendo solo lo suyo, así que el resultado no depende de los hilos. Lo que es igual para
  todas las sesiones de una perspectiva (el tramo y la forma avistada de cada columna ajena, lo propio de cada
  sitio, la red explorada) se calcula una vez. Los alijos del `HEROE` también se ponen al día en paralelo. Cada
  10 s de pared el servidor escribe una línea `carga:` con la ocupación del actor, la parte de las vistas, las
  órdenes y lo que tardaron, y cuántas esperaron en la fila. Desde el 2026-11-05 tarde esa medida tiene más campos, se
  puede apagar y encender en caliente y tiene un detalle opcional: ver `Medida_De_Carga.md`.
- **Implementado (2026-12-08, escalado):** lo que el reparto calcula por sesión no crece con cuántos comparten el
  sitio. Del campamento de mercenarios, la planta se traza una vez por partida (`Nucleo::planta_de_campamento` la
  guarda), la `VISTA` proyecta solo lo que pinta, y cada sesión de `CAMPAMENTO` guarda lo que tiene el cliente en
  dos partes compartidas, lo común y lo que depende de quién mira (`interior::CampamentoVisto`): en un reparto
  cada parte se proyecta una vez y cada máscara se calcula una vez (`interior::CampamentosRepartidos`). De la
  `VISTA`, lo que tiene cada cliente se pone al día en su sitio en cada muestreo, sin rehacerlo, y lo que es igual
  para todas las perspectivas (dónde está cada columna y las Facciones) lo calcula una
  vez el muestreo (`vista::DeTodas`). La prueba con
  1.000 bots de ese día midió 63 ms por entrada en un campamento con 1.046 sesiones repartidas y 182 ms con 211
  en el mismo; el banco da ahora 5 ms y 3 ms. Y lo que no pasa por el registro (lo de `ADMIN`, lo que cobra el
  campamento, el almacén del pueblo y lo que el paso de minuto cambia de las plazas propias) ya no se repasa para
  todas las sesiones en cada reparto, sino como la `VISTA`: para todas en cada muestreo, con el reloj parado o
  cuando una plaza da su paso de minuto, y para quien da una orden, al momento (con 1.060 bots en el PC del autor
  era lo que más ocupaba al actor: 303 ms por segundo con 169 órdenes por segundo). Y dos listas que viajaban
  enteras a todos dejan de hacerlo: el directorio de Facciones es una entidad por Facción y viaja solo la que
  cambia (era el 39 % del tráfico con 1.000 bots), y los contadores de tecnología en curso llegan a cada `HEROE`
  como mucho una vez por minuto (a quien da una orden, al momento). Y el muestreo de la `VISTA` deja de crecer con
  el cuadrado de los jugadores cuando no hace falta: cada perspectiva busca las columnas que ven sus ojos en una
  rejilla de celdas de 64 u que el muestreo arma una vez (`vista::DeTodas`), y no entre todas las del mundo; qué
  columnas son de cada Facción y de cada cuenta, y qué héroes hay dentro de cada plaza, también se calcula una vez;
  lo que cada sesión tiene del mapa se busca por clase y número (`vista::Clave`), no por el id en texto, y de lo
  que no cambió no se toca nada más; y el directorio de Facciones no se rehace mientras ninguna Facción cambie.
  Lo que queda es lo que tiene que ser: en un sitio con N jugadores cada uno ve a los otros N. El banco
  (`muestreo_con_muchos_sin_faccion_en_el_mapa` de `tests/carga.rs`, 1.000 jugadores sin Facción a la puerta de
  10 campamentos) pasó de 113 a unos 40 ms por muestreo. Y la presencia que el servidor da por la conexión de un
  jugador cuenta para el reparto como una orden suya: antes cada jugador que entraba o salía ponía al día al
  momento la `VISTA` de todos. Y lo que el mundo hace solo (una columna que llega, una obra que acaba) tampoco
  la pone al día al momento: espera al muestreo siguiente, como las órdenes de los demás (decisión del autor del
  2026-12-08; con 2.000 bots en su PC eran 17 repasos del mapa de todos por segundo en vez de 4, y la mitad de lo
  que ocupaba al actor).
- **Implementado (2026-12-08, escalado, paso 2: los repartidores; alternativa A):** hasta aquí un solo hilo, el
  actor, aplicaba las órdenes y además repartía a todas las sesiones. Ahora el **hilo principal** tiene el núcleo
  y es el único que lo cambia (traduce y aplica las órdenes, avanza el mundo con el reloj y atiende a la
  administración) y no reparte nada. Lo que aplica, cada petición aceptada con su instante y cada avance de la
  cola (los `Paso` del núcleo, lo mismo que va al registro del disco), se lo manda a N **repartidores**
  (`sesiones::Repartidor`), cada uno en su hilo con una **réplica** del núcleo (`Nucleo::replica`: copia exacta
  del estado y de lo derivado para las sesiones) que repite esos pasos; de la réplica salen las fotos, las deltas
  y el mapa (`VISTA`) de sus sesiones. Es el mismo mecanismo determinista de la recuperación del registro. El
  resultado de una orden sale por el repartidor de su sesión, detrás de lo que repartieron sus pasos, así que la
  causalidad del contrato se mantiene para cada sesión (antes del `ResultadoOrden`, todas las `Delta` con
  `hasta <= version_tras`); entre sesiones de repartidores distintos no hay orden garantizado, y para el cliente
  nunca lo hubo (son sockets distintos). Las sesiones de una misma Facción van al mismo repartidor, para que lo
  que ve la Facción en el mapa se calcule una vez por repartidor; las que no tienen Facción, por su cuenta. La
  sesión se queda en su repartidor aunque su héroe cambie después de Facción (atajo marcado con `shortcut:`).
  Cada repartidor muestrea el mapa de sus sesiones cada 250 ms, como antes, pero en su propio instante dentro de
  ese intervalo (con 4: a los 0, 62, 125 y 187 ms): el muestreo ya usa todos los núcleos de la máquina, y a la vez
  se los disputaban y cada repartidor tardaba lo que uno solo con todas las sesiones (medido el 2026-12-08).
  Cuántos repartidores hay lo dice la variable de entorno `BRONZEAGE_REPARTIDORES`; sin ella, uno por cada cuatro
  hilos de la máquina, entre 1 y 8 (es un ajuste por máquina). Tras cada tanda de pasos cada repartidor comprueba
  que su réplica queda en la misma versión que el núcleo y, cada 512 tandas, con la misma huella del estado; si
  se separa (no debería pasar), pide otra réplica y sus sesiones reciben `Foto` de todos sus ámbitos: el
  servidor lo escribe en el registro (`sesiones: la réplica del repartidor N se separó del núcleo...`) y la
  medida de carga lo cuenta (`replicas_rehechas`). La fila de cada repartidor es acotada (1.024 encargos): qué
  pasa cuando uno se atrasa está abajo, en «Saturación del reparto». Para el
  cliente no cambia nada observable (mismo contrato, mismos mensajes, misma causalidad, sin cambios de
  `proto/`). Es también el mecanismo del paso 3 (repartidores en otras máquinas: lo mismo con red por medio).
  Medida (2026-12-08, máquina del autor, 16 hilos, bots en la misma máquina): con 2.000 sesiones y 4
  repartidores, el hilo principal ocupado el 2,9 % y cada repartidor el 4,7 % (antes de este paso, un solo hilo
  al 18,9 %), una orden p95 13 ms y de punta a punta p95 16 ms (antes 38); con 2.900 sesiones y 28,6 órdenes por
  segundo, el principal el 4,4 % y cada repartidor el 14 %, una orden p95 15 ms. Ninguna réplica separada en dos
  horas de medidas. Lo que cuesta: cada réplica repite lo aplicado (con 2.000: 13 ms por segundo con un
  repartidor, 55 con 4, 139 con 8) y ocupa unos 90 MB; con 2.000 sesiones, 8 repartidores no mejoran a 4.
- **Implementado (2026-12-16, chat): la centralita.** El chat no es estado del mundo y no pasa por el núcleo: lo reparte una **tarea tokio propia** del crate `servidor` (`centralita.rs`), aparte del hilo principal y de los repartidores. Las sesiones le pasan lo que dicen los clientes y los repartidores le pasan, tras cada tanda, el **padrón** (la ficha de chat de cada sesión de héroe: región, plaza, batalla, grupo, amigos y bloqueados; sin texto). Ni ella espera al núcleo ni el núcleo a ella (cola de entrada sin tope, entrega a cada sesión con `try_send`), y nada se guarda. Detalle en `Docs/Mechanics/Grupos_Y_Chat.md` §6.
- **Partir el núcleo por regiones** (simulación paralela de eventos con sincronización conservadora en los bordes)
  solo si una medición lo exige. Las entidades se diseñan con afinidad a una región para poder hacerlo sin rehacer.
- **Números:** posiciones y tiempos en **punto fijo** (`i64`), no `f64`, para que las reproducciones sean idénticas
  en cualquier máquina.
- **Crates orientativos:** `tokio`, `axum` o `tokio-tungstenite`, `rayon`, `crossbeam-channel`, `slotmap`, `bytes`,
  `prost` (Protobuf, el formato del contrato 05, común con C# y TypeScript) + `zstd`, `tracing`, `mimalloc`.

**Saturación del reparto.** Cada repartidor admite 1024 encargos. Si al coger uno tiene 32 o más esperando, los coge todos y agrupa los pasos seguidos: los repite todos en su réplica, reparte una sola vez el resultado y después entrega los `ResultadoOrden` en su orden (desde el 2026-12-22; antes repartía cada paso por separado y, con 2.000 bots volviendo a entrar a la vez, no salía del atasco). Si aun así se llena, el principal sigue simulando. Condensa los pasos posteriores en una réplica del estado alcanzado y aplaza en orden hasta 1023 encargos de control. Cuando se ha vaciado media fila (desde el 2026-12-22; antes bastaba un sitio y la fila se volvía a llenar de réplicas), el repartidor recibe primero la réplica, vuelve a enviar fotos y después atiende los controles. Si se agota también esa reserva o se pierde el receptor, el principal reconstruye solo ese repartidor. Las sesiones afectadas deben reconectar y reanudar.

**Saltos del reloj.** La orden de avance se registra en el instante de partida para poder repetirla. Su versión se cierra y los plazos se rearman en el instante alcanzado, después de procesar los eventos intermedios.

## 5. Protocolo con los clientes: planes y ritmos en vez de posiciones

- **Lo propio:** el plan completo una vez (vértices con su instante). El cliente evalúa `posición(t)` en cada
  fotograma, sin tráfico mientras la columna anda. Un cambio de plan llega como plan nuevo que **empieza donde está
  la columna**: ni parada ni salto.
- **Lo ajeno:** el plan entero revelaría el destino (intención, hoy protegida en 02 §4.1). Se manda **solo el tramo
  dentro de tu vista y con horizonte corto** (p. ej. los próximos 30 s), renovado: fluido y sin filtrar intención.
- **Economía, obras, colas:** «cantidad en t₀ + ritmo» y «termina en t». El cliente anima barras y contadores; el
  servidor no envía nada hasta que un ritmo cambia. **Salvo el almacén y la población de una plaza** (2026-10-22, contrato 05 §5): van en escalones por
  minuto (`Ritmo.en_escalones`), el cliente no interpola y `por_minuto` es la tendencia «+N/min».
- **Se conserva del contrato 03:** fotos + deltas por canal, agrupación por clave de visión, serialización única por
  grupo, `resync`/`revocado`. Lo que cambia es lo que viaja dentro: planes y ritmos en vez de progreso por tick.

**Sesión del lanzador.** Cada mensaje de batalla lleva un `envio_id` que el lanzador conserva al reenviar. El núcleo lo devuelve en `AcuseBatalla`, incluso si rechaza la petición. El lanzador exige que coincidan batalla, tipo e identificador pendientes. Así, un rechazo repetido o tardío no libera el puerto de otra revisión. La idempotencia de la orden sigue dependiendo de la petición del núcleo.

Actualizar primero el motor y después el lanzador. Un motor antiguo no devuelve el identificador ni indica `ticket_revision` en los refuerzos. Las colas viven en memoria y se pierden al reiniciar el lanzador. Véase [el ciclo de batalla, §8.8](../Mechanics/Batalla_Unity_Ciclo.md#88-el-lanzador).

## 6. Persistencia y recuperación

- **Event sourcing:** log de solo añadir (órdenes + resultados de workers) y una **foto periódica** del estado, hecha
  sin parar el núcleo (estructuras persistentes o clon rápido serializado por otro hilo). Se hace una cada 1.000 entradas del log (`Ajustes::foto_cada`; 10.000 hasta el 2026-12-22): es lo máximo que se repite al arrancar tras una caída.
- **Parada limpia:** foto al apagar (2026-11-29, decisión del autor: un despliegue no repite órdenes viejas con reglas nuevas; a cambio, tras ella los clientes reciben foto, contrato 05 §7.4), y los segmentos del log que ya cubren las fotos se borran con cada foto. Con `Sincronia::Intervalo(50 ms)` en el servicio: un `fsync` cada 50 ms como mucho, no uno por orden.
- **BAN92 requiere partida nueva.** Las fotos guardan la versión y las referencias creadas de cada petición aceptada dentro de la ventana de idempotencia. BAN91 carece de esas referencias y se rechaza sin migración. La entrada inicial y cada foto llevan la misma cabecera de partida. Antes de repetir órdenes se comprueban el mundo, la semilla, el identificador, las reglas (incluidos economía y modo de batalla) y el hash del relieve o su ausencia. Sin `partida.id` se recupera el identificador guardado. Un valor distinto o ilegible impide arrancar. En solo consulta no se repone el archivo.
- **Relieve.** Una partida nueva admite que falte el paquete. Si está presente debe poder leerse y ser válido para el mundo. Al reiniciar se exige la configuración de origen, incluso cuando nació sin relieve. Ante un error se corrigen los artefactos y se reintenta. Conservar los datos antiguos aparte y confirmar su configuración con el operador antes de crear una partida. No hay migración automática de BAN90.
- **Recuperación y retención.** Un error de lectura detiene la operación. Las fotos con contenido inválido se conservan para revisión y quedan fuera del cupo de respaldos válidos. Solo se limpian archivos temporales regulares con el nombre exacto de una foto. Antes de podar, Windows publica con reemplazo y escritura directa mediante MoveFileExW y Unix sincroniza el directorio tras renombrar.
- **Lotes interrumpidos.** Tras un error de escritura hay que reabrir el registro y comprobar la última secuencia recuperada. Puede haberse escrito parte del lote. Solo se envían las entradas que falten.
- **Guardado y cierre.** El respaldo y la parada esperan la confirmación de su foto tras sincronizar la crónica. Si fallan la foto, la sincronización del registro o la compactación final, se devuelve el error y el proceso termina con código de fallo al apagar.
- **Un solo escritor por carpeta.** Al abrir, el almacén bloquea el fichero `cerrojo` de la carpeta `mundo/` hasta la parada limpia. Un segundo servidor sobre la misma carpeta no arranca e indica que otro proceso la tiene abierta. El respaldo no copia el cerrojo.
- **Arranque.** La última foto válida fija desde dónde reproducir las entradas contiguas. Si la foto más reciente está dañada pero el registro llega hasta ella, la recuperación es automática. El nombre de la foto dañada permite detectar que falta historia, nunca reservar secuencias. El reloj permanece congelado durante la parada.
- **Cuentas y mundo van juntos** (decisión del autor, 2026-12-22). El servicio se niega a arrancar si hay `partida.id` y `mundo/` no existe o está vacío, y si la partida tiene héroes de jugadores y no hay ninguna cuenta. El mensaje dice qué carpeta restaurar. No escribe nada en `mundo/` al negarse. Para empezar otra partida con las mismas cuentas se quitan `mundo/` y `partida.id`.
- **Historial incompleto.** Si hay hueco o la última foto dañada anuncia entradas que faltan al final, el servicio avisa y sirve solo el último estado reconstruible. Sin avance, órdenes, fotos, respaldos ni compactación. No se abre el diario de crónica y sus páginas se sirven vacías. Sin una foto válida ni entradas iniciales recuperables se bloquea el arranque para evitar crear una partida falsa.
- **Registro de órdenes dañado.** Una entrada incompleta o corrupta, incluso al final o en un segmento conservado anterior a la foto, impide abrir la partida. Se indica el archivo y el desplazamiento. Conservar la carpeta original para revisión manual y comprobar una copia o un respaldo íntegro antes de reabrir. El motor no recorta entradas ni aparta segmentos.
- **Reparación manual del registro.** Con el servidor parado: (1) copiar aparte la carpeta `mundo/` entera; (2) si el archivo señalado es el último segmento y el daño es su última entrada a medio escribir (lo habitual tras un apagón o un disco lleno), recortarlo al byte del mensaje (`truncate -s <byte> <archivo>`) y arrancar: solo se pierde esa entrada; (3) si el daño está en cualquier otro punto, restaurar el último respaldo íntegro sobre la carpeta.
- **En disco:** el registro lleva entradas con secuencia 1, 2, 3… sin huecos, en segmentos con longitud y CRC32; la foto, el estado serializado hasta una secuencia con zstd y sha256, escrita en un temporal, con `sync_all` y renombrada, de modo que un corte deja la foto vieja o la nueva, nunca media. La persistencia guarda bytes opacos y no conoce las reglas del juego.
- **La crónica, aparte** (2026-10-25, sistema 6, 6C): las entradas públicas de la crónica son una salida determinista del mundo y se guardan enteras en un diario propio
  (`<partida>/cronica/`, `persistencia::Diario`), fuera de la foto y del hash. Las escribe por lotes el hilo de la persistencia (el de las fotos), siempre antes que la foto que las cubre; al arrancar
  se trunca a la versión de la foto y la repetición del log las vuelve a escribir. Si el diario falta habiendo foto (`Aviso::DiarioPerdido`) lo anterior no se recompone sin repetir desde el
  principio; si no se puede escribir, el hilo deja de hacer fotos (al reiniciar se vuelve a una anterior y la repetición rehace lo que falte; sin huecos en la crónica, decisión del autor confirmada el 2026-11-29) y avisa en el registro del servidor de que hay que reiniciarlo. Detalle en `Docs/Mechanics/Tecnologia_Aedas.md` §8.
- **Las medidas de la partida, aparte** (2026-12-23, pedido del autor para la prueba del cerco): el registro de órdenes se compacta tras cada foto, así que lo que hace falta para saber cómo juega la
  gente se apunta en `<partida>/mundo/medidas.jsonl`, una línea JSON por versión que traiga algo de esto: la orden de un jugador (nombre de la orden, héroe, Facción, residencia, si tiene cargo y a qué
  cerco o plaza cercada ayuda; nunca los argumentos ni la cuenta), los héroes de cada bando de una batalla y los hechos de `heroe.creado`, `mision.cumplida`, `mercado.`, `cerco.`, `batalla.aplicada` y
  `combate.asedio_*`. Las órdenes de los bots no se apuntan. Queda fuera de la foto y del hash, no se compacta y va en los respaldos. Lo escribe el hilo de la persistencia; si no puede, avisa y sigue sin
  medir hasta reiniciar. Tras un corte la repetición del registro vuelve a escribir las mismas versiones: quien lo lea se queda con la última copia. Lo enciende `Ajustes::medidas` (el servicio, siempre;
  las pruebas y los demás usos del núcleo, no). `node scripts/medidas.mjs <partida>/mundo` saca las diez medidas del análisis de diseño y marca con «OJO» las que pasan de su señal de alarma: ayuda en cada
  cerco, jugadores por bando en los asaltos, sin mercenarios, cómo acaban los cercos, derrotados que siguen a los tres días, ciudadanos sin cargo que siguen a la semana, tiempo de juego hasta tener plaza, quién se va en cada
  paso del tutorial (H14 a H18), quién vuelve al día siguiente, duración de la sesión y órdenes del Mercado con trato o caducadas. Una sesión acaba al desconectarse, o en la última orden si pasan dos
  horas sin ninguna (un apagado del servidor no desconecta a nadie).

### Historial de formatos de la foto

El formato vigente, campo a campo y en orden, de cada códec está en [`Formato_De_Foto.md`](Formato_De_Foto.md).

El formato vigente es `nucleo::FORMATO` (`crates/nucleo/src/estado.rs`). Solo se lee ese: uno anterior se rechaza sin migración. Cada subida añade aquí su línea, la más reciente arriba.

- BAN103 (2026-12-25): BAN102 con los avisos guardados para cada jugador ausente.
- BAN102 (2026-12-25): BAN101 con la cuenta de los últimos siete días en el encargo de cada caravana.
- BAN101 (2026-12-25): BAN100 con las armas de asedio de cada cerco, la que se está armando y las que van en el ticket del asalto.
- BAN100 (2026-12-25): BAN99 con el eje de la calle mayor en cada fundación pendiente y el trazado con los quiebros anchos (`LAYOUT_VERSION` 9).
- BAN99 (2026-12-24): BAN98 con el trazado de ciudades nuevo (`LAYOUT_VERSION` 8): el agua del sitio y el puente de cada ciudad, el frente de cada edificio (también en la plaza congelada de una batalla), la categoría cívica y los parámetros nuevos del trazado; las piezas pierden las marcas de ancla llena y semilla saturada.
- BAN97 (2026-12-24): BAN96 con, en la plaza congelada de cada batalla, sus calles y caminos, el nivel, el estilo de época, el ascenso en curso, la muralla sin levantar y la receta, el buey y la mejora de cada edificio.
- BAN98 (2026-12-24): BAN97 con el rediseño del 23-12 (fronteras según el terreno y diseños 98 a 107): la tierra, los ojos, las decisiones de ciudad, los rangos, lo arrasado y la reconquista.
- BAN94 (2026-12-22): BAN93 con, por plaza, el registro de agravios y la marca de tesoro vacío; en cada orden de Mercado, la comisión cobrada (propia y ajena); la política de unión que el héroe recupera al volver (`politica_al_volver`); cada caravana, con `en_creacion` y sin la marca de caravana de campamento; el bando y la clase de cada caravana en batalla, en campos propios; el instante de asignación de cada batalla; y los plazos del levantamiento sin el de convocatoria. BAN93 y anteriores ya no se leen, piden partida nueva.
- BAN93 (2026-12-21): BAN92 con lo de mercenario de cada héroe del informe de una columna ajena (su marca y su ficha pública de cuando se inspeccionó).
- BAN92: las peticiones recordadas incluyen las referencias creadas.
- BAN91: cabecera común a Inicio y foto con semilla, identidad de partida y relieve.
- BAN90: BAN89 con los grupos (Grupos_Y_Chat, 2026-12-16) y los amigos, solicitudes de amistad y bloqueados de cada héroe. BAN89 y anteriores ya no se leen.
- BAN89: BAN88 con el equilibrio del arranque (2026-12-16): 47 recursos (los cinco raros), el Tesoro en el catálogo, la cesta de la población, la última fiesta y el descanso del Tesoro de la plaza, el flujo neto y la cesta importada del comercio, y sin la tropa prestada. BAN88 y anteriores ya no se leen.
- BAN88: BAN87 con el informe de una columna ajena completo (2026-12-14): el nivel y la herida de cada héroe, y el nivel de cada escuadra. BAN87 y anteriores ya no se leen.
- BAN87: BAN86 con la fase 4 del orden público (2026-12-13): la plaza tomada y su bonificación al retomarla (en la economía), los plazos del levantamiento por plaza y los contextos de batalla del levantamiento y de la retoma. BAN86 y anteriores ya no se leen.
- BAN86: BAN85 con la fase 3 del orden público (2026-12-13): el incidente (resistencia u ocupación) de cada pueblo y avanzada. BAN85 y anteriores ya no se leen.
- BAN85: BAN84 con la fase 2 del orden público (2026-12-13): origen fundacional y de descontento y último saqueo de cada campamento, plazos de descontento por plaza, protección de la caravana saqueada, `sin_incidentes` en el cálculo del orden y el contexto de batalla del saqueo. BAN84 y anteriores ya no se leen.
- BAN84: BAN83 con el orden público de cada plaza (2026-12-13: efectivo, minutos seguidos bien alimentada y su último cálculo, en la economía) y `conquistada_hasta` tras `protegida_hasta`. BAN83 y anteriores ya no se leen.
- BAN83: BAN82 con el héroe que propuso cada trueque (2026-12-12, al final de cada acuerdo). BAN82 y anteriores ya no se leen.
- BAN81: BAN80 con la caravana en taller (2026-12-12): `EstadoCaravana` gana `EnTaller` (8).
- BAN80: BAN79 con los mercenarios sin orden (2026-12-12): `Trabajo` pasa a temporal, permanente y servicio personal; `TipoOrden` sin «ir a»; la orden ya no lleva `contra`; el objetivo ya no puede ser un punto; las medallas ya no llevan Asaltante. BAN79 y anteriores ya no se leen.
- BAN79: BAN78 con las llamadas a casa de las caravanas comerciales sin contestar (`EstadoComercio::llamadas`: por cada caravana adjunta, quién la llamó y cuándo vence la pregunta al Líder) y las fundaciones pendientes de mudanza (`EstadoFundacion::pendientes`, tras los fondos de refundación: por columna, el plazo y la respuesta de cada fundador que reside en una plaza), con sus plazos `SucesoMilitar::{CaducaLlamada, VenceMudanza}` en la cola (2026-12-11). `Asentamiento::fundadores` ya no se vacía al mudarse. BAN78 y anteriores ya no se leen.
- BAN78: BAN77 con el instante de «volver a la base» del héroe, la mejora en cola de un edificio y el catálogo de misiones únicas de la partida (2026-12-11, entrada 91). BAN77 y anteriores ya no se leen.
- BAN77: BAN76 con comercio y caravanas (2026-12-11, entrada 90): la orden de mercado guarda lo que tiene apartado y puede estar cancelada; los carros libres de cada plaza; los acuerdos comerciales entre Facciones y su propuesta. BAN76 y anteriores ya no se leen.
- BAN76: BAN75 con las peticiones del playtest del 2026-12-07 (entrada 87): el pueblo extractor y la aldea guardan su nombre; la caravana, los mercenarios que van en ella (`escolta_mercenarios`), y la ubicación de un héroe puede ser una caravana. BAN75 y anteriores ya no se leen.
- BAN75: BAN74 con la comida y logística v2.1 (2026-12-05, entrada 86): cada plaza guarda su política alimentaria con el instante del último cambio y la ventana de cobertura de 15 minutos; el carro de acarreo guarda su última salida; los cargos ya no llevan Sacerdote. BAN74 y anteriores ya no se leen.
- BAN74: BAN73 con los mercenarios del motor (2026-12-03, entrada 85): el contrato es de plaza o personal y lleva sus premios, su retención y su juramento; se guardan la consigna, las elecciones de pieza y los «Contigo», y el héroe sin cuenta es del motor. BAN73 y anteriores ya no se leen.
- BAN73: BAN72 con el Séquito (2026-12-02, entrada 82): el contrato lleva su contratante (Facción o héroe), el cargo con que se firmó es opcional y la espera de recontrato y lo valorable se guardan por contratante; la marca `sequito` y el objetivo `heroe` son nuevos. BAN72 y anteriores ya no se leen.
- BAN72: BAN71 con lo comido, las necesidades y la saciedad del último paso en la tendencia de cada plaza (2026-12-02, comida de la plaza): tras lo consumido (`codec_economia`). BAN71 y anteriores ya no se leen.
- BAN71: BAN70 con los primeros contactos de la visión (2026-11-29, revisión del motor, hallazgo 7): `Estado::contactos_vision`, tras los contratos. BAN70 y anteriores ya no se leen.
- BAN70: BAN69 con las procedencias de cada batalla (2026-11-26, entrada 78: el recorte del lugar), al final de cada batalla (`codec_batallas`). BAN69 y anteriores ya no se leen.
- BAN69: BAN68 con las paradas de la ruta compuesta en cada encargo (2026-11-23): `mas` y `tramo` tras `llego_en`. BAN68 y anteriores ya no se leen.
- BAN68: BAN67 con las escalas de cada caravana (2026-11-23, bloque E: las plazas que atraviesa), tras sus peajes, y el suceso `EntradaEnPlaza`. BAN67 y anteriores ya no se leen.
- BAN67: BAN66 con `Encargo::llego_en` (2026-11-23, «Tamaños y distancias del mapa», bloque E: la parada mínima), un `opt_i64` tras `detener`. BAN66 y anteriores ya no se leen.
- BAN66: BAN65 con la distancia mínima a un nodo al fundar en las reglas del territorio (2026-11-23, «Tamaños y distancias del mapa»): un `i64` tras `exclusion_campamento`. BAN65 y anteriores ya no se leen.
- BAN65: BAN64 con el estilo de época de cada plaza (2026-11-16, Tecnologia_Aedas §4.2): `Asentamiento::estilo`, la Era y el grado (dos `u8`) tras la forja. BAN64 y anteriores ya no se admiten.
- BAN64: BAN63 con el aspecto de cada héroe que lo eligió (2026-11-13): género y piezas del avatar (`EstadoMilitar::aspectos`, al final del estado militar, `codec_militar`) y, en el registro, el aspecto al final de `CrearHeroe`. BAN63 y anteriores ya no se admiten.
- BAN63: BAN62 con lo de las Eras IV y V y los objetos del héroe (2026-11-12): los 36 contadores de tecnología (`codec_tecnologia`: 12 más en los contadores y en sus restos) y el recurso 42, el aceite de sésamo (42 en cada almacén, flujo y tendencia, `codec_economia`) y, en cada héroe, los puntos repartidos, el equipo, la mochila y el almacén de objetos donde iban los atributos (`codec_militar`; Heroe_Y_Tropa §4.5); y, en cada plaza, su forja (`Asentamiento::forja`, tras los fundadores: la apertura y el recargo de cada grupo de fuera y el fondo). BAN62 y anteriores ya no se admiten.
- BAN62: BAN61 con la formación de cada escuadra (2026-11-11, Heroe_Y_Tropa §10.4): `Escuadra::formacion` al final de cada escuadra (`codec_militar`) y, en el ticket de cada batalla, la formación elegida y las familias permitidas de cada escuadra (`codec_batallas`). BAN61 y anteriores ya no se admiten.
- BAN61: BAN60 con lo del 2026-11-10: el cierre del reclutamiento a los ciudadanos de cada plaza (`Asentamiento::reclutamiento_cerrado_a_ciudadanos`, detrás de `almacen_cerrado_a_ciudadanos`), los bienes de consumo pausados de cada plaza (`codec_economia`) y el nombre de cada plaza en las fichas de la memoria (`memoria`). BAN60 y anteriores ya no se admiten.
- BAN60: BAN59 con los cultivos de las zonas húmedas (2026-11-09): los tres recursos nuevos (41 en cada almacén, flujo y tendencia: cebada, cerveza y sésamo) y la receta activa de cada bodega y prensa (`codec_economia`). BAN59 y anteriores ya no se admiten: sus listas de recursos son de 38 y la partida es nueva.
- BAN59: BAN58 con lo de la tanda 69 (2026-11-08): los nueve recursos nuevos (38 en cada almacén, flujo y tendencia), el cultivo de cada aldea y el buey de cada edificio (`codec_economia`); las monedas del héroe, un solo número en vez de bronce, plata y oro (`codec_militar`); el prestigio de cada Facción (`codec_politica`); los combates entre cada par de Facciones para los rendimientos decrecientes de las monedas (`codec_combate`) y los informes de región de la taberna (`memoria`). BAN58 y anteriores ya no se admiten: sus listas de recursos son de 29 y la partida es nueva.
- BAN58: BAN57 con las plazas vivas del mundo cuando se cumplió cada logro (`EstadoTecnologia::plazas_al_cumplir`, tras los logros en `codec_tecnologia`; umbrales por plaza, 2026-11-07). BAN57 y anteriores ya no se admiten.
- BAN57: BAN56 sin la cuota de parcelas por masa en la cabecera de reglas (2026-11-06, la regla se quita). BAN56 y anteriores ya no se admiten.
- BAN56: BAN55 más, en el encargo de cada caravana, el inicio del paso en curso y si la ruta está detenida (2026-11-04, `codec_comercio`). BAN55 ya no se admite.
- BAN55: BAN54 con el nombre de cada caravana comercial (`Caravana::nombre`, `renombrarCaravana`, 2026-11-02; al final de cada caravana, en `codec_comercio`). BAN54 a BAN40 ya no se admiten.
- BAN54: BAN53 con los mercenarios por contrato (entrada 48): las marcas de ciudadanía de cada Facción (`politica::Faccion::marcas`, en el códec de la política) y `Estado::contratos` al final, tras las misiones recurrentes. BAN53 a BAN40 ya no se admiten.
- BAN53: BAN52 sin los minutos sin cupo de los extractores de la cola automática (`Asentamiento::extractor_minutos_sin_cupo`; desde el 2026-11-01 la cola no propone ningún extractor: la Cantera es de pueblo extractor). BAN52 a BAN40 ya no se admiten.
- BAN52: BAN51 con el encargo de cada caravana (`Caravana::encargo`, rutas de caravanas automáticas, 2026-10-31; `codec_comercio`) y un sexto cargo local por plaza (el Maestro de Caravanas, tras los cinco de antes). BAN51 a BAN40 ya no se admiten.
- BAN51: BAN50 con el cierre del almacén a los ciudadanos de cada plaza (`Asentamiento::almacen_cerrado_a_ciudadanos`, detrás de `permite_reabastecer_aliados`; 2026-10-29). BAN50 a BAN40 ya no se admiten.
- BAN50: BAN49 con las misiones recurrentes (mecánica 55, 2026-10-28; `Estado::recurrentes`, al final: el catálogo vigente, el origen de las semanas, la renovación en la cola y cada tablón). BAN49 a BAN40 ya no se admiten.
- BAN49: BAN48 con la participación de cada héroe en cada plaza (mecánica 54, 2026-10-28; `Estado::participacion`, al final). BAN48 a BAN40 ya no se admiten.
- BAN48: BAN47 con lo producido y lo consumido de cada recurso en el último paso de minuto, por separado (mecánica 60, 2026-10-28; `Tendencia::producido` y `consumido`, en `codec_economia`). BAN47 a BAN40 ya no se admiten.
- BAN47: BAN46 con las aldeas agrícolas (mecánica 50, 2026-10-27): cada pueblo guarda su sitio (nodo o punto con su fertilidad), su nivel y su subida en curso (`codec_economia`). BAN46 a BAN40 ya no se admiten.
- BAN46: BAN45 con las misiones de cada dueño (`Estado::misiones`, al final; mecánica 49, 2026-10-27). BAN45 a BAN40 ya no se admiten.
- BAN45: BAN44 con las columnas en marcha forzada (la lista de sus ids, al final del estado; `Columna::forzada`; 2026-10-27). BAN44 a BAN40 ya no se admiten.
- BAN44: BAN43 con la tabla de precios de mercado vigente y su plazo (`Estado::precios`, `Estado::precios_en` y `Estado::precios_rearmar`, al final; `Carga::Precios` en la cola; 2026-10-27). BAN43 a BAN40 ya no se admiten.
- BAN43: BAN42 con el nombre que eligió el jugador para cada héroe (`EstadoMilitar::nombres`, al final del estado militar; 2026-10-27). BAN42, BAN41 y BAN40 ya no se admiten.
- BAN42: BAN41 con la ruta guardada del carro de acarreo de cada pueblo (`EstadoComercio::rutas_acarreo`, al final del comercio; decisión del autor del 2026-10-27). BAN41 y BAN40 ya no se admiten.
- BAN41: BAN40 con cuántos héroes eligieron cada campamento de mercenarios para nacer (`EstadoMilitar::eligieron`, paridad P6, al final del estado militar). BAN40 ya no se admite.
- BAN40: BAN39 (6D, los Aedas itinerantes) con los Aedas residentes y sus épicas (sistema 6, tanda 6E; `codec_tecnologia::escribir_residentes`): cada residente (su N, su plaza, su Facción, cuándo llegó y su épica con el capítulo, los hechos, el último y sus claves), el contador de ids, desde cuándo espera cada plaza con cupo libre, las épicas cumplidas por Facción y la cita de llegada de cada plaza que espera (`Estado::residentes_citas` y `Carga::Residentes`). BAN39 y BAN38 se rechazan: no traen los residentes ni las épicas, que no se pueden deducir.
- BAN39: BAN38 con los Aedas itinerantes (sistema 6, tanda 6D; `Estado::aedas`): dónde está cada uno, en qué plaza se detuvo y hasta cuándo, adónde va y por qué plan, y las plazas que visitó hace poco, más su único evento en la cola (`Carga::Aeda`). BAN38 se rechaza: no trae los Aedas, y los que ya habían nacido, con lo que han recorrido, no se pueden deducir del estado.
- BAN38: BAN37 con las dos citas de cada tecnología descubierta (sistema 6, tanda 6C; `Carga::Tecnologia`): la de conocimiento (`primeros.en + retrasoConocimiento`: la cantan los Aedas) y la del campamento (`primeros.en + horasTrasLaPrimera`: la desbloquean los campamentos de mercenarios); lo ya cantado (`cantadas`) iba ya en BAN37. BAN37 se rechaza: sus tecnologías ya descubiertas no traen esas citas en la cola, y sin ellas nunca se cantarían ni llegarían a los campamentos por plazo.
- BAN37: BAN36 con el estado de tecnología del mundo (sistema 6, tanda 6B; `codec_tecnologia`): la Era vigente y desde cuándo, los 24 contadores de los logros con el resto oculto de los que crecen por un flujo, cuándo se cumplió cada logro, la descubridora de cada tecnología, lo que los Aedas ya cantaron y las tecnologías de cada Facción (aparecidas, adoptadas y reveladas, por índice del catálogo), más la cita del fin del plazo de la Era (`Estado::era_en` y `Carga::Era`). Sustituye a las tecnologías que daba la administración (`EstadoMilitar::tecnologias`, que desaparece). BAN36 se rechaza: no trae los contadores ni los logros, que no se pueden deducir del estado.
- BAN36: BAN35 con los alijos que abrió cada héroe (sistema 6, tanda 6F: `HeroeNucleo::alijos_abiertos`, por índice del artefacto de mundo). BAN35 se rechaza: sus héroes no dicen qué alijos abrieron, y cada uno se abre una sola vez.
- BAN35: BAN34 con los fundadores de cada plaza (sistema 5, tanda 5H, 5B-9: `Asentamiento::fundadores`, quienes la fundaron y siguen residiendo en ella). BAN34 se rechaza: sus plazas no dicen quién las fundó.
- BAN34: BAN33 con los cargos locales y la puerta del sistema 5 (tanda 5E): cada plaza guarda el titular de sus cinco cargos (`cargos`) y su puerta por grupos con los vetos (`puerta`, que sustituye al acceso provisional por relación). BAN33 se rechaza: sus plazas no traen cargos y su acceso no tiene el grupo de los Aedas ni vetos.
- BAN33: BAN32 con los títulos de prestigio (sistema 5, tanda 5F; Diplomacia_Facciones §7): los de la última evaluación (`politica::Politica::titulos`, para narrar el cambio de la siguiente), el instante del plazo de títulos pendiente (`Estado::titulos_en`) y su plazo en la cola (`Carga::Titulos`). BAN32 se rechaza: no trae los títulos de la última evaluación, y sin ellos la primera de después contaría como «nace» lo que ya existía.
- BAN32: BAN31 con las correcciones del autor a 5C y la diplomacia de 5D (sistema 5): cada plaza guarda desde cuándo es de su Facción (`de_la_faccion_desde`, 5C-1: la capital efectiva es la que lleva más tiempo en la Facción), el resto oculto de su tributo (`resto_tributo`, Q3) y si abre su almacén a los aliados (`permite_reabastecer_aliados`); las relaciones dejan el mapa de pares del andamiaje (`EstadoMilitar::relaciones`) y viven solo en `Estado::politica` (con dirección, estado, fechas, tributo y su historia), y las propuestas de relación, con ellas. BAN31 se rechaza: sus plazas no dicen desde cuándo son de su Facción y sus relaciones no tienen dirección (no se sabe quién es la señora ni quién declaró).
- BAN31: BAN30 con la Caravana de Fundación como entidad y el fondo de refundación de los campamentos (sistema 5, tanda 5G-b; `estado_fundacion`): cada caravana con su Facción, titular, origen (plaza, campamento o ninguno), posición, lo que costó, los aportes, si está suelta, enganchada o volviendo sola (con su plan) y su caducidad; y por campamento lo que aportó cada héroe al fondo. La columna deja de llevar la marca `caravana_fundacion` y la cola gana dos plazos (`Carga::Fundacion`: caducar, llegar). BAN30 se rechaza: su Caravana de Fundación era una marca de la columna sin titular, origen ni coste que devolver.
- BAN30: BAN29 con la experiencia, la capital y el nombre de las plazas (sistema 5, tanda 5C): cada plaza guarda su nombre (`nombreDeCiudadLibre` al fundar, `RenombrarAsentamiento`) y la marca de capital que deja `DesignarCapital` (`capital_de`); el nivel de Facción ya no se guarda suelto (`niveles_faccion` desaparece: se deriva de la experiencia de la Facción) y las reglas del territorio pierden el cap de fundación por nivel (lo da `politica::nivel::cap_fundacion`). BAN29 se rechaza: sus plazas no traen nombre ni marca de capital y su nivel de Facción fijado no se puede convertir en experiencia sin inventarla.
- BAN29: BAN28 con la ciudad de cada plaza de la geometría `LAYOUT_VERSION` 6 (calibración 2, Cal-6 y Cal2-1, decisiones del autor del 2026-10-24): ningún anillo tiene más de 4 puertas, contadas por aberturas, ninguna puerta mide más de 2 celdas y la red de fuera de un cruce cortado o estrechado rodea el muro hasta la puerta. El formato no cambia; BAN28 se rechaza porque sus recintos se trazaron con otra regla y sus ciudades son de otra geometría.
- BAN28: BAN27 con la Facción como entidad (sistema 5, tanda 5B; `codec_politica`): cada Facción con su nombre, sigilo, Rey, Embajador, ciudadanos en orden de ingreso, solicitudes, experiencia, capital designada, derrota y ajuste de admisión, cuándo dejó cada héroe su última Facción, y las relaciones y propuestas del crate `politica` (vacías hasta 5D y 5F); y en cada héroe el instante de su último cambio de residencia (`HeroeNucleo::residencia_cambiada_en`, `codec_militar`). BAN27 se rechaza: sus Facciones no existen como entidad (no se puede deducir quién es el Rey ni el orden de ingreso) y sus héroes no traen el cooldown de residencia.
- BAN27: BAN26 con la economía entera (decisión C3b del autor y dudas EE-1 a EE-7, 2026-10-24): todo almacén (plaza, pueblo, avanzada) guarda unidades enteras —múltiplo de 1000— y, por recurso, el **resto oculto** de sus flujos por minuto en `(−1000, 1000)` (`codec_economia`); carros, caravanas, almacén personal y existencias de los campamentos guardan también unidades enteras, y el mercado de mercenarios anota lo que repondrá cada bien (`MercadoMercenario::repone`, `codec_comercio`). BAN26 se rechaza: sus almacenes guardaban milésimas sueltas y no traen el resto.
- BAN26: BAN25 con la red que cada recinto conserva en sus puertas (`Recinto::red_de_puertas` y `tras_pieza`, `codec_economia`) y tres estados que ya no significan lo mismo (calibración del sistema 4, decisiones del autor del 2026-10-24): la ciudad de cada plaza es de la geometría `LAYOUT_VERSION` 5 (una puerta por cruce que no parte la red y la red de las puertas sembrada conectada, Murallas M1), la `repone_en` de la guarnición de serie de una avanzada es la vuelta del siguiente soldado (M2) y un asedio con números es una batalla con convocatoria que se resuelve al acabar (M8). BAN25 se rechaza: su ciudad es de otra geometría, sus recintos no traen la red de las puertas y su avanzada volvería entera de golpe.
- BAN25: BAN24 con la foto del interior de cada plaza de la que un héroe salió al mundo (4H T7, `HeroeNucleo::plazas_recordadas`, Niebla_De_Guerra §4.5: almacén, cola y guarnición tal como los dejó). BAN24 se rechaza: sus héroes no traen lo que recuerdan, que no se puede deducir del estado.
- BAN24: BAN23 con la memoria de la idempotencia **por actor** (las últimas 64 peticiones de cada cuenta, no 500 de toda la partida; decisión del autor del 2026-10-24), las fichas de la niebla con el **estado** del sitio tal como se vio (activo, en obra, en ruinas; también las de unas ruinas sin dueño: Niebla_De_Guerra §4.1, 2026-10-24) y dos estados que ya no significan lo mismo (2026-10-23, decisiones del autor sobre las dudas del código): la ciudad de cada plaza es de la geometría `LAYOUT_VERSION` 4 (anclas y satélites sin disco urbano, el ancla que nace al proponer y queda en la economía) y la `repone_en` de la guarnición de un pueblo es la vuelta del siguiente minero (uno cada 12 minutos), no la de la guarnición entera. BAN23 se rechaza: su ciudad es de otra geometría, su guarnición volvería entera de golpe, sus peticiones recordadas no van por actor y sus fichas no traen el estado.
- BAN23: BAN22 con la memoria de la niebla (4H T3d, `memoria`): lo explorado por cada Facción y por cada héroe sin bandera (máscaras de bits sobre la rejilla de celdas de 5 unidades), la última ficha de cada sitio ajeno que vio cada Facción (plazas, pueblos y avanzadas, con el instante en que se vio), desde cuándo tiene grabado cada columna lo que ve (su vigía) y desde cuándo vale lo que se ve de cada sitio. BAN22 se rechaza: no trae lo explorado, que no se puede deducir del estado.
- BAN22: BAN21 con la tendencia «+N/min» de cada plaza (4H T3c, `asentamiento::Asentamiento::tendencia`, en `codec_economia`): lo que cambió cada recurso del almacén y cada clase de la población en el último paso de minuto (`asentamiento::asentamiento::Tendencia`), que el contador del cliente rotula junto al valor en escalones. BAN21 se rechaza: sus plazas no traen la tendencia (y no se puede deducir del estado).
- BAN21: BAN20 con lo que 4H (T4) congela en el ticket de una batalla de Unity (`codec_batallas`): la plaza de un asedio (`Ticket::plaza`: edificios internos y recintos con las celdas en pie, `layoutVersion` y `unidadesPorCelda`) y el nivel, la experiencia y la moral de cada escuadra al abrir (`EscuadraEnBatalla`); y, en el informe de inspección de una plaza ajena, sus recintos con el anillo entero y cuántas celdas están levantadas (`codec_militar`). BAN20 se rechaza: su ticket no congelaba nada de esto.
- BAN20: BAN19 con los recintos de muralla (fase de Murallas, segunda tanda, 2026-10-22): cada plaza los guarda en su economía (`codec_economia`: id, nivel y celdas del anillo en pie con su clase, avance, mejora aparte, cita de la siguiente celda, cuándo se comprometió y cuándo se cerró por primera vez) y la ciudad de la plaza (`codec_ciudad`) **deja de guardarlos**: los recibe derivados al leerla. El bloque `MURALLA` entra en la huella de las reglas. BAN19 se rechaza: su ciudad guardaba solo muros, puertas y un «completo» por recinto, sin nivel, avance ni mejora.
- BAN19: BAN18 con el contexto de una batalla de caravana en lista: lleva **todas** las caravanas en juego, cada una con sus carros (`Contexto::Caravana { caravanas, .. }`, `codec_batallas`; quinta ronda de Entrar con todo, 2026-10-22), porque el acoso de los bandidos a una columna pone en juego todas sus caravanas adjuntas. El resto del formato es el mismo. BAN18 se rechaza: su contexto nombraba una sola caravana.
- BAN18: BAN17 con dos ubicaciones nuevas del héroe, dentro de un pueblo extractor y dentro de una avanzada (`Ubicacion::Pueblo` y `Ubicacion::Avanzada`, etiquetas 4 y 5 en `codec_militar`; Entrar con todo, 2026-10-22). El resto del formato es el mismo. BAN17 se rechaza: sus héroes solo podían estar dentro de una plaza o un campamento.
- BAN17: BAN16 más el acceso de cada plaza (`Asentamiento::acceso`: aliados, neutrales y enemigos; Entrar con todo, 2026-10-22). El resto del formato es el mismo: el carro que un héroe lleva sin columna (`HeroeNucleo::carro`, antes `carro_fuera`) ya estaba en la foto. BAN16 se rechaza: sus plazas no traen acceso.
- BAN16: BAN15 con el fin de la obra de una avanzada en una cita propia (`SucesoCombate::FinObraAvanzada`, de la entidad `entidad_obra_de_avanzada`) en lugar de la cita de fin de obras de su plaza (`Carga::FinDeObras`): así cancelarla, o perderla con la avanzada, la descarta sin tocar nada más. Las cifras del bloque `AVANZADAS` cambian (la huella de reglas). BAN15 se rechaza: sus obras de avanzada esperaban en la cita de la plaza y su huella de reglas no es la de hoy.
- BAN15: BAN14 más las avanzadas (fase 4F, 2026-10-22): cada plaza guarda las suyas en su economía (`codec_economia`: etapa, estado, obra de mapa y almacén), el estado del combate guarda su guarnición de serie con las tropas que eligió el Gobernador y las ruinas de ciudadela sin dueño (`codec_combate`), las escuadras pueden estar en la guarnición de una avanzada (`Contenedor::Avanzada`, `codec_militar`) y la cola gana dos plazos de combate (`SucesoCombate::FinInvulnerabilidad` y `ReponeAvanzada`). BAN14 se rechaza: no traía nada de esto y su huella de reglas no incluye las cifras de las avanzadas.
- BAN14: BAN13 más la economía por minuto con fines exactos (2026-10-22): la población es entera con un resto oculto por clase y una marca de recuperación del hambre (`codec_economia`), y dos cargas nuevas de la cola, `Carga::FinDeObras` y `Carga::CaducaPolitica`. BAN13 se rechaza: su población era continua (milésimas de habitante, sin resto ni marca) y no traía las citas de fin de obra, de mejora, de ascenso y de política.
- Del BAN13 (fase 4E) vienen: las batallas de Unity (`codec_batallas`: ticket congelado, incorporaciones, salidas, bloqueo, asignación con sus tokens y resultado), la regla `batallas_en_unity` en la cabecera, el plan en pausa de las columnas apartadas (`codec_columna`), el estado `Apartada` de la ración y una carga nueva de la cola (`Carga::Batalla`). BAN12 se rechaza: no traía nada de esto y sus columnas apartadas no guardaban su plan.
- Del BAN12 (fase 4D) vienen el estado del combate (`codec_combate`: campamentos de bandidos y sus plazos, guarnición de serie de los pueblos y lo que cada héroe ha destruido), el fin de la protección y de la ocupación de cada plaza y `Carga::Combate`.

## 7. Escala orientativa (1.000 jugadores)

- 10-20.000 móviles con los bots, miles de plazas con ritmos: decenas de MB de estado; núcleo casi siempre ocioso.
- El cuello de botella es el envío a los clientes, no la simulación: con planes, una columna cuesta un mensaje por
  orden, no uno por tick; visión y serialización en paralelo y por grupo.

## 8. Riesgos y decisiones abiertas

1. **Reglas que hoy dependen del tick** (consumo de víveres, deserción por hambre, mantenimiento, producción por
   tick, bandidos, catch-up): hay que reescribirlas como ritmos + eventos de umbral (**salvo la economía de cada plaza:
   producción, consumo de comida, recaudación, mantenimiento y población quedan en un paso de un minuto por plaza,
   decidido el 2026-10-22**). Es el grueso del trabajo y es
   **trabajo de reglas**: cada una se valida contra `Docs/Game/` y las simulaciones batch antes de darla por buena.
2. **Órdenes a mitad de camino:** en un mundo continuo se aplican desde la posición real del instante de la orden
   (hoy, desde la del inicio del tick). Cambia sutilmente el resultado de algunas jugadas; decisión de diseño.
3. **Combate de Unity:** su ciclo (`BA-001`) ya es por eventos; encaja, pero el contrato de inicio/fin de batalla se
   revisa al migrar.
4. **Bots** (`12_NPC_Fuera_Del_Motor.md` (retirado el 2026-11-23; sigue en git)): siguen siendo clientes externos, sin privilegios, pero se reescriben en Rust
   como servicio aparte que usa el contrato 05 igual que un jugador.
5. **Herramientas de batch y balance** (`scripts/run-batch-sim.ts`, mediciones): necesitan un modo «acelerado» del
   reloj de mundo (procesar la cola sin esperar al reloj de pared).

## 9. Relación con lo que existe

- `typescript-final:Docs/Arquitectura/10_Modelo_Temporal.md` (tick = minuto de mundo) describe el servidor actual; este documento lo sustituye.
- `typescript-final:Docs/Arquitectura/6_Sincronizacion_Visibilidad_y_Escala.md` y el contrato 03 aportan el envoltorio de la entrega (canales, grupos,
  backpressure), que el contrato 05 conserva.

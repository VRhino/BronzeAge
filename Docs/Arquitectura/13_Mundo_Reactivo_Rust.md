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
- **Orden total y determinista:** los eventos se aplican por `(instante, secuencia)`; a igual entrada, igual mundo.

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
  medida de carga lo cuenta (`replicas_rehechas`). La fila de cada repartidor es acotada (1.024 encargos): si
  uno no da abasto, el hilo principal espera y su propia fila frena a los clientes, como siempre. Para el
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

**Saturación del reparto.** Cada repartidor admite 1024 encargos. Si se llena, el principal sigue simulando. Condensa los pasos posteriores en una réplica del estado alcanzado y aplaza en orden hasta 1023 encargos de control. Cuando hay sitio, el repartidor recibe primero la réplica, vuelve a enviar fotos y después atiende los controles. Si se agota también esa reserva o se pierde el receptor, el principal reconstruye solo ese repartidor. Las sesiones afectadas deben reconectar y reanudar.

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
  sin parar el núcleo (estructuras persistentes o clon rápido serializado por otro hilo).
- **Parada limpia:** foto al apagar (2026-11-29, decisión del autor: un despliegue no repite órdenes viejas con reglas nuevas; a cambio, tras ella los clientes reciben foto, contrato 05 §7.4), y los segmentos del log que ya cubren las fotos se borran con cada foto. Con `Sincronia::Intervalo(50 ms)` en el servicio: un `fsync` cada 50 ms como mucho, no uno por orden.
- **BAN92 requiere partida nueva.** Las fotos guardan la versión y las referencias creadas de cada petición aceptada dentro de la ventana de idempotencia. BAN91 carece de esas referencias y se rechaza sin migración. La entrada inicial y cada foto llevan la misma cabecera de partida. Antes de repetir órdenes se comprueban el mundo, la semilla, el identificador, las reglas (incluidos economía y modo de batalla) y el hash del relieve o su ausencia. Sin `partida.id` se recupera el identificador guardado. Un valor distinto o ilegible impide arrancar. En solo consulta no se repone el archivo.
- **Relieve.** Una partida nueva admite que falte el paquete. Si está presente debe poder leerse y ser válido para el mundo. Al reiniciar se exige la configuración de origen, incluso cuando nació sin relieve. Ante un error se corrigen los artefactos y se reintenta. Conservar los datos antiguos aparte y confirmar su configuración con el operador antes de crear una partida. No hay migración automática de BAN90.
- **Recuperación y retención.** Un error de lectura detiene la operación. Las fotos con contenido inválido se conservan para revisión y quedan fuera del cupo de respaldos válidos. Solo se limpian archivos temporales regulares con el nombre exacto de una foto. Antes de podar, Windows publica con reemplazo y escritura directa mediante MoveFileExW y Unix sincroniza el directorio tras renombrar.
- **Lotes interrumpidos.** Tras un error de escritura hay que reabrir el registro y comprobar la última secuencia recuperada. Puede haberse escrito parte del lote. Solo se envían las entradas que falten.
- **Guardado y cierre.** El respaldo y la parada esperan la confirmación de su foto tras sincronizar la crónica. Si fallan la foto, la sincronización del registro o la compactación final, se devuelve el error y el proceso termina con código de fallo al apagar.
- **Un solo escritor por carpeta.** Al abrir, el almacén bloquea el fichero `cerrojo` de la carpeta `mundo/` hasta la parada limpia. Un segundo servidor sobre la misma carpeta no arranca e indica que otro proceso la tiene abierta. El respaldo no copia el cerrojo.
- **Arranque.** La última foto válida fija desde dónde reproducir las entradas contiguas. Si la foto más reciente está dañada pero el registro llega hasta ella, la recuperación es automática. El nombre de la foto dañada permite detectar que falta historia, nunca reservar secuencias. El reloj permanece congelado durante la parada.
- **Historial incompleto.** Si hay hueco o la última foto dañada anuncia entradas que faltan al final, el servicio avisa y sirve solo el último estado reconstruible. Sin avance, órdenes, fotos, respaldos ni compactación. No se abre el diario de crónica y sus páginas se sirven vacías. Sin una foto válida ni entradas iniciales recuperables se bloquea el arranque para evitar crear una partida falsa.
- **Registro de órdenes dañado.** Una entrada incompleta o corrupta, incluso al final o en un segmento conservado anterior a la foto, impide abrir la partida. Se indica el archivo y el desplazamiento. Conservar la carpeta original para revisión manual y comprobar una copia o un respaldo íntegro antes de reabrir. El motor no recorta entradas ni aparta segmentos.
- **Reparación manual del registro.** Con el servidor parado: (1) copiar aparte la carpeta `mundo/` entera; (2) si el archivo señalado es el último segmento y el daño es su última entrada a medio escribir (lo habitual tras un apagón o un disco lleno), recortarlo al byte del mensaje (`truncate -s <byte> <archivo>`) y arrancar: solo se pierde esa entrada; (3) si el daño está en cualquier otro punto, restaurar el último respaldo íntegro sobre la carpeta.
- **La crónica, aparte** (2026-10-25, sistema 6, 6C): las entradas públicas de la crónica son una salida determinista del mundo y se guardan enteras en un diario propio
  (`<partida>/cronica/`, `persistencia::Diario`), fuera de la foto y del hash. Las escribe por lotes el hilo de la persistencia (el de las fotos), siempre antes que la foto que las cubre; al arrancar
  se trunca a la versión de la foto y la repetición del log las vuelve a escribir. Si el diario falta habiendo foto (`Aviso::DiarioPerdido`) lo anterior no se recompone sin repetir desde el
  principio; si no se puede escribir, el hilo deja de hacer fotos (al reiniciar se vuelve a una anterior y la repetición rehace lo que falte; sin huecos en la crónica, decisión del autor confirmada el 2026-11-29) y avisa en el registro del servidor de que hay que reiniciarlo. Detalle en `Docs/Mechanics/Tecnologia_Aedas.md` §8.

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

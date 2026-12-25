# Murallas — los recintos

> **Reescrito el 2026-10-13** para el mundo reactivo: la obra de un recinto es una obra con evento de fin por celda y el upkeep es un ritmo. Las murallas por nivel (empalizada nivel 2, piedra nivel 3, adarve nivel 4) siguen como en el canon 4.2.1. La jerarquía de puertas se descartó y la demolición de un recinto está en Ideas. El «cómo funcionaba» está en `typescript-final:Docs/Mechanics/Murallas.md`.
>
> **Revisado para la reconstrucción (2026-10-22), con las decisiones del autor del mismo día (Q1-Q5):**
> - **Q1, defiende lo que está en pie.** Mientras un recinto se mejora o se amplía, el mejor recinto completo (con su nivel de antes) sigue dando multiplicador, cupo de guarnición y requisito del nivel 4; lo nuevo cuenta al cerrarse. Es igual con números que en Unity, y el mantenimiento cuenta las celdas en pie. Sustituye la regla del 2026-10-09 de «integridad 0 al mejorar»: el progreso de una mejora ya no se guarda en `avance`, sino en una `mejora` aparte (§2, §6).
> - **Q2.** Tras una conquista la reparación sigue sola a costa del nuevo dueño; un recinto que alguna vez estuvo completo no se puede abandonar (solo los que nunca se cerraron) (§7, §9.6).
> - **Q3.** Ampliar solo exige el arrabal: recinto anterior completo y ≥ 6 edificios extramuros, sin nivel de plaza propio (§8).
> - **Q4, tarifas acumuladas.** Construir directamente en un nivel cuesta lo mismo que subir nivel a nivel: el coste directo del nivel N es la suma de las tarifas de los niveles 1..N (por celda llana, con el oro de abajo: empalizada 26, piedra 72, adarve 142; antes del 2026-12-16, 22, 52 y 82). Se sigue pudiendo comprometer directamente en cualquier nivel (2026-10-10) (§4, §5, §11).
> - **Q5.** Esta fase da solo `recintos_en_pie(plaza)` y el dibujo (`VistaCiudad.murallas`); el ticket del asedio y el informe de inspección de una plaza los congela y proyecta la fase 4H (§9.1).
>
> **Una sola muralla (2026-12-24, decisión del autor: «una sola muralla es mejor»; pide partida nueva).** Ampliar ya no levanta un segundo anillo: la muralla **se estira**. El trazo nuevo conserva lo que ya encerraba, solo se pagan las celdas nuevas y, al cerrarse, el recinto viejo desaparece. El trazo deja además una celda libre a cada lado del muro y una explanada fuera de cada puerta, lleva las puertas a la calle mayor y se cierra contra el agua (§3, §4, §8).
>
> Además se corrigieron restos del TypeScript (el texto viejo del multiplicador, el recálculo de torres al mejorar, el upkeep de una mejora) y se dejó **una sola copia** del bloque `GUARNICION` (la de [`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md) §7). La lista de lo resuelto está en §13.

Cómo se traza, se paga, se mejora, se amplía, defiende, cuesta mantener y se daña un **recinto** (la muralla de un asentamiento). Un recinto **no es un edificio**: es un anillo cerrado de celdas
alrededor del casco urbano que se levanta celda a celda.

- **Referencia en TypeScript** (`typescript-final`, verificado contra `e18c0b4`, 2026-10-09): `src/engine/muralla.ts` (≈980 líneas: trazo, comprometer, obra, mejora, ampliación, defensa, upkeep), `src/engine/trazado.ts`, `src/engine/combate.ts`,
  `src/engine/asentamientoQuery.ts`, `src/engine/mantenimiento.ts`, `src/session/comandos/murallas.ts`.
- **En Rust:** el trazo es `trazado::muralla` (`crates/trazado/src/muralla.rs`, §3); la economía de los recintos (obra, mejora, defensa, upkeep) es `asentamiento::recintos` (`crates/asentamiento/src/recintos.rs`) y se guarda en la plaza; el núcleo (`crates/nucleo/src/nucleo/murallas.rs`) los traza, los ordena y los sincroniza con la ciudad.
- **Canon:** Doc 4 «Murallas», Doc 4.5 (nivel 4), Doc 5.2.5 (el multiplicador en el combate), Doc 5.15.3 (guarnición). **Diseño e historia:** `typescript-final:Consideraciones/Murallas_Definicion.md`; contraste y plan: `Murallas_Contraste_y_Plan.md` (retirado el 2026-11-23; sigue en git).
- Vocabulario de celdas, rejilla y red de calles: [`Trazado_Urbano.md`](Trazado_Urbano.md).
- «Nivel de recinto» (1 empalizada, 2 muro de piedra, 3 muralla con adarve) no es el «nivel de plaza» (el del asentamiento, 1 a 5).

## 1. Idea

La muralla es una ventaja defensiva abrumadora —**menos puertas benefician al defensor**, que solo defiende un embudo— y por eso tiene que ser cara de obtener **y de mantener**. Eso fija la forma
de las reglas: el coste escala con el perímetro, existe un mantenimiento por celda, y el bono defensivo se reparte entre las puertas. Amurallar pronto da una fortaleza con pocas puertas; amurallar tarde
protege una metrópoli con más frentes que cubrir.

**El jugador no elige dónde va la muralla**: el trazo es automático y determinista (§3). El jugador solo decide el nivel y quién la encarga; una torre no es un edificio, es una clase de celda del anillo.

## 2. Modelo de datos

```
CeldaMuro = { col, row, clase: 'muro' | 'puerta' | 'torre' }

Recinto = {
  id:             (plaza, n)  con n = el mayor id que tenga la plaza + 1   (en el contrato de texto: 'recinto-<idAsentamiento>-<n>')
  nivel:          1 empalizada · 2 muro de piedra · 3 muralla con adarve      el nivel del anillo EN PIE
  celdas:         CeldaMuro[]   el anillo COMPLETO en orden de recorrido desde la puerta principal — es el orden en que se levanta. CONGELADO al comprometer
                                (solo cambia la clase de las celdas de muro a torre y viceversa al terminar una mejora)
  redDePuertas:   { col, row, camino }[]   la red que conserva en sus puertas (LAYOUT_VERSION 5, §3). CONGELADA al comprometer
  trasPieza:      la pieza de mayor id de la ciudad al trazarlo: la red de las puertas entra tras ella al rehacer la red
  avance:         índice de la última celda ya levantada del anillo en pie. −1 = ninguna. Completo ⇔ avance = celdas.length − 1
  mejora?:        { nivel (destino), avance }   solo mientras se mejora: su progreso va APARTE, el anillo en pie conserva su avance y su nivel
  siguienteCeldaEn?: instante antes del cual no se levanta otra celda
  comprometidoEn, completadoEn?:  instante en que se cerró POR PRIMERA VEZ; no se borra (distingue un recinto dañado de uno que nunca se cerró)
}
Asentamiento.recintos?: Recinto[]    uno; dos solo mientras se amplía: el que está en pie y, detrás, el que se levanta
```

- `integridad = (avance + 1) / celdas.length` (0 si no hay celdas), siempre la del anillo en pie: **una mejora no la toca**.
- Un recinto está **completo** si `avance = celdas.length − 1` (aunque se esté mejorando) y **dañado** si tiene `completadoEn` y `avance` por debajo (lo dejó así una conquista, §9.6); uno **en obra** es el que aún no ha llegado a cerrarse nunca.
- Las celdas **no levantadas ocupan suelo igual** desde que se compromete (si no, se construiría encima y el anillo no podría cerrarse). Las **puertas no ocupan**.
- **Las puertas se congelan al trazar**: ni mejorar ni el crecimiento de la ciudad las cambian. Ganar puertas solo se consigue **ampliando**.
- **Una puerta es una abertura** (calibración 2, Cal-6, decisión del autor del 2026-10-24, `LAYOUT_VERSION` 6): una tirada 4-conexa de celdas `'puerta'` del anillo (`trazado::aberturas`), porque el paso que reabre `reabrirCortes` por una calle pegada al muro (§3) es una sola puerta de varias celdas. **Ningún anillo tiene más de `puertasMaximas` (4) puertas**; lo normal, `puertasNormales` (2-3), es la referencia del batch, no una regla del trazo. **Una puerta mide como mucho `anchoMaximoPuerta` (2) celdas** (Cal2-1, decisión del autor del 2026-10-24): más ancha deja de ser un cuello de botella defensivo; cada puerta, de 1 o de 2 celdas, cuenta como una. **Desde la `LAYOUT_VERSION` 7 cada puerta tiene además 2 celdas de muro recto a cada lado** (`enderezarPuertas`, §3). Lo que cuenta las puertas —el tope, el divisor del bono (§9.1), el hecho `muralla.recinto_comprometido`— cuenta aberturas; el coste se sigue pagando por celda (`factorPuerta` por cada celda de puerta).

## 3. El trazo (`trazar_recinto`, función pura)

Entrada: la ciudad (`Ciudad`) y el `nivel` que se presupuesta (por defecto 1). Salida: `Trazo { celdas (ordenadas), area_encerrada, dentro, fuera, afueras_dentro }` (las puertas y las torres se cuentan de las celdas) o un **error explícito** (no hay
trazo válido: «un recinto que no se puede cerrar no es un recinto»). Determinista: el orden de todo lo que decide es el de la rejilla (fila y columna) y nunca el de un conjunto hash. El coste lo calcula quien conoce las tarifas (§4, §11) con las puertas y las torres del trazo.

```
red := la red de calles de la ciudad sin su muralla;  previo := el interior de la muralla que ya hay (ampliación)

1. vetadas := celdas de granjas y corrales, más dos alrededor
2. loQueHayQueEncerrar := celdas de los edificios urbanos ∪ calles a 2 celdas o menos de ellos ∪ calle mayor a 4 o menos
                        ∪ suelo reservado al mercado y a lo cívico ∪ previo ∪ agua a 6 celdas o menos y su orilla
                        ∪ (con puente) la calle mayor de la otra orilla, a 5 celdas o menos del puente
3. repetir (hasta 60 veces):
       región := la parte unida al Centro Urbano de (lo que hay que encerrar, ensanchado franjaDeRonda y sin entrantes estrechos), con sus huecos rellenos
                 // en una ampliación solo se ensancha lo nuevo: donde la ciudad no ha crecido, el muro no se mueve
       muro   := anillo(región) = celdas fuera de la región 4-adyacentes a ella      // toca el borde de la ventana → FueraDeVentana
       si ninguna pieza está en el muro ni a una celda de él → listo                 // las últimas 20 vueltas se conforman con que no la pise
       si no: encerrar también esas piezas; si son afueras, retirar la región de su lado
   si no se resuelve → otra vez con la franja 1 a 6 celdas más ancha;  si tampoco → NoSePuedeCerrar
4. quitar las muescas de una celda;  validar: desde fuera, sin cruzar el muro, no se llega al Centro Urbano
5. clasificarPuertas:  celda del muro que pisa la red (calle o camino) → 'puerta'; el resto 'muro'
6. ordenarAnillo → colapsarPuertas → reabrirCortes → estrecharPuertas → cerrarPuertasMenores → limitarPuertas → enderezarPuertas → abrir al agua → marcarTorres
```

- **Una celda libre a cada lado del muro** (autor, 2026-12-24: el modelo de la muralla mide casi una celda y los edificios se metían en él). La de dentro es la **calle de ronda**: se siembra como calle al rehacer la red. La de fuera queda reservada. Fuera de cada puerta se reserva además una **explanada** de 5 × 5 celdas (68 m; `explanadaDePuerta`, [`Trazado_Urbano.md`](Trazado_Urbano.md) §4). Por eso la primera empalizada es más larga que antes: unas 70 celdas en vez de unas 55.
- **`cerrarPuertasMenores`** (2026-12-24): las puertas van en la **calle mayor**. De menos a más importante (la calle mayor; después, cuánto camino sirve fuera), se cierra toda puerta a menos de `separacionDePuertas` (7) celdas de otra y las que no son de la calle mayor mientras queden más de dos, siempre que nadie se quede sin salida. En la calle mayor el muro se endereza hasta tener un paso recto de sus dos celdas de ancho.
- **El agua cierra la muralla** (autor, 2026-12-24): donde el anillo caería en el río o el mar no hay celda, y en la orilla tampoco hay muro. Al llegar al agua el muro termina en ella; quedan solo las celdas que flanquean una puerta. Vale mientras no haya barcos. El interior cuenta solo tierra.
- **Ventana.** El trazo trabaja en la rejilla de la ciudad, de ±96 celdas ([`Trazado_Urbano.md`](Trazado_Urbano.md) §2). El anillo (la región más una celda) tiene que caber entera; si no cabe **se rechaza** (`FueraDeVentana`), nunca se recorta. Con el `radioCiudad` máximo (180 u.l. = 60 celdas) cabe con holgura; una ampliación tras mucho crecimiento puede rozar el borde.
- El muro **sigue la forma de la ciudad**, no un círculo ni un casco convexo; solo se cierran los entrantes de menos de 8 celdas de boca.
- **`rellenarAgujeros`**: toda celda fuera de la región y sin salida al exterior pasa a la región (si no, un patio encerrado generaría un anillo interior). **Excepción conocida:** una
  granja o corral rodeado por los cuatro costados queda **intramuros** (`afueras_dentro`); no es un fallo, ya no son «las afueras». Aparece desde el nivel 3 (0,3–12 % de las celdas urbanas).
- **El anillo** es la capa 4-adyacente exterior: mide una celda y es impermeable (para entrar hay que pisar una celda 4-adyacente a la región, y todas son muro).
- **`ordenarAnillo`**: empieza en la **puerta de menor `(row, col)`** (la «principal»; si no hay puertas, la celda de menor `(row, col)`), y sigue por **vecindad 8** probando `dr = −1..1`, `dc = −1..1` (en ese orden)
  la primera vecina no visitada. Si el paseo se queda sin salida en un punto grueso (una esquina de la capa 4-adyacente deja una celda atrás), sigue desde la **celda sin visitar más cercana** (Chebyshev; a igual distancia, la de menor `(row, col)`), de modo que no se pierde ninguna celda y el desorden queda en un salto local (en 20 ciudades de 35 a 130 piezas salen de 0 a 6 saltos por anillo con la geometría de la versión 4).
  *Cambio respecto al TypeScript*, que al atascarse añadía al final todas las que faltaban ordenadas por `(row, col)` y dejaba más de la mitad del anillo desordenado en una ciudad pequeña. **Es la regla** (decisión del autor, 2026-10-23, tras medir puertas y torres con los dos órdenes en 20 ciudades: se mantiene el del Rust); no cambia nada del juego salvo el orden de levantamiento.
- **`colapsarPuertas`** (una puerta por cruce): recorre el anillo **circularmente**; de cada tirada contigua de puertas conserva **una** celda —la primera que «atraviesa» (tiene red dentro de la región a un lado y red fuera del muro al otro),
  o la del medio (`floor(n/2)`) si ninguna lo hace— y devuelve el resto a `muro`. Importa porque **el nº de puertas es el divisor del bono defensivo**: un camino que rozara el muro cinco celdas dividiría la defensa por cinco.
- **`reabrirCortes`** (`LAYOUT_VERSION` 5, decisión del autor del 2026-10-24, calibración del sistema 4, M1): una puerta por cruce **no puede partir la red**. Cuando una calle o un camino corre pegado al anillo, el colapso puede cerrar justo la celda por la que la red de dentro sale al camino de la Granja (o la que une dos partes de dentro), y entonces la ciudad se queda sin salida: la puerta que queda da a una bolsa de una o dos celdas entre el muro y la región. Tras colapsar, se inunda la red de antes del muro desde el anillo de calle del Centro Urbano sin pasar por las celdas cerradas; si queda red sin alcanzar, se busca (en anchura, desde las celdas cerradas que tocan lo alcanzado, en el orden del anillo) el paso más corto por celdas cerradas que eran red hasta una celda de red no alcanzada, y ese paso vuelve a ser puerta; se repite hasta que la red de antes, con el muro, es una sola pieza. **Sube algo el nº de puertas** (en 200 ciudades de prueba de 45 piezas, de 467 a 516 puertas en total) y con él baja el bono defensivo de esas plazas: es el precio de que la puerta saque de verdad. **Ni a una pieza** (`LAYOUT_VERSION` 6): una pieza encajada en un entrante del muro cuya única salida eran celdas de red que el anillo cerró recupera la primera de ellas como puerta (suele ser vecina de la puerta del cruce, y entonces es la misma abertura).
- **`estrecharPuertas`** (`LAYOUT_VERSION` 6, Cal2-1): de una abertura de más de `anchoMaximoPuerta` (2) celdas —el paso que reabre `reabrirCortes` por una calle pegada al muro, que así tampoco pasa de 2— quedan como puerta las 2 celdas **centradas en el cruce** (la primera celda que atraviesa o, si ninguna, la del medio, con su vecina de la abertura más cercana al medio) y el resto vuelve a ser **muro**. Las celdas de la abertura van en el orden del recorrido del anillo también cuando la abertura pasa por su primera celda (desde el 2026-11-29: hasta entonces quedaban desordenadas y podían salir dos puertas sueltas de una sola). Su red a cada lado se conserva como la de un cruce cortado y la calle de fuera rodea el muro hasta la puerta. Se rehace la red con el muro: si una pieza que tenía salida la pierde, el anillo **no se puede cerrar** (`NoSePuedeCerrar`).
- **`limitarPuertas`** (`LAYOUT_VERSION` 6, Cal-6): si quedan más de `puertasMaximas` (4) aberturas, se ordenan por la **red de fuera que sirven** —la red de antes del muro, fuera del anillo, que toca la abertura sin cruzarlo—, contando solo la que no sirve ya otra mejor: primero las que sirven algún **camino** (la salida de la Granja), después las de más celdas de red y, a igualdad, la primera del anillo. Se **cortan** enteras, de la que menos sirve a la que más, mientras sobren: sus celdas vuelven a ser muro y su red de fuera **rodea el muro hasta la puerta más cercana** (la red de las puertas, abajo). Un corte que partiría la red rehecha con el muro o dejaría sin salida a una pieza que la tenía no se hace; si ni así se baja de 4, el anillo no se puede cerrar con la regla (`NoSePuedeCerrar`). En las 200 ciudades de prueba (`crates/trazado/tests/muralla.rs`, 35 a 140 piezas): sin tope 199 anillos con 1 / 2 / 3 / 4 / más de 4 aberturas = 6 / 64 / 79 / 23 / 27 (en celdas de puerta, como se contaban: 5 / 51 / 66 / 24 / 53); con el tope, 198 anillos con 6 / 64 / 79 / 49 / 0 y uno (una ciudad de 135 piezas con 11 aberturas) que no se puede cerrar; con el tope y puertas de 2 celdas como mucho (Cal2-1), 197 anillos con 6 / 64 / 77 / 50 / 0, ninguna puerta de más de 2 celdas, y una más que no se puede cerrar porque sus piezas solo salían por un paso ancho (de las 20 ciudades de las demás pruebas, una: la de 130 piezas). En el batch de población (semilla 42, 212 anillos de empalizada, todos se pueden cerrar) ninguno pasa de 4 aberturas: 157 / 35 / 17 / 3 / 0 (en celdas eran 134 / 37 / 27 / 10 / 4), 0 piezas sin salida, madera de la empalizada 1.180 → 1.160 de mediana (menos celdas de puerta) y bono medio ×1,233 → ×1,256 por contar aberturas.
- **`enderezarPuertas`** (`LAYOUT_VERSION` 7, tanda 69): **toda puerta tiene al menos 2 celdas de muro en línea recta a cada lado**, en la misma fila (o columna) que la puerta: `xxpxx`, y una puerta de 2 celdas queda en un tramo recto de 6 (`xxppxx`). Si el anillo no lo tiene, se **endereza el muro** a su alrededor, para que la puerta quede donde llega el camino: la línea de la puerta pasa a ser muro, su fila de dentro región y su fila de fuera no; solo queda la parte de la región que toca la puerta (lo que se separa queda fuera) y se rellenan los agujeros, así que el muro enderezado **puede encerrar o dejar fuera alguna celda**, pero nunca un edificio que ya estaba dentro (desde el 2026-11-29 un intento que lo saca no vale; antes `valida` solo miraba que el muro no pisara piezas). Se prueba por puerta, en el orden del anillo, con cada eje posible (el muro corre en fila o en columna, y la región puede estar a un lado o al otro; si la red cruza la puerta de lado a lado, solo valen los ejes por los que cruza):
  1. **En su sitio.** Vale si el anillo resultante es válido (no pisa ninguna pieza, aísla el Centro Urbano, deja la red de la ciudad en una pieza), no pierde ninguna puerta y deja intacto el tramo recto de las puertas que ya eran rectas.
  2. **Corrida por su camino.** Si no, la puerta se corre por su propio camino (el muro cruza la misma calle o camino unas celdas más adentro o más afuera) hasta `desplazamientoMaximoPuerta` (3) celdas, de la más cercana a la más lejana y, a igual distancia, primero hacia dentro; solo vale si todas las celdas del recorrido, la nueva puerta incluida, son red.
  3. **Si ni así**, la puerta se queda como estaba: el anillo sigue siendo válido y la puerta, donde llega el camino, aunque su muro no sea recto (no se tira ningún edificio ni se saca de la muralla para enderezarla). En 200 ciudades de prueba (`crates/trazado/tests/muralla.rs`) quedan sin enderezar **60 de 559 puertas**.
  El muro enderezado **puede cortar una calle vecina** (la red que pisa fuera de la puerta): pasa a ser un **corte**, como los de `limitarPuertas` (no es una puerta nueva ni cuenta para el tope de 4), y la calle rodea el muro hasta la puerta más cercana; **nunca parte la red** (si el corte la partiría, ese intento no vale). `cortados` queda con los cortes del muro final y la red de las puertas (abajo) se congela con ellos. Las murallas ya trazadas no cambian (las puertas están congeladas, arriba), y las ciudades de una foto de otra `LAYOUT_VERSION` no se leen.
- **La red de las puertas** (`red_de_puertas`, `LAYOUT_VERSION` 5): por cada puerta, la puerta y el tramo de la red de antes del muro que la toca a cada lado sin cruzar el anillo (desde la 6, también el tramo a cada lado de cada **cruce cortado** por `limitarPuertas`, sin la celda, que es muro: al sembrarlo, lo que no toca la red se une a ella por el corredor más corto por suelo libre, que rodea el muro hasta la puerta más cercana); se congela con el anillo al comprometer (`Recinto.red_de_puertas` y `tras_pieza`, en la foto desde `BAN26`) y la ciudad la siembra conectada al rehacer la red ([`Trazado_Urbano.md`](Trazado_Urbano.md) §5.2). Con la empalizada temprana (nivel 2, ~45 piezas, `franjaDeRonda` 1) la Granja conserva su camino y la ciudad sigue creciendo por fuera del muro.
- **`marcarTorres`** (solo niveles con `pasoTorres`: 2 y 3; la empalizada no tiene): **primero borra las torres que hubiera** (al mejorar de nivel se recalculan sobre las celdas de muro y no quedan torres juntas), después recorre el anillo ya ordenado con un contador `desdeLaUltima` que empieza en `paso`. En cada celda: si es puerta, solo cuenta; si no,
  se convierte en torre cuando `desdeLaUltima ≥ paso` **y** es **esquina convexa** (la región está en su vertical y en su horizontal), o cuando se llevan `2 × paso` sin ninguna. Una puerta nunca es torre. Marcar las torres del nivel 3 sobre el anillo del nivel 2 da exactamente el trazo directo del nivel 3.
- **Coste del trazo**: `Σ tarifaPorCelda[nivel] × factor(clase)` (la tarifa es la **acumulada**, §11), con `factor` = `factorPuerta` (4) para puertas, `factorTorre` (3) para torres, 1 para muro; redondeado por recurso. **Desde el 2026-12-16 la tarifa lleva también oro** (§11): 4 la empalizada, 20 la de piedra y 60 el adarve por celda llana, con los mismos factores de puerta y torre. Sin oro la obra espera, como hoy sin madera o sin piedra (el oro, como los otros dos, no baja de la reserva del almacén), y la **reparación tras una conquista** también lo paga. Una primera empalizada de unas 55 celdas cuesta unos 240 de oro; un muro de piedra de unas 100 celdas, unos 2.400; un adarve de unas 150 celdas, unos 10.800 en total. **El recinto no paga mantenimiento en oro** (`upkeepPorCelda` sigue sin oro).
- **Consultas sobre un anillo ya trazado** (todas puras): `interior_de(celdas)` (inundación 4-conexa desde el Centro Urbano que no cruza el anillo, **puertas incluidas**: la puerta es un hueco para quien camina, no un agujero en la contabilidad del interior; da el mismo resultado que la región del trazo), el área encerrada (el tamaño del interior),
  y `edificios_extramuros(interior)` (§4).

> **Implementado en Rust (2026-11-08, tanda 69):** `trazado::muralla::enderezar_puertas` (con `ejes_de_la_puerta`, `tramo_recto`, `es_recta`, `region_enderezada` y `puerta_corrida`) en `crates/trazado/src/muralla.rs`, tras `limitar_puertas` y antes de `marcar_torres`; el parámetro nuevo `desplazamientoMaximoPuerta` (3) del bloque `MURALLA` de §11 lo lee `ParametrosMuralla`. **`LAYOUT_VERSION` pasa a 7** (la constante de `crates/trazado/src/tipos.rs`), así que pide partida nueva. Decisiones del autor (2026-11-08) que corrigen el diseño: la puerta que no se puede enderezar en su sitio se corre por su camino hasta `desplazamientoMaximoPuerta` celdas y, si ni así, se queda como estaba; el muro enderezado puede cortar una calle vecina como los cortes de `limitarPuertas`. Pruebas: `crates/trazado/tests/muralla.rs` y `crates/nucleo/tests/murallas.rs`.

## 4. Comprometer

`comprometerRecintoManualmente(asentamiento, cargo, nivel, instante)` (comando `comprometerRecinto`, Gobernador o Maestro de Obras residente con ese cargo):

1. Debe haber alguien con ese cargo. 2. **Gate de nivel de plaza por nivel de recinto** (`MURALLA.nivelAsentamientoPorNivelDeRecinto`): empalizada (1) desde la plaza de nivel 2, muro de piedra (2) desde el 3,
muralla con adarve (3) desde el 4 (el nivel **operativo**; decidido el 2026-10-09). 3. Delega en `comprometerRecinto`:

```
si algún recinto está incompleto o mejorándose, o tiene una brecha abierta → error EnObra        // también uno dañado por una conquista, hasta repararse
si hay recinto (AMPLIACIÓN):
    si nivel < el del recinto que hay → error NivelInferior
    extramuros := edificiosExtramuros(recinto);  si < arrabalMinimo (6) → error      // sin más gate de plaza que el del nivel elegido (Q3)
trazo := trazar_recinto(ciudad, nivel);  si es un error → rechazo (sin Centro Urbano · no se puede cerrar · no cabe en la ventana)
crear Recinto { nivel, celdas: trazo.celdas, avance: −1, comprometidoEn }
```

- **Comprometer es gratis.** Lo que cuesta es levantarlo, celda a celda (§5). Así «anillo a medio cerrar» es un estado normal y visible.
- **Consulta de presupuesto** (sin comprometer): el mismo trazo con sus celdas, puertas, torres, coste, área y extramuros. Hace falta porque el nº de puertas es irreversible y se enseña antes de pagar.
- **Lo que ya encerraba sigue dentro:** el interior del recinto viejo entra entero en la región del nuevo (§3), así que el área encerrada nunca decrece. En 24 ciudades de prueba, algo más de una de cada cuatro celdas del muro viejo sirve tal cual para el nuevo.
- **Extramuros** = edificios urbanos (no granja/corral) con alguna celda fuera del interior del recinto.
- El interior de un recinto ya congelado es `interior_de` (§3); da el mismo número en cualquier instante posterior (el anillo no cambia).
- Un recinto se puede comprometer **directamente en cualquier nivel permitido por su gate** (el esquema acepta 1, 2 o 3) pagando la tarifa acumulada de ese nivel (§5, §11), sin pasar por los anteriores. Es intencional (2026-10-10): permite defenderse antes con lo que se pueda, o levantar la muralla más tarde con la ciudad más grande. Por la tarifa acumulada (Q4) saltarse niveles **no** sale más barato que subirlos uno a uno.

## 5. La obra

Se corre como cualquier obra de cada asentamiento **después** de `evaluarNecesidades`, para que la construcción normal tenga preferencia sobre los materiales. No ocupa hueco de la cola de edificios. Sirve para tres cosas con el mismo recorrido: **construir** un recinto, **repararlo** (un recinto dañado, §9.6) y **mejorarlo** (§6).

```
para cada recinto en obra, dañado o con mejora:
    pagado := nivel en que se paga:   construir o reparar → el nivel del recinto;   mejorar → el nivel destino
    celda  := la siguiente a levantar:   construir o reparar → celdas[avance + 1];   mejorar → celdas[mejora.avance + 1]
    si siguienteCeldaEn existe y instante < siguienteCeldaEn → nada
    coste := tarifa × factor(clase de la celda):   construir o reparar → tarifaPorCelda[nivel];   mejorar → tarifaPorCelda[destino] − tarifaPorCelda[destino − 1]
             ampliar, en una celda que ya está en pie en el recinto viejo → lo que le falta a esa celda para su clase y su nivel nuevos (0 si nada: se da por hecha, sin tiempo)
    si no hay recursos, o pagarlos dejaría un recurso por debajo de la RESERVA de mantenimiento → nada en este evento (no falla, no se cancela, no hay deuda)
    descontar; avanza una celda;  siguienteCeldaEn := instante + minutosPorCelda[pagado] × factorTiempoMuralla × factorTiempoConstruccion
    si el recinto se cierra por primera vez: completadoEn := instante; evento construccion.recinto_completado; si era una ampliación, el recinto viejo se borra
    si se cierra una reparación: no hay evento propio (vuelve a estar completo)
    si se cierra una mejora: nivel := destino; recalcular torres sobre el mismo anillo (marcarTorres con el interior); borrar mejora; evento construccion.recinto_mejorado
```

- La **reserva** es la misma que cualquier obra automática: la obra nunca se come lo que Mantenimiento y la comida van a cobrar. Sin excepción por recurso.
- **`factorTiempoMuralla`** y **`factorCosteMuralla`** (decisiones de la ciudad, [`Economia_Construccion.md`](Economia_Construccion.md) §12; 2026-12-24, rediseño del 23-12): con Compacta la muralla cuesta y tarda ×0,7; con Caminera, ×1,3. El coste se calcula al pagar cada celda. Pruebas: `el_factor_de_tiempo_de_compacta_acorta_cada_celda` y `la_muralla_cuesta_un_30_menos_con_compacta_y_un_30_mas_con_caminera` (`recintos.rs`).
- **`factorTiempoConstruccion`** (desde el 2026-11-15, pedido del autor: toda obra usa el factor de construcción): la Vía Rápida, que desde el 2026-12-24 es una herramienta de administración (§12 de Economía), acorta también cada celda; se multiplica por `factorTiempoMuralla`. Prueba: `la_via_rapida_tambien_acorta_la_muralla_y_se_multiplica_con_compacta` (`asentamiento`, `recintos.rs`).
- Se avanza **una celda por pasada** (el contador `siguienteCeldaEn` espacia el ritmo): 15 / 30 / 60 minutos por celda a empalizada / piedra / adarve.
- **Reloj.** Cada celda es una cita en `siguienteCeldaEn` (obra de fin programado, como las demás: ver «fines exactos» en [`Economia_Construccion.md`](Economia_Construccion.md)). Si cuando llega no hay materiales o se bajaría de la reserva, no se programa otra y el paso de minuto reintenta la obra; con la plaza ocupada tras una conquista el mantenimiento está congelado pero la obra sigue; en una plaza **tomada** por los rebeldes la obra se pausa (nada se acaba: ni las celdas con cita ni el reintento del minuto) y las celdas que vencieron se levantan al retomarla ([`Orden_Publico.md`](Orden_Publico.md) §10.2, §10.6).
- El orden de levantamiento es el del anillo: se ve cerrarse desde la puerta principal.
- **El coste de mejorar es la diferencia de tarifas acumuladas**, de modo que 1→2→3 cuesta lo mismo que comprometer directamente el 3 (por celda llana: 26 + 46 + 70 = 142, con 4 + 16 + 40 de oro). La clase de la celda que se paga es la que tiene en el anillo en pie; las torres nuevas se marcan al terminar, así que la suma de subir nivel a nivel puede diferir del directo en las celdas que cambian de clase.

## 6. Mejorar de nivel

`iniciarMejoraDeRecintoManualmente(asentamiento, cargo, recintoId)` (comando `mejorarRecinto`, mismo camino que comprometer):

1. Cargo asignado. 2. **Gate de nivel de plaza del nivel destino** (`nivel + 1`): a piedra desde el 3, a adarve desde el 4. 3. `iniciarMejoraDeRecinto`: el recinto existe, está **completo** (`avance = celdas.length − 1`: un recinto dañado primero se repara),
no tiene ya una mejora en curso, no se está ampliando y `nivel < nivelMaximo (3)`. Resultado: `mejora = { nivel: nivel + 1, avance: −1 }`. Gratis empezarla.

La obra de mejora es **la misma obra** (§5) pagando la diferencia de tarifas del nivel destino. No se retraza nada: puertas y largo del anillo no
cambian; al terminar solo se recalculan qué celdas de muro pasan a torre (§3). **Mientras dura, el anillo en pie sigue defendiendo con su nivel de antes** (multiplicador, cupo de guarnición y requisito del nivel 4, §9) y su upkeep no cambia (Q1).

## 7. Abandonar

`abandonarRecinto`: solo el **Gobernador**. Solo un recinto **que nunca se ha cerrado** (sin `completadoEn`): se borra entero (celdas levantadas incluidas), su suelo queda libre, **sin devolución**. Es una escotilla de seguridad (una obra atascada por
falta de piedra bloquearía su franja para siempre), no una mecánica. **Un recinto que alguna vez estuvo completo no se destruye**, ni siquiera dañado por una conquista (Q2): se repara.

## 8. Ampliar

Es comprometer un recinto cuando ya hay uno (§4): el que hay completo y sin obra, ≥ 6 edificios extramuros (`arrabalMinimo`) y un nivel igual o mayor. **No hay más gate que ese** (Q3: ni un nivel de plaza propio; el que se elija de recinto lleva su gate normal).

- **La muralla se estira** (autor, 2026-12-24). El trazo nuevo parte de lo que ya estaba encerrado y recoge el arrabal. Las celdas del muro viejo que el nuevo reaprovecha no se pagan ni tardan (solo la diferencia si cambian de clase o de nivel); las demás, como cualquier celda.
- **Mientras se levanta sigue defendiendo el viejo** (Q1), con su cupo y su mantenimiento. Una celda que está en los dos se cuenta y se paga una vez, y así viaja a la batalla.
- **Al cerrarse el nuevo, el viejo desaparece**: sus celdas sobrantes dejan suelo libre, sin devolución de materiales, y sus brechas con él. Queda **un solo recinto**. Abandonar la ampliación (§7) deja el viejo como estaba.

## 9. Qué hace un recinto

### 9.1 Bono defensivo en el asedio

El **recinto de referencia** es el último de los que han llegado a cerrarse alguna vez (`completadoEn`); si ninguno se ha cerrado, el que haya. Así, mientras se levanta una ampliación o se mejora un recinto, el anillo anterior (con su nivel de antes) sigue siendo el de referencia; el nuevo cuenta al cerrarse (Q1).
`1` si no hay ninguno.

```
1 + (bonoDefensaPorNivel[nivel] − 1) × integridad / nºPuertas        (nºPuertas = 0 → 1)
```

El «1 +» garantiza que un muro nunca perjudique al defensor; `integridad` hace que un anillo a medio cerrar (el primero, a medio levantar, o uno dañado por una conquista) defienda casi nada; dividir por las puertas es lo que hace real el eje fortaleza↔metrópoli. Con el bono de
nivel 3 (2,5) y el anillo entero: ×2,5 con una puerta, ×1,75 con dos, ×1,5 con tres y ×1,38 con cuatro, que es el tope (§2; antes de Cal-6 un anillo podía tener ocho, ×1,19). `nºPuertas` son las **aberturas** del anillo (§2).

- **Solo se aplica en el asalto de un cerco ([`Cerco.md`](Cerco.md)) resuelto con números**, es decir, cuando no hay servidores de batalla de Unity ([`Combate.md`](Combate.md) §6: con servidores toda batalla va a Unity, también las de bot contra bot). Multiplica el poder del defensor junto con `MILITAR.ventajaDefensor`. Las brechas y la puerta abierta le restan celdas (§9.7). La columna, el pueblo extractor, la caravana, la avanzada y el campamento de cerco siguen con multiplicador 1, y tampoco cuenta en el levantamiento popular ni en la retoma de una plaza tomada resueltos con números, que no la usan ([`Orden_Publico.md`](Orden_Publico.md) §9.3, §10.5): **las avanzadas no tienen recintos** (su fortaleza son las guarniciones de serie de cada etapa, [`Combate.md`](Combate.md) §7.4; «fuerte (empalizada)» y «ciudadela (piedra)» son nombres de etapa).
- **El equipo de asedio no lo reduce** (decidido el 2026-10-19: sin efecto en el combate con números). Lo que sí exigen las tecnologías de Carpintería es el predicado «plaza con **muralla completa**» (≥ 1 recinto con integridad ≥ 1) para sus contadores de logros (`asedios.contraMurallaCompleta`, `conquistas.conMurallaCompleta`), que se calcula **antes** del daño de la conquista.
- No consume tirada del generador: el multiplicador es una constante de la plaza en ese instante.

**En una batalla de Unity el recinto no es un multiplicador: viaja como geometría.** La batalla entrega a Unity, por cada recinto, `{ recintoId, nivel, celdas }` con las celdas **levantadas** (`celdas[0..avance]`, al nivel que tiene en pie; una mejora en curso no cambia nada), con `layoutVersion` y `unidadesPorCelda`; un recinto sin celdas en pie no viaja. Lo que la muralla vale dentro de la partida lo decide Unity. Lo hace `Nucleo::recintos_en_pie(plaza)` y, desde 4H T4 (2026-10-23), el ticket del asedio lo congela al abrir la batalla (`Ticket.plaza`: `SettlementBattleSnapshot` con los edificios y los recintos `{recintoId, nivel, celdas}` en pie, `layoutVersion` y `unidadesPorCelda`; una vivienda o una celda levantadas después no lo cambian); el informe de inspección de una plaza trae sus `RecintoInforme {nivel, celdas, avance}` (los que tienen alguna celda levantada), y quien está dentro ve cada recinto con su anillo entero y su `avance` en `Asentamiento.recintos` (`ASENTAMIENTO`, T3c), con los ids `recinto-<plaza>-<n>` (K14). El dibujo sigue en `VistaCiudad.murallas` (levantadas y planificadas, fusionadas por clase); el cliente deduce de `avance` las celdas en pie y las que faltan, y el progreso de una mejora de recinto no se dibuja.

### 9.2 Cupo de guarnición

`cupoGuarnicion` ([`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md) §7, donde está el bloque `GUARNICION`) suma `recintoCompletoPorNivel[n−1]` (+10 / +15 / +20), con `n` = nivel del recinto con integridad ≥ 1, y solo si el asentamiento ya tiene cupo por edificios (Barracón, Galería de tiro o Caballerizas; sin ninguno el cupo es 0).
Un recinto en mejora **sigue sumando con su nivel de antes** (Q1). Progresivo por decisión del autor (2026-10-10).

### 9.3 Requisito del nivel 4

`NIVEL_ASENTAMIENTO.requisitos[4]` exige `recintoCompletoNivelMinimo = 2`: un recinto **completo de piedra o superior** (la empalizada no basta: el comentario del TypeScript que decía lo contrario era un resto obsoleto), 2.000 pesants, 1.600 artesanos (1.000 y 800 hasta la tanda 69) y una Sala del Consejo.
En Rust se resume en un entero, el `recinto_nivel` del `Exterior` = el nivel del mejor recinto con integridad ≥ 1; un recinto en mejora cuenta con su nivel de antes.

### 9.4 Mantenimiento (upkeep)

`upkeepDeRecintos`: por cada recinto con celdas levantadas, `upkeepPorCelda[nivel] × (avance + 1)` por recurso y minuto (un **ritmo** de coste que se suma al mantenimiento). Durante una ampliación, la celda que está en los dos recintos se paga una vez, con el nivel del viejo. Usa el nivel y el `avance` del **anillo en pie**: una mejora no lo cambia (las celdas que se van mejorando no cobran el nivel nuevo hasta cerrarse la mejora)
y un recinto en reparación paga las celdas que quedan en pie. Se **suma** al coste de mantenimiento del asentamiento
(`calcularCostoMantenimiento`) sin el factor de población ni de distancia: el muro cuesta lo que pesan sus celdas. Con la plaza ocupada tras una conquista, o tomada por los rebeldes ([`Orden_Publico.md`](Orden_Publico.md) §10.2), el mantenimiento está congelado.

### 9.5 Colocación de edificios

Los recintos influyen en dónde caen los edificios: muro y torre ocupan suelo, y con la muralla completa los urbanos se colocan primero intramuros ([`Trazado_Urbano.md`](Trazado_Urbano.md) §6.6).

### 9.6 Daño por conquista

`aplicarConquista`: cada recinto **completo y sin mejora en curso** pierde `floor(fraccionDanoMuralla × celdas.length)` de `avance` (mínimo −1). Un recinto en obra o con una mejora en curso **no recibe daño** y lo sigue el nuevo dueño. La muralla no cae: el recinto dañado deja de dar el multiplicador pleno (su integridad baja), el cupo y el requisito del nivel 4 (integridad < 1) hasta repararse **solo, por la obra normal (§5), a costa del nuevo dueño** (Q2), aunque la plaza esté ocupada. La reparación **empieza en el instante de la conquista**: la primera celda sale entonces, si hay con qué, y deja la cita de la siguiente (el TypeScript la dejaba a la pasada de obra siguiente; decisión del autor, 2026-10-23).
Mientras tanto bloquea mejorar y ampliar (está incompleto) y **no se puede abandonar** (§7). La obra de ascenso en curso, en cambio, la conquista sí la cancela. Las brechas abiertas (§9.7) no se tocan: las cierra el nuevo dueño.

**Arrasar** (implementado en Rust, 2026-12-24, rediseño del 23-12; `recintos::arrasar`, [`Cerco.md`](Cerco.md)). Arrasar la ciudad baja **todos** los recintos a cero celdas, quita la mejora en curso, borra las brechas y los marca `Recinto.arrasado`: conservan su anillo y su nivel y se vuelven a levantar, también si eran por piezas, a la mitad de coste y de tiempo (`OCUPACION.fraccionReconstruccionArrasado`, 0,5). Al cerrarse se quita la marca. Además, durante `CERCO.sinMantenimientoArrasadaMinutos` la plaza no paga mantenimiento. Pruebas: `la_muralla_arrasada_se_vuelve_a_levantar_a_mitad_de_coste_y_de_tiempo_aunque_fuera_por_piezas` y `arrasada_no_se_le_cobra_mantenimiento_durante_el_plazo` (`recintos.rs`).

### 9.7 Brechas

Las abre un cerco puesto ([`Cerco.md`](Cerco.md)); las cifras son las de su bloque `CERCO`. Viven en `Estado.cercos.plazas[plaza].brechas`: `Brecha { id, recinto, desde, celdas, abierta_en, cierra_en? }`, un tramo seguido del anillo. No cambian el `avance` del recinto: ni su integridad, ni el cupo de guarnición, ni el requisito del nivel 4, ni el upkeep, ni «muralla completa».

- **Cuándo se abren** (`Nucleo::mirar_brechas`, en el paso de minuto de la plaza): como mucho una cada `brechaCadaMinutos` **por plaza**, aunque la cerquen varios, y nunca más de `brechasAbiertas` a la vez.
- **Qué cerco:** el primero del orden de turno que lleve `brechaCadaMinutos` plantado (o desde que cambió la plaza de dueño), tenga `brechaMadera` en su almacén, no esté marcado sin víveres (no hace falta trigo en el almacén: el campamento come también de las columnas de dentro) y no haya perdido una salida en las últimas `salidaCadaMinutos`. La brecha gasta esa madera.
- **Dónde:** `brechaCeldas` celdas de **muro** seguidas (ni puertas ni torres), levantadas, del recinto de referencia (§9.1) y sin solaparse con otra brecha. El sitio sale del generador de la partida. Si no hay ninguno, no se abre, no se cobra y no se gasta tirada.
- **No se cierran solas**, tampoco al levantarse el cerco ni al conquistar la plaza.
- **Repararla** (`RepararBrecha { asentamiento, cargo, brecha }`): el Gobernador o el Maestro de Obras. Cuesta sus celdas a `tarifaPorCelda[nivel]` del recinto (§11), se paga al momento del almacén **sin respetar la reserva**. Tarda `brechaObraMinutos` si la plaza tiene algún cerco al encargarla; si no, lo que tardan esas celdas en levantarse (§5, con sus factores). Se cierra en el primer paso de minuto que alcanza `cierra_en`; hasta entonces sigue abierta.
- **Rechazos**, en orden: `asentamiento.desconocido`, `orden.plaza_tomada` o `no_autorizado`, `murallas.sin_cargo`, `cerco.brecha_desconocida`, `cerco.brecha_en_obra` y `cerco.sin_materiales`.
- **Abandonar** un recinto (§7) borra sus brechas.
- **Con números** (`Nucleo::multiplicador_de_plaza`), las celdas caídas restan de las levantadas en la fórmula de §9.1: `1 + (bono − 1) × (levantadas − caídas) / (celdas × puertas)`. Caídas = las de las brechas del recinto de referencia que siguen en pie, más `brechaCeldas` si la puerta está abierta ([`Orden_Publico.md`](Orden_Publico.md) §9.6).
- **En Unity** cada recinto del ticket lleva sus brechas abiertas (`brechas`: `desde` y `celdas`, recortadas a lo levantado), congeladas con la plaza al abrirse la batalla. Una en reparación cuenta como abierta.
- **Hechos:** `cerco.brecha_abierta`, `cerco.brecha_en_obra`, `cerco.brecha_cerrada`.
- Pruebas: `crates/nucleo/src/nucleo/cerco/pruebas_l4.rs`.

## 10. Comandos y permisos

| Comando (código en Rust) | Quién | Qué |
|---|---|---|
| `comprometerRecinto { asentamientoId, cargo, nivel ∈ {1,2,3} }` (123) | residente con el cargo `gobernador` o `maestroObras` | §4. Evento `construccion.recinto_comprometido`; `creadas` lleva el id del recinto |
| `mejorarRecinto { asentamientoId, cargo, recintoId }` (124) | ídem | §6. Evento `construccion.recinto_mejora_iniciada` |
| `abandonarRecinto { asentamientoId, recintoId }` (125) | solo el Gobernador | §7. Evento `construccion.recinto_abandonado` |
| `RepararBrecha { asentamiento, cargo, brecha }` (`reparar_brecha`, 285) | residente con el cargo `gobernador` o `maestroObras` | §9.7. Evento `cerco.brecha_en_obra` |

**Rechazos en Rust** (códigos estables `murallas.*`, en el orden en que se comprueban; un rechazo no deja rastro). Siempre antes: `asentamiento.desconocido` y `no_autorizado`. *Comprometer:* `sin_cargo` (no es el Gobernador ni el Maestro de Obras), `nivel_inexistente`, `nivel_de_plaza` (empalizada 2, piedra 3, adarve 4), `en_obra` (la muralla está sin cerrar, mejorándose, ampliándose, dañada o con una brecha), `nivel_inferior` (ampliar con un nivel menor que el que hay), `arrabal` (ampliar con menos de 6 edificios extramuros), `sin_centro_urbano` / `no_se_puede_cerrar` / `fuera_de_la_ventana` (del trazo). *Mejorar:* `sin_cargo`, `recinto_desconocido`, `en_el_maximo`, `nivel_de_plaza` (del nivel destino), `incompleto`, `ya_mejorando`. *Abandonar:* `recinto_desconocido` y `ya_cerrado` (alguna vez estuvo completo). Quién da cada una: [`Proyecciones_Y_Autorizacion.md`](Proyecciones_Y_Autorizacion.md) §5.1.

> **Implementado en Rust (2026-10-25, 5E):** `no_autorizado` es la matriz de [`Proyecciones_Y_Autorizacion.md`](Proyecciones_Y_Autorizacion.md) §5.2.5: comprometer y mejorar los da el titular del cargo que nombra la orden, residente y dentro de la plaza (y ese cargo tiene que ser el Gobernador o el Maestro de Obras: `murallas.sin_cargo`); abandonar, el Gobernador. El cargo ya no se da por ocupado.

**Hechos de la obra** (datos entre paréntesis): `construccion.recinto_comprometido` (recinto, nivel, celdas, puertas), `construccion.recinto_celda` (recinto, levantadas, siguienteEn; −1 si era la última), `construccion.recinto_completado` y `construccion.recinto_mejorado` (recinto, nivel, celdas, puertas), `construccion.recinto_mejora_iniciada` (recinto, nivel destino) y `construccion.recinto_abandonado` (recinto). La reparación de un recinto dañado no tiene hecho de cierre propio (el último `recinto_celda`).

La auto-construcción **no** levanta murallas; la gobernanza de los bots las añade a mano (`bots/cerebro/gobierno.ts`: comprometer el nivel 1 y mejorar a piedra cuando la subida al nivel 4 está al alcance).
Eventos de la obra: `construccion.recinto_completado` y `construccion.recinto_mejorado`, con `{ recintoId, nivel, celdas, puertas }`.

## 11. Parámetros

`tarifaPorCelda` es la tarifa **acumulada** (Q4): lo que cuesta una celda llana construida directamente en ese nivel (26, 72 y 142 en total desde el 2026-12-16, con 4, 20 y 60 de oro; antes, 22, 52 y 82); mejorar cuesta la diferencia con el nivel anterior (§5): de empalizada a piedra, 5 de madera, 25 de piedra y 16 de oro; de piedra a adarve, 10, 20 y 40.

<!-- parametros:MURALLA -->
```json
{
  "nivelAsentamientoPorNivelDeRecinto": {
    "1": 2,
    "2": 3,
    "3": 4
  },
  "nivelMaximo": 3,
  "franjaDeRonda": 1,
  "pasoTorres": {
    "2": 8,
    "3": 5
  },
  "puertasMaximas": 4,
  "puertasNormales": [2, 3],
  "anchoMaximoPuerta": 2,
  "desplazamientoMaximoPuerta": 3,
  "separacionDePuertas": 7,
  "arrabalMinimo": 6,
  "minutosPorCelda": {
    "1": 15,
    "2": 30,
    "3": 60
  },
  "factorPuerta": 4,
  "factorTorre": 3,
  "tarifaPorCelda": {
    "1": {
      "madera": 20,
      "piedra": 2,
      "oro": 4
    },
    "2": {
      "madera": 25,
      "piedra": 27,
      "oro": 20
    },
    "3": {
      "madera": 35,
      "piedra": 47,
      "oro": 60
    }
  },
  "upkeepPorCelda": {
    "1": {
      "madera": 0.02
    },
    "2": {
      "piedra": 0.02
    },
    "3": {
      "piedra": 0.04
    }
  },
  "bonoDefensaPorNivel": {
    "1": 1.3,
    "2": 1.8,
    "3": 2.5
  }
}
```
<!-- /parametros -->

<!-- parametros:OCUPACION -->
```json
{
  "proteccionMinutos": 1440,
  "duracionMinutos": 90,
  "fraccionSaqueoPoblacion": 0.25,
  "fraccionEdificiosDanados": 0.25,
  "fraccionCosteReconstruccion": 0.5,
  "fraccionReconstruccionArrasado": 0.5,
  "fraccionDanoMuralla": 0.3,
  "factorRecaudacion": 0.5,
  "factorCrecimiento": 0.5,
  "fraccionSaqueoOro": 0.3,
  "tesoroSinSaqueoMinutos": 1440
}
```
<!-- /parametros -->

El bloque `GUARNICION` (cupo por edificios y `recintoCompletoPorNivel`) vive solo en [`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md) §7.

Los valores de `tarifaPorCelda` (acumuladas desde el 2026-10-22; antes eran las de mejora, 22 / 30 / 30, importadas del TypeScript), `upkeepPorCelda` y los ritmos son **placeholder sin calibrar**: nunca se midieron (se calibran con el batch, al final de la fase de Murallas). `fraccionDanoMuralla` está en `OCUPACION`; `ventajaDefensor` en `MILITAR`.

`OCUPACION` lleva además, desde el 2026-12-16, las dos claves del **saqueo del oro** (`Combate.md` §8.1): `fraccionSaqueoOro` (0,3, la parte del oro robable que se lleva el atacante) y `tesoroSinSaqueoMinutos` (1440: lo que el Tesoro no se puede volver a saquear tras un saqueo).

## 12. Invariantes

| Invariante | Dónde se vigila |
|---|---|
| El anillo aísla el Centro Urbano: un flood fill desde fuera, sin cruzar muro/torre, no lo alcanza | `crates/trazado/tests/muralla.rs` (y validación en el trazo) |
| El anillo no pisa ninguna pieza y es la capa exterior del interior; el recorrido no repite ni pierde celdas | `crates/trazado/tests/muralla.rs` |
| Cada cruce con la red es **una** puerta | `crates/trazado/tests/muralla.rs` |
| Ningún anillo pasa de `puertasMaximas` (4) puertas (aberturas), ninguna puerta de `anchoMaximoPuerta` (2) celdas y, rehecha la red con el muro, sigue siendo una pieza y toda pieza (Granjas incluidas) tiene salida (200 ciudades) | `crates/trazado/tests/muralla.rs` (`ningun_anillo_pasa_de_cuatro_puertas_y_la_red_sigue_conectada_en_200_ciudades`) y `muralla_puertas_max` del batch de población |
| La red de calles sigue siendo un solo componente conexo con el muro puesto | `crates/trazado/tests/muralla.rs` |
| Las torres respetan su separación y mejorar de nivel recalcula las torres sin juntarlas | `crates/trazado/tests/muralla.rs` |
| Si el anillo no cabe en la ventana, se rechaza sin recortar; el trazo es determinista | `crates/trazado/tests/muralla.rs` |
| Una ampliación conserva dentro todo lo que ya encerraba y reaprovecha parte del muro viejo | `crates/trazado/tests/muralla.rs` |
| Al cerrarse una ampliación queda un solo recinto, y solo se pagan las celdas nuevas | `crates/asentamiento/src/recintos.rs` y `crates/nucleo/tests/murallas.rs` |
| Ningún edificio está pegado al muro, ni dentro ni fuera, y el muro no pisa el agua | `crates/trazado/tests/muralla.rs` |
| Las celdas sin levantar ocupan suelo desde el compromiso | `crates/nucleo/tests/murallas.rs` (comprometer, abandonar) |
| Un recinto incompleto no se mejora; uno que alguna vez estuvo completo no se abandona | `crates/asentamiento/src/recintos.rs` y `crates/nucleo/tests/murallas.rs` (rechazos) |
| Cada nivel de recinto respeta su gate de plaza (2/3/4) al trazar y al mejorar | ídem |
| Mejorar o ampliar no quita multiplicador, cupo ni requisito del nivel 4 al anillo en pie | ídem (mejora y ampliación con Q1) |
| El bono nunca baja de 1 | `crates/asentamiento/src/recintos.rs` |
| El multiplicador no consume tirada: un asedio sin recinto es el de antes, con y sin anillo el generador queda en el mismo punto | `crates/combate/src/asedio.rs` y `crates/nucleo/tests/murallas_asedio.rs` |
| El multiplicador vale ×2,5 / ×1,375 / ×1,1875 con 1 / 4 / 8 puertas (nivel 3) y solo cambia el poder del defensor; la columna y la avanzada llevan 1 | `crates/combate/src/asedio.rs` y `crates/nucleo/tests/murallas_asedio.rs` |
| La conquista daña el 30 % de cada recinto completo y sin mejora, no toca los que están en obra o en mejora, y la reparación sigue sola con su cita; es igual por los números y por Unity | `crates/combate/src/conquista.rs`, `crates/nucleo/tests/murallas_asedio.rs` y `crates/nucleo/tests/batallas.rs` |
| Lo que viaja a Unity son solo las celdas en pie, con el nivel en pie | `crates/nucleo/tests/murallas_asedio.rs` |
| Subir nivel a nivel cuesta lo mismo que comprometer directamente el nivel (celda llana) | `crates/asentamiento/src/recintos.rs` |
| Todo recinto con una celda esperando tiene su cita en la cola y no hay citas de sobra | `crates/nucleo/tests/murallas.rs` y `inv_fines` del batch |

## 13. Contradicciones resueltas (2026-10-22)

| # | Resolución |
|---|---|
| K1 | El jugador no coloca la muralla: trazo automático (§1; corregido el canon 4.2). |
| K2 | La fórmula del multiplicador, «solo el recinto de referencia» y «solo con números» pasan al canon 5.2.5. |
| K3 | El texto viejo del §9.1 dice ya la regla vigente: el multiplicador solo vale en el asedio resuelto sin servidores de Unity (§9.1). |
| K4, K5 | Q1: defiende lo que está en pie, igual con números que en Unity (§6, §8, §9). |
| K6 | La mejora lleva su progreso aparte; el upkeep cuenta el anillo en pie (§2, §9.4). |
| K7 | `marcarTorres` borra antes las torres (§3); probado. |
| K8 | Q2: la reparación sigue sola; lo que alguna vez estuvo completo no se abandona (§7, §9.6). |
| K9 | Q4: tarifas acumuladas; mejorar cuesta la diferencia (§5, §11). |
| K10 | Q3: solo el arrabal (§8). |
| K11 | El bloque `GUARNICION` queda solo en `Heroe_Y_Tropa.md`. |
| K12 | La empalizada no basta para el nivel 4 (§9.3); el comentario del TypeScript y `nivelMinimoConstruccion` de Ritmo_Crecimiento son restos que no se portan. |
| K13 | `recinto_nivel` = nivel del mejor recinto con integridad ≥ 1 (§9.3). |
| K14 | Id numérico `(plaza, n)` en Rust, texto en el contrato; el snapshot de Unity lo proyecta 4H (Q5, §9.1). |
| K15 | El equipo de asedio no reduce el multiplicador (§9.1). |
| K16 | Las avanzadas no tienen recintos y siguen con multiplicador 1 (§9.1). |

> **Implementado en Rust (2026-10-20, fase 4D): la ocupación.** Al conquistar una plaza (`crates/nucleo/src/nucleo/conquistas.rs`) se guardan `protegida_hasta` (`proteccionMinutos`: inatacable un día; atacarla se rechaza con `combate.plaza_protegida`) y `ocupada_hasta` (`duracionMinutos`: 90 min), cada una con su evento de fin en la cola (prioridad 2, ligados a la generación de la conquista; ninguno recurre). Mientras dura la ocupación, el paso de minuto de la plaza pasa `factorCrecimiento` y `factorRecaudacion` al `Exterior` (`felicidad_extra`, `recaudacion_extra`) y `Asentamiento::ocupado` congela el mantenimiento. `fraccionSaqueoPoblacion`, `fraccionEdificiosDanados` y `fraccionCosteReconstruccion` los aplica `combate::aplicar_conquista`. (`fraccionDanoMuralla` se aplica desde la tercera tanda de Murallas, abajo.)

> **Implementado en Rust (2026-10-22, fase de Murallas, paso 1: geometría).** Módulo `trazado::muralla` (`crates/trazado/src/muralla.rs`): `trazar_recinto(ciudad, ParametrosMuralla, nivel) -> Result<Trazo, ErrorMuralla>`, `interior_de(ciudad, celdas) -> Option<Interior>` (con `contiene` y `area`), `edificios_extramuros(ciudad, interior)` y `marcar_torres(celdas, interior, parametros, nivel)` (borra y vuelve a marcar), más `Recinto::desde_celdas(celdas, completo)` para pasarle el anillo a `Ciudad::set_recintos`. Tipos `ClaseCelda { Muro, Puerta, Torre }`, `CeldaMuro { celda, clase }`, `Trazo { celdas, area_encerrada, dentro, fuera, afueras_dentro }` (`puertas()` y `torres()`) y `ErrorMuralla { SinCentroUrbano, NoSePuedeCerrar, FueraDeVentana }`. Todo en la rejilla de la ventana, sin ordenar nunca un conjunto hash; no hay paridad celda a celda con el TypeScript (otro hash), se vigilan sus invariantes. `ParametrosMuralla { franja_de_ronda, paso_torres }` los construye quien parsee el bloque `MURALLA` (`Default` = 1 y `[0, 8, 5]`). Faltan, en este orden: la economía de los recintos (`asentamiento::recintos`), su estado y órdenes en el núcleo (foto nueva), el trazado con recintos reales, el combate con números y la conquista, las vistas de Unity y la calibración.

> **Implementado en Rust (2026-10-22, fase de Murallas, segunda tanda: pasos 2 y 3, la economía de los recintos y su estado en el núcleo).**
>
> **Modelo y reglas (`asentamiento::recintos`).** `ReglasMuralla` lee el bloque `MURALLA` (entra en `asentamiento::Reglas.muralla` y en la huella de las reglas; `parametros_de_trazo()` da el `ParametrosMuralla` del trazo). `Recinto { id, nivel, celdas, avance, mejora: Option<Mejora { nivel, avance }>, siguiente_celda_en, comprometido_en, completado_en }` se guarda en `Asentamiento.recintos`, del más interior al más exterior; `nivel` y `avance` son siempre los del anillo en pie (Q1) y `completado_en` se fija al cerrarse por primera vez y no se borra. Funciones puras: `coste_de_celda` (tarifa acumulada × factor de la clase), `coste_de_mejora_de_celda` (diferencia con el nivel anterior, ×factor de la clase que la celda tiene en el anillo en pie), `coste_de_trazo`, `multiplicador_defensivo` (ppm; `UNO + (bono − UNO) × celdas levantadas / (celdas × puertas)` con una sola división entera hacia abajo del recinto de referencia, `de_referencia` = el más exterior de los que alguna vez se cerraron), `nivel_del_mejor_completo` (cupo de guarnición y requisito del nivel 4), `upkeep` (Costo en milésimas: `upkeepPorCelda[nivel] × celdas en pie`, 0,02 = 20), `danar_por_conquista(recintos, fraccion)` (completos y sin mejora pierden `floor(fracción × celdas)` de avance; conserva `completado_en`; **aún sin llamador**: lo cablea el paso 5), `proyeccion` (lo que recibe la ciudad). En `Asentamiento`: `comprobar_comprometer` / `comprometer_recinto`, `comprobar_mejora` / `iniciar_mejora`, `abandonar_recinto`, `levantar_recintos` (una pasada de obra si algún recinto toca) y `avanzar_recintos`; los dos primeros no necesitan geometría (la ponen el trazo y `contiene_a`, que llama el núcleo). `asentamiento` depende de `trazado` para usar `CeldaMuro`, `ClaseCelda` y `ParametrosMuralla`.
>
> **El núcleo (`crates/nucleo/src/nucleo/murallas.rs`).** Órdenes 123-125 (arriba), foto **`BAN20`** (`codec_economia` guarda los recintos de cada plaza; `codec_ciudad` **deja de guardarlos** y la ciudad se reconstruye con la proyección derivada de la economía; **`BAN19` se rechaza** con su motivo, y una cabecera `BAN2x` distinta de `BAN20` es «no es un estado del núcleo»), `Nucleo::presupuesto_de_recinto(plaza, nivel) -> Result<Presupuesto, ErrorPresupuesto>` (el trazo, su coste y el arrabal; no toca nada). La sincronía con la ciudad es `Urbe::set_recintos(proyeccion)` y solo se llama si la proyección cambia (al comprometer, al cerrarse o repararse un anillo y al abandonar; no por cada celda ni al mejorar, porque muro y torre ocupan igual). El cupo de guarnición (`Nucleo::cupo_de_guarnicion`), el requisito del nivel 4 (`bloqueos_de_ascenso`) y el mantenimiento (`coste_mantenimiento`, también el de la reserva y el de la solvencia del ascenso) leen ya los recintos reales; `Exterior.recinto_nivel` desaparece.
>
> **El reloj.** La primera celda se levanta en el instante de la orden; cada celda deja una cita `Carga::FinDeObras` (prioridad 1) a `minutosPorCelda[nivel pagado] × factorTiempoMuralla × factorTiempoConstruccion` (en ms exactos, no en minutos redondeados) y `Evento::RecintoCelda` es lo que la programa. Si al llegar la cita faltan materiales o se bajaría de la reserva (la manual del Tesorero incluida), no se programa otra y el paso de minuto reintenta la celda (Paso 8 de la cadena, tras la auto-construcción y con la misma reserva); la cadencia cuenta desde que se levantó de verdad. Ver [`Reloj_Y_Eventos.md`](Reloj_Y_Eventos.md). Al terminar una mejora, las torres se recalculan con `trazado::marcar_torres` sobre el interior que da la ciudad (`Sitios::reclasificar_torres`) y dan exactamente el trazo directo del nivel.
>
> Dudas anotadas en las filas de paridad de [`Mecanicas a desarrollar.md`](../Mecanicas%20a%20desarrollar.md). Pruebas: unitarias en `asentamiento::recintos` e integración en `crates/nucleo/tests/murallas.rs`. Lo que quedaba (el multiplicador del asedio, el daño de la conquista, la colocación con recintos reales, el dibujo y `recintos_en_pie`) lo hizo la tercera tanda, abajo; sigue pendiente el batch y la calibración.
>
> **Implementado en Rust (2026-10-22, murallas, tercera tanda: pasos 4, 5, 6 y 8).**
>
> **Combate con números (`combate::asedio`, `Nucleo::multiplicador_de_plaza`).** `resolver_asedio` recibe el multiplicador del defensor (ppm); el asalto del cerco (`resolver_asalto_con_numeros`) le pasa `Nucleo::multiplicador_de_plaza` (el recinto de referencia: Q1, §9.1, menos brechas y puerta abierta: §9.7) y todo lo demás pasa [`asedio::SIN_RECINTO`] (1,0): la columna (`atacar_columna`), la avanzada (`avanzada::resolver_ataque`; el pueblo usa su `ventajaAguante`, la caravana no usa `resolver_combate`). El multiplicador no consume tirada: el asedio gasta las mismas dos de siempre, y uno a una plaza sin recintos es bit a bit el de antes. Los ejemplos del documento están en la prueba de `combate::asedio` (×2,5 con una puerta, ×1,375 con cuatro, ×1,1875 con ocho, nivel 3 y anillo entero). El equipo de asedio no lo reduce (Q7). `combate.asedio_conquista` y `combate.asedio_resistido` llevan `multiplicadorMuralla` (ppm) y `murallaCompleta` (0/1, el predicado antes de cualquier daño).
>
> **Daño de la conquista (`combate::conquista::aplicar_conquista`, `Nucleo::conquistar_plaza`).** Tras calcular el predicado `recintos::muralla_completa` (algún recinto con integridad ≥ 1; sin más consumidor que el hecho hasta el sistema 6), cada recinto completo y sin mejora en curso pierde `floor(fraccionDanoMuralla × celdas)` de `avance` y se queda sin cita; los que están en obra o en mejora no se tocan. `Conquistada` lleva `muralla_completa` y `muralla_danada`, y `asentamiento.conquistada` los publica (`murallaCompleta`, `murallaDanada`). Si hubo daño, el núcleo rehace la proyección de la ciudad (el anillo deja de estar completo: sin preferencia intramuros) y **empieza la reparación en ese mismo instante**: levanta la primera celda con el `Exterior` del nuevo dueño y deja la cita de la siguiente (si no hay materiales o se bajaría de la reserva no hay cita y el paso de minuto lo reintenta, como cualquier celda). La plaza ocupada tiene el mantenimiento congelado pero la obra sigue. Es lo mismo por los números y por el resultado de Unity: las dos rutas pasan por `conquistar_plaza`. La reparación no vuelve a anunciar el cierre (`completado_en` no se toca).
>
> **Unity y el dibujo.** `Nucleo::recintos_en_pie(plaza) -> Vec<RecintoEnPie { id, nivel, celdas }>`: de cada recinto con alguna celda en pie, su nivel físico y las celdas `[0..=avance]` con su clase (una mejora en curso no cambia nada; uno sin celdas no viaja); el `layoutVersion` es `trazado::LAYOUT_VERSION` y las `unidadesPorCelda`, `trazado::CELDA_UL`. `VistaCiudad.murallas` (ver [`Trazado_Urbano.md`](Trazado_Urbano.md) §10) dibuja las celdas en pie por clase y las planificadas aparte. **No** van todavía (Q5, 4H): el `SettlementBattleSnapshot` del ticket del asedio y el informe de inspección con `recintos {nivel, celdas, avance}`; ni la foto cambia (`BAN20` sigue: no hay estado nuevo).
>
> **Aún no:** la calibración (el batch del paso 7 se hizo el 2026-10-24, ver la nota del final), el predicado «muralla completa» en los contadores de logros (sistema 6) y las cuatro proyecciones al Protobuf (4H). Pruebas: `asentamiento::recintos` (predicado), `combate::{asedio, conquista}` (multiplicador y daño) y, en el núcleo, `crates/nucleo/tests/murallas_asedio.rs` (asedio con y sin anillo con las mismas tiradas, mejora en curso, columna, daño y reparación con su cita, mejora y obra sin daño, `recintos_en_pie`, `VistaCiudad.murallas`, colocación con recintos reales y determinismo normal/acelerado/a trozos) y `crates/nucleo/tests/batallas.rs` (la conquista por Unity).

> **Implementado en Rust (2026-10-23, 4H T4: el ticket y el informe).** Foto `BAN21`. El ticket de un asedio congela la plaza al abrir (`combate::ciclo::Ticket.plaza`: edificios internos y, por cada recinto con alguna celda en pie, su nivel físico y solo esas celdas, con `layoutVersion` y `unidadesPorCelda`; `Nucleo::recintos_en_pie`) y se proyecta como `SettlementBattleSnapshot`; el informe de inspección de una plaza ajena trae sus recintos con alguna celda levantada (`militar::inspeccion::RecintoAvistado`: nivel, anillo entero y `avance`) como `RecintoInforme`. Pruebas: `crates/nucleo/tests/batalla_unity.rs` (el ticket con una empalizada completa y el informe de la plaza). Ver [`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md) §3.3 y su última nota.

## Decisiones del autor del 2026-10-27 (paridad con TypeScript)

Confirmadas por el autor al repasar las dudas de la paridad (plan «Paridad con TypeScript: plan de tandas», D1-D16): describen lo que ya hace el motor y pasan a ser la regla.

- **D1, el «mejor recinto completo»:** es el **último de los que han llegado a cerrarse** (desde el 2026-12-24 solo hay uno, §8). El multiplicador de muralla usa ese solo; el cupo de guarnición y el requisito del nivel 4 usan el de mayor nivel entre los completos. «Sin nivel de plaza» quiere decir que la ampliación no añade requisito propio, pero sigue el del nivel de recinto que se elige (la empalizada, desde el nivel 2). Mejorar cuesta la diferencia de tarifas acumuladas con la clase de la celda en el anillo en pie, así que subir 1→2→3 y comprometer el 3 directamente pueden diferir en las celdas que pasan a torre.
- **D2, la segunda tanda:** quedan como regla los puntos que se decidieron al implementarla: (1) la primera celda se levanta en el instante de la orden y cada celda tarda `minutosPorCelda × factorTiempoMuralla` en milisegundos exactos; (2) el orden de los rechazos de comprometer y de mejorar mira primero que el recinto exista; (4) cada celda levantada deja el hecho `construccion.recinto_celda`; (5) la reserva de la obra se calcula en el instante de su cita y, en el paso de minuto, con la del paso; (6) (retirado el 2026-12-24: no se mejora mientras se amplía); (7) un recinto dañado por una conquista no recibe otro daño hasta repararse; (8) `asentamiento` depende de `trazado`; (9) la ruina de la plaza descarta la cita de una celda igual que la de una obra.
- Descartado como recorte (el autor, 2026-10-27): no hay «levas de guarnición» como un número aparte: el cupo de guarnición de la muralla (`Nucleo::cupo_de_guarnicion`) ya es real.

## Catálogo de eventos

Los códigos de los hechos de dominio de este documento (4H T5, 2026-10-23; contrato 05 §8). La prueba `crates/nucleo/tests/catalogo.rs` lee el bloque de cada documento de `Docs/Mechanics` y exige que todo código que emite el núcleo esté en alguno, y que los que el núcleo aún no emite figuren como paridad pendiente en `Docs/Mecanicas a desarrollar.md`. El núcleo los emite todos.

<!-- eventos -->
```json
[
  "construccion.recinto_abandonado", "construccion.recinto_celda", "construccion.recinto_completado", "construccion.recinto_comprometido",
  "construccion.recinto_mejora_iniciada", "construccion.recinto_mejorado"
]
```
<!-- /eventos -->

> **Medido con `batch poblacion` (2026-10-24, paso 7 del plan).** El jugador sintético compromete la empalizada en cuanto la plaza tiene el nivel operativo 2 y la ciudad del batch lleva la proyección de los recintos, como el núcleo. Resultado en `Docs/Mecanicas a balancear.md` («Murallas»): 0,55 días de obra, 1.160 de madera y 116 de piedra, upkeep = 10,8 % del mantenimiento; y un hueco de reglas (fila de `Mecanicas a desarrollar.md`, decisión M1): en el 6-7 % de las plazas el anillo ceñido y la red recalculada dejan la ciudad sin calle fuera del muro y sin crecimiento, y piezas de las afueras sin salida. Las cifras del bloque siguen sin calibrar.

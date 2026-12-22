# Hambre, ritmo del orden y levantamiento (diseño del 2026-12-17)

**Cerrado con el autor el 2026-12-17, sin implementar.** Entrada 94 de `Docs/Mecanicas a desarrollar.md`. Cambia lo que hoy cuenta [`Mechanics/Orden_Publico.md`](../Mechanics/Orden_Publico.md) §1, §2, §9 y el bloque `ORDEN_PUBLICO`.

## Por qué

Medido con el motor (main `f18d99e`, plaza de nivel 1, 400 pesants, toda la comida en pausa): con el hambre sola el orden **se queda para siempre en −60** (−65 con pueblos) y nunca hay levantamiento. La hambruna resta 70 (30 − 70 = −40, techo −50), entre −40 y −70 solo caben 4 campamentos (−20) y 1 resistencia (−5), y lo que lleva a −100 (6 campamentos, 2 resistencias, ocupaciones) solo se enciende por debajo de −70. Además el levantamiento pide 12 h seguidas en −100 y 4 campamentos vivos, y se cancela con menos de 2: hacía falta juntar todos los negativos.

La idea del autor: **el hambre, en la vida real, es el mayor motivo de levantamiento**; hambruna y muerte de hambre llevan al levantamiento seguro. **−100 es levantamiento**, y hay más de un motivo que puede llevar ahí por su cuenta; todo lo demás (campamentos, resistencias, ocupaciones) solo ayuda a llegar o a salir.

## 1. Ritmo del orden ×2

| Parámetro | Hoy | Nuevo |
|---|---|---|
| `deterioroPorMinuto` | 0,1 (6 por hora) | **0,2** (12 por hora) |
| `recuperacionPorMinuto` | 0,05 (3 por hora) | **0,1** (6 por hora) |

## 2. El hambre pesa más

| Estado alimentario | `hambre` hoy | `hambre` nuevo | `maximoAlimentario` hoy | `maximoAlimentario` nuevo |
|---|---|---|---|---|
| bien | 0 | 0 | 100 | 100 |
| leve | −10 | **−20** | 60 | **40** |
| moderada | −25 | **−40** | 20 | **0** |
| grave | −45 | **−65** | −20 | **−50** |
| hambruna | −70 | **−100** | −50 | **−100** |

- **La hambruna apaga los positivos**: con el techo en −100, «hacia dónde va» es −100 diga lo que diga el resto de factores, y la plaza acaba en levantamiento. En **grave** los positivos siguen contando (con su techo de −50).

## 3. Levantamiento: −100 es levantamiento

| Hoy | Nuevo |
|---|---|
| Convoca tras `colapsoMinutos` (12 h) seguidos en −100 | Convoca **en el minuto en que el efectivo llega a −100** (`colapsoMinutos` fuera) |
| Pide `campamentos` (4) de descontento vivos | **Sin requisito de campamentos** |
| Se cancela con el efectivo en −40 o más (`cancelaDesde`) o con menos de 2 campamentos (`cancelaConMenosDe`) | **Ineludible**: una vez convocado, la batalla llega aunque el orden suba o se destruyan los campamentos (`cancelaDesde` y `cancelaConMenosDe` fuera) |
| `avisoMinutos` 1440 (24 h) | **720 (12 h)** |
| Lo frena cualquier protección (`protegida_hasta`: fundar y conquista) | Lo frena **solo la de después de una conquista** (`conquistada_hasta`). La de la fundación **no**: si una plaza nueva llega a −100, aplica igual |
| `calmaMinutos` 2880 (48 h) tras ganar el defensor | **1440 (24 h)** |

- Siguen cancelándolo la **conquista** y la **ruina** de la plaza (causas 2 y 3).
- Ganar no arregla el orden: si la plaza sigue en −100 al acabar la calma, se convoca otro al momento.
- Los campamentos de descontento siguen restando mientras viven y se combaten destruyéndolos; ya no son requisito ni freno del levantamiento.
- **Sin suelo** a la muerte por hambre (decisión del autor): sigue la de hoy.
- **«Sofocar el levantamiento»** (orden nueva): durante el aviso, el Gobernador o un héroe de la Facción dueña dentro de la plaza abre ya la batalla, con la convocatoria de 30 s de siempre para que se unan los suyos y los aliados. Si gana el defensor, 24 h de calma, la abra quien la abra.
- La calma tras **retomar** una plaza tomada (§10.6, que comparte `calmaMinutos`) también pasa a 24 h.

## 4. Factores negativos nuevos (decididos el 2026-12-17)

Para que haya más de un motivo, sin hambre, que lleve a −100. Entran en «hacia dónde va» como los demás factores (Orden_Publico §2).

| Factor | Puntos | Cuánto dura |
|---|---|---|
| Pueblo o aldea propios saqueados, o avanzada propia caída | −10 cada uno, **tope −30** | 12 h desde el saqueo o la caída |
| Caravana propia destruida: se pierde entera, o pierde un carro destruido en una batalla de saqueo | −10 cada una | 12 h |
| Caravana propia saqueada: los bandidos le roban un porcentaje de la carga | −5 cada una | 12 h |
| (las dos de caravanas juntas) | **tope −15** | |
| Plaza sin Gobernador: el **cargo vacío** (ausente no cuenta) | −15 | mientras dure |
| Tesoro vacío: el minuto en que la plaza **no puede pagar entero** el sueldo de la guarnición o el oro de mantenimiento (el oro a 0 sin deber nada no cuenta) | −15 | mientras dure |
| Sin guarnición, plazas de nivel 2 o más | −10 | mientras dure |
| La Facción es vasalla de otra | −10 | mientras dure |
| Sin muralla completa (ningún recinto con integridad ≥ 1, Murallas §6): plaza de nivel 3, 4 o 5 | −5 / −10 / −15 | mientras dure |
| Imperio demasiado grande: −2 × distancia a la capital ÷ `escalaDistancia` (300 u, la del mantenimiento): 0 en la capital, −2 a 300 u, −4 a 600 u | **tope −15** | mientras dure |

«Sin Gobernador» cuenta **de inmediato**, también en una plaza de nivel 1 recién fundada.

### 4.1 Factores positivos nuevos (decididos el 2026-12-17)

Hoy la prosperidad (80) solo llega desde el nivel 2 con la guarnición completa. Tres caminos más:

| Factor | Puntos | Cuándo |
|---|---|---|
| Tesoro lleno | +10 | con un Tesoro activo y el oro de la plaza al 80 % o más de su capacidad |
| Muralla completa (≥ 1 recinto con integridad ≥ 1, el mismo predicado que los logros de Carpintería y el cupo de guarnición; una dañada por una conquista no cuenta hasta repararse) | +10 | mientras la tenga, en cualquier nivel |
| Capital | +10 | la plaza es la capital de su Facción (`Nucleo::capital_de`; una tomada no lo es) |


### 4.2 Cambio de residencia: 2 horas (decidido el 2026-12-17)

El plazo entre dos cambios de residencia (`cambiarResidencia`, `dejarResidencia` y `residirEnCampamento`; Diplomacia_Facciones §4.1) pasa de **3 días** (`CIUDADANIA.cooldownCambioResidenciaDias`) a **2 horas**. El parámetro pasa a contarse en minutos (`cooldownCambioResidenciaMinutos`: 120). Lo demás no cambia: el primero es libre, la reubicación forzosa (conquista, ruina) no cuenta y la mudanza al fundar abre un plazo nuevo.

## 5. Resultado esperado (cálculo con el motor, reglas 1 y 2 y convocatoria a −100)

Plaza de nivel 1, 400 habitantes, toda la comida en pausa. Horas de mundo (a ×10, en tiempo real):

| Momento | Cuándo |
|---|---|
| Descontento | 4 h (24 min) |
| Primer campamento | 6 h (36 min) |
| Rebelión | 9 h (54 min) |
| −100: levantamiento convocado | 10 h 50 (65 min) |
| Nutrición 0, empieza a morir gente | 12 h (72 min) |
| Batalla | ~22 h 50 (2,3 h) |

Las horas hasta −100 están medidas con el motor; la convocatoria a −100 y el aviso de 12 h, calculados.

## 6. Lo que toca al implementar

- `ORDEN_PUBLICO` (parámetros de arriba), `ReglasOrden`, `levantamiento.rs` (convocar sin plazo ni campamentos, sin cancelaciones por orden o campamentos, mirar `conquistada_hasta` en vez de `protegida_hasta`), pruebas de `orden_publico.rs`, `orden_tomada.rs` y `orden.rs`.
- `CIUDADANIA.cooldownCambioResidenciaDias` → `cooldownCambioResidenciaMinutos` (rechazo y su detalle de «disponible en» incluidos) y los textos del cliente que digan «días».
- La orden «Sofocar el levantamiento» va al `proto/` (sube `contrato`) con sus rechazos.
- Huella de reglas nueva: **partida nueva**.
- Los factores de §4: un registro por plaza de saqueos y caravanas perdidas con su hora, y el resto leído del estado (cargos, oro, guarnición, diplomacia, distancia a la capital).
- Fuera del motor: los textos del cliente de jugador (el aviso ya no se cancela; el «sin incidentes»), Conquest y BotsBrain (sus reglas del orden).

## Anexo. Cambios del motor identificados con el cliente de jugador (2026-12-20)

No son de este diseño. El autor pidió el 2026-12-20 apuntarlos aquí para tener juntos los cambios del motor que esperan, y abordarlos cuando se pueda tocar el motor. Salen de su revisión del cliente de jugador del 19 y 20 de diciembre (cliente 0.271.10, motor `main` `8ce932f`). **Ninguno está implementado**; cada uno dice si está decidido o qué falta por decidir.

### A.1 Renombre del mercenario por batallas ganadas (decidido el 2026-12-19)

Hoy (`contratos/renombre.rs`, Mercenarios_Por_Contrato §8.2) solo gana renombre por lo que hace con la orden que tiene (`atacar`, `guardar`, escolta), el temporal lo guarda en su contrato hasta acabar y lo pierde con el despido; batallar «Contigo» no da nada. Lo decidido:

- Gana renombre **solo cuando su bando gana**, y en **todas** las batallas en las que está su tropa (bandidos, columnas, mercenarios, plazas), tenga la orden que tenga, también yendo «Contigo».
- Se apunta **en el momento** y **no se pierde con el despido**: es batalla cumplida.
- Escoltar, defender o acompañar a un ejército solo cuentan **si hubo batalla**; sin batalla no hay puntos de estos.
- Cumplir el contrato sigue dando su **extra** de siempre.

Por concretar al diseñar: cuánto da cada tipo de batalla.

### A.2 Fundar: la pregunta de la mudanza no espera a los mercenarios (decidido el 2026-12-20)

La regla de hoy está bien (`zonas.rs`: se pregunta a los fundadores que residen en una plaza y se espera hasta `PLAZO_DE_MUDANZA`, 60 s; quien reside en un campamento o no tiene residencia se muda sin preguntar). El problema: **también cuenta a los mercenarios** de la columna, que no contestan, así que los jugadores esperan los 60 s enteros con la columna expuesta. El cambio: los mercenarios no entran en las preguntas ni hacen esperar.

Por concretar: qué se hace con ellos sin preguntar (propuesta: lo mismo que hoy al vencer el plazo sin respuesta).

### A.3 La caravana del ejército en los dos sentidos, como el carro (decidido el 2026-12-20)

El autor quiere poder **meter y sacar** cosas de la caravana del ejército recurso a recurso, como con el carro, con la misma interfaz de flechas de la ventana Almacén y de «Salir al mundo» (una pestaña «Plaza ↔ caravana» junto a «Plaza ↔ carro»). Nada de un botón que la vacíe entera.

Hoy el motor ya tiene la ida: `CargarCaravana` (del almacén de una plaza a la caravana adjunta, por recurso y cantidad, hasta lo que cabe; con la columna a la puerta; la plaza ha de ser de su Facción o abrirle su almacén, `abre_su_almacen_a`; cualquier participante). Falta la vuelta: solo existe `SoltarCaravana`, que la suelta entera y solo dentro de la plaza.

El cambio: una orden nueva, espejo de `CargarCaravana`: de la caravana adjunta al almacén de la plaza, por recurso y cantidad, hasta lo que hay en la caravana y lo que cabe en el almacén. Toca el `proto/` (sube `contrato`). El cliente pinta la caravana con las mismas filas y flechas que el carro, con la columna dentro o a la puerta.

Por confirmar: que la vuelta tenga **las mismas condiciones que la ida** (propuesta: sí; con la columna dentro o a la puerta, en una plaza de su Facción o de una aliada que le abra el almacén, cualquier participante).

### A.4 Campamento: devolver del carro al almacén personal recurso a recurso (propuesto, por decidir)

Hoy `VaciarCarro` lo vacía entero. Propuesta: que acepte un recurso y una cantidad. El cliente ya tiene las flechas por recurso, apagadas en el campamento (`src/ui/cargaDeSalida.ts`, `vaciable`).

Por decidir: ampliar `VaciarCarro` o una orden nueva.

### A.5 Ver la tropa de todos los que van en el ejército o en la convocatoria (decidido el 2026-12-20)

En un ejército o una convocatoria se ha de ver la tropa de **todos** sus integrantes, también la de los mercenarios de otros jugadores. Hoy al cliente no le llega la del mercenario ajeno que no tiene a la vista y sale «sin tropa». La moral, la experiencia y la formación de las escuadras del mercenario **no hacen falta**.

### A.6 Lo que el cliente calcula o suple a falta del dato del motor (aceptado el 2026-12-20)

Marcados en el cliente con `shortcut:`; cada uno se quita cuando el motor mande el dato.

| Qué | Hoy en el cliente | Lo que pide al motor |
|---|---|---|
| Planta de cada aldea en la batalla (`src/batalla/campo/aldea.ts`) | todas las aldeas de trigo de nivel 1 salen con la misma planta de plantilla | la planta de cada pueblo, con su semilla, en el ticket |
| Convocar con carga (`src/ui/convocatoria.ts`) | sin el balance no sabe lo que cabe; salir con las caravanas comerciales no es una sola operación (si una se rechaza, el ejército ya salió) | la capacidad de carga en la proyección; aceptar las comerciales y su carga en `partirConvocatoria` |
| Comida (`src/ui/raciones.ts`, `crecimientoPoblacion.ts`, `tipsPlaza.ts`) | la cobertura de cada bien cuenta entera, «dura» sale de lo comido el último minuto y los talleres «de comida» van puestos a mano | la cobertura de cada bien, la autonomía por alimento y por recurso, y qué talleres no notan la nutrición |
| Mercado (`src/ui/panelMercado.ts`) | que una ruta está «en edición» vive en el navegador | distinguir crear de editar una ruta |
| Resistencias (`src/ui/incidentes.ts`) | con dos a la vez solo conoce el borde de la última | el borde de cada resistencia |
| Cuenta atrás de la batalla (`src/main.ts`) | empieza cuando cada cliente recibe la asignación | un instante común del motor en la asignación |

### A.7 Mirado y fuera del motor

- **Seguir a alguien en el mapa** se queda en el cliente (decidido el 2026-12-20).
- **El alcance de asalto de los bandidos** ya llega en los datos (`radio_ataque_caravana`); es el cliente el que aún lo lleva a mano (`src/mundo3d/estado.ts`).

## Anexo B. Cambios del motor que salen de las pruebas de juego (2026-12-22)

Notas del autor de sus partidas, revisadas contra el código el 21 y 22 de diciembre. Como el anexo A, esperan aquí a que terminen los hilos de la auditoría. **Ninguno está implementado.** Los que ya estaban en el anexo A no se repiten (la mudanza y los mercenarios al fundar, A.2).

### B.1 Fallos

| Qué pasa hoy | Lo decidido |
|---|---|
| Quien crea una Facción yendo en ejército con su mercenario se queda con el mapa a oscuras: al cambiar de Facción (`ciudadania.rs`, `tras_cambiar_de_faccion`) la columna solo cambia con él si va solo | la columna cambia de Facción con su Líder aunque lleve a su mercenario |
| «No hay sitio libre para este edificio» al crear una vivienda en una plaza que solo necesita subir de nivel (`nivelGateAnclas`: las anclas nuevas de vivienda piden nivel 2) | la regla se queda; el texto del rechazo dice que hay que subir de nivel la plaza |
| Los campamentos de bandidos nacen sin mirar la distancia a los que ya hay: en 44 de 200 anillos de mercenarios nacieron dos montados, y al vencer a uno parece que sigue ahí | separación mínima de **5 u** entre campamentos de bandidos, sean del origen que sean. La reposición del anillo sigue siendo al instante |
| Las columnas no van más rápido por los caminos (`poner_ruta` no usa `factorCamino`), aunque `Movimiento_Ejercitos.md` §4.2 dice que sí | la ruta de una columna cuenta los caminos, como dice Mechanics |
| El premio de tropa al subir de rango un mercenario ofrece tropas que ya tiene, y aceptarlas falla (`tropas_de_premio_de`) | el premio no ofrece las que ya tiene |
| Al desconectarse el héroe, su mercenario se queda en el mundo con el ejército y el héroe no puede volver a él (`sale_del_mundo`) | salen juntos y vuelven juntos, con el ejército como estaba. Los mercenarios que tiene prestados a otro se quedan donde están |

### B.2 Datos

| Dato | Hoy | Nuevo |
|---|---|---|
| Coste de equipo de los honderos, por soldado | 1 arma de madera | **1 cuero básico** |
| Velocidad de los hacheros ligeros | 24 (media) | **30** (ligera) |

Las demás velocidades se quedan como están.

### B.3 Combinar ejércitos

Un ejército puede unirse a otro **de la misma Facción**, no solo una columna personal. Manda el **Líder del ejército que acepta**. Va al `proto/`.

### B.4 Comprar cabezas en la aldea ganadera

Se compran con oro, a **12 de oro** cada una (lo que vale un buey), y solo **hasta el pie de cría** (20 por corral), para que no sea oro convertido en carne y piel. Va al `proto/`.

### B.5 Protección de las avanzadas contra bandidos

Dentro del radio no aparecen bandidos ni pueden asaltar a una caravana. Protege **solo de los bandidos**, no de otros jugadores.

| Avanzada | Radio |
|---|---|
| Atalaya | **5 u** |
| Fuerte | **7 u** |
| Ciudadela | **10 u** |

**Deja de proteger** mientras la ocupan los rebeldes.

### B.6 Las rutas del reino en un solo sitio

Una consulta de solo lectura con todas las rutas activas de la Facción, que se pide **al abrir la pestaña** y no se envía siempre. La ven **el Rey y los cargos**.

### B.7 Traer de vuelta la escolta

Una orden que saca las tropas propias de la escolta de una caravana, esté donde esté, y las deja en la base del héroe al instante. Hoy `quitar_escolta` solo vale en el taller o esperando en su origen. **Bloqueada** con la caravana en batalla o mientras la asaltan. Va al `proto/`.

### B.8 Bandidos hasta el nivel 5 y armaduras como botín

**Niveles 4 y 5** (`CAMPAMENTOS_BANDIDOS.niveles` y `ORDEN_PUBLICO.saqueo.exteriores`; los tres primeros no cambian):

| Nivel | Poder | Hombres | Monedas por héroe | Madera y piedra por héroe (de cada una) | Roba a las caravanas |
|---|---|---|---|---|---|
| 4 | 240 | 68 | 150 | 14 | 35 % |
| 5 | 450 | 71 | 250 | 20 | 40 % |

- **Tropa en la batalla jugada:** nivel 4, dos escuadras de 25 lanceros de mimbre y una de 18 honderos; nivel 5, dos de 18 espadachines de bronce, una de 25 lanceros de mimbre y una de 10 honderos.
- **Dónde:** solo los de las plazas llegan al 4 y al 5. El anillo de los campamentos de mercenarios se queda en el 3 como máximo, para no castigar al jugador nuevo.
- **Cuándo:** el nivel 4 aparece desde la Era II y el 5 desde la Era III.
- **Descontento** (`nivelesPorNivelDePlaza`): una plaza de nivel 4 los saca de nivel 3 a 4, y una de nivel 5, de 4 a 5. Las de nivel 1 a 3, como hoy.

**Pieza de armadura** (`BOTIN_OBJETOS.bandidos`), desde el nivel 3. Una sola tirada por héroe, así que cae **una pieza como mucho**:

| Nivel del campamento | Tier 1 | Tier 2 | Tier 3 |
|---|---|---|---|
| 3 | 10 % | 4 % | 0,5 % |
| 4 | 15 % | 6 % | 1 % |
| 5 | 20 % | 8 % | 2 % |

- La pieza es al azar dentro del tier, de un peso que la clase del héroe pueda llevar.
- Cuenta como el resto de objetos: solo en las 8 primeras destrucciones de la ventana de 24 h.
- Los niveles 4 y 5 dan los planos con las mismas probabilidades que el 3.

**Con qué frecuencia sale cada nivel** (`peso`, el sorteo al nacer un campamento junto a una plaza):

| Nivel | 1 | 2 | 3 | 4 | 5 |
|---|---|---|---|---|---|
| Era I, y siempre en el anillo de mercenarios (como hoy) | 50 % | 30 % | 20 % | | |
| Desde la Era III, con los cinco activos | 40 % | 28 % | 18 % | 10 % | 4 % |

En la Era II, sin el 5 todavía, los mismos pesos entre los cuatro primeros.

Por concretar al implementar: la probabilidad de crisoles y medallas, el trigo y el intervalo entre saqueos de los niveles 4 y 5.

### B.9 La comisión cobrada en cada orden del Mercado

El autor quiere que la barra del contrato de una orden separe con otro color lo ya pagado de cada parte: el oro a su precio y la comisión (pedido el 2026-12-22 en la revisión del cliente). En las compras el cliente lo saca de lo apartado; en las **ventas** falta el dato: la orden no guarda la comisión que cobró.

El cambio: `OrdenMercado` acumula la comisión cobrada en cada toma (la diferencia entre `oro_movido` y `valor` en `servir`, `crates/comercio/src/mostrador.rs`). Viaja en el contrato solo para su Facción, como `apartado`, y va en la foto: suben `contrato` y el formato de foto. Cuando exista, el cliente pinta el segmento en las ventas (`shortcut:` en `src/ui/panelMercado.ts`).

Por decidir: una sola cifra o dos, la comisión de su propia Facción y la de otras (propuesta: dos).

### B.10 Mirado y sin cambio en el motor

- **Un carro asegurado por los bandidos está perdido** aunque la defensa gane la batalla jugada: es lo que significa asegurar. Con números, si la defensa gana no se pierde nada.
- **El tiempo que le queda a la Era** ya lo manda el motor (`era_minimo_hasta_ms`, `era_plazo_hasta_ms`); falta pintarlo en el cliente.
- **La moral 0 entra como 100** en las batallas del navegador: es del servidor de batallas (`BronzeAgeClient/servidor-batalla/batalla.ts`).
- **El aviso de saqueo no dice el nivel del campamento**: el hecho ya lo lleva; es texto del cliente.

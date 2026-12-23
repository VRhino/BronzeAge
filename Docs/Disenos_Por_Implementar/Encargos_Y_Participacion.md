# Encargos, Participación y crónica

> **Diseño cerrado con el autor el 2026-12-23. Sin implementar** (vive en `Docs/Disenos_Por_Implementar/` hasta que se implemente; ver su README). Entrada 103 de `Docs/Mecanicas a desarrollar.md`. Lo marcado **(propuesto)** es de quien lo escribe, para que las piezas encajen, y falta que el autor lo mire. Las cifras son placeholders por calibrar; no hay bloque `parametros` hasta implementarlo.

El tablón deja de sacar misiones automáticas. Quien tiene un cargo cuelga encargos concretos cuando los necesita, cualquiera los cumple y su nombre queda a la vista. Sustituye a las recurrentes de la plaza y de la Facción ([`Misiones_Recurrentes.md`](../Mechanics/Misiones_Recurrentes.md)). Las misiones únicas (H, A y F) siguen.

## 1. Un encargo

Dice qué, cuánto, dónde y hasta cuándo. Por ejemplo:

> **300 de piedra para la muralla.** Micenas, hasta el jueves. Tres personas, 100 cada una. Paga 100 monedas y 2 medallas de héroe por persona. Suma 10 de Participación. Lo pide el Maestro de Obras.

| Encargo | Quién lo cuelga | Se cumple cuando |
|---|---|---|
| Porte | Tesorero o Maestro de Caravanas | La carga llega a la ciudad indicada |
| Material | Maestro de Obras o Tesorero | Se entrega la cantidad en la obra o el almacén |
| Escolta | Maestro de Caravanas o General | La caravana llega contigo |
| Limpieza | General | Cae el campamento de bandidos marcado |
| Guarnición | General | Tu escuadra aguanta el tiempo pedido |
| Ataque | General, en guerra | Ganas al objetivo marcado |

- El **Gobernador** cuelga cualquiera. En el tablón de la **Facción** los cuelgan el Rey y el Embajador.
- Se cuelgan **en cualquier momento**, sin esperar a la semana siguiente.
- Los cumplen los residentes, también los Reclutas; los de la Facción, sus ciudadanos.

Detalles **(propuestos)**:

- Se acepta para reservar el puesto. Vence con el encargo.
- Un tablón tiene como mucho 14 abiertos a la vez, los huecos que hay hoy.
- La paga se aparta al colgarlo y lo que no se cobra vuelve. Se puede retirar mientras nadie lo haya aceptado.
- Un porte que saca carga del almacén pide ser Miembro, porque un Recluta no puede sacarla ([`Rangos_Y_Puerta_Abierta.md`](Rangos_Y_Puerta_Abierta.md)).
- Una avanzada, un pueblo o una aldea valen de obra y de sitio que guarnecer. Con las fronteras nuevas ([`Fronteras_Y_Vision.md`](Fronteras_Y_Vision.md)) son lo que mueve la línea: hay encargos que colgar también en paz.
- Cada encargo cumplido da 2 de experiencia a la Facción, lo de una diaria de hoy. Sin eso, quitar las automáticas la dejaría sin ella.

## 2. Qué paga

- **Participación**: 10 por encargo, a cada persona que lo cumple.
- **Monedas**: del fondo de la ciudad, que llena el impuesto de la forja. Diez vecinos que forjan una pieza de tier II al día dejan 1.000, diez pagas de 100.
- **Medallas y planos**: los pone el juego, con un cupo por ciudad que el Gobernador reparte entre los encargos.

| Nivel de la ciudad | Medallas de héroe al día | Medallas de unidad al día | Planos II a la semana | Planos III a la semana |
|---|---|---|---|---|
| 1 | 10 | 10 | 2 | 0 |
| 2 | 20 | 20 | 4 | 0 |
| 3 | 30 | 30 | 6 | 1 |
| 4 | 40 | 40 | 8 | 2 |
| 5 | 50 | 50 | 10 | 3 |

- El cupo es **de la ciudad**, no de cada jugador (el autor, 2026-12-23).
- Las medallas de héroe del tablón son solo las de 10 % ([`Experiencia_Y_Medallas.md`](Experiencia_Y_Medallas.md)). Las de unidad, las pequeñas **(propuesto)**.
- Los planos III salen desde la Era III. Los IV y V no salen del tablón.
- Cada héroe cobra como mucho 5 medallas de héroe al día del tablón, para que nadie las reparta entre amigos **(propuesto)**.
- El primer encargo que cumple un héroe cada día añade, aparte del cupo, lo que hoy da una diaria: un crisol, una medalla de tropa pequeña y una de héroe muy pequeña. Sin eso, quitar las diarias frenaría la forja **(propuesto)**.
- Lo que no se reparte del cupo no se acumula **(propuesto)**.
- El tablón de la Facción paga monedas del fondo de la capital, y no da medallas ni planos **(propuesto)**.

## 3. Que el tablón no se quede vacío

- El juego prepara **borradores** con lo que falta de verdad, «faltan 300 de piedra para la muralla», y se publican con un toque.
- Si una ciudad pasa **un día sin ninguno**, cuelga uno sola con lo que le falte. Paga solo Participación.

## 4. Participación

| Qué haces | Puntos |
|---|---|
| Cumplir un encargo | 10, como hoy una misión |
| Ganar una batalla o defender | 5, como hoy |
| Tener tropas en la guarnición | Hasta 5 al día con el cupo lleno; menos si está a medias |
| Que tus tropas guarnecidas o de escolta peleen sin ti | 5 por batalla, hasta 10 al día |
| Ayudar en un cerco | Los de su tablón (entrada 98) |

- La guarnición **siempre** da puntos, porque es defensa preventiva (el autor, 2026-12-23).
- La de avanzadas, pueblos y aldeas también, **dentro del mismo tope de 5** (el autor, 2026-12-23): con las fronteras nuevas, perderlos es perder tierra y vista.
- **Dejar material que nadie ha pedido no da nada.**

Detalles **(propuestos)**:

- La parte del cupo es la media del día, para que no baste con llenarlo a última hora. Los puntos se redondean hacia abajo.
- Una batalla que ya da `defensa` por la escolta cedida no se cuenta dos veces.

## 5. Crónica y relevo

- La crónica de la ciudad destaca cada semana a las **tres personas que más aportaron**.
- La Participación decide quién releva a un cargo ausente ([`Ciudad_Abandonada_Y_Relevo.md`](Ciudad_Abandonada_Y_Relevo.md) §2).
- No hay asamblea ni obra popular (descartadas por el autor, 2026-12-23).

## 6. Una regla cerrada que cambia

Desde el 2026-11-12 las misiones no dan planos ni crisoles, porque sería una forma de pasarlos entre jugadores. El motivo se mantiene: ahora los da el juego, con un cupo por ciudad, y no quien cuelga el encargo.

## 7. Qué cambia en el motor

- **Fuera las recurrentes**: el catálogo `MISIONES_RECURRENTES`, `elegir_tablon`, `fijar_catalogo_misiones`, la renovación diaria y semanal y la tabla `misionDiaria` como premio de una diaria.
- **Encargos**: colgar, aceptar, retirar y cobrar, con lo apartado del fondo y el cupo del día y de la semana. Los contadores de origen que ya existen (entregas, bandidos, victorias) se reutilizan con un objetivo concreto.
- **Un solo tablón** para esto y el del cerco (entrada 98): el mismo tipo con otro dueño.
- **Borradores**: de lo que espera cada obra, el almacén y las brechas.
- **Participación**: la guarnición del día, las batallas sin su héroe y la suma de la semana para la crónica.
- **F6** pide activar una política, que desaparece. Pasa a pedir la primera decisión de una ciudad ([`Decisiones_De_La_Ciudad.md`](Decisiones_De_La_Ciudad.md)) **(propuesto)**.
- **Contrato, foto y partida nueva.**

## 8. Fuera del motor

- **Cliente de jugador.** El tablón, colgar un encargo desde un borrador, el cupo del Gobernador y la crónica de la semana.
- **BotsBrain.** Que sus cargos cuelguen y que sus ciudadanos cumplan. Hoy siguen las recurrentes.
- **AdminClient.** Quitar lo que use de `fijar_catalogo_misiones`, que desaparece.

## 9. Cómo se sabrá que está hecho

- El encargo del ejemplo lo cumplen tres personas, cada una cobra lo suyo y la muralla tiene su piedra.
- Un Gobernador de una ciudad de nivel 2 no puede prometer más de 20 medallas de héroe en un día.
- Una ciudad sin cargos conectados tiene un encargo al día siguiente.
- Entregar 500 de madera que nadie pidió no suma nada.
- Con el cupo lleno todo el día, 5 puntos; con la mitad, 2.
- Tres batallas de tu guarnición sin ti en un día dan 10, no 15.

## 10. Por mirar

- **El fondo.** Una ciudad sin forja no tiene monedas para pagar. Hay que ver en la prueba si basta con Participación y medallas.
- **Planos.** Van justos a propósito. Los bandidos ya dan 5 o 6 planos II por semana a quien apura sus ocho victorias diarias.

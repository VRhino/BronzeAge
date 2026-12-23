# Tutorial con dos caminos y tablón del campamento

> **Diseño cerrado con el autor el 2026-12-23. Sin implementar** (vive en `Docs/Disenos_Por_Implementar/` hasta que se implemente; ver su README). Entrada 107 de `Docs/Mecanicas a desarrollar.md`. Lo marcado **(propuesto)** es de quien lo escribe, para que las piezas encajen, y falta que el autor lo mire. Las cifras son placeholders por calibrar; no hay bloque `parametros` hasta implementarlo.

En la prueba del 22 de noviembre muchos jugadores se fueron en la primera hora sin saber cómo fundar. El tutorial enseña jugando, en el mapa de verdad, y deja elegir entre unirse y fundar. **Unirse sale primero**, porque el juego quiere incentivar el juego en comunidad (el autor, 2026-12-23).

Va detrás de las demás piezas porque las enseña. Sustituye a la cadena «Tu primera plaza», H14 a H19 ([`Misiones.md`](../Mechanics/Misiones.md) §6).

## 1. Los seis capítulos

Cortos, con premio en cada uno, y se pueden saltar.

| Capítulo | Si te unes | Si fundas |
|---|---|---|
| 1. Tu primera batalla | Ganas a unos bandidos de nivel 1, con consejos en pantalla | Igual |
| 2. No vayas solo | Contratas a tu primer mercenario y repites: el botín se suma | Igual |
| 3. Elige casa | Entras en una Facción con la puerta abierta y viajas a su ciudad | Creas tu Facción y reúnes la caravana con tu mercenario: 116 de madera, 24 de piedra y 4 de trigo |
| 4. Tu ciudad come | Dejas trigo en el almacén y ves cuánto come tu ciudad | Fundas, levantas una aldea y una cantera, y eliges el trazado |
| 5. Tu primer encargo | Coges uno del tablón y lo cobras | Cuelgas uno para tu ciudad y lo cumples |
| 6. Ahí fuera hay gente | Inspeccionas una columna, escoltas una caravana o peleas con otro jugador | Lo mismo |

- **Elige casa** son dos cartas. La guía cambia según la que se elija.
- Se puede cambiar de carta hasta entrar en una Facción o fundar **(propuesto)**.
- Saquear un pueblo no está en el capítulo 6, porque inicia una guerra.
- El trazado es la decisión de nivel 1 ([`Decisiones_De_La_Ciudad.md`](Decisiones_De_La_Ciudad.md)).
- Los premios son los de la cadena de hoy, repartidos por capítulo **(propuesto)**.

El capítulo 2 es el que más cambia: con un mercenario se gana el doble de madera, y la caravana sale en una media hora. La guía de hoy no lo dice.

## 2. El tablón del campamento de mercenarios

Vale para el nuevo y para quien perdió su ciudad. **Todo lleva a unirse a una Facción o a fundar la propia** (el autor, 2026-12-23). Enseña primero las Facciones que buscan gente (§3) y debajo tres encargos, una vez cada uno **(propuesto: cuáles y su paga)**:

| Encargo | Qué pide | Adónde lleva |
|---|---|---|
| No vayas solo | Ganar a unos bandidos con un mercenario contratado | A tener botín para fundar o para llegar con algo |
| Conoce una ciudad | Visitar una con la puerta abierta | A unirse, con el botón delante |
| Prepara tu caravana | Reunir 116 de madera, 24 de piedra y 4 de trigo | A fundar la tuya |

Pagan monedas. Hechos los tres, el tablón solo enseña las dos salidas: unirse o fundar.

## 3. Las Facciones que buscan gente

- Salen las que tienen sitio y no tienen la puerta cerrada ([`Rangos_Y_Puerta_Abierta.md`](Rangos_Y_Puerta_Abierta.md) §2), con cuánta gente se conectó hoy, dónde está su ciudad y qué buscan.
- Van primero las pequeñas, para no engordar siempre a la misma.
- Las de bots no salen: un jugador no puede entrar en ellas.
- Si no hay ninguna cerca, el juego propone fundar.
- «Qué buscan» es una frase que escribe el Rey **(propuesto)**.

## 4. Qué cambia en el motor

- **Cadena nueva** de misiones de héroe con dos ramas, y la elección guardada en el héroe.
- **Contadores** que hoy no existen: inspeccionar una columna, dejar trigo en el almacén, colgar y cobrar un encargo, y visitar una ciudad.
- **`conPlaza`** deja de hacer falta: quien se une va por su rama.
- **Tablón del campamento** en el ámbito `CAMPAMENTO`, con las Facciones y los tres encargos de cada héroe.
- **Conectados hoy** por Facción, de la última conexión que pide la entrada 101.
- **Contrato, foto y partida nueva.**

## 5. Fuera del motor

- **Cliente de jugador.** Es casi todo suyo: las dos cartas, los consejos de la primera batalla y la guía por capítulos.
- **BotsBrain.** Qué rama eligen sus bots, si siguen la cadena.

## 6. Cómo se sabrá que está hecho

- Un jugador nuevo que elige unirse vive en una ciudad ajena y cobra un encargo sin salir de la guía.
- Uno que elige fundar tiene su ciudad con una aldea y una cantera.
- Quien cambia de carta sigue por la otra rama y no cobra dos veces.
- Quien pierde su última ciudad ve en el campamento las dos salidas.
- La herramienta de medidas (`scripts/medidas.mjs`) dice en qué capítulo se para cada uno, y ninguno pierde a más de 1 de cada 4.

## 7. Por mirar

- **La primera batalla.** Los mapas de bandidos de nivel 1 y sus consejos se diseñan aparte, con las batallas del navegador.

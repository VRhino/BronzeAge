# Experiencia por rival y medallas de tiempo

> **Diseño cerrado con el autor el 2026-12-23. Sin implementar** (vive en `Docs/Disenos_Por_Implementar/` hasta que se implemente; ver su README). Entrada 104 de `Docs/Mecanicas a desarrollar.md`. Lo marcado **(propuesto)** es de quien lo escribe, para que las piezas encajen, y falta que el autor lo mire. Las cifras son placeholders por calibrar; no hay bloque `parametros` hasta implementarlo.

Hoy ganar da lo mismo contra cualquier rival, así que lo más rentable es repetir el más fácil. Y una medalla da un porcentaje del nivel, que a niveles altos vale más que pelear ([`Heroe_Y_Tropa.md`](../Mechanics/Heroe_Y_Tropa.md) §4.3).

## 1. Experiencia del héroe

| Rival | Bandidos 1 | Bandidos 2 | Bandidos 3 | Bandidos 4 | Bandidos 5 | Otros jugadores |
|---|---|---|---|---|---|---|
| Ganar | 3 | 4 | 6 | 9 | 12 | 12 |
| Perder | 1 | 1 | 1 | 1 | 1 | 1 |

Hoy son 4 y 2 contra todos. La curva de niveles no cambia. Así quedan los días hasta el nivel 25, donde el Liderazgo llega a su tope, sin contar medallas y peleando contra el nivel que cada uno puede ganar:

| Victorias al día | Hoy | Con la tabla |
|---|---|---|
| 3 | 157 | 96 |
| 5 | 94 | 58 |
| 8 | 59 | 36 |

Detalles **(propuestos)**:

- La tabla vale para las batallas jugadas. En las que se resuelven con números, donde hoy se da la cuarta parte (1 y 0,5), se da la cuarta parte de la tabla.
- Contra los rebeldes se queda en 4 al ganar y 1 al perder.
- Las escuadras siguen con sus 4 y 2.

## 2. Medallas de héroe

Dan más experiencia de batalla durante **dos horas**, contra bandidos y contra jugadores. Los cuatro tamaños de hoy se quedan:

| Medalla de héroe | Hoy, del nivel | Con el cambio |
|---|---|---|
| Muy pequeña | 5 % | +10 % |
| Pequeña | 10 % | +20 % |
| Mediana | 25 % | +35 % |
| Grande | 50 % | +50 % |

- El tablón da solo las de 10 % ([`Encargos_Y_Participacion.md`](Encargos_Y_Participacion.md) §2). Las otras salen de donde hoy.
- Se guarda y se gasta cuando uno quiera, y el reloj solo corre con el jugador conectado **(propuesto)**.
- Solo una activa a la vez **(propuesto)**.
- Las medallas de tropa siguen dando su experiencia fija a una escuadra **(propuesto)**.

## 3. Qué cambia en el motor

- **`experienciaUnityPorVictoria` y `experienciaUnityPorDerrota`** se separan: la del héroe, por rival; la de la escuadra, como hoy.
- **Efecto con tiempo** en el héroe: porcentaje y lo que le queda, que solo baja conectado. `experienciaHeroePct` cambia de significado.
- **Contrato, foto y partida nueva.**

## 4. Fuera del motor

- **Cliente de jugador.** La experiencia de cada rival antes de atacar, la medalla activa con su tiempo y el texto nuevo de las medallas.
- **Conquest.** La experiencia ya la pone el motor. Solo cambian los textos.

## 5. Cómo se sabrá que está hecho

- Ganar a un campamento de nivel 5 da 12, y a uno de nivel 1, 3. Perder da 1 en los dos.
- Con una medalla grande activa, esa victoria da 18.
- Dos horas de juego en tres días gastan la medalla. Desconectado no baja.

## 6. Por mirar

- Media hora de juego son unas ocho batallas: una medalla de 10 % no llega a una victoria más. Hay que ver si hace ilusión.

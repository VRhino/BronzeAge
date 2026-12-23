# Ciudad abandonada y relevo de cargos

> **Diseño cerrado con el autor el 2026-12-23. Sin implementar** (vive en `Docs/Disenos_Por_Implementar/` hasta que se implemente; ver su README). Entrada 101 de `Docs/Mecanicas a desarrollar.md`. Lo marcado **(propuesto)** es de quien lo escribe, para que las piezas encajen, y falta que el autor lo mire. Las cifras son placeholders por calibrar; no hay bloque `parametros` hasta implementarlo.

Una ciudad sin nadie se pierde en unas dos semanas y deja libre su sitio. Antes, el relevo intenta salvarla.

Hoy no ocurre. En una simulación de 120 días sin órdenes, con el motor real, ninguna ciudad llegó a ruinas: la leñera paga sola el mantenimiento del nivel 1, y una ciudad tomada por los rebeldes deja de pagarlo ([`Orden_Publico.md`](../Mechanics/Orden_Publico.md) §10.2). Además, un Gobernador que no vuelve sigue siendo Gobernador.

## 1. El reloj

| Cuándo | Qué pasa |
|---|---|
| 5 días sin conectarse el Gobernador | Pierde el cargo (§2) |
| 10 días sin conectarse nadie de la Facción | Cada ciudad suya pierde un nivel, y otro cada día. Al perder el nivel 1 cae en ruinas |
| 7 días tomada por los rebeldes | Cae en ruinas si nadie la recupera ni la conquista |

- Los días son de reloj de mundo, que se congela con el servidor apagado ([`Reloj_Y_Eventos.md`](../Mechanics/Reloj_Y_Eventos.md) §10): una parada no acerca a nadie a la ruina.
- El primer nivel se pierde al cumplirse los 10 días: una ciudad de nivel 1 cae ese día y una de nivel 5, cuatro después **(propuesto)**.
- En cuanto se conecta alguien de la Facción, la cuenta se para y vuelve a cero. Los niveles perdidos no vuelven solos **(propuesto)**.
- Bajan el nivel alcanzado y el operativo, como al arrasar ([`Cerco_Arrasar_Y_Tablon.md`](Cerco_Arrasar_Y_Tablon.md) §1.3), pero sin dañar edificios ni muralla **(propuesto)**.
- La ruina es la de siempre: `Economia_Construccion.md` §10.4.
- Una ciudad tomada de una Facción abandonada sigue los dos relojes, y manda el que llegue antes **(propuesto)**.

## 2. El relevo

- El cargo de Gobernador pasa al **Miembro de la ciudad con más Participación** en ella. Un Recluta no lo hereda ([`Rangos_Y_Puerta_Abierta.md`](Rangos_Y_Puerta_Abierta.md)).
- Tiene que haberse conectado en los últimos 5 días. A igual Participación, quien lleva más tiempo en la Facción **(propuesto)**.
- Si no hay nadie que cumpla, el cargo queda vacante.
- El Rey puede cambiarlo después, como hoy.
- Los otros cuatro cargos de la ciudad siguen la misma regla **(propuesto)**.

## 3. La tierra

Con las fronteras nuevas ([`Fronteras_Y_Vision.md`](Fronteras_Y_Vision.md)), una ciudad abandonada o tomada deja de empujar: conserva sus 15 u y nada más hasta que alguien vuelva o la recupere **(propuesto)**. Es la misma regla que ya vale para un pueblo ocupado, «lo que no funciona no empuja», y evita que una ciudad muerta bloquee dos semanas la tierra de sus vecinos. En ruinas la suelta toda.

## 4. Qué cambia en el motor

- **Última conexión de cada héroe**: `Presencia` guarda hoy si está fuera, no desde cuándo. Hay que guardarlo, y también lo usan los umbrales de tecnología ([`Umbrales_De_Tecnologia.md`](Umbrales_De_Tecnologia.md)).
- **Citas** nuevas: relevo, pérdida de nivel y ruina de una tomada.
- **Bajar de nivel**: lo mismo que pide arrasar (entrada 98). Se hace una vez.
- **Ruina** con dos motivos nuevos, abandonada y tomada. Hoy «una plaza tomada no llega a ruinas» es regla.
- **Hechos**: el relevo, con quién sale y quién entra; el aviso de abandono a la Facción; y el motivo de la ruina en la crónica.
- **Contrato, foto y partida nueva.**

| Parámetro | Valor |
|---|---|
| Relevo del Gobernador | 5 días |
| Abandono de la Facción | 10 días, y un nivel al día |
| Ruina de una tomada | 7 días |

## 5. Fuera del motor

- **Cliente de jugador.** Los días que faltan, a la vista de la Facción; y quién heredó el cargo.
- **BotsBrain.** Nada mientras sus bots se conecten como hoy. Una Facción de bots apagada se abandona como cualquiera.

## 6. Cómo se sabrá que está hecho

- Sin conexiones durante 15 días, una Facción con una ciudad de cada nivel se queda sin ninguna, cada una en su día.
- Una conexión el día 12 para la cuenta, y la ciudad se queda en el nivel que tenga.
- El Gobernador ausente deja paso al Miembro con más Participación, nunca a un Recluta.
- Una ciudad tomada cae en ruinas al séptimo día. Retomada el sexto, no.
- El servidor apagado una semana no cambia nada.

## 7. Por mirar

- **El Rey ausente.** Solo él nombra Gobernador, y hoy conserva el trono aunque no vuelva. El autor ha decidido el relevo de los cargos de la ciudad; el del Rey está sin decidir.

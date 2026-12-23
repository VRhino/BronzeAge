# Pagar una orden con lo que la ciudad busca

> **Diseño cerrado con el autor el 2026-12-23. Sin implementar** (vive en `Docs/Disenos_Por_Implementar/` hasta que se implemente; ver su README). Entrada 106 de `Docs/Mecanicas a desarrollar.md`. Lo marcado **(propuesto)** es de quien lo escribe, para que las piezas encajen, y falta que el autor lo mire. Las cifras son placeholders por calibrar; no hay bloque `parametros` hasta implementarlo.

Compras lo que una ciudad vende y pagas con lo que esa misma ciudad compra. El precio de cada orden pone la equivalencia en oro. Con eso el **trueque sobra y se quita**, y cada herramienta tiene su sitio:

| Herramienta | Para qué |
|---|---|
| Órdenes de mercado | Comerciar con otras Facciones |
| Rutas propias | Mover bienes entre ciudades de la misma Facción |

Parte de [`Comercio_Caravanas.md`](../Mechanics/Comercio_Caravanas.md) §8.

## 1. La cuenta

Un ejemplo, con la comisión del 8 % entre Facciones:

| Paso | Cuenta |
|---|---|
| Micenas vende madera a 2 de oro y compra cobre a 5 | Son sus dos órdenes, ya puestas |
| Llegas con 40 de cobre | 40 × 5 = 200 de valor |
| Se descuenta la comisión, una sola vez | 200 − 16 = 184 |
| Te llevas madera | 184 ÷ 2 = 92 |

No se mueve oro. Hoy se puede hacer algo parecido en dos pasos, si Micenas tiene oro, pero se paga la comisión dos veces y salen 85 de madera.

- Si tu carga vale menos que lo que quieres, **pones el resto en oro**.
- Vale igual **en persona y con una caravana con encargo**.

Detalles **(propuestos)**:

- Las dos órdenes avanzan lo servido: en el ejemplo, 40 de la compra de cobre y 92 de la venta de madera. El oro que la compra tenía apartado para esos 40 vuelve al almacén.
- La cantidad se recorta a lo que queda en cada orden, a lo que cabe en tu carro y a lo que cabe en el almacén de la ciudad. La madera se redondea hacia abajo.
- La parte pagada en oro lleva la comisión de hoy del mostrador.
- Lo que acuña el comercio entre Facciones sigue las reglas de hoy (§3.5), con cada mercancía en su sentido.
- Dentro de la misma Facción vale también, con su tasa de siempre.

## 2. Las órdenes

- **«A cambio».** Una ciudad sin oro puede poner una orden de compra que no aparta oro y solo se paga con lo que ella vende. No ocupa espacio de comercio de oro **(propuesto)**.
- **Duran tres días**, y siete como máximo. Hoy, 200 minutos: entre bots caducaron 197 de 200.

## 3. Reputación

El primer trato del día entre dos Facciones da **+3 a cada una**. Sustituye al +5 del trueque cumplido y al −8 del vencido. Da también la experiencia que daba el trueque, 2 a cada Facción **(propuesto)**. El prestigio por comercio no cambia: ya sale de las órdenes, por cantidad.

## 4. Qué cambia en el motor

- **Fuera el trueque**: proponer, contestar, retirar, el reparto automático de caravanas, su entrega, su caducidad y su reputación, con los bloques que solo usa él.
- **El mostrador** y el paso de una caravana con encargo por una ciudad ajena aceptan dos órdenes a la vez y un resto en oro.
- **Orden «a cambio»**, y la duración como dato de la orden.
- **Primer trato del día** por pareja de Facciones.
- **F7 y F8** piden trueques. Pasan a pedir tratos con otra Facción, 1 y 5 **(propuesto)**.
- **Contrato, foto y partida nueva.**

| Parámetro | Valor |
|---|---|
| Duración de una orden | 3 días; 7 como máximo |
| Reputación del primer trato del día | +3 a cada Facción |

## 5. Fuera del motor

- **Cliente de jugador.** En el mostrador, elegir con qué pagas y ver la cuenta antes de cerrar. Fuera la ventana de trueques, que se rediseñó este mes.
- **BotsBrain.** Hoy proponen trueques: pasan a las órdenes, también «a cambio».
- **Conquest.** Quitar el trueque.

## 6. Cómo se sabrá que está hecho

- El ejemplo da 92 de madera, Micenas conserva todo su oro y las dos órdenes bajan lo servido.
- Con 20 de cobre y ganas de 92 de madera, el resto se paga en oro.
- Una ciudad con 0 de oro consigue cobre con una orden «a cambio».
- Una caravana con encargo hace el mismo trato sin héroe.
- Diez tratos en un día entre las mismas dos Facciones dan +3, no +30.
- No queda ninguna orden, hecho ni parámetro de trueque.

## 7. Por mirar

- **Tratos de una unidad.** Un trato mínimo cada día daría +3 gratis, y la reputación solo baja 2,88 al día. Puede hacer falta una cantidad mínima.

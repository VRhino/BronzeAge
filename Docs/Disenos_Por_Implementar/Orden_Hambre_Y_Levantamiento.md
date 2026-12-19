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

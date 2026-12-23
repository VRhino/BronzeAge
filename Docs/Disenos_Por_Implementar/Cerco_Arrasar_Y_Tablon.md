# El cerco, segunda parte: arrasar, reconquista, turno, tablón y ataques sin guerra

> **Diseño cerrado con el autor el 2026-12-23. Sin implementar** (vive en `Docs/Disenos_Por_Implementar/` hasta que se implemente; ver su README). Entrada 98 de `Docs/Mecanicas a desarrollar.md`. Lo marcado **(propuesto)** es de quien lo escribe, para que las piezas encajen, y falta que el autor lo mire. Las cifras son placeholders por calibrar; no hay bloque `parametros` hasta implementarlo.

Es la primera tanda del rediseño del 2026-12-23, la que se nota en la próxima prueba del cerco. Parte de [`Cerco.md`](../Mechanics/Cerco.md), que ya está en el motor.

| Pieza | Qué cambia |
|---|---|
| Arrasar | Sustituye a saquear como final del cerco |
| Reconquista | Quien pierde una ciudad la puede cercar con ventaja durante 7 días |
| Turno | La espera suma sin tope |
| Tablón del cerco | El campamento tiene encargos y una clasificación de quién ayuda |
| Ataques sin guerra | Atacar a un jugador ya no declara la guerra; atacar algo de su Facción, sí |

## 1. Arrasar

### 1.1 Los finales

Al ganar el asalto se elige entre **quedársela**, **arrasarla** o, si es la capital, hacerla **vasalla**. Saquearla desaparece. Quién elige, el plazo y qué pasa sin respuesta (quedársela) no cambian.

Arrasar sirve para frenar a una Facción enemiga sin tomar su ciudad.

### 1.2 Cuánto baja

| Nivel de la ciudad | Queda en |
|---|---|
| 5 | 3 |
| 4 | 2 |
| 3 | 2 |
| 2 | 1 |
| 1 | Ruinas |

El autor decidió «de 1 a 2 niveles» y que la de nivel 1 quede en ruinas. El reparto por nivel es **(propuesto)**.

### 1.3 Qué le pasa a la ciudad que sobrevive

En este orden, para que un Tesoro destruido no deje de proteger antes de tiempo:

1. **Oro.** El saqueo del oro de hoy (`Combate.md` §8.1), igual que al quedársela. Los demás recursos no se tocan, al revés que en el saqueo de hoy **(propuesto)**.
2. **Nivel.** Bajan el nivel alcanzado y el operativo. La obra de ascenso en curso se pierde.
3. **Edificios.** Todos quedan dañados. Quedan en pie el Centro Urbano, las viviendas, las granjas, las leñeras, los almacenes y los graneros **(propuesto)**. Repararlos cuesta y tarda la mitad de **todo lo invertido, mejoras incluidas** (el autor, 2026-12-23): la reparación de hoy cobra solo la mitad del edificio básico y devuelve gratis su nivel interno (`Economia_Construccion.md` §8), así que un Palacio de nivel 3 se rehace con 300 de madera, 200 de piedra y 50 de oro. Tras una conquista sigue la regla de hoy.
4. **Muralla.** Todos los recintos caen y se levantan de nuevo a mitad de coste y de tiempo (el autor, 2026-12-23).
5. **Población.** Se va la que no cabe en el techo del nivel nuevo **(propuesto)**.
6. **Mantenimiento.** El medidor vuelve a 100 y no cobra durante un día **(propuesto)**.

La razón de dejar en pie la leñera y la comida: sin ellas la ciudad no paga su mantenimiento y acaba sola en ruinas, y eso solo debe pasarle a la de nivel 1.

- Un edificio que pide un nivel perdido no se repara hasta recuperarlo. Vale también para su nivel interno.
- El dueño, los cargos, los residentes, los pueblos y las avanzadas siguen igual. Lo que pase del cupo del nivel nuevo se queda, pero no se puede añadir más.
- La zona no se encoge.
- Una ciudad tomada por los rebeldes también se puede arrasar, y sigue tomada.

### 1.4 La ciudad de nivel 1

Se saquea su oro y cae en ruinas con las reglas de siempre (`Economia_Construccion.md` §10.4, `Heroe_Y_Tropa.md`):

- Sus residentes pasan a la plaza más cercana de su Facción o, si no queda ninguna, al campamento de mercenarios más cercano.
- Los héroes de dentro salen al mapa con su columna, su carro y sus víveres.
- Si era la última plaza de la Facción, queda derrotada por quien la arrasó **(propuesto)**. Hoy una ruina no deja ganador.
- Los demás cercos sobre ella se levantan sin castigo.

**Lo que protege al que empieza** ya existe: un día de protección al fundar y 48 horas de aviso del cerco. Nadie pierde su ciudad antes del tercer día. Si la prueba enseña que los fuertes borran a los nuevos, se alarga la protección.

### 1.5 Qué se lleva quien arrasa

El oro del punto 1 y el almacén del campamento, que vuelve a sus carros. No da prestigio ni experiencia de Facción, como hoy el saqueo **(propuesto)**.

### 1.6 El descanso

Una ciudad arrasada descansa **7 días y frena a cualquiera**, pese lo que pese **(propuesto)**. El descanso de hoy, 3 días y solo para quien pesa igual o menos, dejaría llevar una ciudad de nivel 5 a nivel 1 en una semana.

### 1.7 Lo que cuesta

El freno está en los edificios y la muralla más que en el ascenso: cuantos más tiene la ciudad, más hay que reparar (el autor, 2026-12-23). La tabla cuenta una ciudad con un edificio de cada tipo, mejorado al máximo de su nivel, y la muralla entera (75, 96, 110 y 120 celdas en los niveles 2 a 5; el anillo medido en una ciudad de 150 edificios es de 96, los demás son estimaciones).

| Arrasada | Subir de nivel | Edificios | Muralla | Total | Como antes en | El cerco costó |
|---|---|---|---|---|---|---|
| De 5 a 3 | 7.500 madera, 7.500 piedra, 3.500 oro, 150 bronce y 1.000 de vino, cerveza, aceite y aceite de sésamo | 7.300 madera, 7.100 piedra, 1.900 oro, 190 bronce, 60 hierro | 3.200 madera, 4.300 piedra, 5.500 oro | 18.000 madera, 18.900 piedra, 10.900 oro, 340 bronce | 12 días | 3.750 madera, 1.500 oro |
| De 4 a 2 | 3.700 madera, 3.500 piedra, 1.400 oro, 250 bronce | 7.300 madera, 7.100 piedra, 1.900 oro, 190 bronce, 60 hierro | 2.900 madera, 3.900 piedra, 5.000 oro | 14.000 madera, 14.600 piedra, 8.400 oro, 440 bronce | 9,5 días | 3.000 madera, 1.200 oro |
| De 3 a 2 | 1.200 madera, 1.000 piedra, 400 oro, 100 bronce | 4.600 madera, 3.200 piedra, 500 oro, 40 bronce | 1.700 madera, 1.800 piedra, 1.400 oro | 7.500 madera, 6.100 piedra, 2.300 oro, 140 bronce | 3,5 días | 2.250 madera, 900 oro |
| De 2 a 1 | 600 madera, 400 piedra, 150 oro | 1.200 madera, 500 piedra | 900 madera, 100 piedra, 200 oro | 2.700 madera, 1.000 piedra, 340 oro | 10 h | 1.500 madera, 600 oro |
| De 1 a ruinas | Fundar otra: 116 madera, 24 piedra, 4 trigo | | | | Empezar de cero | 750 madera, 300 oro |

- El bronce y el hierro son lingotes.
- Repetir un edificio suma: otra Armería de nivel 3 son 340 de madera y 165 de piedra.
- El plazo lo marca el Palacio: volver al nivel interno 3 son 9 días de obra, y el nivel 5 de la ciudad lo exige.

## 2. Reconquista

Quien pierde una ciudad porque otra Facción **se la queda** tiene 7 días para plantarle un cerco con ventaja:

- Cuesta la mitad de `costePorNivel`.
- Va el primero en el turno, por delante del peso y sin que lo frene el descanso.
- No pide `prestigioMinimo` **(propuesto)**: el prestigio nunca baja, pero una Facción pequeña puede no haber llegado y el derecho no le serviría.

El autor decidió los 7 días, la mitad de precio y el primer puesto en el turno. Los detalles que siguen son **(propuestos)**.

Cuenta el momento de plantar, no el del asalto. Como toda ciudad conquistada tiene un día de protección, quedan 6 días útiles.

- El derecho es de la última Facción que la perdió. Si vuelve a cambiar de manos, pasa a la nueva perdedora.
- No lo da una anexión, una fusión, un levantamiento ni una ruina.
- Va primero aunque haya roto un lazo con quien se la quitó (`lazoRotoMinutos`).
- Si entre medias otra Facción arrasa la ciudad, el descanso de 7 días también frena a quien reconquista. El plazo no se alarga.
- Se gasta al plantar. Si pierde ese asalto, vale el veto de siempre.

### 2.1 La espera ya no tiene tope

El peso en el turno sigue siendo el prestigio corregido por la reputación, y cada día entero esperando suma `esperaPorDia`. Desaparece `esperaMaxima` (decidido por el autor el 2026-12-23): con él, quien pesaba menos de la mitad que otro iba siempre detrás, por mucho que esperara.

| El rival pesa | Le adelantas tras esperar |
|---|---|
| El doble | 4 días |
| El triple | 8 días |
| Cinco veces más | 16 días |

La cuenta es contra un rival que acaba de llegar al turno, y a igual peso pasa quien plantó antes; si él también espera, su peso crece igual. Esperar cuesta trigo cada día, y un campamento 24 horas sin víveres se levanta. El descanso y el lazo roto siguen mandando sobre la espera.

## 3. El tablón del cerco

### 3.1 Los encargos que salen solos

El campamento tiene tablón desde que se planta. Los encargos automáticos **no se aceptan**: cada acción que ayuda suma en el momento. Las cifras y los límites son **(propuestos)**.

| Encargo | Qué suma | Participación |
|---|---|---|
| Abastecer | Cada 200 de trigo que un héroe deposita, sumando varias veces | 10 |
| Materiales | Cada 100 de madera o piedra, mientras hagan falta para la próxima brecha o la próxima ampliación del almacén | 10 |
| Escoltar | Llegar al campamento en un ejército que trae una caravana adjunta, o 200 o más de carga que allí hace falta, sin ser su Líder. Una vez al día por héroe | 10 |
| Cortar convoyes | Ganar a una caravana que va a la ciudad cercada o sale de ella, o a una columna enemiga dentro de su zona. El mismo rival cuenta una vez al día | 15 |
| Rechazar una salida | Defender el campamento y ganar | 10 |
| Acudir al asalto | Estar dentro del campamento a la hora, aunque no quede sitio para combatir (15 por bando). En una de nivel 5, cada uno de los dos días | 20 |

Con 1.500 de trigo comen dos días 4 héroes con 85 soldados: son ocho entregas.

- Lo que no cabe en el almacén no suma, porque se queda en el carro.
- Los 5 puntos de cualquier batalla ganada (`Participacion.md`) siguen igual y van aparte. La clasificación solo cuenta los del tablón.
- Los puntos se apuntan en la plaza donde reside cada héroe, como toda batalla ganada. Quien no reside en ninguna sale en la clasificación y no gana Participación.
- Un mercenario no suma, como en todo lo demás.

### 3.2 Los encargos del mando

El Rey, un General o quien plantó cuelgan los suyos en cualquier momento: uno de los tipos de arriba con un objetivo concreto, un plazo y un texto. Por ejemplo, «corta la caravana del norte». Hasta tres a la vez **(propuesto)**.

En esta tanda pagan solo Participación, la misma que su tipo, y se suma a la automática. Las monedas, las medallas y los planos llegan con el cupo de los encargos de la plaza, que es otra tanda.

### 3.3 La clasificación

El tablón enseña a cada héroe con lo que ha hecho y sus puntos, de más a menos. La ven la Facción atacante y quien está dentro del campamento **(propuesto)**. Al acabar el cerco, la crónica de la atacante cuenta el resultado con los tres primeros.

### 3.4 La ciudad cercada

Su tablón tiene lo equivalente mientras dure el cerco **(propuesto)**: traer trigo, dejar materiales para cerrar brechas, ganar una salida y estar dentro a la hora del asalto. Con los mismos puntos y su propia clasificación, que solo ve la Facción defensora.

## 4. Atacar a jugadores sin guerra

Lo que es de un jugador no inicia una guerra. Lo que es de una plaza o de la Facción, sí.

| Objetivo de una Facción neutral | Guerra |
|---|---|
| Una columna personal, o un ejército sin caravanas adjuntas | No |
| Un ejército con caravanas adjuntas o con la de Fundación | Sí, con confirmación |
| Una caravana, un pueblo, una aldea o una avanzada | Sí, con confirmación |
| Una ciudad, al plantar el cerco | Sí, con confirmación |

- **Coste.** Cada ataque sin guerra quita 2 de reputación a la Facción que ataca. Se cobra al abrirse la batalla, gane o pierda **(propuesto)**. La reputación recupera 2,88 al día, así que uno suelto se olvida.
- **Aliados.** Atacar a un jugador de una Facción aliada sigue siendo traición, con su confirmación y su castigo.
- **Vasallaje.** Entre señora y vasalla sigue prohibido.
- **Sin Facción.** Atacar a un héroe sin Facción no cuesta reputación, como hoy.
- **Lo demás no cambia:** la protección junto a los campamentos de mercenarios, personal contra personal y ejército contra ejército, el medio carro del que pierde, y las monedas con su tope por pareja de Facciones.
- **El acuerdo comercial** entre las dos sigue en pie **(propuesto)**.

Con los rangos de Facción, que son otra tanda, un Recluta no podrá atacar nada que inicie una guerra. Hasta entonces puede cualquier ciudadano, como hoy.

## 5. Qué cambia en el motor

- **`ElegirFinDeCerco`**: `FIN_ARRASARLA` sustituye a `FIN_SAQUEARLA`. `opciones_de_fin` cambia el saqueo por el nivel en que quedaría la ciudad, y mantiene el oro.
- **Bajar de nivel** es nuevo: `nivel` nunca baja hoy (invariante de `Economia_Construccion.md` §15). Hay que revisar los contadores de tecnología que miran cuántas plazas hay de un nivel, el cupo de nivel de la Facción y los cultivos que dependen de él.
- **Reparar lo arrasado** cobra también las mejoras (hoy `obras.rs` cobra solo `costo`), sin cambiar la reparación tras una conquista.
- **Ruina por arrasar**: la misma cascada que la de mantenimiento, con otro motivo y con ganador.
- **Reconquista** por ciudad: Facción y hasta cuándo.
- **Turno**: fuera `CERCO.esperaMaxima` y su recorte en el peso.
- **Tablón del cerco**, en el campamento y en la ciudad cercada: puntos por héroe y tipo, restos de lo depositado, ayudas del día y encargos del mando, con sus órdenes de colgar y quitar.
- **`comprobar_agresion`** distingue la columna sin caravanas. `REPUTACION` gana `penalizacionAtaqueSinGuerra`.
- **Hechos**: `cerco.arrasada` sustituye a `cerco.saqueo`; nuevos para la ayuda apuntada y el encargo del mando. `cerco.acabado` lleva un motivo nuevo para arrasar y los tres primeros.
- **Contrato, foto y partida nueva.**

| Parámetro | Valor |
|---|---|
| Niveles que baja al arrasar, del 1 al 5 | ruinas, 1, 1, 2, 2 |
| Descanso tras arrasar | 7 días |
| Plazo de la reconquista | 7 días |
| Coste de la reconquista | ×0,5 |
| Reparar lo arrasado | ×0,5 del coste y del tiempo, mejoras y muralla incluidas |
| Reputación por ataque sin guerra | −2 |
| Puntos y cantidades del tablón | los de §3.1 |

## 6. Fuera del motor

- **Cliente de jugador.** La carta de arrasar en lugar de la de saquear, con el nivel en que queda y el aviso de ruinas en la de nivel 1; el tablón y la clasificación en el campamento; la ventaja de la reconquista al plantar; y, al atacar una columna neutral, lo que cuesta en reputación en vez del aviso de guerra.
- **BotsBrain.** Elegir entre quedársela y arrasar, y no atacar columnas neutrales sin mirar su reputación.
- **Conquest.** Nada nuevo en la batalla.

## 7. Cómo se sabrá que está hecho

- Arrasar una ciudad de cada nivel la deja en el que dice §1.2, y la de nivel 1 desaparece con sus residentes reubicados.
- Reparar un Palacio de nivel interno 3 tras arrasar cobra la mitad de lo que costaron los tres niveles; tras una conquista, lo de hoy.
- Una ciudad arrasada a la que nadie da órdenes no cae en ruinas en 30 días.
- Arrasada, nadie la asalta durante 7 días, tampoco quien pesa más.
- Quien estaba en el campamento a la hora suma aunque el bando estuviera lleno.
- Quien la perdió la cerca a mitad de precio y asalta antes que uno de más peso. Al octavo día, no.
- Con el triple de peso enfrente, un cerco que lleva 9 días esperando se lleva el turno.
- Depositar 150 y luego 50 de trigo suma 10 puntos, y la madera que no hace falta no suma nada.
- La clasificación y la Participación de la plaza cuadran al acabar el cerco.
- Atacar una columna neutral no crea ninguna guerra y quita 2 de reputación. Con una caravana adjunta pide confirmación.

## 8. Por mirar

- **Maravilla.** Qué le pasa si se arrasa la ciudad que la tiene. Depende del final de temporada, que está sin diseñar.
- **Cercos amañados.** Una amiga que arrasa daría 7 días de descanso contra todos. Cuesta uno o dos niveles, así que no parece rentable; hay que verlo en la prueba.
- **Pueblos y avanzadas.** Arrasarlos en guerra abierta sigue sin decidir (entrada 81).

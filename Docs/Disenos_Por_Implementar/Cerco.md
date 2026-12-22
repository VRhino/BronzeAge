# El cerco: cómo se conquista una ciudad

> **Diseño del 2026-12-22 con el autor. Sin implementar.** Sustituye a la campaña de conquista de la entrada 81 (campamento, declaración, calendario de 18 h, franja común, colas y contraataques). Contrastado con `main` `ab92b00b`. Las cifras de §12 son propuestas por calibrar; lo que decidió el autor está en §13. No hay bloque `parametros` hasta implementarlo.

## 1. Objetivo

Una ciudad que costó meses no se pierde por sorpresa ni con su gente dormida. La deciden jugadores en una batalla con hora conocida, y quien juega 40 minutos al día también pesa. El jugador aprende una sola cosa: «nos han cercado, el jueves a las 21 se decide».

**El cerco es la única forma de asediar una ciudad.** No queda ningún asedio a cualquier hora, ni para conquistar ni para saquear (autor, 2026-12-22; anula la decisión 3 del 2026-12-17). La guerra abierta sigue las 24 h contra todo lo demás: ejércitos, caravanas, pueblos, aldeas y avanzadas.

## 2. La hora de asalto

- Cada Facción fija **una hora en punto entre las 18 y las 23** (hora del servidor), la misma para todas sus ciudades. La cambia el Rey. Es pública.
- Un cambio tarda **7 días** en valer y no mueve los asaltos de los cercos ya plantados.
- Una Facción nueva nace con las 21.

## 3. Plantar el cerco

Lo planta el Líder de un **ejército** a la puerta de una ciudad enemiga. Plantar **es** la declaración: abre la guerra si no la había (con su arrastre por vasallaje), avisa a las dos Facciones y cita el asalto. Se rechaza si:

1. Las dos Facciones tienen una **alianza** o un **vasallaje**, en cualquier sentido, o son vasallas de la misma señora. Hay que romper antes; aquí no vale la traición al atacar.
2. La Facción atacante tiene menos de **50 de prestigio** (§6).
3. La ciudad está protegida (24 h tras fundarla o conquistarla).
4. La Facción ya tiene un cerco en esa ciudad, o perdió uno allí hace menos de 7 días.
5. El ejército no trae en sus carros la madera y el oro que cuesta (§12).
6. No lo autoriza la Facción: hace falta que el Líder sea el Rey o un General, porque un cerco abandonado cuesta reputación a todos.

El **campamento de cerco** es un lugar del mapa junto a la ciudad, con almacén y guarnición, en el que se entra y se deja tropa como en una avanzada. Entran la Facción atacante y quien pueda unirse a sus ataques (`admiteOtrasEnAtaques`).

## 4. Cuándo es el asalto

- El asalto es a la **primera hora de asalto del defensor pasadas 48 h** desde que se plantó: siempre entre 48 y 72 h después.
- **Un asalto al día como mucho por Facción defensora**, sea cual sea la ciudad. Si hay varios cercos listos para la misma hora, decide el turno (§6).
- El turno se **cierra 24 h antes** y se avisa a todos: el defensor siempre sabe quién viene y a qué ciudad.
- Desde 1 h antes del asalto no se abre ninguna otra batalla sobre esa ciudad ni sobre ese campamento.

## 5. Mientras dura el cerco

| Se pelea por | El atacante | El defensor | En el asalto |
|---|---|---|---|
| **Muralla** | Abre una brecha al día si el campamento tiene madera y víveres | La cierra pagando sus celdas (24 h de obra con el cerco puesto), o hace una salida: si gana, no hay brecha en las 24 h siguientes | Cada brecha abierta es un hueco real en la muralla |
| **Comida** | Corta el acarreo de los pueblos y aldeas | Come del granero, mete comida en persona o en caravana (que se puede asaltar), y asalta las caravanas del campamento | El hambre ya baja la moral y el orden |
| **Orden** | Lo hunde con el hambre, los saqueos y las caravanas perdidas | Lo sostiene como siempre | A −100, los rebeldes abren una puerta |

**Topes, para que nadie pierda durmiendo:**

- Ni la ciudad ni un campamento con su asalto por llegar pueden caer antes de esa hora.
- **Una brecha al día en total por ciudad**, aunque la cerquen varios: la abre el cerco que va primero en el turno. Como mucho 3 abiertas a la vez.
- El campamento se puede atacar a cualquier hora, pero cada cerco solo sufre **una salida ganada cada 24 h**, y se lleva como mucho el 30 % de sus víveres. Lo defienden la tropa que hayan dejado y quien esté dentro.
- Un campamento sin víveres no abre brechas y su tropa deserta con las reglas de siempre, pero sigue en pie. Solo el que ya pasó su primera hora y **espera turno** se levanta si está 24 h seguidas sin víveres.

**Ciudad tomada por los rebeldes.** También se conquista solo con cerco. Mientras tanto su dueño puede retomarla con las reglas de siempre, y el cerco sigue contra él.

**Lo que consigue cada defensa.** Las brechas se abren a las 24 y a las 48 h de plantar (y a las 72 si el asalto cae entonces). Quien no hace nada llega al asalto con dos o tres; quien paga las reparaciones, solo con la última; quien gana las salidas, con ninguna.

**Lo que come el campamento.** Cuatro veces lo de una columna acampada: unos 190 de comida al día por un héroe con 85 soldados, unos 2.860 con quince. Con el carro y los víveres llenos aguanta casi 3 días; esperar turno obliga a traer caravanas. Con el ritmo de una columna acampada de hoy (48 al día) no se notaría.

**Levantamiento.** Con un cerco puesto no se convoca ninguno: si la ciudad está en −100 al llegar el asalto, se abre una puerta. Uno convocado antes de plantarse el cerco sigue su curso.

**Entrar en la ciudad.** El cerco no impide a sus dueños llegar a defenderla: la puerta sigue abierta con las reglas de siempre, y valen como hoy la vuelta a la base (al instante, una vez cada 24 h) y la mudanza.

## 6. El turno de ataque

Evita que un amigo o una Facción creada para eso ocupe la noche y deje fuera a los enemigos de verdad.

```
peso            = prestigio × (1 + reputación ÷ 200)          ; reputación −100..100 → ×0,5 a ×1,5
peso de turno   = peso × (1 + 0,25 × días enteros de espera)   ; como mucho ×2
```

1. **Asalta el de mayor peso de turno.** Si empatan, el que plantó antes.
2. **La espera** se cuenta desde la primera hora de asalto que le tocaba y no tuvo, también la que pasa por el descanso de §7. Da turno a los reinos jóvenes. Solo cuenta para el orden, **no para saltarse el descanso**.
3. **Quien rompió una alianza o un vasallaje con el defensor** (o se rebeló contra él) va detrás de todos durante **7 días**, pese lo que pese. Puede traicionarle, pero no taparle la cola.
4. **Hacen falta 50 de prestigio para plantar.** Una Facción recién creada tiene 0. Fundar da 20, subir la ciudad al nivel 2 da 20 y al nivel 3, 30.
5. El peso se toma al cerrar el turno (24 h antes) y es público.

**Por qué el prestigio y no solo la reputación.** El prestigio (`Diplomacia_Facciones.md` §3.5b) se gana con hechos que cuestan y nunca baja. La reputación (§3.6) empieza en 0 y vuelve a 0 sola: con ella sola, una Facción recién creada pasaría delante de una seria que rompió una alianza.

**Ejemplo.** Una ciudad con hora 21 y tres cercos listos para el jueves:

| Facción | Prestigio | Reputación | Peso | Turno |
|---|---:|---:|---:|---|
| Reino veterano | 420 | +20 | 462 | Jueves |
| Reino mediano | 180 | 0 | 180 | Domingo, tras el descanso; para entonces su peso de turno es 315 |
| Exaliado que rompió hace dos días | 300 | −12 | 282 | Detrás de los dos |
| Diez Facciones de un héroe | 0 | 0 | 0 | No pueden plantar |

## 7. El descanso de la ciudad

- Tras un asalto **jugado de verdad** que no cambia el dueño, la ciudad descansa **3 días**, pero solo frente a las Facciones con un peso **igual o menor** que el de quien asaltó.
- Es **por ciudad**, no por Facción: un imperio no se protege entero con un solo asalto.
- «Jugado de verdad»: el atacante entró con al menos 5 héroes jugadores y aguantó 10 minutos o ganó. Con menos se juega igual, pero no da descanso.
- Los cercos que esperan siguen puestos y tienen que alimentar su campamento.

## 8. El asalto

- **15 contra 15.** Atacan quienes estén en el campamento; defienden quienes estén dentro de la ciudad y su guarnición de oficio, como hoy. La convocatoria se abre **10 minutos antes**, no 30 segundos.
- **30 minutos sin muralla, 45 con ella** (cualquier recinto en pie, aunque esté dañado).
- **Nivel 5: dos fases** de 45 minutos, **Murallas** e **Interior**. La segunda es al día siguiente a la misma hora, tiene ese asalto reservado y solo se juega si el atacante gana la primera. No hay contraataques entre medias.
- No entra quien haya cambiado de Facción después de plantarse el cerco.
- Si el defensor no se presenta, defiende la guarnición. Si no se presenta nadie en el ataque, §9.
- La bandera del Tesoro sigue igual (`Combate.md` §8.1).
- En una partida sin servidores de batalla se resuelve con números a esa hora; las brechas bajan la integridad del recinto.

## 9. Cómo acaba

**Si gana el atacante, elige** en los 10 minutos siguientes su Rey o, si no está, el Líder. Sin respuesta, se queda la ciudad.

| Elección | Qué pasa |
|---|---|
| **Quedársela** | La conquista de hoy (`Combate.md` §8), con 24 h de protección |
| **Saquearla** | El 30 % del oro robable y lo que quepa en sus carros del resto, por encima de la mitad de cada almacén. La ciudad sigue siendo de su dueño y descansa 3 días |
| **Hacer vasalla a la Facción** | Nace el vasallaje y acaba la guerra entre las dos. El tributo lo fija el vencedor, hasta el 10 % de lo que la vasalla produce de un recurso. La vasalla no puede rebelarse en 7 días. No se ofrece si ya es vasalla de otra |

**Si el atacante pierde**, pierde el campamento: la mitad de lo que guardaba pasa al defensor, hasta lo que le quepa, y el resto se destruye. No puede cercar esa ciudad en 7 días. La tropa que quede vuelve con sus héroes.

**Si no se presenta**, lo mismo, más **−25 de reputación** (lo mismo que atacar a un aliado), y el defensor no gana descanso.

**Si se retira antes** de cerrarse el turno, recupera la mitad de lo que costó y no pierde reputación. Después de cerrarse cuenta como no presentarse.

**Los otros cercos** de una ciudad que cambia de dueño siguen, ahora contra el dueño nuevo, y sus 48 h vuelven a empezar. Los de Facciones amigas del dueño nuevo se levantan sin castigo. Lo mismo si la ciudad cambia de manos por anexión o fusión: el cerco va con la ciudad. Así, dejarse conquistar o anexionar por un amigo no levanta los cercos de los demás.

## 10. Trampas y respuestas

| Trampa | Respuesta |
|---|---|
| Un aliado o vasallo te cerca para taparte | No puede; si rompe antes, va detrás de todos 7 días |
| Diez Facciones de un héroe ocupan la cola | Sin 50 de prestigio no plantan |
| Una Facción pequeña de un amigo asalta y te da descanso | El descanso solo vale frente a quien pese igual o menos |
| Diez cercos a la vez tiran la muralla | Una brecha al día en total |
| Plantar y no presentarse | Pierde el campamento, 7 días sin cercar y −25 de reputación, que baja su peso |
| Dejarse conquistar o anexionar por un amigo | Los demás cercos siguen contra el dueño nuevo |
| Cambiar la hora con el cerco puesto | Tarda 7 días y no mueve los asaltos citados |
| Esperar meses para acumular peso | La espera se corta en el doble y hay que alimentar el campamento |
| Mover la capital o fusionarse en pleno cerco | No se traslada la capital con una ciudad cercada; el cerco va con la ciudad |

**Lo que no se evita:** un amigo con mucho prestigio puede dar 3 días de descanso con un asalto amañado de cinco héroes, a cambio de tropas, campamento y 7 días sin poder repetir. Y varios enemigos de peso creciente pueden asaltar la misma ciudad noches seguidas.

## 11. Qué hay en el motor y qué falta

**Se aprovecha:** el prestigio y la reputación por Facción; la guerra al atacar; la batalla de asedio de 15 contra 15 con la plaza y sus recintos congelados en el ticket; la obra que repara el recinto celda a celda; los víveres y la deserción de una columna; las avanzadas (entrar, almacén y guarnición de un lugar del mapa); la conquista, el saqueo del oro y la protección; el vasallaje con su tributo; el orden público con sus factores.

**Falta:**

| Pieza | Nota |
|---|---|
| El cerco como entidad, con su campamento, almacén y guarnición | Lo más parecido es la avanzada |
| Hora de asalto por Facción y su cambio aplazado | Nuevo |
| Citas de mundo: cierre del turno, convocatoria y asalto | Eventos de cola como los demás plazos |
| Turno, espera, marca de quién rompió el lazo y descanso | `rotaPor`/`rotaEn` ya existe para las alianzas; falta para los vasallajes |
| Brechas | Hoy un recinto solo pierde integridad; falta señalar qué celdas caen antes de la conquista |
| Puerta abierta a −100 y levantamiento frenado por el cerco | Cambia `Orden_Publico.md` §9.1 |
| Elegir al ganar; saqueo de ciudad sin conquista; vasallaje por asalto | Hoy un asedio ganado siempre conquista |
| `atacar` contra una plaza | Se retira; la batalla la abre el cerco |
| Contrato, BotsBrain, batch militar y clientes | Los bots asedian hoy con `atacar` |
| Batallas del navegador | El asedio es un campo llano: falta dibujar la ciudad, la muralla con sus brechas y el mapa del Interior |

**Orden recomendado**

1. Hora de asalto, plantar, cita a las 48 h, asalto y final con conquista. Con esto ya nadie pierde una ciudad por sorpresa.
2. Turno, espera, descanso y castigos.
3. Brechas, salidas, comida y puerta abierta, con la ciudad dibujada en el navegador.
4. Saquear y hacer vasalla como finales, y las dos fases del nivel 5.

Pide partida nueva.

## 12. Cifras propuestas

| Parámetro | Valor |
|---|---|
| Horas de asalto posibles | 18 a 23 (de partida, 21) |
| Cambio de hora | 7 días |
| Aviso mínimo | 48 h |
| Coste de plantar, por nivel de la ciudad | 750 de madera y 300 de oro (nivel 3: 2.250 y 900, unos 7 carros; nivel 5: 3.750 y 1.500, unos 11). Subido por el autor el 2026-12-22 desde 500 y 200 |
| Comida del campamento | ×4 la de una columna acampada |
| Prestigio mínimo para plantar | 50 |
| Reputación en el peso | de ×0,5 a ×1,5 |
| Espera | +25 % por día, hasta el doble (el 25 % lo decidió el autor; el tope es propuesto) |
| Exaliado o exvasallo | detrás de todos 7 días |
| Cierre del turno | 24 h antes |
| Descanso de la ciudad | 3 días |
| Brechas | 1 al día por ciudad, 3 abiertas como mucho, 200 de madera cada una; 4 celdas de ancho |
| Cerrar una brecha | 24 h y el precio de sus 4 celdas (de piedra: 100 de madera, 108 de piedra y 80 de oro) |
| Salida ganada | una cada 24 h por cerco, 30 % de los víveres |
| No presentarse | −25 de reputación: unos 9 días en recuperarse |
| Volver a cercar tras perder | 7 días |
| Vasallaje por asalto | tributo de hasta el 10 % de un recurso; 7 días sin rebelión |
| Saqueo tras el asalto | 30 % del oro robable y, del resto, lo que pase de la mitad de cada almacén y quepa en los carros |
| Asalto que da descanso | 5 héroes jugadores y 10 minutos, o ganarlo |

## 13. Decisiones del autor

**2026-12-22**
- El cerco es la base y sustituye a la campaña de la 81, que era demasiado compleja.
- Reemplaza cualquier tipo de asedio.
- Un aliado o un vasallo no puede cercarte.
- Hay un orden de ataque por prioridad, para que las Facciones falsas no bloqueen la cola.
- Manda el **prestigio corregido por la reputación**.
- El descanso es **por ciudad**.
- **Esperar suma un 25 % de peso por día.**
- Una **ciudad tomada por los rebeldes** se conquista también con cerco, y su dueño puede retomarla mientras tanto (anula la decisión 1 del 2026-12-17).
- Con un cerco puesto **no se convoca un levantamiento**: a −100, los rebeldes abren una puerta en el asalto (anula la decisión 2 del 2026-12-17).
- **Se puede volver a la base a una ciudad cercada**, como hoy: sus dueños deben poder llegar a defenderla.

**Siguen en pie del 2026-12-17:** 24 h de protección tras una conquista; los saqueos y caravanas perdidas se borran del orden al conquistar (ya hecho); 30 minutos sin muralla y 45 con ella; dos fases solo en el nivel 5, Murallas e Interior; se prueba en las batallas del navegador; un grupo nunca se enfrenta entre sí.

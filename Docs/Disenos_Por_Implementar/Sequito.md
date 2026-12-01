# Séquito: mercenarios al mando de un jugador

> **Diseño cerrado con el autor el 2026-12-02. Sin implementar** (vive en `Docs/Disenos_Por_Implementar/` hasta que se implemente; ver su README). Parte de la especificación del autor «Squad System v1.0» (2026-12-01) y de las decisiones que tomó al contrastarla con el motor el 1 y el 2 de diciembre; **donde difieren, manda lo escrito aquí**. Las cifras son de partida y se calibran con el batch; no hay bloque `parametros` hasta implementarlo. Entrada 82 de `Docs/Mecanicas a desarrollar.md`.

## 1. Qué es

Cada héroe jugador lleva un **Séquito** de hasta cuatro mercenarios bot, contratados por él (**personales**) o cedidos por su Facción (**cedidos**). El sistema amplía los mercenarios por contrato ([`Mercenarios_Por_Contrato.md`](../Mechanics/Mercenarios_Por_Contrato.md)): no los sustituye. Se mantienen los cinco trabajos, las cuatro órdenes, la ficha, el renombre, los rangos y las medallas.

Para qué (autor): una carrera de comandante aparte del nivel del héroe; que el jugador casual o con otro horario pueda hacer operaciones pequeñas sin depender de otros humanos, sin sustituir la cooperación; que la Facción reparta sus permanentes entre sus ciudadanos; relaciones duraderas entre comandante y mercenario.

| Pieza | Qué es |
|---|---|
| Séquito | El grupo personal y permanente de cada héroe jugador. Existe siempre, aunque esté vacío, el jugador desconectado o sin Facción. No tiene inventario ni tesorería |
| Comandante | El héroe jugador dueño del Séquito |
| Mercenario personal | Un bot contratado y pagado por el comandante |
| Mercenario cedido | Un permanente de la Facción que el Rey o el Embajador ponen a las órdenes de un ciudadano |
| Mando | La carrera del comandante, de 1 a 50. Solo abre plazas del Séquito |
| Lealtad | Un valor de 0 a 100 por cada pareja de comandante y mercenario |

Un mercenario tiene un solo contrato y está como mucho en un Séquito. Cada integrante ocupa una plaza esté donde esté: acompañando, destacado o en su campamento.

**El nombre.** La especificación lo llamaba «Squad». Se llama **Séquito** (decisión del autor): «squad» es «escuadra», que ya es una pieza del motor y del contrato con Conquest (`SquadSnapshot`).

## 2. Decisiones anteriores que este diseño cambia

Están escritas en `Mercenarios_Por_Contrato.md` como decisión del autor y se reescriben a propósito (autor, 2026-12-02: «esto es una iteración»). Mechanics no cambia hasta que cada paso esté implementado.

| Hoy (Mechanics) | Con el Séquito |
|---|---|
| «El mercenario como héroe personal de otro» está fuera (§1) | Es el centro del sistema |
| No hay tope de permanentes por Facción (§11) | Tope de 15 a 50, según el máximo de miembros (§6.2) |
| Prorrogar es siempre en persona (§3.3 y §6.2) | El contrato personal se renueva también a distancia y solo (§7.1) |
| Toda orden a un mercenario la da un cargo (§6.5) | A un integrante de un Séquito solo le ordena su comandante |
| Una Facción no tiene máximo de miembros | Máximo por nivel de Facción, de 30 a 100 (§6.1) |
| En una batalla entran los héroes de más nivel, humanos o bots (`Combate.md` §3.1) | Primero los humanos (§5) |

## 3. El contrato personal

Un héroe jugador contrata a un mercenario del tablón para sí mismo, con su propio dinero, y el mercenario entra en su Séquito.

| Parámetro | Valor |
|---|---|
| Quién contrata | Cualquier héroe jugador con una plaza libre en su Séquito, tenga Facción o no |
| Dónde | En el campamento del mercenario, o desde la taberna de una plaza de su Facción en esa región, como hoy |
| Plazos | 1, 3 o 7 días. **No hay permanente personal** |
| Tarifa | La misma que pagaría una Facción por ese plazo (multiplicador 1,0), menos el descuento por lealtad (§7.2) |
| Pago | Único y por adelantado, con monedas, carro o almacén personal. Nunca se devuelve. Sin salarios, fianzas ni pagos por resultado |
| Trabajo | «Servicio personal»; el objetivo es el comandante |
| Residencia | El mercenario sigue en su campamento, como el temporal de hoy |
| Despido | Lo decide el comandante. Abre 72 h sin poder recontratarlo él y resta lealtad |
| Valoración | El comandante, durante 72 h tras el fin |

La espera de recontrato y la valoración, que hoy son por Facción, pasan a ser por contratante.

### 3.1 Qué es el mercenario personal para la Facción

**No es ciudadano.** No lleva marca, no cuenta como miembro, no ocupa plaza de jugador, no tiene cargos y no alimenta la memoria de mapa de la Facción ni usa el almacén de sus plazas. Recluta y repone en su campamento.

Como subordinado de uno de la Facción, **comparte bando con su comandante, entra en las plazas de esa Facción y las guarnece como uno más** (autor, 2026-12-02).

### 3.2 Qué le ordena el comandante

Solo el comandante le da órdenes. Los cargos de la Facción no ordenan a un integrante de un Séquito; para recuperar el mando sobre un cedido tienen que revocar la cesión (§6.3).

Las acciones del Séquito no son órdenes nuevas: son las que ya existen, dadas por el comandante.

| Acción | Orden del motor | Qué permite |
|---|---|---|
| Acompañar, Reagrupar | `unirse` a la columna del comandante | Viajar y combatir con él |
| Destacar | `guardar` una plaza, un pueblo, una avanzada o una caravana de la Facción del comandante | Guarnecer, ceder escolta y defender ese objetivo |
| Convocar, Enviar a base | `ir_a` | Nada nuevo; solo le dice adónde ir |
| Liberar | Despedir (personal) o devolver al pool (cedido) | Sale del Séquito |

- **Atacar.** El mercenario del Séquito solo ataca yendo en la columna de su comandante. Destacado, solo defiende. No hay orden de atacar por su cuenta.
- **La columna.** Viajar juntos es una columna normal: la velocidad es la del más lento y **los víveres y el carro son comunes**, como en cualquier columna.
- **Destacados.** No hay más límite que las plazas de Mando y el cupo de guarnición de cada sitio. Siguen destacados con el comandante desconectado.
- El Séquito no da permisos diplomáticos ni militares nuevos.

### 3.3 Casos

- **Comandante sin Facción.** Puede contratar. Su mercenario solo le acompaña, porque no hay nada que guardar.
- **El comandante cambia de Facción.** El personal le sigue con su contrato y sus órdenes de guardar caducan. El cedido vuelve al pool (§6.3).
- **Comandante herido.** Como en cualquier columna: los sanos entran en la batalla y él no.
- **El contrato vence en mitad de una batalla.** El fin se aplaza hasta que acaba, como hoy. Con el contrato vencido no empieza operaciones nuevas.
- **Desconexión del comandante.** El motor usa la gracia que ya existe (`PRESENCIA.retardoDesconexionMs`, 150 s en la caída; ninguna al cerrar sesión), no los 120 s de la especificación. Los contratos siguen corriendo. Desconectado no se empiezan ofensivas ni se gana XP de Mando. Qué hace entonces el mercenario es conducta del bot (§9).

## 4. Mando

Carrera aparte del nivel del héroe, de su Liderazgo y de sus atributos. **Solo abre plazas del Séquito**: no da ninguna ventaja de combate. Nunca baja, ni por derrotas, ni por despidos, ni por cambiar de Facción, ni por estar sin mercenarios.

| Nivel de Mando | Mercenarios | XP acumulada para llegar |
|---|---:|---:|
| 1 | 1 | 0 |
| 10 | 2 | 1.620 |
| 25 | 3 | 7.920 |
| 50 | 4 | 28.420 |

Pasar del nivel n al siguiente cuesta `100 + 20 × (n − 1)`; llegar al nivel n, `10 × (n − 1) × (n + 8)`.

| Actividad | XP |
|---|---:|
| Batalla contra otra Facción | 100 |
| Victoria en esa batalla | +50 |
| Asedio | 200 |
| Victoria en el asedio | +100 |
| Defensa efectiva | 100 |
| Escolta que llega a destino | 75 |
| Batalla contra bandidos | 25 |
| Victoria contra bandidos | +10 |
| Entrenar, moverse, dar órdenes, contratar o estar desconectado | 0 |

«Los bandidos dan poco y las batallas reales mucho más» (autor, 2026-12-02); las dos cifras de bandidos son una propuesta por calibrar.

- El comandante y al menos un mercenario de su Séquito tienen que haber participado en la batalla.
- No se multiplica por el número de mercenarios. Personales y cedidos dan lo mismo.
- Batalla y asedio no se suman para la misma batalla. Cada batalla se cuenta una sola vez (el resultado ya es idempotente, `Batalla_Unity_Ciclo.md` §8.6).
- La derrota conserva la XP base.
- La escolta y la defensa se cuentan en los mismos momentos que hoy dan renombre al mercenario (`escoltaLlegada`, `defensaGanada`).

## 5. Quién entra en la batalla

Cuando en un bando hay más héroes que plazas, entran por este orden:

1. **Los humanos**, entre ellos en el orden de hoy (nivel de héroe, luego poder de sus escuadras, luego id).
2. **Los mercenarios de los Séquitos, por rondas**: en cada ronda entra uno por comandante presente, en el orden de prioridad que ese comandante haya fijado para su Séquito.
3. **Los demás bots** (mercenarios sueltos de la Facción y héroes bot), en el orden de hoy.

Las plazas no cambian (`BATALLA.capacidad`): 15 por bando en los asedios y 5 en campo abierto, caravanas y bandidos. Cada mercenario ocupa una plaza.

- **Un bando sin humanos se ordena exactamente como hoy**: las Facciones solo de bots no notan el cambio (condición del autor).
- La composición se cierra al empezar la batalla. Un humano que llega tarde no echa a un bot que ya combate.
- En campo abierto, un comandante con cuatro mercenarios llena su bando. Con dos comandantes en el mismo bando entran los dos y tres mercenarios: dos del primero y uno del segundo.
- Un mercenario no está en dos batallas a la vez.

## 6. Jugadores por Facción, permanentes y cesión

### 6.1 Máximo de jugadores por Facción

El nivel de la Facción fija cuántos miembros caben. Es la tabla de la entrada 81.1 (conquista programada), que **entra en este desarrollo** (autor, 2026-12-02); el resto de la 81 sigue aparte.

| Nivel de Facción | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Miembros máximos | 30 | 30 | 45 | 60 | 75 | 80 | 85 | 90 | 95 | 100 |
| Permanentes máximos | 15 | 15 | 22 | 30 | 37 | 40 | 42 | 45 | 47 | 50 |

- Cuentan como miembros los ciudadanos **sin marca**, como en el directorio de hoy. **Ningún mercenario ocupa plaza de jugador**: van adjuntos a la Facción, no son héroes suyos (autor).
- Con la Facción llena no se aceptan más ingresos. No se expulsa a nadie.
- Vale igual para las Facciones de bots.

### 6.2 Tope de permanentes

`permanentes máximos = 15 + ⌊(miembros máximos − 30) × 0,5⌋`. Cuentan los permanentes de la Facción, cedidos o no (un cedido no cuenta dos veces). No cuentan los contratos personales ni los temporales de Facción. Conquistar no sube el tope. Una Facción que ya esté por encima no despide a nadie: no puede contratar más.

### 6.3 El pool y la cesión

El pool son los permanentes de la Facción sin asignar. No es un lugar: mientras están en él, siguen a las órdenes de los cargos como hoy. Los temporales de Facción no se ceden.

1. El **Rey o el Embajador** proponen ceder un permanente del pool a un ciudadano de la Facción.
2. La propuesta dura 48 h. Un mercenario tiene como mucho una propuesta abierta; mientras tanto sigue trabajando y no se reserva plaza. Si caduca, vuelve a estar disponible.
3. El ciudadano acepta o rechaza. Aceptar es gratis y pide una plaza libre en su Séquito; se comprueban la capacidad, la ciudadanía, el contrato y la disponibilidad.
4. Si el mercenario está en batalla, la plaza se reserva desde la aceptación y entra al acabar. Sus órdenes anteriores se cancelan al hacerse efectiva la cesión.

La cesión no es un contrato nuevo ni cuesta nada, y dura hasta que se revoca. El cedido sigue siendo ciudadano marcado de la Facción y su contrato sigue siendo de ella. Mientras está cedido, solo le ordena su comandante.

| | Personal | Cedido |
|---|---|---|
| Quién paga el contrato | El jugador | La Facción |
| Quién le manda | El comandante | El comandante |
| Ocupa plaza del Séquito | Sí | Sí |
| Lo puede retirar el Rey o el Embajador | No | Sí |
| Da lealtad y XP de Mando | Sí | Sí |
| Al liberarlo | Acaba el contrato | Vuelve al pool |

| Qué pasa | Resultado |
|---|---|
| El Rey o el Embajador revocan, o el jugador lo devuelve | Vuelve al pool. No es un despido ni abre las 72 h |
| El comandante deja la Facción o lo expulsan | Vuelve al pool |
| Cambia el Rey, el comandante se desconecta o pierde una batalla | Sigue cedido |
| Acaba el contrato del permanente | Sale del Séquito y de la Facción |

Las revocaciones se aplazan hasta que acaba la batalla. Los miembros de la Facción pueden ver quién tiene cedido a quién.

## 7. Renovación, lealtad y recursos

### 7.1 Renovación del contrato personal

- Se renueva en persona o a distancia. Renovar antes de tiempo añade el plazo al vencimiento que ya había.
- La renovación automática es opcional y viene apagada. Pide que el comandante la active, elija el plazo y tenga fondos. Si faltan fondos, el contrato vence sin más.
- Avisos al comandante 24 h y 1 h antes del vencimiento.

### 7.2 Lealtad

Cada pareja de comandante y mercenario tiene su lealtad, de 0 a 100. Empieza en 0, se conserva al acabar el contrato y no baja por inactividad. Vale también para los cedidos.

| Qué pasa | Lealtad |
|---|---:|
| Día de servicio activo (un día en que la pareja ganó XP de Mando) | +1 |
| Victoria conjunta (máximo 3 al día) | +2 |
| Renovación personal (máximo 1 al día) | +2 |
| Despido anticipado de un personal | −10 |
| Derrota, inactividad, devolución al pool o vencimiento | 0 |

| Lealtad | Relación | Descuento en contratos personales |
|---|---|---:|
| 0 a 24 | Profesional | 0 % |
| 25 a 49 | Familiar | 5 % |
| 50 a 74 | Camarada | 10 % |
| 75 a 99 | Leal | 15 % |
| 100 | Compañero de armas | 20 % |

No cambia atributos, IA, Liderazgo ni reclutamiento, y no descuenta nada a la Facción. La ganada con un cedido sirve si un día ese mercenario queda libre y el jugador lo contrata. La medalla «Leal» de la ficha sigue como está (días seguidos como permanente de una Facción): es otra cosa.

### 7.3 Recursos

Cada mercenario lleva lo suyo: equipo, tropas, almacén, recompensas y pérdidas. Recluta y repone con sus reglas de hoy. La tesorería de la Facción no paga nada de forma automática.

El comandante puede darle recursos para reponer tropa y equipo. Salen de su **almacén personal** y se los entrega **de su carro estando los dos juntos**. No hay envíos a distancia.

## 8. Equipo y loadout del mercenario

El comandante puede elegir lo que lleva puesto cada mercenario de su Séquito y con qué tropas sale. Lo que no elige, lo sigue eligiendo el mercenario, como hoy. No estaba en la especificación: es una pieza añadida por el autor el 2026-12-02 y va como último paso.

| Tema | Regla |
|---|---|
| Qué objetos | Los que el mercenario ya tiene, y también objetos del comandante en préstamo |
| Qué huecos | Todos: casco, pecho, botas, guantes y también el arma, que le cambia la clase |
| Dónde | Estando los dos juntos en una plaza, un pueblo o un campamento, como cuando un héroe se equipa a sí mismo. Nunca con tropa en batalla |
| Tropas | El comandante elige el loadout entre las escuadras que el mercenario ya tiene, dentro del Liderazgo del mercenario. No se prestan escuadras |
| Bloqueo | Lo que fija el comandante queda fijado para el mercenario hasta que el comandante lo suelte o acabe el contrato |
| Personales y cedidos | Igual para los dos |
| Devolución | Los objetos prestados vuelven al almacén de objetos del comandante cuando acaba el contrato personal o cuando el cedido vuelve al pool |

Lo que el mercenario llevaba puesto y el comandante sustituye va a la mochila del mercenario, como en cualquier cambio de equipo. Hoy no existe pasar un objeto de un héroe a otro: el préstamo es la primera vía.

## 9. Lo que va en otros frentes

- **Cerebro de bots** (aparte, decisión del autor). El motor no mueve a ningún mercenario: guarda la membresía y la orden vigente y da los permisos. Cómo el bot cumple las órdenes del comandante, vuelve a su campamento, se recupera y qué hace cuando el comandante se desconecta (la especificación: quien acompañaba vuelve a base, el destacado sigue defendiendo, y al reconectar hay que convocarlo de nuevo, sin teletransporte) es conducta del bot.
- **Conquest.** Cada mercenario es un héroe bot completo en la batalla. El jugador le da objetivos, no controla su cuerpo ni sus tropas: Seguir, Mantener posición, Atacar, Proteger y Reagruparse, a uno, a varios o a todo el Séquito. Si el comandante cae o se desconecta, la IA sigue hasta el final. Depende del paso 7.
- **Interfaces.** La pantalla del Séquito (Mando, plazas, integrantes, origen, lealtad, tropas, vencimiento, propuestas) y la de permanentes de la Facción (límite, pool, propuestas, asignaciones), en el cliente y en Unity.

## 10. Pasos de implementación

Ocho pasos en el motor, cada uno con su PR, sus pruebas, su subida de versión y su ronda de Mechanics. Cada paso se puede jugar al acabar.

| Paso | Qué entra | Notas |
|---|---|---|
| 1 | Contrato personal con una plaza de Séquito: contratante héroe, órdenes del comandante, entrar y guarnecer sin ser ciudadano, guarda contra los cargos, cambio de Facción | Foto nueva |
| 2 | Mando: XP, niveles y plazas 2 a 4 | Foto nueva |
| 3 | Batalla: prioridad humana, rondas y orden de prioridad del Séquito | |
| 4 | Máximo de jugadores por nivel de Facción y tope de permanentes | |
| 5 | Cesión: pool, propuestas, aceptación, revocación y devolución | Foto nueva |
| 6 | Renovación a distancia y automática, avisos, lealtad, descuentos y entrega de recursos del carro | Foto nueva |
| 7 | El comandante de cada mercenario en el ticket de batalla | Sube `contrato` |
| 8 | Equipo y loadout del mercenario elegidos por el comandante | Foto nueva |

La columna de notas es una previsión; se confirma al hacer cada paso.

## 11. Fuera de este desarrollo

Temporadas (el motor no las tiene), compañías independientes, mercenarios humanos, varios contratos a la vez, subcontratar, salarios diarios, inventario colectivo, especializaciones de Mando, prestar escuadras al mercenario, y el resto de la conquista programada (entrada 81), incluido su reparto de plazas de asedio, que partirá del orden del §5.

## 12. Riesgos anotados

- **Campo abierto de un humano por bando.** Con tope de 5 y prioridad humana, dos comandantes completos que se cruzan juegan 1 humano y 4 bots contra lo mismo.
- **El Liderazgo no se toca.** El Séquito multiplica por cinco la tropa que mueve un jugador; el único freno es la tarifa (7 días cuestan hoy el 17,5 % del valor del mercenario). A medir con el batch.
- **Defensa mientras se duerme.** Los destacados siguen con el comandante desconectado; lo frena el cupo de guarnición.
- **Escala.** Una Facción de 100 jugadores llega a 400 personales y 50 permanentes, y cada bot es un cliente conectado desde el cerebro de bots. No está medido cuántos aguanta.
- **Oferta de mercenarios.** Cuatro por jugador pide cuatro bots libres por jugador en los tablones.

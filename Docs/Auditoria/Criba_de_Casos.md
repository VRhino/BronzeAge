# Criba de los casos de la auditoría

[Plan vivo](Plan_de_Pruebas.md) · [Decisiones](Decisiones.md) · [Original](Plan_de_Pruebas_Original.md)

**20 de diciembre de 2026 · sobre la revisión 29 del plan vivo (rama auditoria/pruebas, 22637ee6).**

Este documento no cambia ningún veredicto del plan. Separa los casos por lo que le importan a una partida, para decidir en la fase 5 qué se arregla, qué se deja y qué es en realidad una regla nueva. Cubre los 23 crates con pasada hecha. Servicio (SVC) y núcleo (NUC) no tienen pasada todavía y van al final, sin clasificar.

## Cómo se ha marcado

| Marca | Qué significa | Qué pide en la fase 5 |
|---|---|---|
| **Partida** | Puede pasar jugando o al operar el servidor con datos y órdenes normales: una orden de jugador, un corte de red, un disco que falla, un reinicio. | Arreglarlo. Su prueba roja se queda. |
| **Extremo** | Solo falla con valores que el juego no produce, con llamadas directas a una función interna que el núcleo ya filtra, o con un estado, catálogo o mundo alterado a mano. | Decidir caso a caso. Por defecto no se arregla y se borra su prueba roja; si se arregla, que sea la validación más barata (rechazar al cargar), no aritmética defensiva repartida. |
| **Regla** | El motor hace hoy lo que se diseñó. Lo que cambia es la regla, por decisión de Víctor. | Es un cambio de juego: versión del crate, Mechanics y canon, y aviso a cliente, Conquest y bots si lo ven. |
| **Sin fallo** | Caracterización en verde, coste sin medir, estructura o redacción. | Nada en la fase 5. Lo de redacción va a la fase 6. |

Criterio para «Extremo». Un caso lo es si se cumple al menos una de estas tres cosas, y la justificación de cada fila dice cuál:

1. **Valor fuera del juego.** El mundo acordado mide 2 667 000 × 2 000 000 milésimas y encuentros documenta coordenadas menores que 2^26. Los instantes son milisegundos en `i64` (292 millones de años). Un caso que necesita `i64::MAX`, `i128::MAX`, `u64` desbordado o cantidades de 10^14 no llega por ninguna orden.
2. **Puerta interior.** La prueba llama a una función del crate saltándose al núcleo, y el propio plan anota que el núcleo valida antes («el núcleo rechaza», «llamada directa a la API», «sin reproducir por órdenes normales»).
3. **Dato alterado.** Hace falta una foto modificada en memoria, un catálogo inventado o un mundo que nuestro generador no produce. El mundo que se carga es siempre el acordado, validado por su hash.

Un extremo no es «falso»: la prueba falla de verdad. Es que arreglarlo no cambia ninguna partida y sí añade código. Donde un extremo se puede cerrar con una sola comprobación al cargar, se dice.

## Resumen

Lo que de verdad hay que arreglar, por orden de daño:

| Orden | Casos | Por qué primero |
|---|---|---|
| 1 | PER-01, PER-02, PER-03, NUC-02, ACC-01 | Se pierde o se corrompe la partida o las cuentas al arrancar tras un fallo. |
| 2 | COM-01, COM-02, COM-07 | Desaparece mercancía con órdenes normales. Reproducido en el mundo acordado. |
| 3 | BAT-01, BAT-02, LAN-01 a LAN-06 | Un resultado de batalla incoherente o repetido cambia tropas y oro. |
| 4 | SRV-01, SRV-02, SRV-03, SRV-04, SRV-09 | El jugador se queda sin respuesta o con un héroe fantasma. |
| 5 | MUN-02 con RUT-10, RUT-01, RUT-04, RUT-05, MIL-03, POL-01 | Efectos visibles en el mapa o en órdenes concretas. |


## Por crate

### batch e informe

Son herramientas de medición, no el juego. «Partida» aquí significa «pasa al usar la herramienta».

| Caso | Marca | Justificación |
|---|---|---|
| BCH-01 | Partida | Las pruebas pasaban sin mundo. Ya corregido en las pruebas de la rama. |
| BCH-02, BCH-11 | Regla | Decisiones aprobadas: retirar `--decisiones`; anomalías dan éxito normal y fallo en modo estricto. |
| BCH-03, 05, 06, 07, 12, 14, 16 | Partida | Métricas o etiquetas que el informe da mal en una corrida corriente (déficit de trigo, eventos tras restaurar, huella, «CPU», redondeo, BAN42, JSON pisado). |
| BCH-15 | Extremo | Valor fuera del juego: hace falta pedir 4 294 967 296 días, plazas o facciones. |
| BCH-04, 08, 09, 10, 13 | Sin fallo | Inspección o límite declarado del modelo; nada reproducido. |
| INF-02, INF-03 | Partida | El semáforo y el resumen se leen mal con datos corrientes (1,0004 frente a 1; cero frente a «sin dato»). |
| INF-05 (dimensiones) | Extremo | Valor fuera del juego: imagen de `usize::MAX` por 2. El plan anota que no se alcanza en una corrida. |
| INF-01, 04, 06, 07 | Sin fallo | Verdes o caracterización. |

### base

| Caso | Marca | Justificación |
|---|---|---|
| BASE-01 | Extremo | Valor fuera del juego: raíz de `i128::MAX`. El mayor cuadrado de distancia del mapa ronda 10^13. El plan mantiene «crítico» solo por herencia y reconoce que no se demostró alcanzable. |
| BASE-02, 03, 08, 10 | Extremo | Valor fuera del juego: operan con `i64::MIN` o `i64::MAX` como coordenada o instante. |
| BASE-06 | Extremo | Puerta interior: un plan con tiempos descendentes construido a mano; rutas no los genera. |
| BASE-09 | Extremo | Puerta interior: el núcleo rechaza la segunda reanudación. |
| BASE-12 | Extremo | Puerta interior: los llamadores ya evitan sortear con lista vacía. Decisión aprobada de rechazar el cero; barato, pero no cambia partidas. |
| BASE-04 (con MIL-02) | Partida | Pasa en cualquier columna que reancla consumo: 1 milésima y 166 ms de retraso del hambre. Daño mínimo; arreglo de una línea. |
| BASE-05 | Partida | Con factor de reloj distinto de 1 el redondeo adelanta 1 ms. No se demostró una orden adelantada. Prioridad baja. |
| BASE-07 | Partida | Dos vértices en el mismo instante pasan con saltos reales (entrar, salir, teletransportes del motor). Decisión aprobada, prioridad baja. |
| BASE-11, 13, 14 | Sin fallo | Verdes. |

### cola

| Caso | Marca | Justificación |
|---|---|---|
| COL-04 | Extremo | Dato alterado: hay que cambiar un campo de una foto íntegra en memoria. Si se quiere cerrar, validar prioridad y secuencia al leer la foto. |
| COL-08 | Extremo | Valor fuera del juego: agotar `u64` de generaciones o secuencias. |
| COL-05 | Partida | Tras restaurar, la cola anuncia un despertar antes de tiempo. Sin efecto en el estado; solo trabajo de más. |
| COL-01, 02, 03 | Sin fallo | Acumulación y coste medidos, sin fuga ni daño demostrado. Volver si una partida larga lo nota. |
| COL-06, 07, 09, 10, 11 | Sin fallo | Verdes o caracterización. |
| COL-12 | Sin fallo | Redacción (fase 6). |

### persistencia

| Caso | Marca | Justificación |
|---|---|---|
| PER-01, PER-02 | Partida | Una foto dañada y un hueco en el registro pasan con un disco que falla o un corte. Hoy acepta órdenes y guarda encima. Decisión aprobada: solo consulta. |
| PER-03 | Partida | Abrir recorta el registro dañado y borra la evidencia. Decisión aprobada: bloquear. |
| PER-04, PER-05 | Partida | Error de lectura tratado como corrupción y lote reintentado que duplica (A,A,B): pasan con fallos de disco reales. |
| PER-11, PER-12 | Partida | Una foto rota desplaza a una válida de la retención; al abrir se borra un `.tmp` ajeno. |
| PER-13 | Partida | Falta sincronizar el directorio; el daño solo se vería en un apagón. Sin demostrar. |
| PER-16 | Partida | Dos escritores sobre la misma carpeta: solo por error de operación (dos servidores a la vez), pero el daño es total. Un cerrojo de fichero lo cierra. |
| PER-14, 15, 17 | Extremo | Puerta interior: claves desordenadas, secuencia repetida, clave corta o tipo 9 metidos directamente en el diario. El núcleo no las escribe así. |
| PER-21/22 (límite `u64` máximo) | Extremo | Valor fuera del juego. |
| PER-06 a 10, 18 a 20, resto de 21/22 | Sin fallo | Coste por inspección o verdes. |

### mundo

El mundo que se carga es el acordado, generado por nosotros y comprobado por hash. Casi todo lo que valida «mundos mal formados» es extremo por dato alterado.

| Caso | Marca | Justificación |
|---|---|---|
| MUN-02 | Partida | El ancho real (2667 u) no es múltiplo de la celda y queda una franja al este que se trata como válida. Es la causa de RUT-10. |
| MUN-01 | Regla | Decisión aprobada: validación exacta en el generador y básica en el servidor. |
| MUN-03, 07, 14, 15 | Extremo | Dato alterado: referencias inexistentes, nodo aislado, nombres o ID repetidos, valor 255. El plan confirma que el mundo acordado no tiene ninguno. |
| MUN-04, 12, 13 | Extremo | Dato alterado y valor fuera del juego: lado cero, radio cero o negativo, ancho `i64::MAX`. |
| MUN-06 | Extremo | Dato alterado: una tesela de 1 MiB donde van 18 bytes; ya se rechaza, solo se expande antes. |
| MUN-05, 08 a 11, 16 a 25 | Sin fallo | Verdes, inspección o redacción. |

### rutas

| Caso | Marca | Justificación |
|---|---|---|
| RUT-10 (con MUN-02, RUT-11, 30) | Partida | Demostrado en el mundo acordado: una columna marcha hasta x = 2667,5 con ancho 2667. |
| RUT-01 | Partida | Una recta con extremos válidos cruza una esquina cerrada entre muestras. Caso sintético, pero con geometría que el mapa real tiene. |
| RUT-04 | Partida | Cuatro candidatos aislados tapan al quinto que sí conecta: «sin camino» falso. Depende solo de la forma de la red. |
| RUT-05 | Partida | Un tramo que entra y sale de un círculo no se corta en el primer cruce. |
| RUT-21 | Partida | Al cortar la ruta se pierde el ID del nodo. Efecto menor. |
| RUT-16 (con RUT-09) | Partida | La heurística sobrestima con descuento del 50 %: puede elegir una ruta peor. No se demostró en partida; prioridad baja. |
| RUT-02, RUT-03 | Regla | Hoy el directo y el enganche cuestan como llano, y el código lo documenta. Decisión aprobada: coste real del terreno. Cambia tiempos de marcha. |
| RUT-24 | Regla | Decisión aprobada: rodear plazas siempre que haya alternativa. Cambia rutas. |
| RUT-06 | Extremo | Dato alterado: dos discos a 8 u, cuando la separación mínima de plazas es 60 u. |
| RUT-07, RUT-08 | Extremo | Puerta interior: coste cero en arista positiva y velocidad cero o negativa, que el contrato actual ya convierte. |
| RUT-19 | Extremo | Valor fuera del juego: salida a 1 ms del máximo de `i64`. |
| RUT-23 | Extremo | Puerta interior: escritorio de un nodo con red de ocho; uso incompatible de la API. |
| RUT-15 | Extremo | Dos aristas a 0,4 u: la red no las tiene; sin daño demostrado. |
| RUT-17, RUT-20 | — | Mismo caso que BASE-07. |
| RUT-12 a 14, 18, 22, 25 a 29, 31 | Sin fallo | Verdes o inspección. |

### encuentros

| Caso | Marca | Justificación |
|---|---|---|
| ENC-03 | Partida | Un salto final o interior pierde o inventa un contacto. Familia de BASE-07. |
| ENC-12 | Regla | Decisión aprobada: un vértice aislado es «quieto hasta otro plan». |
| ENC-01 | Extremo, a confirmar | Tramo de 66 000 000 ms (18 h) sin vértices intermedios. El plan dice que está dentro de las cotas documentadas; falta comprobar si rutas produce un tramo recto tan largo en el mapa real. Si lo produce, pasa a Partida. |
| ENC-02 | Extremo | Valor fuera del juego: presa a 0,001 u/s durante 60 000 s. |
| ENC-04 | Extremo | Hay que superar en una milésima el margen admitido de 15 u; el plan anota que no ocurre con los parámetros de partida. |
| ENC-05 a 11, 13, 14 | Sin fallo | Verdes, criterio matemático respetado o inspección. |
| ENC-15 a 22 | Sin ficha | — |

### visión

| Caso | Marca | Justificación |
|---|---|---|
| VIS-01 | Regla | Hoy el primer contacto solo lo da la columna propia. Decisión aprobada: toda la visión de facción (plazas, aliados, Miradas), sin la personal de grupo. Cambia cuándo sale el aviso. |
| VIS-02, VIS-03 (tangencia y horizonte) | Partida | `ultima_vez` da 0 en vez de 101 ms cerca de la tangencia; el recorte manda 30 000 ms donde van 29 999 o 20 000. Pasa con marchas normales; efecto de milisegundos. Prioridad baja. |
| VIS-02/03 (salto de 40 u que explora el medio) | Regla | Expectativa provisional: falta la decisión de Víctor sobre si un salto explora lo que cruza. |
| VIS-04 a 26 | Sin ficha | — |

### territorio

| Caso | Marca | Justificación |
|---|---|---|
| TER-01, TER-03 | Regla | Hoy la línea exacta es de las dos y el orden de alta desempata. Decisión aprobada: línea neutral, con paso, sin repostaje ni fundación. Choca con la prueba original `frontera_reparte_por_radios` y con la regla escrita. |
| TER-02 | Regla | Decisión aprobada (B): recortar solo donde llegan las dos. Cambia la forma del territorio y lo que pinta el cliente. |
| TER-09 | Partida | Con distancias truncadas iguales se elige la parcela de índice menor aunque otra esté más cerca. Efecto menor. |
| TER-04 | Extremo | Valor fuera del juego: radios `i64::MAX`. |
| TER-05, 06, 07 | Extremo | Dato alterado: rectángulos a 0,001 u y vértices repetidos. Son contornos de dibujo, sin efecto en la propiedad. |
| TER-08, 10 a 16 | Sin fallo | Coste medido o inspección. |
| TER-17, TER-18 | Sin fallo | Redacción (fase 6). |

### trazado

| Caso | Marca | Justificación |
|---|---|---|
| TRA-04, TRA-22 | Partida | La prueba original del hash se compara consigo misma (no protege nada) y la cabecera cita la versión 3 con la constante en 7. La prueba nueva ya fija el vector. |
| TRA-10 | Partida | Se devuelve `None` y se pierde el motivo del rechazo. Menor. |
| TRA-02, TRA-09 | Extremo | Puerta interior: reubicar sobre el Centro o aceptar un sitio de dos celdas, por llamada directa. Sin acceso demostrado desde órdenes. |
| TRA-03, TRA-12 | Extremo | Dato alterado: una ciudad guardada con ancho cero o filas de 8 a 3. |
| TRA-11, 18, 23 | Extremo | Valor fuera del juego: Centro de 201×4, columna `i32::MAX`. No ocurre con el catálogo. |
| TRA-17 | Extremo | Puerta interior: presupuesto de puente cero; nadie lo pide así. |
| TRA-01, 05 a 08, 13 a 16, 19 a 21 | Sin fallo | Verdes, comportamiento documentado o inspección. |
| TRA-24 a 32 | Sin ficha | — |

### objetos

| Caso | Marca | Justificación |
|---|---|---|
| OBJ-06 | Regla, sin decidir | Un lote que no cabe en ningún inventario se pierde entero: es la regla actual. Queda pendiente el caso de la facción sin plazas. |
| OBJ-01 | Extremo | Valor fuera del juego: precio o saldo `i64::MAX`. |
| OBJ-03, 05, 08 | Extremo | Dato alterado: ficha de equipo marcada apilable, cofre que apunta a un crisol, dos monturas del mismo tier. El catálogo real no tiene nada de eso. Se cierran validando el catálogo al cargar. |
| OBJ-04 | Extremo | Puerta interior: montura en el casco por llamada directa. |
| OBJ-09 | Extremo | Dato alterado: casco sintético por encima del 100 %. |
| OBJ-02, 07, 10 | Sin fallo | Verdes, inspección o redacción. |

### asentamiento

| Caso | Marca | Justificación |
|---|---|---|
| ASE-04 | Partida | No se comprueba el resultado de pagar tras validar. No se reprodujo un alta gratis, pero la ruta es la normal de construir. Arreglo barato. |
| ASE-05, ASE-06 | Regla, sin decidir | Pérdidas documentadas al bajar la capacidad o al llenar el almacén. Es la pregunta LOCAL-03, sin contestar. |
| ASE-01, 14, 02, 03 | Extremo | Dato alterado: costes con líneas repetidas o fraccionarias (6+6, 1,5, 10,5). El plan confirma que el catálogo cargado no tiene ninguna. Se cierra con una comprobación al cargar el catálogo. |
| ASE-11 | Extremo | Dato alterado: una unidad por encima del tope inyectada en una copia de la plaza. |
| ASE-12 | Extremo | Puerta interior: el núcleo comprueba nivel y trazo antes. |
| ASE-07 a 10, 13, 15 a 18 | Sin fallo | Verdes, inspección o redacción. |

### comercio

| Caso | Marca | Justificación |
|---|---|---|
| COM-01 | Partida | Crítico de verdad: con órdenes normales en el mundo acordado, aceptar un trueque borra 30 de cobre que la caravana aún llevaba. |
| COM-02 | Partida | Preparar un envío con carga a bordo la sustituye o sale con 530 sobre 500 de capacidad. |
| COM-07 | Partida | Cancelar en tránsito pierde el resto que traía el carro. |
| LOCAL-02 | Regla, sin decidir | Qué se hace con una caravana que vuelve con sobrante. Sin esa respuesta no se puede cerrar COM-01/02. |
| COM-04, COM-05 | Regla | Hoy el trueque se liquida por lo transportado (lo cubren pruebas originales). Decisión aprobada: reputación por lo que llega, comisión y progreso solo por lo almacenado. |
| COM-06 | Sin fallo | La transición intermedia no se demostró alcanzable en juego. |
| COM-03, 08 a 17 | Sin fallo | Verdes, reglas actuales caracterizadas o inspección. |

### tecnología

| Caso | Marca | Justificación |
|---|---|---|
| NUC-02 | Partida | Pasa al operar: se cambia una regla y se reinicia antes de la primera foto, y el registro se reproduce con reglas distintas sin aviso. |
| TEC-01 | Partida | Cambiar la sangría de una línea del documento de tecnologías aborta la carga. Falla con ruido al arrancar, no en silencio; menor. |
| TEC-08 | Extremo, con aviso | Dato alterado: posiciones permutadas en memoria. Ojo: reordenar el catálogo de verdad con una partida viva sí cambiaría qué tecnología es cuál; lo protege hoy la huella de documentos. |
| TEC-02, TEC-03 | Extremo | Puerta interior: índices 64 o 255 pasados a mano; el cargador ya limita a 64. |
| TEC-04, 05, 09 | Extremo | Dato alterado: `faccionesPorAeda` a 0,5 en el JSON. Es un error nuestro de configuración; se cierra validando el rango al cargar. |
| TEC-06, TEC-07 | Extremo | Valor fuera del juego (`u64` desbordado) o llamada equivocada que nadie hace. |
| TEC-10 | Sin fallo | Redacción (fase 6). |

### política

| Caso | Marca | Justificación |
|---|---|---|
| POL-01 | Partida | Si el rey es su propio embajador, la salida de otro ciudadano o el despido de un mercenario le quita la embajada. Órdenes normales. |
| POL-02 | Regla | Decisión aprobada: quien propuso debe seguir siendo rey o embajador al aceptar. Reproducido en el mundo real. |
| POL-03, 04, 06, 07 | Extremo | Puerta interior o dato alterado: ID de facción o de relación repetido, unión inválida o ciudadanía doble inyectados directamente. El plan anota que no se reproducen por órdenes. |
| POL-09 | Extremo | Dato alterado: catálogo de ocho sigilos. Conviene mirar una vez cuántos sigilos tiene el real frente al máximo de facciones. |
| POL-05, 08, 10 a 12 | Sin fallo | Verdes o inspección. |

### militar

| Caso | Marca | Justificación |
|---|---|---|
| MIL-03 | Partida | Un repostaje que mueve cero se acepta y da aviso y progreso. Órdenes normales. |
| MIL-02 | Partida | Es BASE-04. |
| MIL-01 | Regla | Hoy separar recorta la fracción y una prueba original lo admite. Decisión aprobada: parte entera para quien sale más lo que no cabe en origen. |
| MIL-04, 06, 09 | Extremo | Puerta interior: `con_capacidad`, reposición de 0 o −1 y lista de escuadras falsa; el núcleo filtra o deriva los datos. |
| MIL-05, 07, 08, 10 a 14 | Sin fallo | Verdes, diseño actual o inspección. |

### mercenarios

| Caso | Marca | Justificación |
|---|---|---|
| MER-01 | Regla | Decisión aprobada: el general va antes que el gobernador, sea cual sea el orden de entrada. Pasa en partida con los dos cargos en la misma plaza. |
| MER-07 | Regla, de efecto lejano | Decisión aprobada: precio por nivel real. Solo se nota con héroes por encima del nivel 255; conviene confirmar si la curva de experiencia deja llegar. |
| MER-03 | Extremo | Valor fuera del juego: valor propio de 10^14 milésimas. |
| MER-04 | Extremo | Puerta interior: rango o escalón 0, 6 o 255 pasados a mano. |
| MER-05, 06, 10 | Extremo | Dato alterado: `monedasPorOro` o reintentos a cero, nombre de 4096 caracteres. Se cierran al cargar. |
| MER-08 | Extremo | Días 2, 1, 2: el reloj no retrocede. |
| MER-02, 09, 11, 12 | Sin fallo | Verdes o redacción. |

### combate

El informe de batalla llega de fuera del motor (servidor de batallas, lanzador). Un informe incoherente no es un extremo: es la frontera que el motor tiene que defender.

| Caso | Marca | Justificación |
|---|---|---|
| BAT-01 | Partida | Se aceptan 25 bajas con cero desplegados. |
| BAT-02 | Partida | Con dos dueños del Tesoro se mueve oro (50 610 → 59 701) aunque gane el defensor. |
| BAT-07 | Partida | Dos tokens para un héroe en la asignación inicial. Menor. |
| BAT-03, BAT-04 | Regla | Decisiones aprobadas: experiencia solo con al menos un soldado desplegado; sin heridas para quien no participó. |
| BAT-06 | Extremo | Valor fuera del juego: `i64::MAX` supervivientes; el relé usa `u32`. |
| BAT-12 | Extremo | Puerta interior: la vía normal valida antes. |
| BAT-05, 08 a 11, 13 a 18 | Sin fallo | Verdes, inspección o redacción. |

### contrato

| Caso | Marca | Justificación |
|---|---|---|
| CON-08 | Partida | Un cliente sin foto que recibe niebla parcial entra en pánico, y un tramo fuera de rango deja el destino a medias. Visto en el cliente de referencia. |
| CON-09 | Partida | A veces el parcial pesa más que la completa (318 frente a 312 bytes). Solo tráfico. |
| CON-03 | Extremo | Puerta interior: una delta con el campo repetido. El emisor ya deduplica; no se vio en tráfico real. Decisión aprobada de deduplicar al aplicar: barata. |
| CON-07 | Extremo | Puerta interior: reutilizar a mano la huella de otra entidad; el servidor indexa por clave. |
| CON-01, 02, 04 a 06, 10 a 18 | Sin fallo | Verdes, coste sin umbral o inspección. |

### acceso

| Caso | Marca | Justificación |
|---|---|---|
| ACC-01 | Partida | Si no se puede leer el fichero de sesiones o de cuentas (permisos, antivirus, disco), el servidor arranca como instalación nueva y lo pisa. |
| ACC-04 | Partida | El contador de fallos se reinicia o no según el tamaño del mapa (4096). |
| ACC-06 | Partida | Un registro dañado cuenta como contraseña mala del usuario. |
| ACC-07 | Partida | Un token cerrado sigue mandando órdenes por el canal ya abierto. Decisión aprobada: cerrar sus conexiones. |
| ACC-08 | Partida | El 429 sale con el texto «Internal Server Error». |
| ACC-05 | Sin fallo | Comportamiento documentado; solo avisarlo en administración. |
| ACC-02, 03, 09, 10 | Sin fallo | Verdes o inspección. |

### servidor

| Caso | Marca | Justificación |
|---|---|---|
| SRV-01 | Partida | Una respuesta de crónica que no cabe se descarta en silencio y deja el cupo de órdenes ocupado. |
| SRV-02 | Partida | Una segunda conexión con mundo incompatible tira la buena y deja al héroe en el mundo sin salida programada. |
| SRV-03, SRV-04 | Partida | Con la cola del núcleo llena no se contesta el ping; la sustitución de sesión depende de un plazo fijo de 5 s. |
| SRV-08 | Partida | Un texto libre que contiene «heroe-42» hace que se añada un nombre al mensaje. |
| SRV-09 | Partida | Se pierde el aviso de «amigo conectado» si la entrega falla. |
| SRV-05, SRV-07 | Sin fallo | Cola sin límite y contadores retenidos: riesgo real a largo plazo, sin agotamiento demostrado. |
| SRV-06, 10 a 12 | Sin fallo | Inspección o redacción. |

### lanzador

| Caso | Marca | Justificación |
|---|---|---|
| LAN-01 a LAN-06 | Partida | Mensajes pendientes hasta reconectar, refuerzo perdido sin puerto, secuencia entregada dos veces, cola vaciada sin entregar, trama cortada y acuses repetidos: todo ocurre con cortes de red normales. |
| LAN-08 | Partida | Si faltan las reglas, el relé resuelve con poder cero y da la victoria al defensor. Es un fallo de configuración, pero silencioso y con efecto en la partida. |
| LAN-12 | Partida | Repetir un ticket en espera lo retrasa y admite una revisión anterior. Menor. |
| LAN-09 | Regla, sin decidir | La resolución numérica del relé (bajas 5/25) frente a la del motor: falta comparar y decidir si se conserva. |
| LAN-07, 10, 11 | Sin fallo | Inspección sin reproducir. |

## Decisiones aprobadas que son cambio de regla

Estas no son arreglos. Cuando se implementen cambian lo que hace el juego y arrastran versión, Mechanics, canon y, donde se indica, a los clientes.

| Casos | Qué cambia para el jugador | A quién más toca |
|---|---|---|
| RUT-02, 03, 24 | Tiempos y trazado de las marchas | Cliente (previsión de ruta), bots |
| TER-01, 02, 03 | Forma de la frontera, repostaje y fundación en la línea | Cliente y Conquest (dibujo del territorio), bots |
| VIS-01 | Cuándo salta el primer contacto con otra Facción | Cliente (avisos) |
| ENC-12 | Una columna de un solo punto puede ser encontrada | — |
| COM-04, 05 | Comisión, progreso y Camino Real con el almacén lleno | Cliente (textos del trueque) |
| MIL-01 | Víveres al separar columnas | — |
| MER-01, 07 | Quién manda al contratado; precio a niveles altos | Cliente (ficha del contrato) |
| BAT-03, 04 | Experiencia de reservas y heridas de ausentes | Cliente e informes de batalla |
| POL-02 | Una anexión cae si el proponente pierde el cargo | — |
| ACC-07, SRV-02, SRV-04 | Cerrar sesión corta la conexión abierta | Cliente, Conquest, bots (reconexión) |

Sin contestar todavía: LOCAL-02 (carga residual), LOCAL-03 (excedente al bajar capacidad), salto de exploración en visión, experiencia comercial, OBJ-06 con facción sin plazas y LAN-09.

## Reglas de la casa para las fases 5 a 7

El plan vivo no las recoge y obligan en cuanto se toque producción. Están en `CLAUDE.md` de la raíz; aquí va lo que afecta a esta auditoría.

| Regla | Cómo se aplica aquí |
|---|---|
| **Ponytail en nivel full, siempre** | Todo cambio de código sigue `.claude/skills/ponytail/SKILL.md`: el cambio más pequeño que resuelve el caso. Es el motivo de la marca «Extremo»: no se añade código defensivo para lo que no puede pasar. |
| **`/ponytail-review` antes de cada PR** | Cada tanda de correcciones de la fase 5 la pasa antes de abrir su PR. |
| **Cambios quirúrgicos** | Cada línea cambiada sale del caso que se arregla. No se retoca código, comentarios ni formato de al lado. La limpieza de comentarios es la fase 6, en commits aparte. |
| **Criterio de éxito comprobable** | Ya lo cumple el plan: la prueba roja del caso es el criterio, y pasa a verde sin tocar su expectativa. |
| **Versión por crate, en el mismo commit** | Arreglo sin cambio de comportamiento sube el tercer número; cambio de regla, de contrato o de comportamiento sube el segundo. Un cambio de `proto/` sube `contrato`. Solo pruebas o comentarios no suben nada (por eso la fase 3 no ha subido ninguna). Una vez por tanda. |
| **Mechanics y canon contra el código** | Todo caso marcado «Regla», y todo arreglo que cambie lo que hace el juego, lleva su ronda final de `Docs/Mechanics` y `Docs/Game` en el mismo PR. Si se contradicen, gana Mechanics y se corrige el canon. En PR grandes, además, la revisión exhaustiva de documentación. |
| **Decisiones en documentación, no en código** | Antes de borrar en la fase 6 un comentario que guarda una decisión, la decisión pasa a Mechanics o a `Decisiones.md`. Los `shortcut:` son la única justificación que se queda en el código. |
| **Atajos marcados** | Un arreglo con un límite conocido lleva `shortcut: <el límite>, <cuándo mejorarlo>`. |
| **Código muerto: tolerancia cero** | Lo que un arreglo deja huérfano se borra en el mismo cambio, tras comprobar que nadie lo usa. Incluye las pruebas rojas de los extremos que se decida no arreglar. |
| **Suite completa con `node scripts/suite.mjs`** | Nunca `cargo test --workspace`. Con el mundo acordado. Para un crate o una prueba, `cargo test -p` como hace el plan. La congelación de la fase 4 y el cierre de la fase 7 se miden con la suite. |
| **Formato de foto y partida nueva** | Si un arreglo cambia lo que se guarda (PER, COL, NUC-02), sube el formato BAN y se avisa de que pide partida nueva. |
| **Otros clientes** | Un cambio de contrato o de regla visible se avisa para el cliente TS, Conquest y BotsBrain; no se dan por adaptados. |

## Sin pasada todavía

Servicio (SVC-01 a 10) y núcleo (NUC-01 a 49) solo tienen la línea del inventario histórico, sin prueba. No se clasifican aquí. Como orientación para cuando toque: por su descripción, NUC-03 a NUC-10, SVC-01 y SVC-02 apuntan a «Partida» (respaldo, apagado, repartidor saturado), y NUC-11 a 14, 37 a 41 y 47 a «Sin fallo» (estructura y redacción).

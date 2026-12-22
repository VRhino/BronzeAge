# Decisiones de la auditoría

[Original](Plan_de_Pruebas_Original.md) · [Plan vivo, pruebas y pendientes](Plan_de_Pruebas.md)

Criterios acordados para las correcciones posteriores. La fase 3 documenta el comportamiento actual y añade pruebas. Una decisión aprobada no implica que el código de producción ya la aplique.

| Casos | Acuerdo y motivo |
|---|---|
| BCH-02, 11 | Analizar la corrida actual y retirar --decisiones conservando el histórico. Anomalías con informe válido dan éxito normal y fallo estricto. Los errores de ejecución fallan siempre. |
| BASE-07, 12 | Usar el último vértice del mismo instante para coincidir con el tramo activo. Evitar sorteos vacíos y rechazar cero antes de avanzar el generador. |
| PER-01 a 03 | Reconstrucción automática con registro completo. Si falta historia tras perder la foto, solo consulta sin órdenes ni guardado. Cualquier daño del registro bloquea hasta revisión manual para conservar evidencia. |
| MUN-01 | Conservar parcelas. Validación geométrica exacta al generar y básica en servidor para evitar repetir el cálculo. |
| RUT-02, 03, 24 | Validar terreno en enlaces directos. Desviar por plaza como último recurso. |
| ENC-12 | Un punto aislado representa espera hasta otro plan para poder detectar encuentros. |
| VIS-01 | Primer contacto por toda visión de facción, incluidas plazas, aliados y Miradas activas. Excluir visión personal de grupo. |
| TER-01 a 03 | Recortar solo la intersección. Empate neutral transitable sin privilegios, repostaje automático ni fundación. El orden de creación no decide la frontera. |
| COM-04, 05 | Cumplimiento y reputación por carga llegada tras peajes. Se pierde el excedente. Solo lo almacenado alimenta el flujo neto, la comisión y Camino Real. Experiencia fija por cumplimiento entre facciones, una vez por acuerdo. |
| POL-02 | Revalidar rey o embajador al aceptar para impedir que se use autoridad caducada. |
| MIL-01 | Reparto entero para quienes salen y traslado del exceso de capacidad. |
| MER-01, 07 | Priorizar general elegible sobre gobernador y mantener niveles reales por encima de 255. |
| BAT-03, 04 | Mínimo de una unidad de experiencia para desplegados. Sin heridas para ausentes. |
| CON-R2 | Deduplicar máscaras y validar la niebla completa. Ante fallo pedir foto. Verificar identidad y medir tamaños antes de optimizar. |
| ACC-R2 | Preservar archivos ilegibles y detener carga. Avisar de invitaciones temporales. Reiniciar límite tras un minuto, distinguir datos dañados y comunicar exceso de solicitudes. |
| SRV-02, 04 y ACC-07 | Validar antes de sustituir sesión. Aplicar desconexión normal de 2 min 30 s al quedar sin sesiones. Cerrar todas las conexiones del token revocado y conservar las demás. |
| SRV-01, 03 | Acotar esperas y cerrar sesiones lentas imposibles de sincronizar para evitar pérdidas silenciosas de respuestas. |

Ver el [registro de consolidación](Consolidacion.md) para los temas aún sin aprobar.

## LAN-R2 · Continuidad de las batallas

Aprobado para lanzador, servicio, núcleo y persistencia. Implementación pendiente.

- Persistir el modo de resolución por partida y conservarlo al restaurar. En modo numérico y en combates sin humanos se mantienen las bajas por escuadra del 5 % para el ganador y 25 % para el perdedor, con el redondeo actual. No imponer esos porcentajes a un combate táctico.
- En modo servidor de batallas, exigir al menos un servidor operativo al arrancar. Distribuir la carga entre servidores activos configurables. Si queda uno, continuar y avisar al administrador. Con servidores sanos ocupados, encolar por turno.
- Si falla un servidor, reasignar sus batallas humanas a otro. Opción A aprobada por su menor complejidad. Reiniciar desde el ticket original con los participantes, tropas y condiciones iniciales. Se pierde el avance táctico del intento fallido. Descartar efectos parciales y resultados tardíos del intento sustituido. Aplicar una sola vez el resultado válido.
- Si todos caen, detener tiempo y órdenes, guardar el estado consistente y los tickets pendientes, notificar, desconectar a los jugadores y cerrar el servidor de partida. Sin conversión automática a números ni espera indefinida con clientes conectados. Recuperar con capacidad disponible y sin contabilizar el tiempo de caída.

Pruebas de aceptación pendientes: caída de un nodo con batalla activa, saturación sin caída, llegada tardía del resultado viejo, pérdida total, fallo de guardado y restauración en carpeta vacía con identidad, modo y tickets intactos. Se mantienen los criterios PER de recuperación.

## NUC-R2 · Decisiones aprobadas para Núcleo

Criterios para las correcciones. [Resultados previos](Resultados/fase3-nucleo/resultados.csv). Aplicados en #118 y #121, salvo NUC-18, que se conserva como evidencia.

| Casos | Acuerdo y comprobación |
|---|---|
| NUC-01, 02 | Identidad inmutable desde el inicio. Validar identificador de partida, mundo, semilla, formato, huella de reglas y modo de batalla antes de reproducir órdenes, con y sin foto. Bloquear incompatibilidades y explicar la discrepancia. |
| NUC-03, 04 | Confirmar la escritura efectiva antes de comunicar éxito en respaldo o apagado. Ante fallo, preservar los datos anteriores y propagar el error al operador. Verificar junto a SVC-01 y SVC-02. |
| NUC-05 | Cerrar el salto de reloj con el instante alcanzado. Comprobar historial sin retrocesos y plazos tras el salto. |
| NUC-06, 35 | Rechazar el identificador de petición vacío antes de ejecutar. Si se reintenta una creación ya aplicada, devolver las referencias originales sin repetir sus efectos. Comprobar reconexión y compatibilidad de clientes. Sustituye la propuesta histórica D-230. |
| NUC-07, 08 | Aislar el repartidor saturado o caído, reconstruir su réplica y resincronizar sus sesiones. El núcleo continúa sin bloquearse ni descartar cambios silenciosamente. |
| NUC-18 | Conservar la evidencia del lote mixto de salto y marcha. Excluir de correcciones mientras el servidor no use esa combinación. |
| NUC-36 | Conservar la semántica del contrato. Rechazar si la versión actual superó la esperada. |

Ver el [estado consolidado](Consolidacion.md). Las observaciones técnicas siguen en la [criba](Criba_de_Casos.md).

## R33 · Capacidad y orden Desechar

- LOCAL-03, ASE-05 y ASE-06 aprobados. Conservar las fracciones que caben y perder exclusivamente el exceso sobre el tope físico, sin generar avisos de pérdida. No reaparece al ampliar capacidad.
- Nueva necesidad de juego. Desechar recursos de una caravana o del carro del héroe desde cualquier punto para poder liberar espacio sin almacén. Es una orden voluntaria. Ver alcance en R34. Implementación pendiente.

## R34 · Acuerdos para la fase 4

Se conserva la numeración de la [consolidación](Consolidacion.md). Las reglas aprobadas orientan las correcciones y pruebas de aceptación. Esta ronda no modifica el motor.

| Punto | Decisión | Efecto que comprobar |
|---|---|---|
| 1 · LOCAL-02, COM-01/02 | Excluir del reparto automático las caravanas con carga residual. En manual exigir vaciarlas antes de preparar otro envío. Permitir descargar lo que quepa en casa o desechar voluntariamente. | No sustituir el contenido, sobrecargar ni reservar stock si se rechaza el envío. |
| 1 y 2 · Desechar | Orden voluntaria para seleccionar recurso y cantidad o todo ese recurso, confirmar y destruir sin compensación ni aviso global. Desde cualquier ubicación de la caravana o carro del héroe. Respetar autoridad logística, líder para carga común y bloqueo en batalla activa. | Sin almacén próximo, en marcha o en origen, conservar vehículo y otros recursos. Reintentar no descuenta dos veces. Comprobar posible retorno instantáneo con escolta y avisar a los clientes del contrato nuevo. |
| 2 · COM-07 | Al cancelar durante la preparación, devolver solo lo que quepa y retener el resto a bordo. En tránsito se sigue rechazando. | De 10 con hueco para 3 quedan 7 en el carro. No se repite el reintegro. Distinguir de una entrega final. |
| 3 · LOCAL-03 | Mantener el tope físico y perder solo el excedente sin avisos. | No reaparece al ampliar capacidad. |
| 4 · VIS-02/03 | Mantener la clasificación de R33 para el salto artificial. | La vuelta real conserva la exploración previa. No excluir los casos de tangencia y horizonte. |
| 5 · COM-04/05 | Experiencia fija para ambas facciones distintas una vez al cumplir el trueque, aunque el almacén se haya llenado. | Ninguna por comercio interno ni repetida por entregas parciales o reintentos. Comisión, flujo neto y Camino Real siguen ligados a lo almacenado. |
| 6 · D-233 | Aplazar hasta después de los cambios del motor. | Sin cambio de captura durante la estabilización. Ver condiciones de revisión en la consolidación. |
| 7 · SVC-04, D-249 | Guardar si la partida se creó con relieve y su identidad. Exigir presencia, lectura y validación del relieve esperado. Permitir partidas nacidas sin relieve. | Ausente, corrupto, diferente o ilegible bloquea si se esperaba. Permitir reintentar tras corregirlo. Si una partida antigua carece de datos, el operador confirma la configuración antes de fijarla. |

## R36 · Entrega y alcance de fase 5

Acuerdos del 20 de diciembre tras revisar [la propuesta de la criba](Criba_de_Casos.md#propuestas-de-la-revisión-del-20-de-diciembre-antes-de-la-fase-5). Prevalecen sobre las propuestas previas.

- **Ramas.** Mantener historial, mediciones, pruebas de extremos y seguimiento en `auditoria/pruebas`. Abrir cada rama de entrega desde `origin/main` actualizado. Un PR por crate principal con las dependencias necesarias explicadas en el PR. QA va aparte por ser infraestructura. Revisar localmente antes de abrir y en la nube con `/ponytail-review` antes de integrar. Conservar las [reglas de la casa](Criba_de_Casos.md#reglas-de-la-casa-para-las-fases-5-a-7).
- **Pruebas.** Incluir en cada PR las pruebas pertinentes. Excluir las de extremos aplazados y conservarlas en auditoría. Verificar el fallo previo, los controles y la corrección. Si una prueba verde describe el defecto, demostrar que la expectativa corregida falla sobre el código anterior. Comparar por nombre con la base del PR y, en auditoría, con fase 4. Indicar en el PR las diferencias de inventario y los resultados. Mantener `Resultados/` fuera de main.
- **Persistencia y acceso.** Empezar por PER-01 a 03 con sus consumidores. Para ACC-01 comprobar en Windows y Linux la lectura denegada de cuentas y sesiones, incluido el arranque del servicio. En Linux verificar que el usuario de la prueba recibe realmente la denegación. Conservar la cobertura multiplataforma de datos inválidos.
- **Identidad y relieve.** Revisar NUC-01 a 04 y SVC-01 a 04. Distinguir ausencia de errores de lectura y validación en el servicio. Inventariar lo que ya se puede validar con foto y con registro solo. Coordinar los campos nuevos de identidad, reglas, relieve y, si procede, modo de batalla en una sola subida de BAN y anunciar cuándo se requiere partida nueva. Sigue vigente R34 para partidas antiguas.
- **Comercio.** Incluir Desechar en fase 5 junto a COM-01, COM-02 y COM-07. Conservar el sobrante y permitir al jugador liberar capacidad desde cualquier lugar sin depender de un almacén. Aplicar las condiciones de R34 tanto a caravanas como a carros de héroes. Probar cancelación con devolución parcial, descarte de ese resto, reintento y posterior reutilización. Coordinar la interfaz con la descarga por recurso del [anexo del diseño 94](https://github.com/VRhino/BronzeAge/blob/86725915/Docs/Disenos_Por_Implementar/Orden_Hambre_Y_Levantamiento.md). Descargar transfiere recursos al almacén y desechar los destruye tras confirmar. Incluir contrato y documentar el impacto en cliente TS, Conquest y BotsBrain.
- **Batallas.** LAN-01 a 06 siguen en fase 5. La [redundancia LAN-R2](../Disenos_Por_Implementar/Redundancia_De_Batallas.md) queda aprobada para después de la estabilización. La captura de carros D-233 continúa aplazada.

## R43 · Deuda técnica y próximas entregas

21 de diciembre de 2026. Víctor aprobó mantener separadas las fases y registrar desde ahora la deuda de las PR anteriores y posteriores.

- En fase 5 buscar implementaciones y pruebas reutilizables en todo el repositorio antes de añadir lógica. Corregir duplicaciones y antipatrones vinculados directamente al caso. Evitar comentarios que repitan el código. Los cambios ajenos al fallo se registran aparte.
- Cada nueva PR incluye la [revisión de reutilización y deuda](Revision_de_PR.md). Indicar lo revisado, lo compartido, lo conservado, lo pendiente y cómo verificarlo. Al integrar, contrastar las correcciones de la revisión y actualizar el [inventario](Deuda_Tecnica_Fase_6.md).
- En fase 6 revisar por este orden el inventario transversal, la lógica compartida, el código muerto y los antipatrones, la simplificación de funciones y estructuras, la documentación y la reducción global del 99 % de comentarios con las excepciones revisadas. Verificar equivalencia y rendimiento en cada tanda. Mantener la validación integral de fase 7.
- Conservar las decisiones en Mechanics o en el registro correspondiente antes de eliminar comentarios. Separar los commits editoriales. Si las excepciones impiden alcanzar el objetivo, presentar el desfase a Víctor. No alterar reglas, formatos o API bajo una etiqueta de limpieza.
- El cierre exige enlazar resolución o conservación justificada por caso y contabilizar aparte lo aplazado, lo no medido y lo que carece de ficha. Se mantienen la criba funcional y las deudas de diseño ya acordadas.

## Fase 7 · Dudas de los informes (2026-12-22)

- Un ejército en batalla sigue descubriendo Facciones. Se conserva.
- Dos torres casi juntas donde se cierra el anillo de la muralla. Se conserva.
- Las plazas, pozos y demás anclas vuelven a admitir vecinos cuando se libera sitio en la ciudad.
- El servidor no arranca si faltan los datos del mundo de una partida que ya existía (hay `partida.id`), ni si la partida tiene héroes de jugadores y no hay ninguna cuenta. Quitar `mundo/` y `partida.id` a la vez sigue empezando otra partida con las mismas cuentas, como hace el despliegue.
- El mundo se guarda más a menudo, para que el arranque tras una caída repita menos.

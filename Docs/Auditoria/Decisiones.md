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
| COM-04, 05 | Reputación por carga llegada tras peajes. Se pierde el excedente y se almacena lo que cabe. Comisiones sobre el neto del Camino Real. |
| POL-02 | Revalidar rey o embajador al aceptar para impedir que se use autoridad caducada. |
| MIL-01 | Reparto entero para quienes salen y traslado del exceso de capacidad. |
| MER-01, 07 | Priorizar general elegible sobre gobernador y mantener niveles reales por encima de 255. |
| BAT-03, 04 | Mínimo de una unidad de experiencia para desplegados. Sin heridas para ausentes. |
| CON-R2 | Deduplicar máscaras y validar la niebla completa. Ante fallo pedir foto. Verificar identidad y medir tamaños antes de optimizar. |
| ACC-R2 | Preservar archivos ilegibles y detener carga. Avisar de invitaciones temporales. Reiniciar límite tras un minuto, distinguir datos dañados y comunicar exceso de solicitudes. |
| SRV-02, 04 y ACC-07 | Validar antes de sustituir sesión. Aplicar desconexión normal de 2 min 30 s al quedar sin sesiones. Cerrar todas las conexiones del token revocado y conservar las demás. |
| SRV-01, 03 | Acotar esperas y cerrar sesiones lentas imposibles de sincronizar para evitar pérdidas silenciosas de respuestas. |

Continúan abiertos LOCAL-02 (reasignación de caravanas), experiencia comercial y saltos de exploración. El plan vivo conserva los detalles de cada ronda.

## LAN-R2 · Continuidad de las batallas

Aprobado para lanzador, servicio, núcleo y persistencia. Implementación pendiente.

- Persistir el modo de resolución por partida y conservarlo al restaurar. En modo numérico y en combates sin humanos se mantienen las bajas por escuadra del 5 % para el ganador y 25 % para el perdedor, con el redondeo actual. No imponer esos porcentajes a un combate táctico.
- En modo servidor de batallas, exigir al menos un servidor operativo al arrancar. Distribuir la carga entre servidores activos configurables. Si queda uno, continuar y avisar al administrador. Con servidores sanos ocupados, encolar por turno.
- Si falla un servidor, reasignar sus batallas humanas a otro. Opción A aprobada por su menor complejidad. Reiniciar desde el ticket original con los participantes, tropas y condiciones iniciales. Se pierde el avance táctico del intento fallido. Descartar efectos parciales y resultados tardíos del intento sustituido. Aplicar una sola vez el resultado válido.
- Si todos caen, detener tiempo y órdenes, guardar el estado consistente y los tickets pendientes, notificar, desconectar a los jugadores y cerrar el servidor de partida. Sin conversión automática a números ni espera indefinida con clientes conectados. Recuperar con capacidad disponible y sin contabilizar el tiempo de caída.

Pruebas de aceptación pendientes: caída de un nodo con batalla activa, saturación sin caída, llegada tardía del resultado viejo, pérdida total, fallo de guardado y restauración en carpeta vacía con identidad, modo y tickets intactos. Se mantienen los criterios PER de recuperación.

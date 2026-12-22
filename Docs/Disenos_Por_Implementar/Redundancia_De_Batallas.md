# Redundancia de servidores de batalla

Diseño cerrado con el autor el 2026-12-20, para después de la estabilización del motor. Entrada 95 de [`Mecanicas a desarrollar.md`](../Mecanicas%20a%20desarrollar.md).

Aprobado para lanzador, servicio, núcleo y persistencia. Implementación pendiente.

- Persistir el modo de resolución por partida y conservarlo al restaurar. En modo numérico y en combates sin humanos se mantienen las bajas por escuadra del 5 % para el ganador y 25 % para el perdedor, con el redondeo actual. No imponer esos porcentajes a un combate táctico.
- En modo servidor de batallas, exigir al menos un servidor operativo al arrancar. Distribuir la carga entre servidores activos configurables. Si queda uno, continuar y avisar al administrador. Con servidores sanos ocupados, encolar por turno.
- Si falla un servidor, reasignar sus batallas humanas a otro. Opción A aprobada por su menor complejidad. Reiniciar desde el ticket original con los participantes, tropas y condiciones iniciales. Se pierde el avance táctico del intento fallido. Descartar efectos parciales y resultados tardíos del intento sustituido. Aplicar una sola vez el resultado válido.
- Si todos caen, detener tiempo y órdenes, guardar el estado consistente y los tickets pendientes, notificar, desconectar a los jugadores y cerrar el servidor de partida. Sin conversión automática a números ni espera indefinida con clientes conectados. Recuperar con capacidad disponible y sin contabilizar el tiempo de caída.

Pruebas de aceptación pendientes: caída de un nodo con batalla activa, saturación sin caída, llegada tardía del resultado viejo, pérdida total, fallo de guardado y restauración en carpeta vacía con identidad, modo y tickets intactos.

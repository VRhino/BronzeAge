# R46 · Coordinación de la fase 5

**26 casos funcionales · cinco ramas · una integración.** La línea A coordina desde local. Para lanzar B, C, D y E, abre cuatro tareas independientes en el repo VRhino/BronzeAge y copia en cada una el bloque inicial de su ficha. Cada tarea tiene su propia copia de trabajo.

**Punto de partida.** Al preparar R46, main está en 04124da2 (#127) y [#128](https://github.com/VRhino/BronzeAge/pull/128) sigue en revisión. Las cinco líneas están preparadas, sin iniciar. La segunda oleada de 16 cambios de reglas, LAN-R2 y D-233 queda fuera.

| Ficha | Ejecución | Casos | Crates | Rama |
|---|---|---:|---|---|
| [A · Batallas y lanzador](A.md) | Local | 2 | combate, lanzador | `fase5/batallas-lanzador-2` |
| [B · Consumo, reloj y cola](B.md) | Nube 1 | 4 | base, militar, cola | `fase5/base-consumo-reloj` |
| [C · Movimiento, encuentros y visión](C.md) | Nube 2 | 4 | base, encuentros, vision | `fase5/movimiento-encuentros-vision` |
| [D · Rutas, territorio, trazado y tecnología](D.md) | Nube 3 | 7 | rutas, territorio, trazado, tecnologia | `fase5/rutas-territorio-trazado` |
| [E · Batch e informes](E.md) | Nube 4 | 9 | batch, informe | `fase5/batch-informes` |

## Arranque común

1. A verifica la integración de #128, revisa su diff y la suite de referencia. Obtiene el SHA completo con `git fetch origin main auditoria/pruebas` y `git rev-parse origin/main`. Comunica ese mismo SHA a las cuatro tareas junto con el bloque de su ficha. Si main cambia, conserva el punto de partida comunicado.
2. Cada agente comprueba que la copia está limpia, que conoce ese commit y que la rama asignada está libre. Si existe, revisa su estado con A antes de reutilizarla. Crea la rama desde el SHA comunicado con el comando de la ficha. Registra el SHA en la PR.
3. Lee CLAUDE.md y las guías ponytail y ponytail-review de la rama de trabajo. Consulta el [plan](../Plan_de_Pruebas.md), la [criba](../Criba_de_Casos.md), las [decisiones](../Decisiones.md), la [revisión R43](../Revision_de_PR.md) y el [inventario](../Resultados/fase6/inventario.csv) desde origin/auditoria/pruebas con git show. La rama de auditoría es de solo lectura para los agentes. Recupera solo los controles aplicables y adapta las API que hayan cambiado. No mezcles el historial de auditoría en main.

## Propiedad y conflictos

- Cada línea edita solo sus crates, pruebas y apartados vinculados de Mechanics y canon. Los nombres de archivo de las fichas son relativos a crates/. Se permite consultar cualquier consumidor. Si hace falta cambiar un crate ajeno, un protocolo o formato compartido, comunica a A el símbolo, motivo, prueba y riesgo. Continúa con los demás casos. A decide el propietario antes del cambio.
- **B y C comparten crates/base/src/lib.rs.** B controla Ritmo y RelojMundo. C controla Plan e interpolar. No reordenar el archivo ni ejecutar formato global. B integra primero. C trabaja en paralelo y conserva su commit local provisional hasta incorporar el main que contiene B. Entonces comprueba los dos conjuntos de pruebas y prepara el commit definitivo con la versión que corresponda sobre la de B. Si B no modifica base, C toma la versión de main. Ninguno debe descartar cambios del otro.
- **Versiones y Cargo.lock.** Cada propietario actualiza el manifiesto en el commit del arreglo y deja que Cargo actualice solo lo necesario. Tercer número para arreglos compatibles, segundo para cambios de comportamiento, reglas o contrato. Solo pruebas o comentarios no suben versión. Ante conflicto, conservar los manifiestos ya integrados y recalcular las entradas afectadas con Cargo. Revisar el diff sin actualizar dependencias ajenas.
- **Documentación.** En el primer informe indica archivo y encabezado previstos. Si se solapan, A asigna la sección a una línea y la otra entrega el texto en la PR. No tocar el plan, la criba, el inventario ni los resultados desde las ramas funcionales.

## Entrega de cada línea

1. Busca soluciones reutilizables en otros crates antes de implementar. Reproduce el fallo en la base y conserva un control positivo. Si no se reproduce o ya hay protección, deja evidencia y propone conservar sin código. Evita defensas especulativas, refactorizaciones generales y cambios de reglas.
2. Aplica la corrección mínima y vuelve a ejecutar los mismos controles. Elimina solo comentarios redundantes vinculados al cambio. Sigue la revisión ponytail-review y documenta cualquier límite pendiente. Separa commits por causa.
3. Ejecuta las pruebas dirigidas de la ficha y `node scripts/suite.mjs` en la rama final con el mundo acordado. Registra entorno, mundo, SHA, correctas, fallos, ignoradas y binarios. Si el entorno carece de artefactos, indica qué falta y deja la PR en borrador hasta completar la validación. No sustituir la suite por cargo test --workspace.
4. Revisa `git diff --check origin/main...HEAD`, archivos modificados y estado. Sube solo tu rama y abre una PR contra main sin fusionar. Incluye la lista de [revisión R43](../Revision_de_PR.md) bajo **Reutilización y deuda técnica** y una fila por caso.

| ID | Base y reproducción | Resultado final y control | Archivos y versión | Pendiente o decisión |
|---|---|---|---|---|
| Caso | SHA, comando, síntoma | Comando, evidencia | Rutas | Riesgo o motivo para conservar |

## Integración a cargo de A

Orden previsto A → B → C → D → E. Las líneas independientes pueden adelantarse si no hay conflictos. Mantener B antes de C. No fusionar automáticamente.

- Antes de cada fusión, comparar contra main actualizado, revisar duplicidades, versiones, documentación y pruebas afectadas. Incorporar main y repetir la suite si cambia el código probado. Elevar al usuario las decisiones de diseño con ejemplo y recomendación.
- Tras cada fusión, revisar el diff definitivo y registrar PR, SHA, pruebas y deuda en auditoria/pruebas. Marcar los casos en revisión hasta comprobar su integración. Distinguir corregido, conservado con evidencia y pendiente.
- Al cerrar, ejecutar la suite sobre main integrado y comparar por nombre con la referencia posterior a #128. Reconciliar los 26 identificadores sin duplicar BASE-04 y MIL-02 como dos arreglos. Conservar los dos IDs para trazabilidad.

# Diseños por implementar

Diseños **cerrados con el autor pero sin implementar**. Aquí viven mientras no existan en el motor: ni `Docs/Game/` (canon) ni `Docs/Mechanics/` llevan cambios sin implementar, porque describen lo que está hecho y su estado actual. Los pendientes se anotan en `Docs/Mecanicas a desarrollar.md` y las ideas sin diseño en `Docs/Ideas a diseñar.md`.

**Al implementar un diseño:** su contenido pasa a `Docs/Mechanics/` (documento nuevo o el existente que cambia, con su nota «Implementado en Rust (fecha, tanda)» y sus bloques `parametros`), el canon se corrige, la entrada de `Mecanicas a desarrollar.md` se borra y el documento de esta carpeta se borra con ella.

| Documento | Diseño | Entrada |
|---|---|---|
| [`Informes_De_Taberna.md`](Informes_De_Taberna.md) | 2026-10-31 | `Mecanicas a desarrollar.md` 65 |
| [`Redundancia_De_Batallas.md`](Redundancia_De_Batallas.md) | 2026-12-20 | `Mecanicas a desarrollar.md` 95 |
| [`Cerco_Arrasar_Y_Tablon.md`](Cerco_Arrasar_Y_Tablon.md) | 2026-12-23 | `Mecanicas a desarrollar.md` 98 |
| [`Fronteras_Y_Vision.md`](Fronteras_Y_Vision.md) | 2026-12-23 | `Mecanicas a desarrollar.md` 99 |
| [`Umbrales_De_Tecnologia.md`](Umbrales_De_Tecnologia.md) | 2026-12-23 | `Mecanicas a desarrollar.md` 100 |
| [`Ciudad_Abandonada_Y_Relevo.md`](Ciudad_Abandonada_Y_Relevo.md) | 2026-12-23 | `Mecanicas a desarrollar.md` 101 |
| [`Rangos_Y_Puerta_Abierta.md`](Rangos_Y_Puerta_Abierta.md) | 2026-12-23 | `Mecanicas a desarrollar.md` 102 |
| [`Encargos_Y_Participacion.md`](Encargos_Y_Participacion.md) | 2026-12-23 | `Mecanicas a desarrollar.md` 103 |
| [`Experiencia_Y_Medallas.md`](Experiencia_Y_Medallas.md) | 2026-12-23 | `Mecanicas a desarrollar.md` 104 |
| [`Decisiones_De_La_Ciudad.md`](Decisiones_De_La_Ciudad.md) | 2026-12-23 | `Mecanicas a desarrollar.md` 105 |
| [`Pagar_Con_Ordenes.md`](Pagar_Con_Ordenes.md) | 2026-12-23 | `Mecanicas a desarrollar.md` 106 |
| [`Tutorial_Elige_Casa.md`](Tutorial_Elige_Casa.md) | 2026-12-23 | `Mecanicas a desarrollar.md` 107 |

## El rediseño del 2026-12-23

Las entradas 98 y 100 a 107 son un solo rediseño, cerrado con el autor ese día. La idea: «incentivar el juego en comunidad». El tablón de encargos es el centro, y lo demás lo alimenta o recoge lo que produce. **Nada se programa hasta que el autor lo ordene.**

| Tanda | Qué entra | Por qué ahí |
|---|---|---|
| 1. Para la prueba del cerco | 98 | Es lo que se va a jugar |
| 2. Para que el mundo no se atasque | 100 y 101 | Ayuda a cualquier partida |
| 3. Para la comunidad | 102, 103 y 104 | Aprovecha el tablón de la tanda 1 |
| 4. Para la ciudad y el mercado | 105 y 106 | Hay que medir sus cifras |
| 5. Para quien llega | 107 | Enseña todo lo anterior |
| 6. Más adelante | 24, el final de temporada | Se diseña después de la prueba del cerco |

Las fronteras (99) se diseñaron aparte. Encajan con la tanda 2: la ciudad abandonada decide cuándo una ciudad deja de empujar (101 §3).

Cambia cuatro reglas que ya estaban cerradas:

| Regla de hoy | Qué cambia | Entrada |
|---|---|---|
| Las misiones no dan planos ni crisoles (2026-11-12) | Los da el juego, con un cupo por ciudad | 103 |
| Toda agresión entre Facciones exige guerra o la declara (2026-10-11) | Solo si el objetivo es de una ciudad o de la Facción | 98 |
| El nivel de una ciudad nunca baja | Baja al arrasarla y al abandonarla | 98 y 101 |
| El cerco permite saquear (2026-12-22) | Se sustituye por arrasar | 98 |

Descartado por el autor: la asamblea, la obra popular, los objetivos marcados para toda la Facción y un premio a la Facción por acoger nuevos. Aparcado hasta tener datos: gremios, mar, materiales exóticos y más capas políticas.

# R46 · E · Batch e informes

## Encargo listo para copiar junto con el SHA común

```text
Trabaja en VRhino/BronzeAge, línea E de R46. Tu rama exclusiva es fase5/batch-informes. Solo aborda BCH-03, BCH-05, BCH-06, BCH-07, BCH-12, BCH-14, BCH-16, INF-02, INF-03.
Ejecuta git fetch origin main auditoria/pruebas y lee estas dos instrucciones completas sin cambiar a la rama de auditoría.
git show origin/auditoria/pruebas:Docs/Auditoria/R46/README.md
git show origin/auditoria/pruebas:Docs/Auditoria/R46/E.md
Usa el SHA común comunicado por coordinación tras integrar #128. Si falta, solicita ese dato antes de crear la rama. No partas de auditoria/pruebas. Respeta la propiedad de archivos y el orden de integración de R46.
Reproduce, corrige, verifica y abre una PR a main con la revisión R43 y evidencias por caso. No fusiones ni escribas en la rama de auditoría. Entrega el enlace, SHA, resultados y decisiones pendientes.
```

## Alcance

Crates asignados — batch, informe. Agrupa los commits por métricas, semáforo y publicación. Trabaja sobre el motor actual. No reejecutes versiones antiguas ni sobrescribas informes históricos. No cambies las reglas económicas para alterar el resultado.

| Caso | Control y alcance |
|---|---|
| BCH-03 | En `batch/src/simpob.rs` diferencia hambre acumulada de déficit actual. Con consumo 600 de 600 no atribuyas un déficit de trigo. Añade un control con déficit real. |
| BCH-05 | En `simmil.rs` compara corrida continua y restaurada, seis plazas, un día y semilla 42. Distingue totales de contadores del tramo y comprueba el estado final. |
| BCH-06 | Comprueba que variar el historial de consumo o los datos de un pueblo altera la huella relevante. Repetir la misma semilla y entradas debe ser determinista. |
| BCH-07 | En `armarmil.rs` identifica correctamente tiempo transcurrido y CPU. Verifica unidades y etiquetas. |
| BCH-12 | En `armar.rs` evalúa el semáforo antes del redondeo de presentación. Prueba ambos lados del umbral junto con INF-02. |
| BCH-14 | Contrasta las etiquetas BAN42 con la versión vigente del motor y reutiliza su fuente si existe. |
| BCH-16 | En `batch/src/main.rs` simula un fallo entre JSON, HTML y SVG dentro de un directorio temporal. Evita dejar una entrega mezclada y verifica el camino normal. |
| INF-02 | En `informe/src/lib.rs` distingue invariantes estrictos de métricas con tolerancia. Usa 1,0004 frente al máximo 1. Conserva la política de salida de BCH-11. |
| INF-03 | En `informe/src/render.rs` distingue el cero informativo de un dato ausente en el resumen y en la salida visible. |

## Ejecución

Con la copia limpia y la variable de entorno BASE_R46 fijada al SHA común, usa Bash en el entorno de trabajo.

```bash
git switch --no-track -c fase5/batch-informes "${BASE_R46:?Falta el SHA acordado}"
cargo test --profile suite -p batch -p informe
node scripts/suite.mjs
```

Comunica a A cualquier cruce de propiedad. Incluye el resultado de cada control y el entorno de ejecución en la PR.

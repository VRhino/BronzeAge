# R46 · A · Batallas y lanzador

## Encargo listo para copiar junto con el SHA común

```text
Trabaja en VRhino/BronzeAge, línea A de R46. Tu rama exclusiva es fase5/batallas-lanzador-2. Solo aborda BAT-07, LAN-12.
Ejecuta git fetch origin main auditoria/pruebas y lee estas dos instrucciones completas sin cambiar a la rama de auditoría.
git show origin/auditoria/pruebas:Docs/Auditoria/R46/README.md
git show origin/auditoria/pruebas:Docs/Auditoria/R46/A.md
Usa el SHA común comunicado por coordinación tras integrar #128. Si falta, solicita ese dato antes de crear la rama. No partas de auditoria/pruebas. Respeta la propiedad de archivos y el orden de integración de R46.
Reproduce, corrige, verifica y abre una PR a main con la revisión R43 y evidencias por caso. No fusiones ni escribas en la rama de auditoría. Entrega el enlace, SHA, resultados y decisiones pendientes.
```

## Alcance

Crates asignados — combate, lanzador. Fuera de alcance quedan LAN-R2, la captura de carros, el balance y sustituir la cola por rendimiento sin medición.

| Caso | Control y alcance |
|---|---|
| BAT-07 | En `combate/src/ciclo.rs` compara `registrar_asignacion` y `registrar_tokens`. Comprueba que dos tokens para el mismo héroe no dejan dos credenciales vigentes. Conserva el caso de dos héroes distintos y el control por intento, servidor y revisión. |
| LAN-12 | En `lanzador/src/lib.rs` revisa `ticket` y `siguiente_esperando`. Sin puertos libres encola B y C, repite B con revisión inferior, igual y superior. Al liberar puerto B sigue primero y conserva la revisión más reciente. Comprueba que C sale una vez. |

## Ejecución

Con la copia limpia y la variable de entorno BASE_R46 fijada al SHA común, usa Bash en el entorno de trabajo.

```bash
git switch --no-track -c fase5/batallas-lanzador-2 "${BASE_R46:?Falta el SHA acordado}"
cargo test --profile suite -p combate -p lanzador
node scripts/suite.mjs
```

En PowerShell usa `$env:BASE_R46` en lugar de la expansión de Bash. A también coordina la integración según el documento común.

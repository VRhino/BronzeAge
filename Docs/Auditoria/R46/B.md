# R46 · B · Consumo, reloj y cola

## Encargo listo para copiar junto con el SHA común

```text
Trabaja en VRhino/BronzeAge, línea B de R46. Tu rama exclusiva es fase5/base-consumo-reloj. Solo aborda BASE-04, MIL-02, BASE-05, COL-05.
Ejecuta git fetch origin main auditoria/pruebas y lee estas dos instrucciones completas sin cambiar a la rama de auditoría.
git show origin/auditoria/pruebas:Docs/Auditoria/R46/README.md
git show origin/auditoria/pruebas:Docs/Auditoria/R46/B.md
Usa el SHA común comunicado por coordinación tras integrar #128. Si falta, solicita ese dato antes de crear la rama. No partas de auditoria/pruebas. Respeta la propiedad de archivos y el orden de integración de R46.
Reproduce, corrige, verifica y abre una PR a main con la revisión R43 y evidencias por caso. No fusiones ni escribas en la rama de auditoría. Entrega el enlace, SHA, resultados y decisiones pendientes.
```

## Alcance

Crates asignados — base, militar, cola. En base solo te corresponden Ritmo y RelojMundo. Usa pruebas específicas en base/tests/r46_consumo.rs si necesitas un archivo nuevo. Tú integras primero el cambio de versión de base. Si cambia la representación persistida, comunica el impacto antes de modificar el formato.

| Caso | Control y alcance |
|---|---|
| BASE-04 | En `base/src/lib.rs`, revisa `Ritmo::reanclado` y contrasta dos mitades de consumo frente a un intervalo completo. Comprueba el resto y el instante de agotamiento. |
| MIL-02 | Misma causa que BASE-04. Valida en `militar/src/racion.rs` y revisa `escuadra.rs`. Con 35 000 y gasto 181, compara 34 819 frente a 34 820 y los 166 ms de diferencia. No dupliques el arreglo. |
| BASE-05 | En `RelojMundo::pared_de` verifica el primer instante de pared que alcanza el objetivo. Factor 1,5, ancla (100, 50), mundo 52. Controla factor 1 y pausa. |
| COL-05 | En `cola/src/lib.rs` compara antes y después de restaurar, consultas a 120 y 150, secuencia y hash final. Distingue una consulta extra de una ejecución adelantada. |

## Ejecución

Con la copia limpia y la variable de entorno BASE_R46 fijada al SHA común, usa Bash en el entorno de trabajo.

```bash
git switch --no-track -c fase5/base-consumo-reloj "${BASE_R46:?Falta el SHA acordado}"
cargo test --profile suite -p base -p militar -p cola
node scripts/suite.mjs
```

Comunica a A cualquier cruce de propiedad. Incluye el resultado de cada control y el entorno de ejecución en la PR.

# R46 · C · Movimiento, encuentros y visión

## Encargo listo para copiar junto con el SHA común

```text
Trabaja en VRhino/BronzeAge, línea C de R46. Tu rama exclusiva es fase5/movimiento-encuentros-vision. Solo aborda BASE-07, ENC-03, VIS-02, VIS-03.
Ejecuta git fetch origin main auditoria/pruebas y lee estas dos instrucciones completas sin cambiar a la rama de auditoría.
git show origin/auditoria/pruebas:Docs/Auditoria/R46/README.md
git show origin/auditoria/pruebas:Docs/Auditoria/R46/C.md
Usa el SHA común comunicado por coordinación tras integrar #128. Si falta, solicita ese dato antes de crear la rama. No partas de auditoria/pruebas. Respeta la propiedad de archivos y el orden de integración de R46.
Reproduce, corrige, verifica y abre una PR a main con la revisión R43 y evidencias por caso. No fusiones ni escribas en la rama de auditoría. Entrega el enlace, SHA, resultados y decisiones pendientes.
```

## Alcance

Crates asignados — base, encuentros, vision. En base solo te corresponde Plan y, si se demuestra necesario, interpolar. Para pruebas nuevas usa base/tests/r46_plan.rs. Prepara la solución en paralelo pero aplica el orden B → C de R46 antes de publicar la versión final. Mantén fuera ENC-12, VIS-01 y las reglas de viaje.

| Caso | Control y alcance |
|---|---|
| BASE-07 | En `base/src/lib.rs` contrasta `Plan::posicion_en` y `tramo_en`. Rige el último vértice del mismo instante. Prueba saltos iniciales, interiores y finales, con controles a t−1 y t+1 ms. No agrupes instantes cercanos. |
| ENC-03 | En `encuentros/src/rejilla.rs` comprueba que se encuentra el destino del salto final, se descarta el contacto ficticio interior y no aparece un barrido del espacio intermedio. Conserva el radio de 2 u. |
| VIS-02 | Revisa `ultima_vez` en visión. Contrasta el último instante junto a la tangencia con una referencia independiente por milisegundo en un tramo corto, 101 ms frente a 0. |
| VIS-03 | En `vision/src/tramo.rs` verifica la tangencia y los recortes de horizonte de 30 000, 29 999 y 20 000 ms. Respeta el final real del tramo. |

## Ejecución

Con la copia limpia y la variable de entorno BASE_R46 fijada al SHA común, usa Bash en el entorno de trabajo.

```bash
git switch --no-track -c fase5/movimiento-encuentros-vision "${BASE_R46:?Falta el SHA acordado}"
cargo test --profile suite -p base -p encuentros -p vision
node scripts/suite.mjs
```

Comunica a A cualquier cruce de propiedad. Incluye el resultado de cada control y el entorno de ejecución en la PR.

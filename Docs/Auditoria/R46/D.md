# R46 · D · Rutas, territorio, trazado y tecnología

## Encargo listo para copiar junto con el SHA común

```text
Trabaja en VRhino/BronzeAge, línea D de R46. Tu rama exclusiva es fase5/rutas-territorio-trazado. Solo aborda RUT-16, RUT-21, TER-09, TRA-04, TRA-10, TRA-22, TEC-01.
Ejecuta git fetch origin main auditoria/pruebas y lee estas dos instrucciones completas sin cambiar a la rama de auditoría.
git show origin/auditoria/pruebas:Docs/Auditoria/R46/README.md
git show origin/auditoria/pruebas:Docs/Auditoria/R46/D.md
Usa el SHA común comunicado por coordinación tras integrar #128. Si falta, solicita ese dato antes de crear la rama. No partas de auditoria/pruebas. Respeta la propiedad de archivos y el orden de integración de R46.
Reproduce, corrige, verifica y abre una PR a main con la revisión R43 y evidencias por caso. No fusiones ni escribas en la rama de auditoría. Entrega el enlace, SHA, resultados y decisiones pendientes.
```

## Alcance

Crates asignados — rutas, territorio, trazado, tecnologia. Separa en commits rutas y territorio, trazado y tecnología. Excluye RUT-02/03/24, TER-01/02/03 y cambios de generación del mundo.

| Caso | Control y alcance |
|---|---|
| RUT-16 | Contrasta la ruta con descuento del 50 % frente al coste mínimo de referencia en un grafo pequeño. Separa el ejemplo sintético de los escenarios reproducidos en partida. RUT-09 aporta contexto. |
| RUT-21 | Corta antes del nodo 6 y comprueba que el punto 5 conserva el ID. Controla el corte interior sin inventar un nodo. |
| TER-09 | En `territorio/src/parcelas.rs` compara dos centros de igual densidad a 8 u con distancias truncadas iguales. Comprueba también un empate exacto y el criterio de desempate vigente. |
| TRA-04 | Localiza el vector de hash de la auditoría. Verifica si ya está protegido en main con una constante independiente. Evita comparar el resultado consigo mismo. |
| TRA-10 | Reproduce una colocación con ID repetido. Comprueba el motivo del rechazo y que calles y piezas se conservan. Revisa los consumidores antes de cambiar una firma. |
| TRA-22 | Contrasta la cabecera con `LAYOUT_VERSION` vigente. No incrementes el formato para arreglar la documentación. |
| TEC-01 | Prueba el cambio de sangría sobre una copia aislada. Conserva las 39 posiciones históricas y revisa las entradas actuales. No edites el catálogo real para que pase. |

## Ejecución

Con la copia limpia y la variable de entorno BASE_R46 fijada al SHA común, usa Bash en el entorno de trabajo.

```bash
git switch --no-track -c fase5/rutas-territorio-trazado "${BASE_R46:?Falta el SHA acordado}"
cargo test --profile suite -p rutas -p territorio -p trazado -p tecnologia
node scripts/suite.mjs
```

Comunica a A cualquier cruce de propiedad. Incluye el resultado de cada control y el entorno de ejecución en la PR.

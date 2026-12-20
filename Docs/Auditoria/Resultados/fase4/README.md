# Fase 4 · Referencia ampliada del 20 de diciembre de 2026

**Se conserva la cobertura original.** Se encontraron las 3.056 pruebas originales y cada una mantuvo su estado. Ningún fallo previo, desaparición o cambio de estado en ese conjunto. La salida global fue 1 por los fallos de las pruebas añadidas. Las cifras cuentan pruebas, varias pueden reproducir el mismo defecto.

| Conjunto del perfil suite | Aprobadas | Fallidas | Ignoradas | Total |
|---|---:|---:|---:|---:|
| [Original](../base-c3332d6a/) | 3.038 | 0 | 18 | 3.056 |
| Añadidas | 168 | 191 | 11 | 370 |
| Ampliada | 3.206 | 191 | 29 | 3.426 |

[Comparación nominal](pruebas.csv) · [Resumen por crate](resumen.csv) · [173 binarios](binarios.csv) · [Fallos y ubicaciones](fallos.csv) · [Exclusiones](exclusiones.csv) · [Controles](controles.txt) · [Entorno y huellas](entorno.json)

## Qué se comparó

Producción de referencia en `c3332d6a`. Hasta `8ce932ff` solo cambiaron dos documentos de diseño. La ampliación hasta `2d5de49f` modifica pruebas y documentación. Para revisar el cambio se puede ejecutar `git diff 8ce932ff 2d5de49f -- . ':!Docs'`. Los ensayos de batch exigen el mundo acordado en vez de terminar en silencio si falta. Los auxiliares de grupos y taberna mantienen el muestreo original de 0 ms. No hubo sustituciones de pruebas de la referencia.

Se contrastó el inventario de Cargo y los listados de cada ejecutable con los registros individuales. Clave de comparación por crate, binario y nombre de prueba. Los 173 resúmenes coinciden con las líneas individuales, sin duplicados, filtros ni omisiones por falta de mundo. Se comprobó también la lista de ignoradas. Esto permite verificar el total independientemente de los problemas conocidos del ejecutor.

## Interpretación de los resultados

- De las 198 pruebas Rust que fallaron entre ambas ejecuciones, 195 tienen un fallo anterior con el mismo nombre en los CSV de fase 3. Los otros tres casos están documentados en [INF-R1 y la revisión de BCH-02](../../Plan_de_Pruebas.md). INF-03 agrupa la ausencia de medición con cero e INF-05 desborda al dimensionar la imagen. BCH-02 sustituyó una prueba añadida en fase 3 por la expectativa aprobada de retirar la importación de decisiones históricas. Las rutas de antecedentes en el CSV parten de Resultados, salvo las referencias al plan.
- Con mundo y relieve se ejecutaron aparte las 11 nuevas ignoradas. Pasaron 4 y fallaron 7. Dos corresponden al borde de rutas, dos a la frontera y el repostaje y tres al primer contacto por plaza, aliado y Mirada activa. Estas 11 permanecen en la columna de ignoradas del recuento oficial. Las 18 mediciones originales quedaron fuera.
- Los 25 grupos de documentación terminaron sin errores y sin ejemplos ejecutables. Generador de parcelas 6 de 6. Ejecutor de Node 4 de 8. Persisten QA-02 (cero binarios), QA-03 (falta resumen), QA-04 (todo filtrado) y QA-06 (doble cómputo de omisiones).
- El perfil suite deja fuera los fallos exclusivos de release, entre ellos los de secuencias de COL-04 y COL-08. Siguen vigentes las pruebas por perfil del plan. Los experimentos de escala de política y de alteración del documento tecnológico tienen condiciones distintas. Hubo tareas concurrentes durante la ejecución, por lo que estos tiempos no fijan umbrales de rendimiento.

## Reproducción en PowerShell

Usar la revisión de pruebas y las versiones de entorno registradas. Verificar las huellas de Cargo.lock y de los datos de semilla 42. Ejecutar desde la raíz y conservar los registros antes de repetir la suite.

```powershell
node scripts/suite.mjs
cargo test --locked --workspace --profile suite --doc --no-fail-fast
node --test scripts/suite.test.mjs
Push-Location generador
.\node_modules\.bin\vitest.cmd run src/__tests__/parcelas.test.ts --reporter=verbose
Pop-Location

$env:CARGO_INCREMENTAL = '0'
$hash = (Get-Content generador/mundo-acordado.json | ConvertFrom-Json).hash
$env:MUNDO_BIN = (Resolve-Path "generador/salida/mundo/mundo-$hash.bin").Path
cargo test --profile suite --locked -p nucleo --test columnas --test grupos --test taberna --no-fail-fast -- --ignored --show-output
cargo test --profile suite --locked -p mundo --test generado -- --ignored --show-output
cargo test --profile suite --locked -p rutas --lib rut_10_11_30 -- --ignored --show-output
```

## Paso a correcciones

Priorizar los cuatro fallos de QA y volver a contrastar los resultados nominales. Antes de cambiar producción, comprobar la causa de cada rojo y su control. Una caracterización verde de lanzador o servicio puede describir un problema actual. Añadir la prueba de aceptación correspondiente antes de corregirlo. La orden Desechar y la identidad del relieve requieren cubrir los [acuerdos R34](../../Decisiones.md). La captura de carros D-233 queda como [deuda de diseño posterior al motor](../../Consolidacion.md). Consultar la [criba](../../Criba_de_Casos.md) para separar defectos, extremos y decisiones.

# BronzeAge · Plan de pruebas y registro de continuidad

**19 de diciembre de 2026 · Revisión 2 · Responsable de decisiones de diseño: Víctor**

## Leer primero al retomar

- **Punto de reanudación.** Fase 2, en la máquina local. El censo estático queda cerrado como referencia provisional. El lanzador se ha ensayado en aislamiento. La línea base Rust sigue pendiente. Próximo paso: inventariar con libtest en un entorno preparado, conservar la salida original y contrastarla con el censo estático de este documento.
- **Referencia.** [VRhino/BronzeAge](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499) en `c3332d6a6af49c1a337fe5474fea0b51e6471499`, coincidente con main al consultar. Si cambia la revisión, guardar los resultados por separado y revisar las diferencias antes de compararlos.
- **Alcance autorizado.** Inspección y documentación. Conservar producción y las pruebas originales hasta medirlas. Después, preparar primero los cambios de pruebas. Toda modificación de producción queda detrás de la revisión de la batería ampliada y su línea base.
- **Acuerdos.** Preservar el comportamiento correcto. Demostrar cada defecto reproducible con una prueba que falle por la causa buscada. Revisar con Víctor las decisiones contraintuitivas antes de fijar la expectativa o tocar el comentario asociado. Conservar restos temporales y de recursos. Revisar por separado pérdidas por capacidad.
- **Continuidad.** Actualizar este mismo archivo al terminar cada bloque. Registrar revisión, entorno, comandos, resultados, decisiones textuales, cambios, evidencias y siguiente paso. No sobrescribir mediciones antiguas. Si el chat y el registro discrepan, verificar el código y la última decisión explícita. El inventario original figura íntegro al final como instantánea de fase 0.
- **Alcance del recuento.** 447 registros históricos, 407 descritos y 40 sin ficha. De 288 decisiones solo se recuperaron 67 temas individualizados. No crear expectativas para esas lagunas. Los identificadores QA corresponden a esta fase y se mantienen separados del recuento histórico.

## Encargo al agente local

Lee primero este bloque y el último registro de continuidad. Trabaja sobre el repositorio local de BronzeAge y respeta sus instrucciones. Empieza por [obtener la línea base original](#procedimiento-para-obtener-la-línea-base-original). No repitas el censo remoto. Conserva los cambios ajenos y los registros de ejecuciones anteriores. Si la revisión difiere, identifica las diferencias que afectan a los casos y registra el nuevo punto de partida sin descartar trabajo local.

**Primera entrega local.** Completar BASE-RUST-01, BASE-DOC-01 y BASE-MUNDO-01 con las pruebas originales. Guardar nombres, resultados y rutas de evidencia, explicar discrepancias frente a las 3 056 declaraciones y dejar constancia de cualquier escenario omitido. Si falta un prerrequisito, registrar el bloqueo y avanzar en los casos independientes. No presentar una ejecución parcial como referencia completa.

**Después de medir.** Auditar cada prueba relevante al mismo tiempo que se decide si reutilizarla, ampliarla o crear una nueva. Ejecutarla en esa misma pasada. No iniciar una segunda auditoría exhaustiva previa. Hasta la congelación, limitar los cambios a pruebas, datos de prueba aislados y este registro. En archivos mixtos revisar el diff por bloques. Si hay que modificar una API, configuración de producción o el lanzador para poder probar algo, documentar la necesidad y buscar primero un caso externo reproducible. Mantener el comportamiento de referencia intacto.

### Estado y condiciones de avance

| Fase | Entrega verificable | Estado al transferir |
|---|---|---|
| 0 | Inventario maestro y lagunas identificadas | Consolidado con pendientes |
| 1 | Censo estático y diagnóstico aislado del lanzador | Completada en remoto |
| 2 | Línea base original con entorno, nombres, estados y registros archivados | **Siguiente paso local** |
| 3 | Una pasada por crate con auditoría, cambios de pruebas y ejecución | Pendiente |
| 4 | Batería ampliada congelada y comparación con el original | Pendiente |
| 5 | Correcciones funcionales aisladas y verificadas | Pendiente |
| 6 | Refactorización y limpieza de comentarios en cambios separados | Pendiente |
| 7 | Validación integral contra ambas referencias y cierre | Pendiente |

Esta tabla sustituye la numeración anterior. Las fases del anexo C son agrupaciones históricas por tema. La fase 3 actual recorre todos esos temas. La fase 6 mantiene el objetivo global del 99 % sujeto a las excepciones revisadas con Víctor.

### Orden local y seguimiento por crate

Orden propuesto para la fase 3. Empezar por los controles del lanzador QA-01 a QA-08 y la carga del mundo. En cada fila atender primero los críticos y altos. Probar el consumidor desde el primer caso que lo necesite. Si una prueba de núcleo resuelve un cruce anterior, enlazarla al revisar núcleo y evitar duplicarla. La columna de evidencia debe terminar con el identificador de corrida y el veredicto de la pasada.

| Orden | Crate | IDs históricos | Primer cruce a comprobar | Pasada de pruebas | Evidencia y veredicto |
|---|---|---|---|---|---|
| 1 | batch | BCH-01 a BCH-16 | Carga efectiva y omisiones con servicio y núcleo | Pendiente | — |
| 2 | informe | INF-01 a INF-07 | Semáforos y datos ausentes con batch | Pendiente | — |
| 3 | base | BASE-01 a BASE-14 | Raíz entera, reloj y extremos espaciales | Pendiente | — |
| 4 | cola | COL-01 a COL-12 | Generaciones y orden de eventos con núcleo | Pendiente | — |
| 5 | persistencia | PER-01 a PER-22 | Foto corrupta, huecos y reapertura con servicio y núcleo | Pendiente | — |
| 6 | mundo | MUN-01 a MUN-25 | Límites y relaciones del mundo acordado | Pendiente | — |
| 7 | rutas | RUT-01 a RUT-31 | Costes y obstáculos con mundo | Pendiente | — |
| 8 | encuentros | ENC-01 a ENC-22 | Planes instantáneos con rutas | Pendiente | — |
| 9 | vision | VIS-01 a VIS-26 | Bordes y última observación con encuentros | Pendiente | — |
| 10 | territorio | TER-01 a TER-18 | Desempate y repostaje con núcleo | Pendiente | — |
| 11 | trazado | TRA-01 a TRA-32 | Anclas, rechazo y reconstrucción con asentamiento | Pendiente | — |
| 12 | objetos | OBJ-01 a OBJ-10 | Piezas únicas y botín con combate | Pendiente | — |
| 13 | asentamiento | ASE-01 a ASE-18 | Reserva, pago y devolución con trazado | Pendiente | — |
| 14 | comercio | COM-01 a COM-17 | Carga residual automática y manual con núcleo | Pendiente | — |
| 15 | tecnologia | TEC-01 a TEC-10 | Identidad de reglas antes de la primera foto con núcleo | Pendiente | — |
| 16 | politica | POL-01 a POL-12 | Cambios de autoridad con mercenarios | Pendiente | — |
| 17 | militar | MIL-01 a MIL-14 | Separación, restos y repostaje con base | Pendiente | — |
| 18 | mercenarios | MER-01 a MER-12 | Empates de mando con política y militar | Pendiente | — |
| 19 | combate | BAT-01 a BAT-18 | Desplegados, bajas y objetivos con lanzador | Pendiente | — |
| 20 | contrato | CON-01 a CON-18 | Versiones y acuses con servidor | Pendiente | — |
| 21 | acceso | ACC-01 a ACC-10 | Errores de lectura y compactación con servicio | Pendiente | — |
| 22 | servidor | SRV-01 a SRV-12 | Reconexión y saturación con núcleo | Pendiente | — |
| 23 | lanzador | LAN-01 a LAN-12 | Reenvío y aplicación única con combate | Pendiente | — |
| 24 | servicio | SVC-01 a SVC-10 | Restauración completa y fallos de cierre con persistencia | Pendiente | — |
| 25 | nucleo | NUC-01 a NUC-49 | Cerrar cruces pendientes y verificar determinismo global | Pendiente | — |

### Una pasada por crate

1. **Delimitar.** Leer las filas del anexo C, sus cruces y las pruebas relacionadas del anexo B. Verificar productor y consumidor en el código local. Para una ficha perdida, registrar la laguna y abrir un ID nuevo si se descubre algo distinto. No adivinar el significado del ID.
2. **Reutilizar.** Buscar por comportamiento, incluso en otro crate. Si la prueba ya cubre la condición y el efecto observable, registrar el nombre completo y su resultado. Si solo verifica un aviso, añadir el efecto final que falta. Mantener el control positivo.
3. **Probar.** Preparar la entrada mínima, resultado esperado, caso vecino correcto y evidencia de que se alcanzó la aserción. Usar semilla y tiempo reproducibles. Para rechazos, comparar el estado funcional anterior y posterior. Para recursos, detallar entradas, salidas autorizadas y restos por propietario.
4. **Ejecutar.** Adaptar los comandos siguientes al nombre real de paquete, binario y prueba registrado por Cargo. Verificar que el filtro seleccionó el caso. Ejecutar después el crate y sus consumidores afectados. Conservar stdout, stderr, código y recuentos.
5. **Cerrar la pasada.** Actualizar la tabla, los resultados y las decisiones abiertas antes de pasar al siguiente crate. Una pasada completa puede dejar defectos reproducidos en rojo. Indicar cuáles y por qué. Separar cambios de pruebas de cualquier implementación posterior.

```sh
cargo test --locked --profile suite -p PAQUETE --test BINARIO NOMBRE_COMPLETO -- --exact --show-output
cargo test --locked --profile suite -p PAQUETE --lib NOMBRE_COMPLETO -- --exact --show-output
cargo test --locked --profile suite -p PAQUETE --no-fail-fast
```

Las dos primeras líneas son alternativas para integración y biblioteca. Para un objetivo de ejecutable usar `--bin NOMBRE`. Una prueba bloqueada por falta de mundo, un fallo de compilación o cero casos seleccionados no demuestran un defecto de juego.

### Tratamiento y criterios de aceptación

| Situación | Evidencia exigida para la fase 4 |
|---|---|
| Defecto reproducido | Aserción que falla por el efecto previsto con producción original y control válido en verde |
| Riesgo sin reproducir | Entradas y límites ensayados, resultado y escenario que queda por investigar |
| Comportamiento correcto o refactorización | Caracterización verde de efectos observables, independiente de la implementación interna |
| Regla contraintuitiva | Pregunta concreta a Víctor, alternativa y efecto. Hasta recibir respuesta, proteger lo independiente y marcar la expectativa pendiente |
| Medición | Mismo equipo, perfil, carga, semilla y paralelismo. Registrar repeticiones y dispersión antes de proponer un umbral |
| Comentario o deuda editorial | Ruta, motivo y decisión documentada. Revisar doctests si corresponde |
| Duplicado o ficha incompleta | Referencia al caso principal o detalle faltante. Conservar el identificador sin sumar un defecto nuevo |

**Congelación.** Registrar la revisión de producción original, la revisión o diff de pruebas, los datos, el entorno y la ejecución completa ampliada. Verificar que todas las pruebas verdes originales siguen cubiertas y que cualquier sustitución tiene justificación acordada. Enumerar por nombre los fallos previos, rojos nuevos esperados, exclusiones y bloqueos. Investigar todo fallo inesperado y toda desaparición. Conservar ambas referencias por separado. No dar por resuelta una decisión abierta.

**Corrección y cierre.** Después de congelar, comprobar por defecto que la prueba asociada falla antes del cambio y pasa después. Ejecutar controles y consumidores. No modificar la expectativa para conseguir verde. Comparar el workspace completo, doctests, determinismo y rendimiento al terminar. Registrar excepciones pendientes y emitir un veredicto por crate. Separar correcciones, refactorización y edición documental para identificar el origen de una regresión.

### Registro vivo de casos y decisiones

Añadir una fila por caso o grupo que comparta exactamente la misma comprobación. Los escenarios siguientes son propuestas. Sustituir los guiones por nombres y evidencias reales al ejecutarlos.

| ID | Efecto o decisión | Prueba y control | Original / ampliada / corregida | Estado y evidencia |
|---|---|---|---|---|
| PER-01 y PER-02 | Foto corrupta antes de abrir y secuencia incompleta | Reapertura con hueco y con registro completo | — / — / — | Pendiente de política de escritura |
| BASE-01 | Límite superior de la raíz entera | Extremo y cuadrado vecino | — / — / — | Pendiente de ejecutar |
| COM-01 y COM-02 | Conservar cobre al reasignar una caravana | Reparto manual y automático, control con carro vacío | — / — / — | Destino de carga por decidir |
| NUC-02 | Identidad de reglas antes de la primera foto | Cambiar solo reglas y comparar con reglas iguales | — / — / — | Pendiente de ejecutar |

| Clave local | Pregunta para Víctor | Qué se puede comprobar mientras tanto | Respuesta, fecha y comentario asociado |
|---|---|---|---|
| LOCAL-01 | Si falta un tramo del registro, ¿se bloquea el arranque o se permite abrir en modo de diagnóstico sin escritura? | Continuidad, detección del hueco y conservación de archivos | Pendiente |
| LOCAL-02 | Con carga residual, ¿se bloquea la nueva orden, se mezcla la carga o se devuelve el sobrante? | Contabilidad por recurso y propietario | Pendiente |
| LOCAL-03 | Si se reduce la capacidad, ¿qué ocurre con el excedente fraccionario? | Medir el resto antes y después y distinguirlo de los redondeos | Pendiente |

Estas claves son locales. No sustituyen las decisiones históricas. Al recibir una respuesta, anotar el motivo, IDs afectados y destino del comentario antes de fijar la expectativa.

### Actualización obligatoria después de cada crate o interrupción

Editar el mismo documento de trabajo y conservar la historia de corridas. Si el agente local solo dispone de una copia descargada, registrar su ruta y devolver la copia actualizada para sincronizarla. No asumir que una edición local actualiza automáticamente el archivo compartido. Al reanudar, leer el último parte, comprobar el estado de Git y continuar desde la primera acción pendiente. Si existe evidencia válida para la misma revisión y condiciones, reutilizarla.

```text
Fecha y hora · fase · crate · revisión Git · cambios locales relevantes
IDs revisados · pruebas reutilizadas, ampliadas y nuevas · consumidores
Comandos · perfil · semilla · mundo · identificador y ruta de registros
Resultados por estado · diferencia frente a referencia · causa de cada rojo
Decisiones de Víctor y motivos · dudas abiertas · comentarios protegidos
Veredicto del crate · trabajo pendiente · siguiente acción o comando exacto
```

**Último parte · 19 de diciembre de 2026 · Transferencia al entorno local.** Referencia remota c3332d6. Sin cambios en producción ni tests. Ocho ensayos aislados del lanzador y censo estático disponibles. Ninguna ejecución Rust acreditada. Siguiente acción en la raíz local del repositorio: ejecutar `git rev-parse HEAD` y `git status --short`, comprobar el entorno y seguir la fase 2. Actualizar este parte al completar la primera corrida.

## Evidencia del lanzador

Se ejecutó una copia literal de [suite.mjs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/scripts/suite.mjs#L112) con Node v24.24.0 en un directorio temporal. Para aislar la lógica del lanzador, un sustituto local de Cargo emitió cero o un artefacto de prueba y un ejecutable simulado produjo la salida indicada. Se utilizó un archivo vacío con el nombre acordado después del primer caso. Es una prueba del orquestador. No se compiló Rust ni se simuló una partida.

| Ensayo | Entrada controlada | Salida real del lanzador | Veredicto |
|---|---|---|---|
| QA-01 | Sin archivo de mundo | Código 2 | Bloquea correctamente antes de compilar |
| QA-02 | Compilación con éxito y cero binarios | Código 0, 0 bien, 0 mal | Insuficiente para certificar la batería |
| QA-03 | Un binario acaba con 0 sin resumen | Código 0, 0 bien, 0 mal | Acepta una salida sin evidencia |
| QA-04 | Un binario con una prueba filtrada y cero ejecutadas | Código 0, 0 bien, 0 mal | Diferenciar filtro intencional de ejecución completa |
| QA-05 | Un aprobado con resumen normal | Código 0, 1 bien | Control positivo |
| QA-06 | Un aprobado con aviso visible de omisión | Código 1, 1 bien y 1 mal | Detecta la frase, duplica el cómputo de ese caso |
| QA-07 | Proceso con código 1 sin resumen | Código 1, 1 mal | Detecta terminación anómala |
| QA-08 | Resumen con una fallida y código 1 | Código 1, 1 mal | Control negativo |

**Veredicto.** El código de salida por sí solo resulta insuficiente para certificar una ejecución completa. Verificar lista de binarios, nombres ejecutados, resúmenes y motivos de cada ausencia. Un binario vacío puede ser válido si lo justifica el inventario. No penalizar automáticamente una biblioteca sin tests.

### Comprobaciones cruzadas

- **BCH-01.** [La macro de batch](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/tests/batch.rs#L8) transforma errores de búsqueda y carga en ausencia, escribe un aviso y retorna. [El lanzador](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/scripts/suite.mjs#L120) busca el texto en el flujo visible. Con captura normal, el mensaje de una prueba que retorna con éxito puede quedar oculto. QA-06 solo prueba el aviso visible. Falta comparar la captura por defecto con `--show-output` ante un error de carga controlado en una copia desechable.
- **Elección del mundo.** [La selección de batch](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/geo.rs#L49) admite el archivo único y busca el acordado si hay varios. La suite exige que exista el nombre acordado y avisa si hay varios. En el ensayo, el nombre bastó para atravesar el control inicial. La carga Rust del contenido queda pendiente. No se ha demostrado que el motor acepte un mundo inválido.
- **BCH-02 e INF-01.** [La fusión opcional de decisiones](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/lib.rs#L246) sustituye resumen y decisiones y agrega anomalías. Preservar primero el resultado automático y vincular cada interpretación manual al identificador de ejecución.
- **Informe.** [Las pruebas](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/informe/src/pruebas.rs) cubren límites del semáforo, representación, escape HTML, gráficos y mapas. Las pruebas de presentación no acreditan el origen ni la validez económica de los datos. Mantener separadas la biblioteca usada desde batch y la CLI con uso aún por confirmar.
- **Perfil.** [Cargo.toml](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/Cargo.toml) fija optimización 1 para el workspace y 2 para dependencias externas, con comprobación de desbordamientos y aserciones de depuración. [La suite](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/scripts/suite.mjs#L65) compila con `--no-run` y lanza ejecutables. Inventariar aparte los ejemplos de documentación. No deducir cobertura release de este perfil.
- **Registros.** [La suite limpia los logs anteriores](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/scripts/suite.mjs#L133). Preservarlos antes de cada nueva ejecución. El tiempo por binario depende del paralelismo y de la máquina.

## Censo estático por crate

**3 056 declaraciones localizadas en 303 archivos.** Se buscaron atributos Rust y Tokio por ruta y se leyeron los archivos de la revisión fijada. Se contaron atributos al inicio de línea. La búsqueda indexada puede omitir archivos. Las macros, la compilación condicional y la documentación pueden alterar el total ejecutable. El listado de libtest debe resolver esas diferencias. Los 18 atributos de exclusión son parte del censo.

«Integr.» cuenta archivos bajo tests/. «Avisos» cuenta apariciones literales del mensaje de omisión. «Macro» cuenta usos textuales de `con_mundo!(`. «Con aviso» cuenta archivos distintos con el mensaje. Ninguna de estas medidas cuantifica cuántas pruebas se saltaron realmente.

| Crate | Archivos | Integr. | test | Tokio | ignore | Avisos | Macro | Con aviso |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| contrato | 7 | 2 | 13 | 0 | 0 | 0 | 0 | 0 |
| acceso | 1 | 1 | 0 | 12 | 0 | 0 | 0 | 0 |
| servicio | 1 | 1 | 1 | 3 | 0 | 1 | 0 | 1 |
| mundo | 3 | 1 | 36 | 0 | 0 | 0 | 0 | 0 |
| base | 1 | 0 | 9 | 0 | 0 | 0 | 0 | 0 |
| cola | 1 | 0 | 10 | 0 | 0 | 0 | 0 | 0 |
| rutas | 1 | 0 | 26 | 0 | 1 | 0 | 0 | 0 |
| persistencia | 2 | 0 | 20 | 0 | 2 | 0 | 0 | 0 |
| servidor | 5 | 2 | 4 | 47 | 0 | 0 | 0 | 0 |
| encuentros | 1 | 0 | 12 | 0 | 0 | 0 | 0 | 0 |
| vision | 1 | 0 | 13 | 0 | 0 | 0 | 0 | 0 |
| nucleo | 146 | 106 | 1457 | 104 | 15 | 115 | 1233 | 99 |
| territorio | 4 | 0 | 19 | 0 | 0 | 0 | 0 | 0 |
| informe | 2 | 0 | 18 | 0 | 0 | 0 | 0 | 0 |
| batch | 11 | 6 | 29 | 0 | 0 | 6 | 20 | 6 |
| trazado | 5 | 2 | 51 | 0 | 0 | 0 | 0 | 0 |
| asentamiento | 17 | 3 | 248 | 0 | 0 | 0 | 0 | 0 |
| comercio | 20 | 1 | 237 | 0 | 0 | 0 | 0 | 0 |
| militar | 16 | 0 | 157 | 0 | 0 | 0 | 0 | 0 |
| combate | 12 | 0 | 187 | 0 | 0 | 0 | 0 | 0 |
| politica | 17 | 0 | 119 | 0 | 0 | 0 | 0 | 0 |
| tecnologia | 10 | 0 | 89 | 0 | 0 | 0 | 0 | 0 |
| mercenarios | 7 | 0 | 80 | 0 | 0 | 0 | 0 | 0 |
| objetos | 8 | 0 | 42 | 0 | 0 | 0 | 0 | 0 |
| lanzador | 4 | 1 | 6 | 7 | 0 | 0 | 0 | 0 |
| Total | 303 | 126 | 2883 | 173 | 18 | 122 | 1253 | 106 |

**Prioridad de inspección.** El aviso aparece en 99 archivos de núcleo, 6 de batch y 1 de servicio. Revisar los caminos de carga compartidos antes de cambiar cientos de pruebas. Los 20 usos de batch corresponden a territorio (4), militar (2), comercio (5), política (2), población (5) y tecnología (2). Las otras 9 declaraciones de batch se contabilizan aparte.

## Primer cruce con defectos críticos

| ID | Protección localizada | Caso que añadir o verificar | Control de comportamiento correcto |
|---|---|---|---|
| PER-01 | [pruebas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/persistencia/src/pruebas.rs) comprueba aviso de hueco y secuencias recuperadas 3 y 4 tras caer a foto 2 | Verificar si el servicio admite una orden tras el hueco 5 a 20. Acordar política de escritura | Registro completo tras foto anterior, estado final idéntico |
| PER-02 | La prueba anterior corrompe la foto 20 después de abrir el almacén | Corromper **antes** de reabrir, comparar base del lector y del escritor y comprobar que la apertura conserva la evidencia | Foto 20 válida y siguiente secuencia 21 |
| BASE-01 | [isqrt_exacta](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/base/src/lib.rs) comprueba 0, 99, 100 y cuatro veces el máximo de i64 | Añadir máximo de i128 y vecinos de cuadrados en ambos perfiles. Acotar tiempo si pudiera bloquear | Conservar todos los casos actuales |
| COM-01 | [caravana.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/caravana.rs) prueba reservas, carga, cancelación y pérdida de carros | Repartir con cobre residual y trigo entrante. Rastrear cobre en origen, destino y tránsito. Repetir manualmente por COM-02 | Reparto ordinario de una caravana vacía y pérdida autorizada en combate |
| NUC-02 | [reanudacion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/reanudacion.rs) cubre reconexión, deltas e idempotencia | Interrumpir antes de la primera foto y variar solo reglas. Verificar identidad al reproducir desde disco | Reglas iguales, misma semilla e historial con y sin foto |

No se han observado fallos Rust en esta sesión porque no se han ejecutado esas pruebas. Un caso ya cubierto debe reutilizarse. Si un defecto supuesto no se reproduce, documentar la ruta y los límites alcanzados antes de reclasificarlo.

## Procedimiento para obtener la línea base original

El entorno remoto de la fase 1 disponía de Node y acceso al código mediante GitHub. Allí no estaban instalados Cargo ni rustc. Las consultas de GitHub Actions para push y pull_request en esta revisión devolvieron cero ejecuciones. Falta un entorno Rust con la revisión completa, sus dependencias y el mundo real. Puede ser el equipo de Víctor o un ejecutor equivalente.

1. Usar una copia limpia de la revisión indicada. Registrar SO, arquitectura, procesador, memoria, espacio de disco, versiones y paralelismo. Comprobar Cargo.lock y preservar los registros existentes fuera de target.
2. Verificar [mundo-acordado.json](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/generador/mundo-acordado.json), semilla 42 y archivo `generador/salida/mundo/mundo-c52c4bc469dd0896ec076083b9238b18dc3d615b63e708d23d443f6163f15618.bin`. Registrar también el tamaño y una huella independiente de los bytes. Comprobar carga efectiva. Si falta, seguir la instrucción del generador en suite.mjs, sin editar el valor acordado.
3. Ejecutar desde la raíz en el orden indicado. Guardar salida estándar, errores y código de salida por separado para cada paso. No encadenarlos de forma que el primer fallo borre evidencia del resto. Para un error de preparación, resolverlo antes de interpretar el resultado.
   
```sh
git rev-parse HEAD
git status --short
rustc -Vv
cargo -V
node -v
cargo test --locked --workspace --profile suite --lib --bins --tests -- --list
cargo test --locked --workspace --profile suite --lib --bins --tests -- --ignored --list
node scripts/suite.mjs
```

4. Copiar inmediatamente `target/suite-registros` y `target/suite-tiempos.json` a una carpeta única por corrida. Revisar los resúmenes antes de lanzar otra. Comprobar por separado la documentación y la visibilidad de los avisos. Estos diagnósticos complementan la ejecución original.

```sh
cargo test --locked --workspace --profile suite --doc --no-fail-fast
cargo test --locked --profile suite -p batch --tests --no-fail-fast -- --show-output
git status --short
```

5. Reconciliar cada prueba por paquete, binario y nombre. Registrar aprobada, fallida, ignorada, filtrada, omitida por prerrequisito, bloqueada o sin resultado. No sumar una omisión como aprobado y fallo simultáneamente. Separar errores de compilación y caídas de proceso. Una ejecución filtrada no certifica el workspace.
6. Repetir bajo las mismas condiciones para investigar discrepancias. Medir carga y rendimiento aparte, con máquina y paralelismo fijos. Conservar evidencia de casos intermitentes. Antes de modificar pruebas, guardar la referencia original y comprobar que el árbol sigue intacto.

### Registro de ejecución

| Corrida | Revisión | Entorno | Alcance | Resultado | Evidencia |
|---|---|---|---|---|---|
| QA-SIM-01 | c3332d6 | Node 24.24.0, aislado | 8 entradas controladas del lanzador | 3 éxitos con cero pruebas ejecutadas | Tabla QA-01 a QA-08 |
| BASE-RUST-01 | c3332d6 | Pendiente | Workspace original | Sin ejecutar | Faltan listado y registros |
| BASE-DOC-01 | c3332d6 | Pendiente | Documentación | Sin ejecutar | Falta salida Cargo |
| BASE-MUNDO-01 | c3332d6 | Pendiente | Escenarios con mundo | Sin ejecutar | Falta prueba de carga y salida visible |

### Reglas para la fase de cambios

- Por hallazgo, indicar clase, propietario, caso mínimo, control, prueba existente o nueva, expectativa acordada, resultado previo y posterior, revisión, motivo y estado. No crear un fallo artificial para una cuestión editorial o una hipótesis.
- Separar cambios de pruebas y producción. No relajar aserciones, ocultar fallos con ignore ni aceptar retornos silenciosos. Revisar con Víctor cualquier cambio de expectativa. Conservar las pruebas verdes originales salvo sustitución justificada y acordada.
- Congelar el conjunto ampliado cuando los fallos tengan causa documentada. En cada corrección exigir el paso de los casos afectados, ausencia de regresiones y comparación de costes. Mantener invariantes de recursos, capacidad, rechazo sin efectos, determinismo, idempotencia, tiempo fraccionario y visibilidad.
- **Decisiones abiertas para la siguiente sesión.** Definir el comportamiento de arranque ante huecos y la política de carga residual. La comprobación de conservación puede prepararse independientemente de si se mezcla, devuelve o bloquea. Mantener en revisión los 18 casos excluidos, varios de carga o rendimiento.

## Anexo A · Pruebas marcadas con ignore

- [nucleo/tests/admin.rs · 581](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/admin.rs#L581) — `coste_de_proyectar_admin_con_300_columnas_y_30_facciones` #[ignore = "medición"]
- [nucleo/tests/anexion_fusion.rs · 526](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/anexion_fusion.rs#L526) — `coste_de_una_fusion_grande` #[ignore]
- [nucleo/tests/asentamientos.rs · 782](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/asentamientos.rs#L782) — `rendimiento_de_mil_plazas_tres_dias` #[ignore = "mide 1.000 plazas × 3 días; en release"]
- [nucleo/tests/asentamientos.rs · 788](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/asentamientos.rs#L788) — `rendimiento_de_mil_plazas_tres_dias_con_sesiones` #[ignore = "mide 1.000 plazas × 3 días con sesiones; en release"]
- [nucleo/tests/caravanas.rs · 1819](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/caravanas.rs#L1819) — `rendimiento_de_200_caravanas` #[ignore = "mide 100 plazas con 200 caravanas viajando a la vez; en release"]
- [nucleo/tests/carga.rs · 352](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/carga.rs#L352) — `carga_de_500_sesiones_coste_del_reparto_muestreo_de_la_vista_y_bytes_por_minuto` #[ignore = "medición"]
- [nucleo/tests/carga.rs · 464](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/carga.rs#L464) — `entrar_y_salir_de_campamentos_con_muchas_sesiones` #[ignore = "medición"]
- [nucleo/tests/carga.rs · 519](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/carga.rs#L519) — `muestreo_con_muchos_sin_faccion_en_el_mapa` #[ignore = "medición"]
- [nucleo/tests/coste_niebla.rs · 30](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/coste_niebla.rs#L30) — `coste_de_avanzar_dos_horas_con_300_columnas_que_marchan` #[ignore = "medición: cargo test --release -p nucleo --test coste_niebla -- --ignored --nocapture"]
- [nucleo/tests/cronica.rs · 286](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/cronica.rs#L286) — `historial_largo_de_100000_entradas` #[ignore]
- [nucleo/tests/encuentros.rs · 790](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/encuentros.rs#L790) — `rendimiento_de_5000_columnas` #[ignore = "mide 5.000 columnas en una retícula de 300 × 300; en release"]
- [nucleo/tests/interior.rs · 1189](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/interior.rs#L1189) — `coste_de_proyectar_la_plaza_y_su_mascara` #[ignore = "mide; en release"]
- [nucleo/tests/murallas.rs · 858](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/murallas.rs#L858) — `rendimiento_de_set_recintos_y_del_trazo` #[ignore = "mide el coste de set_recintos y del trazo sobre una ciudad crecida; en release"]
- [nucleo/tests/propios.rs · 1211](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/propios.rs#L1211) — `coste_de_llevar_las_pertenencias` #[ignore = "mide; en release"]
- [nucleo/tests/vista.rs · 728](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/vista.rs#L728) — `coste_de_la_vista_con_300_columnas_y_30_facciones` #[ignore = "medición"]
- [persistencia/src/diario.rs · 374](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/persistencia/src/diario.rs#L374) — `historial_largo` #[ignore]
- [persistencia/src/pruebas.rs · 319](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/persistencia/src/pruebas.rs#L319) — `medir_rendimiento` #[ignore]
- [rutas/src/pruebas.rs · 238](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/rutas/src/pruebas.rs#L238) — `mundo_real_mide_rutas_entre_campamentos` #[ignore]

## Anexo B · Archivos inspeccionados

| Archivo relativo a crates | test | Tokio | ignore | Avisos | Macro |
|---|---:|---:|---:|---:|---:|
| [acceso/tests/acceso.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/acceso/tests/acceso.rs) | 0 | 12 | 0 | 0 | 0 |
| [asentamiento/src/almacen.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/asentamiento/src/almacen.rs) | 11 | 0 | 0 | 0 | 0 |
| [asentamiento/src/avanzadas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/asentamiento/src/avanzadas.rs) | 12 | 0 | 0 | 0 | 0 |
| [asentamiento/src/catalogo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/asentamiento/src/catalogo.rs) | 8 | 0 | 0 | 0 | 0 |
| [asentamiento/src/datos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/asentamiento/src/datos.rs) | 6 | 0 | 0 | 0 | 0 |
| [asentamiento/src/edificio.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/asentamiento/src/edificio.rs) | 1 | 0 | 0 | 0 | 0 |
| [asentamiento/src/mantenimiento.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/asentamiento/src/mantenimiento.rs) | 9 | 0 | 0 | 0 | 0 |
| [asentamiento/src/nivel.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/asentamiento/src/nivel.rs) | 4 | 0 | 0 | 0 | 0 |
| [asentamiento/src/orden.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/asentamiento/src/orden.rs) | 28 | 0 | 0 | 0 | 0 |
| [asentamiento/src/poblacion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/asentamiento/src/poblacion.rs) | 35 | 0 | 0 | 0 | 0 |
| [asentamiento/src/politicas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/asentamiento/src/politicas.rs) | 5 | 0 | 0 | 0 | 0 |
| [asentamiento/src/produccion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/asentamiento/src/produccion.rs) | 20 | 0 | 0 | 0 | 0 |
| [asentamiento/src/pueblos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/asentamiento/src/pueblos.rs) | 28 | 0 | 0 | 0 | 0 |
| [asentamiento/src/recintos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/asentamiento/src/recintos.rs) | 20 | 0 | 0 | 0 | 0 |
| [asentamiento/src/recurso.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/asentamiento/src/recurso.rs) | 1 | 0 | 0 | 0 | 0 |
| [asentamiento/tests/ordenes.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/asentamiento/tests/ordenes.rs) | 39 | 0 | 0 | 0 | 0 |
| [asentamiento/tests/recetas_unicas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/asentamiento/tests/recetas_unicas.rs) | 13 | 0 | 0 | 0 | 0 |
| [asentamiento/tests/simulacion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/asentamiento/tests/simulacion.rs) | 8 | 0 | 0 | 0 | 0 |
| [base/src/lib.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/base/src/lib.rs) | 9 | 0 | 0 | 0 | 0 |
| [batch/src/auditoria.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/auditoria.rs) | 1 | 0 | 0 | 0 | 0 |
| [batch/src/economia.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/economia.rs) | 4 | 0 | 0 | 0 | 0 |
| [batch/src/fondo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/fondo.rs) | 1 | 0 | 0 | 0 | 0 |
| [batch/src/geo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/geo.rs) | 1 | 0 | 0 | 0 | 0 |
| [batch/src/simpob.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/simpob.rs) | 2 | 0 | 0 | 0 | 0 |
| [batch/tests/batch.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/tests/batch.rs) | 4 | 0 | 0 | 1 | 4 |
| [batch/tests/comercio.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/tests/comercio.rs) | 5 | 0 | 0 | 1 | 5 |
| [batch/tests/militar.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/tests/militar.rs) | 2 | 0 | 0 | 1 | 2 |
| [batch/tests/poblacion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/tests/poblacion.rs) | 5 | 0 | 0 | 1 | 5 |
| [batch/tests/politica.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/tests/politica.rs) | 2 | 0 | 0 | 1 | 2 |
| [batch/tests/tecnologia.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/tests/tecnologia.rs) | 2 | 0 | 0 | 1 | 2 |
| [cola/src/lib.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/cola/src/lib.rs) | 10 | 0 | 0 | 0 | 0 |
| [combate/src/asedio.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/combate/src/asedio.rs) | 6 | 0 | 0 | 0 | 0 |
| [combate/src/avanzada.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/combate/src/avanzada.rs) | 13 | 0 | 0 | 0 | 0 |
| [combate/src/bandidos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/combate/src/bandidos.rs) | 22 | 0 | 0 | 0 | 0 |
| [combate/src/botin.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/combate/src/botin.rs) | 9 | 0 | 0 | 0 | 0 |
| [combate/src/caravana.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/combate/src/caravana.rs) | 16 | 0 | 0 | 0 | 0 |
| [combate/src/ciclo/pruebas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/combate/src/ciclo/pruebas.rs) | 52 | 0 | 0 | 0 | 0 |
| [combate/src/conquista.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/combate/src/conquista.rs) | 20 | 0 | 0 | 0 | 0 |
| [combate/src/datos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/combate/src/datos.rs) | 7 | 0 | 0 | 0 | 0 |
| [combate/src/pueblo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/combate/src/pueblo.rs) | 8 | 0 | 0 | 0 | 0 |
| [combate/src/resolucion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/combate/src/resolucion.rs) | 15 | 0 | 0 | 0 | 0 |
| [combate/src/seleccion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/combate/src/seleccion.rs) | 5 | 0 | 0 | 0 | 0 |
| [combate/src/union.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/combate/src/union.rs) | 14 | 0 | 0 | 0 | 0 |
| [comercio/src/acarreo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/acarreo.rs) | 9 | 0 | 0 | 0 | 0 |
| [comercio/src/caravana.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/caravana.rs) | 52 | 0 | 0 | 0 | 0 |
| [comercio/src/datos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/datos.rs) | 4 | 0 | 0 | 0 | 0 |
| [comercio/src/encargo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/encargo.rs) | 25 | 0 | 0 | 0 | 0 |
| [comercio/src/entrega.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/entrega.rs) | 9 | 0 | 0 | 0 | 0 |
| [comercio/src/evento.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/evento.rs) | 2 | 0 | 0 | 0 | 0 |
| [comercio/src/flota.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/flota.rs) | 5 | 0 | 0 | 0 | 0 |
| [comercio/src/flujo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/flujo.rs) | 2 | 0 | 0 | 0 | 0 |
| [comercio/src/mercenarios.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/mercenarios.rs) | 14 | 0 | 0 | 0 | 0 |
| [comercio/src/mostrador.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/mostrador.rs) | 25 | 0 | 0 | 0 | 0 |
| [comercio/src/orden_mercado.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/orden_mercado.rs) | 10 | 0 | 0 | 0 | 0 |
| [comercio/src/precio.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/precio.rs) | 9 | 0 | 0 | 0 | 0 |
| [comercio/src/red_caminos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/red_caminos.rs) | 11 | 0 | 0 | 0 | 0 |
| [comercio/src/reparto.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/reparto.rs) | 13 | 0 | 0 | 0 | 0 |
| [comercio/src/reputacion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/reputacion.rs) | 7 | 0 | 0 | 0 | 0 |
| [comercio/src/ruina.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/ruina.rs) | 9 | 0 | 0 | 0 | 0 |
| [comercio/src/tipos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/tipos.rs) | 2 | 0 | 0 | 0 | 0 |
| [comercio/src/trueque.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/trueque.rs) | 16 | 0 | 0 | 0 | 0 |
| [comercio/src/viaje.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/viaje.rs) | 4 | 0 | 0 | 0 | 0 |
| [comercio/tests/flujo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/tests/flujo.rs) | 9 | 0 | 0 | 0 | 0 |
| [contrato/src/campamento.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/contrato/src/campamento.rs) | 1 | 0 | 0 | 0 | 0 |
| [contrato/src/campos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/contrato/src/campos.rs) | 1 | 0 | 0 | 0 | 0 |
| [contrato/src/lib.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/contrato/src/lib.rs) | 1 | 0 | 0 | 0 | 0 |
| [contrato/src/niebla.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/contrato/src/niebla.rs) | 1 | 0 | 0 | 0 | 0 |
| [contrato/src/parcial.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/contrato/src/parcial.rs) | 2 | 0 | 0 | 0 | 0 |
| [contrato/tests/almacen.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/contrato/tests/almacen.rs) | 1 | 0 | 0 | 0 | 0 |
| [contrato/tests/golden.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/contrato/tests/golden.rs) | 6 | 0 | 0 | 0 | 0 |
| [encuentros/src/pruebas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/encuentros/src/pruebas.rs) | 12 | 0 | 0 | 0 | 0 |
| [informe/src/imagen.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/informe/src/imagen.rs) | 2 | 0 | 0 | 0 | 0 |
| [informe/src/pruebas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/informe/src/pruebas.rs) | 16 | 0 | 0 | 0 | 0 |
| [lanzador/src/lib.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/lanzador/src/lib.rs) | 4 | 1 | 0 | 0 | 0 |
| [lanzador/src/marco.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/lanzador/src/marco.rs) | 0 | 1 | 0 | 0 | 0 |
| [lanzador/src/rele.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/lanzador/src/rele.rs) | 2 | 0 | 0 | 0 | 0 |
| [lanzador/tests/lanzador.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/lanzador/tests/lanzador.rs) | 0 | 5 | 0 | 0 | 0 |
| [mercenarios/src/conducta.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/mercenarios/src/conducta.rs) | 16 | 0 | 0 | 0 | 0 |
| [mercenarios/src/contrato.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/mercenarios/src/contrato.rs) | 12 | 0 | 0 | 0 | 0 |
| [mercenarios/src/datos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/mercenarios/src/datos.rs) | 4 | 0 | 0 | 0 | 0 |
| [mercenarios/src/lealtad.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/mercenarios/src/lealtad.rs) | 7 | 0 | 0 | 0 | 0 |
| [mercenarios/src/mando.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/mercenarios/src/mando.rs) | 5 | 0 | 0 | 0 | 0 |
| [mercenarios/src/orden.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/mercenarios/src/orden.rs) | 21 | 0 | 0 | 0 | 0 |
| [mercenarios/src/progresion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/mercenarios/src/progresion.rs) | 15 | 0 | 0 | 0 | 0 |
| [militar/src/catalogo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/militar/src/catalogo.rs) | 9 | 0 | 0 | 0 | 0 |
| [militar/src/columna.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/militar/src/columna.rs) | 29 | 0 | 0 | 0 | 0 |
| [militar/src/convocatoria.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/militar/src/convocatoria.rs) | 13 | 0 | 0 | 0 | 0 |
| [militar/src/datos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/militar/src/datos.rs) | 7 | 0 | 0 | 0 | 0 |
| [militar/src/escuadra.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/militar/src/escuadra.rs) | 10 | 0 | 0 | 0 | 0 |
| [militar/src/formaciones.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/militar/src/formaciones.rs) | 1 | 0 | 0 | 0 | 0 |
| [militar/src/guarnicion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/militar/src/guarnicion.rs) | 9 | 0 | 0 | 0 | 0 |
| [militar/src/heroe.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/militar/src/heroe.rs) | 16 | 0 | 0 | 0 | 0 |
| [militar/src/inspeccion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/militar/src/inspeccion.rs) | 2 | 0 | 0 | 0 | 0 |
| [militar/src/liderazgo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/militar/src/liderazgo.rs) | 4 | 0 | 0 | 0 | 0 |
| [militar/src/mercenarios.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/militar/src/mercenarios.rs) | 16 | 0 | 0 | 0 | 0 |
| [militar/src/persecucion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/militar/src/persecucion.rs) | 7 | 0 | 0 | 0 | 0 |
| [militar/src/presencia.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/militar/src/presencia.rs) | 6 | 0 | 0 | 0 | 0 |
| [militar/src/racion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/militar/src/racion.rs) | 10 | 0 | 0 | 0 | 0 |
| [militar/src/reclutamiento.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/militar/src/reclutamiento.rs) | 16 | 0 | 0 | 0 | 0 |
| [militar/src/tipos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/militar/src/tipos.rs) | 2 | 0 | 0 | 0 | 0 |
| [mundo/src/fino.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/mundo/src/fino.rs) | 1 | 0 | 0 | 0 | 0 |
| [mundo/src/relieve.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/mundo/src/relieve.rs) | 2 | 0 | 0 | 0 | 0 |
| [mundo/tests/carga.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/mundo/tests/carga.rs) | 33 | 0 | 0 | 0 | 0 |
| [nucleo/src/codec_comercio.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/codec_comercio.rs) | 6 | 0 | 0 | 0 | 0 |
| [nucleo/src/codec_contratos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/codec_contratos.rs) | 1 | 0 | 0 | 0 | 0 |
| [nucleo/src/codec_economia.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/codec_economia.rs) | 3 | 0 | 0 | 0 | 0 |
| [nucleo/src/codec_politica.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/codec_politica.rs) | 1 | 0 | 0 | 0 | 0 |
| [nucleo/src/comando.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/comando.rs) | 9 | 0 | 0 | 0 | 0 |
| [nucleo/src/economia.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/economia.rs) | 1 | 0 | 0 | 0 | 0 |
| [nucleo/src/estado_combate.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/estado_combate.rs) | 1 | 0 | 0 | 0 | 0 |
| [nucleo/src/grupos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/grupos.rs) | 1 | 0 | 0 | 0 | 0 |
| [nucleo/src/misiones.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/misiones.rs) | 4 | 0 | 0 | 0 | 0 |
| [nucleo/src/nucleo/armeria.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/armeria.rs) | 19 | 0 | 0 | 0 | 0 |
| [nucleo/src/nucleo/botin_de_objetos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/botin_de_objetos.rs) | 3 | 0 | 0 | 0 | 0 |
| [nucleo/src/nucleo/contratos/eleccion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/contratos/eleccion.rs) | 1 | 0 | 0 | 0 | 0 |
| [nucleo/src/nucleo/contratos/tropa.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/contratos/tropa.rs) | 7 | 0 | 0 | 0 | 0 |
| [nucleo/src/nucleo/equipo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/equipo.rs) | 3 | 0 | 0 | 0 | 0 |
| [nucleo/src/nucleo/exploracion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/exploracion.rs) | 1 | 0 | 0 | 0 | 0 |
| [nucleo/src/nucleo/levantamiento/pruebas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/levantamiento/pruebas.rs) | 13 | 0 | 0 | 1 | 13 |
| [nucleo/src/nucleo/lugar.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/lugar.rs) | 4 | 0 | 0 | 2 | 0 |
| [nucleo/src/nucleo/monedas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/monedas.rs) | 1 | 0 | 0 | 0 | 0 |
| [nucleo/src/nucleo/prestigio.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/prestigio.rs) | 1 | 0 | 0 | 0 | 0 |
| [nucleo/src/nucleo/progresion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/progresion.rs) | 4 | 0 | 0 | 0 | 0 |
| [nucleo/src/nucleo/rebeldes/pruebas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/rebeldes/pruebas.rs) | 24 | 0 | 0 | 1 | 24 |
| [nucleo/src/nucleo/residentes.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/residentes.rs) | 1 | 0 | 0 | 0 | 0 |
| [nucleo/src/nucleo/rios.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/rios.rs) | 4 | 0 | 0 | 0 | 0 |
| [nucleo/src/nucleo/tomada.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/tomada.rs) | 4 | 0 | 0 | 4 | 0 |
| [nucleo/src/nucleo/zonas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/zonas.rs) | 4 | 0 | 0 | 0 | 0 |
| [nucleo/src/participacion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/participacion.rs) | 1 | 0 | 0 | 0 | 0 |
| [nucleo/src/proyeccion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/proyeccion.rs) | 1 | 0 | 0 | 0 | 0 |
| [nucleo/src/proyeccion/ambito.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/proyeccion/ambito.rs) | 1 | 0 | 0 | 0 | 0 |
| [nucleo/src/proyeccion/eventos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/proyeccion/eventos.rs) | 1 | 0 | 0 | 0 | 0 |
| [nucleo/src/proyeccion/ids.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/proyeccion/ids.rs) | 1 | 0 | 0 | 0 | 0 |
| [nucleo/src/proyeccion/interior.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/proyeccion/interior.rs) | 2 | 0 | 0 | 0 | 0 |
| [nucleo/src/proyeccion/mercenarios.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/proyeccion/mercenarios.rs) | 3 | 0 | 0 | 0 | 0 |
| [nucleo/src/proyeccion/vista.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/proyeccion/vista.rs) | 1 | 0 | 0 | 0 | 0 |
| [nucleo/src/recompensas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/recompensas.rs) | 2 | 0 | 0 | 0 | 0 |
| [nucleo/src/recurrentes.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/recurrentes.rs) | 5 | 0 | 0 | 0 | 0 |
| [nucleo/src/sesiones.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/sesiones.rs) | 1 | 0 | 0 | 0 | 0 |
| [nucleo/src/sesiones/carga.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/sesiones/carga.rs) | 2 | 0 | 0 | 0 | 0 |
| [nucleo/src/sesiones/ordenes/pruebas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/sesiones/ordenes/pruebas.rs) | 8 | 0 | 0 | 0 | 0 |
| [nucleo/src/social.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/social.rs) | 1 | 0 | 0 | 0 | 0 |
| [nucleo/src/urbanismo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/urbanismo.rs) | 7 | 0 | 0 | 0 | 0 |
| [nucleo/tests/a_mano.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/a_mano.rs) | 11 | 2 | 0 | 3 | 11 |
| [nucleo/tests/admin.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/admin.rs) | 1 | 4 | 1 | 1 | 5 |
| [nucleo/tests/aedas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/aedas.rs) | 11 | 2 | 0 | 1 | 13 |
| [nucleo/tests/aedas_residentes.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/aedas_residentes.rs) | 9 | 1 | 0 | 1 | 10 |
| [nucleo/tests/alijos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/alijos.rs) | 6 | 1 | 0 | 1 | 7 |
| [nucleo/tests/ambitos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/ambitos.rs) | 0 | 11 | 0 | 1 | 10 |
| [nucleo/tests/anexion_fusion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/anexion_fusion.rs) | 12 | 0 | 1 | 1 | 5 |
| [nucleo/tests/asentamientos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/asentamientos.rs) | 26 | 0 | 2 | 1 | 21 |
| [nucleo/tests/avanzadas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/avanzadas.rs) | 56 | 0 | 0 | 1 | 55 |
| [nucleo/tests/batalla_unity.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/batalla_unity.rs) | 1 | 7 | 0 | 1 | 8 |
| [nucleo/tests/batallas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/batallas.rs) | 77 | 0 | 0 | 1 | 45 |
| [nucleo/tests/cambios.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/cambios.rs) | 5 | 0 | 0 | 1 | 0 |
| [nucleo/tests/caravanas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/caravanas.rs) | 37 | 0 | 1 | 1 | 36 |
| [nucleo/tests/carga.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/carga.rs) | 0 | 3 | 3 | 3 | 0 |
| [nucleo/tests/cargos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/cargos.rs) | 13 | 0 | 0 | 1 | 13 |
| [nucleo/tests/catalogo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/catalogo.rs) | 3 | 0 | 0 | 0 | 0 |
| [nucleo/tests/cliente_de_ejemplo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/cliente_de_ejemplo.rs) | 0 | 1 | 0 | 1 | 0 |
| [nucleo/tests/columnas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/columnas.rs) | 31 | 0 | 0 | 1 | 31 |
| [nucleo/tests/combate.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/combate.rs) | 61 | 0 | 0 | 1 | 46 |
| [nucleo/tests/comercio.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/comercio.rs) | 29 | 0 | 0 | 1 | 27 |
| [nucleo/tests/consumo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/consumo.rs) | 8 | 0 | 0 | 8 | 0 |
| [nucleo/tests/coste_niebla.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/coste_niebla.rs) | 1 | 0 | 1 | 1 | 0 |
| [nucleo/tests/cronica.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/cronica.rs) | 4 | 2 | 1 | 0 | 0 |
| [nucleo/tests/diplomacia.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/diplomacia.rs) | 15 | 0 | 0 | 1 | 5 |
| [nucleo/tests/encargos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/encargos.rs) | 36 | 0 | 0 | 1 | 36 |
| [nucleo/tests/encargos_caidas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/encargos_caidas.rs) | 7 | 0 | 0 | 1 | 7 |
| [nucleo/tests/encargos_vista.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/encargos_vista.rs) | 6 | 0 | 0 | 1 | 6 |
| [nucleo/tests/encuentros.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/encuentros.rs) | 20 | 0 | 1 | 1 | 2 |
| [nucleo/tests/entrar.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/entrar.rs) | 23 | 0 | 0 | 1 | 23 |
| [nucleo/tests/espacial.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/espacial.rs) | 4 | 0 | 0 | 0 | 0 |
| [nucleo/tests/estilo_epoca.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/estilo_epoca.rs) | 4 | 0 | 0 | 1 | 4 |
| [nucleo/tests/eventos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/eventos.rs) | 5 | 4 | 0 | 1 | 4 |
| [nucleo/tests/fabricacion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/fabricacion.rs) | 1 | 0 | 0 | 1 | 0 |
| [nucleo/tests/frontera_mercenarios.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/frontera_mercenarios.rs) | 3 | 0 | 0 | 0 | 0 |
| [nucleo/tests/fundacion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/fundacion.rs) | 23 | 1 | 0 | 2 | 23 |
| [nucleo/tests/fundar_mudanza.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/fundar_mudanza.rs) | 8 | 0 | 0 | 1 | 8 |
| [nucleo/tests/grupos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/grupos.rs) | 15 | 0 | 0 | 1 | 15 |
| [nucleo/tests/heroes.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/heroes.rs) | 31 | 0 | 0 | 1 | 30 |
| [nucleo/tests/interior.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/interior.rs) | 3 | 10 | 1 | 1 | 13 |
| [nucleo/tests/llamar_caravana.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/llamar_caravana.rs) | 9 | 0 | 0 | 1 | 9 |
| [nucleo/tests/logros.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/logros.rs) | 7 | 0 | 0 | 0 | 0 |
| [nucleo/tests/mercenarios_aparicion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/mercenarios_aparicion.rs) | 8 | 0 | 0 | 1 | 8 |
| [nucleo/tests/mercenarios_caravana.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/mercenarios_caravana.rs) | 16 | 0 | 0 | 1 | 16 |
| [nucleo/tests/mercenarios_conducta.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/mercenarios_conducta.rs) | 4 | 0 | 0 | 1 | 4 |
| [nucleo/tests/mercenarios_contigo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/mercenarios_contigo.rs) | 10 | 0 | 0 | 1 | 10 |
| [nucleo/tests/mercenarios_decide.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/mercenarios_decide.rs) | 10 | 0 | 0 | 1 | 10 |
| [nucleo/tests/mercenarios_equipo_propio.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/mercenarios_equipo_propio.rs) | 5 | 0 | 0 | 1 | 5 |
| [nucleo/tests/mercenarios_fin.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/mercenarios_fin.rs) | 20 | 0 | 0 | 1 | 20 |
| [nucleo/tests/mercenarios_firma.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/mercenarios_firma.rs) | 22 | 0 | 0 | 1 | 22 |
| [nucleo/tests/mercenarios_foto.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/mercenarios_foto.rs) | 1 | 0 | 0 | 0 | 0 |
| [nucleo/tests/mercenarios_guardas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/mercenarios_guardas.rs) | 10 | 0 | 0 | 1 | 10 |
| [nucleo/tests/mercenarios_juramento.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/mercenarios_juramento.rs) | 7 | 0 | 0 | 1 | 7 |
| [nucleo/tests/mercenarios_mando.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/mercenarios_mando.rs) | 22 | 0 | 0 | 1 | 22 |
| [nucleo/tests/mercenarios_plaza.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/mercenarios_plaza.rs) | 4 | 0 | 0 | 1 | 4 |
| [nucleo/tests/mercenarios_premios.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/mercenarios_premios.rs) | 9 | 0 | 0 | 1 | 9 |
| [nucleo/tests/mercenarios_renombre.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/mercenarios_renombre.rs) | 21 | 0 | 0 | 1 | 21 |
| [nucleo/tests/mercenarios_retencion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/mercenarios_retencion.rs) | 4 | 0 | 0 | 1 | 4 |
| [nucleo/tests/mercenarios_sin_economia.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/mercenarios_sin_economia.rs) | 1 | 0 | 0 | 1 | 1 |
| [nucleo/tests/mercenarios_tropa.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/mercenarios_tropa.rs) | 3 | 0 | 0 | 1 | 3 |
| [nucleo/tests/mercenarios_vale.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/mercenarios_vale.rs) | 4 | 0 | 0 | 1 | 4 |
| [nucleo/tests/mercenarios_vistas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/mercenarios_vistas.rs) | 13 | 2 | 0 | 1 | 15 |
| [nucleo/tests/misiones.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/misiones.rs) | 3 | 0 | 0 | 1 | 3 |
| [nucleo/tests/misiones_proyeccion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/misiones_proyeccion.rs) | 3 | 0 | 0 | 1 | 3 |
| [nucleo/tests/misiones_una_a_una.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/misiones_una_a_una.rs) | 40 | 0 | 0 | 1 | 39 |
| [nucleo/tests/misiones_unicas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/misiones_unicas.rs) | 3 | 0 | 0 | 1 | 3 |
| [nucleo/tests/molino.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/molino.rs) | 6 | 0 | 0 | 1 | 6 |
| [nucleo/tests/mundo_real.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/mundo_real.rs) | 1 | 0 | 0 | 1 | 0 |
| [nucleo/tests/murallas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/murallas.rs) | 14 | 0 | 1 | 1 | 14 |
| [nucleo/tests/murallas_asedio.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/murallas_asedio.rs) | 12 | 0 | 0 | 1 | 12 |
| [nucleo/tests/niebla.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/niebla.rs) | 9 | 0 | 0 | 1 | 9 |
| [nucleo/tests/nucleo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/nucleo.rs) | 24 | 0 | 0 | 0 | 0 |
| [nucleo/tests/orden_publico.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/orden_publico.rs) | 34 | 0 | 0 | 1 | 33 |
| [nucleo/tests/orden_tomada.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/orden_tomada.rs) | 6 | 0 | 0 | 1 | 6 |
| [nucleo/tests/ordenes.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/ordenes.rs) | 0 | 1 | 0 | 0 | 0 |
| [nucleo/tests/ordenes_mundo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/ordenes_mundo.rs) | 0 | 8 | 0 | 1 | 8 |
| [nucleo/tests/padron.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/padron.rs) | 0 | 6 | 0 | 1 | 6 |
| [nucleo/tests/participacion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/participacion.rs) | 5 | 0 | 0 | 1 | 5 |
| [nucleo/tests/politica.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/politica.rs) | 17 | 0 | 0 | 1 | 17 |
| [nucleo/tests/politica_contrato.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/politica_contrato.rs) | 5 | 0 | 0 | 1 | 5 |
| [nucleo/tests/prestigio.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/prestigio.rs) | 11 | 0 | 0 | 1 | 7 |
| [nucleo/tests/propios.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/propios.rs) | 2 | 13 | 1 | 1 | 14 |
| [nucleo/tests/pueblos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/pueblos.rs) | 58 | 0 | 0 | 1 | 57 |
| [nucleo/tests/reanudacion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/reanudacion.rs) | 0 | 5 | 0 | 1 | 5 |
| [nucleo/tests/recetas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/recetas.rs) | 5 | 0 | 0 | 1 | 5 |
| [nucleo/tests/recompensas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/recompensas.rs) | 11 | 0 | 0 | 1 | 11 |
| [nucleo/tests/recurrentes.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/recurrentes.rs) | 3 | 0 | 0 | 1 | 3 |
| [nucleo/tests/repartidores.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/repartidores.rs) | 0 | 1 | 0 | 0 | 0 |
| [nucleo/tests/replicas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/replicas.rs) | 0 | 2 | 0 | 0 | 0 |
| [nucleo/tests/sequito_batalla.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/sequito_batalla.rs) | 17 | 0 | 0 | 1 | 9 |
| [nucleo/tests/sequito_cesion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/sequito_cesion.rs) | 15 | 0 | 0 | 1 | 15 |
| [nucleo/tests/sequito_contrato.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/sequito_contrato.rs) | 19 | 0 | 0 | 1 | 19 |
| [nucleo/tests/sequito_detalle.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/sequito_detalle.rs) | 8 | 0 | 0 | 1 | 8 |
| [nucleo/tests/sequito_equipo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/sequito_equipo.rs) | 19 | 0 | 0 | 1 | 19 |
| [nucleo/tests/sequito_lealtad.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/sequito_lealtad.rs) | 19 | 0 | 0 | 1 | 19 |
| [nucleo/tests/sequito_mando.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/sequito_mando.rs) | 12 | 0 | 0 | 1 | 12 |
| [nucleo/tests/sequito_maximos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/sequito_maximos.rs) | 7 | 0 | 0 | 1 | 7 |
| [nucleo/tests/sequito_reposicion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/sequito_reposicion.rs) | 7 | 0 | 0 | 1 | 7 |
| [nucleo/tests/sequito_residencia.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/sequito_residencia.rs) | 7 | 0 | 0 | 1 | 7 |
| [nucleo/tests/sesiones.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/sesiones.rs) | 0 | 5 | 0 | 0 | 0 |
| [nucleo/tests/social.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/social.rs) | 13 | 1 | 0 | 1 | 14 |
| [nucleo/tests/taberna.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/taberna.rs) | 3 | 0 | 0 | 1 | 3 |
| [nucleo/tests/taberna_regional.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/taberna_regional.rs) | 20 | 0 | 0 | 1 | 20 |
| [nucleo/tests/tecnologias.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/tecnologias.rs) | 11 | 2 | 0 | 1 | 13 |
| [nucleo/tests/territorio.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/territorio.rs) | 13 | 0 | 0 | 1 | 12 |
| [nucleo/tests/urbanismo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/urbanismo.rs) | 14 | 0 | 0 | 1 | 2 |
| [nucleo/tests/vista.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/tests/vista.rs) | 7 | 9 | 1 | 1 | 16 |
| [objetos/src/botin.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/objetos/src/botin.rs) | 2 | 0 | 0 | 0 | 0 |
| [objetos/src/consumible.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/objetos/src/consumible.rs) | 3 | 0 | 0 | 0 | 0 |
| [objetos/src/datos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/objetos/src/datos.rs) | 6 | 0 | 0 | 0 | 0 |
| [objetos/src/equipo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/objetos/src/equipo.rs) | 9 | 0 | 0 | 0 | 0 |
| [objetos/src/forja.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/objetos/src/forja.rs) | 6 | 0 | 0 | 0 | 0 |
| [objetos/src/inventario.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/objetos/src/inventario.rs) | 6 | 0 | 0 | 0 | 0 |
| [objetos/src/mejora.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/objetos/src/mejora.rs) | 4 | 0 | 0 | 0 | 0 |
| [objetos/src/tienda.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/objetos/src/tienda.rs) | 6 | 0 | 0 | 0 | 0 |
| [persistencia/src/diario.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/persistencia/src/diario.rs) | 4 | 0 | 1 | 0 | 0 |
| [persistencia/src/pruebas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/persistencia/src/pruebas.rs) | 16 | 0 | 1 | 0 | 0 |
| [politica/src/autorizacion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/politica/src/autorizacion.rs) | 8 | 0 | 0 | 0 | 0 |
| [politica/src/capital.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/politica/src/capital.rs) | 7 | 0 | 0 | 0 | 0 |
| [politica/src/cargos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/politica/src/cargos.rs) | 4 | 0 | 0 | 0 | 0 |
| [politica/src/datos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/politica/src/datos.rs) | 2 | 0 | 0 | 0 | 0 |
| [politica/src/faccion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/politica/src/faccion.rs) | 20 | 0 | 0 | 0 | 0 |
| [politica/src/liga.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/politica/src/liga.rs) | 2 | 0 | 0 | 0 | 0 |
| [politica/src/nivel.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/politica/src/nivel.rs) | 7 | 0 | 0 | 0 | 0 |
| [politica/src/nombres.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/politica/src/nombres.rs) | 4 | 0 | 0 | 0 | 0 |
| [politica/src/propuestas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/politica/src/propuestas.rs) | 14 | 0 | 0 | 0 | 0 |
| [politica/src/puerta.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/politica/src/puerta.rs) | 6 | 0 | 0 | 0 | 0 |
| [politica/src/relaciones.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/politica/src/relaciones.rs) | 14 | 0 | 0 | 0 | 0 |
| [politica/src/residencia.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/politica/src/residencia.rs) | 3 | 0 | 0 | 0 | 0 |
| [politica/src/sigilo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/politica/src/sigilo.rs) | 8 | 0 | 0 | 0 | 0 |
| [politica/src/tipos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/politica/src/tipos.rs) | 2 | 0 | 0 | 0 | 0 |
| [politica/src/titulos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/politica/src/titulos.rs) | 5 | 0 | 0 | 0 | 0 |
| [politica/src/traslado.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/politica/src/traslado.rs) | 7 | 0 | 0 | 0 | 0 |
| [politica/src/tributo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/politica/src/tributo.rs) | 6 | 0 | 0 | 0 | 0 |
| [rutas/src/pruebas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/rutas/src/pruebas.rs) | 26 | 0 | 1 | 0 | 0 |
| [servicio/tests/servicio.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/servicio/tests/servicio.rs) | 1 | 3 | 0 | 1 | 0 |
| [servidor/src/http.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/servidor/src/http.rs) | 2 | 1 | 0 | 0 | 0 |
| [servidor/src/nombres.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/servidor/src/nombres.rs) | 1 | 0 | 0 | 0 | 0 |
| [servidor/src/trafico.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/servidor/src/trafico.rs) | 1 | 0 | 0 | 0 | 0 |
| [servidor/tests/chat.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/servidor/tests/chat.rs) | 0 | 17 | 0 | 0 | 0 |
| [servidor/tests/sesion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/servidor/tests/sesion.rs) | 0 | 29 | 0 | 0 | 0 |
| [tecnologia/src/adopcion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/tecnologia/src/adopcion.rs) | 10 | 0 | 0 | 0 | 0 |
| [tecnologia/src/alijos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/tecnologia/src/alijos.rs) | 3 | 0 | 0 | 0 | 0 |
| [tecnologia/src/contador.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/tecnologia/src/contador.rs) | 16 | 0 | 0 | 0 | 0 |
| [tecnologia/src/datos.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/tecnologia/src/datos.rs) | 6 | 0 | 0 | 0 | 0 |
| [tecnologia/src/epicas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/tecnologia/src/epicas.rs) | 12 | 0 | 0 | 0 | 0 |
| [tecnologia/src/estado.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/tecnologia/src/estado.rs) | 10 | 0 | 0 | 0 | 0 |
| [tecnologia/src/estilo.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/tecnologia/src/estilo.rs) | 4 | 0 | 0 | 0 | 0 |
| [tecnologia/src/hito.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/tecnologia/src/hito.rs) | 11 | 0 | 0 | 0 | 0 |
| [tecnologia/src/itinerantes.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/tecnologia/src/itinerantes.rs) | 6 | 0 | 0 | 0 | 0 |
| [tecnologia/src/residentes.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/tecnologia/src/residentes.rs) | 11 | 0 | 0 | 0 | 0 |
| [territorio/src/contorno.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/territorio/src/contorno.rs) | 4 | 0 | 0 | 0 | 0 |
| [territorio/src/fundacion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/territorio/src/fundacion.rs) | 6 | 0 | 0 | 0 | 0 |
| [territorio/src/parcelas.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/territorio/src/parcelas.rs) | 3 | 0 | 0 | 0 | 0 |
| [territorio/src/zona.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/territorio/src/zona.rs) | 6 | 0 | 0 | 0 | 0 |
| [trazado/src/azar.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/trazado/src/azar.rs) | 3 | 0 | 0 | 0 | 0 |
| [trazado/src/colocacion.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/trazado/src/colocacion.rs) | 2 | 0 | 0 | 0 | 0 |
| [trazado/src/muralla.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/trazado/src/muralla.rs) | 9 | 0 | 0 | 0 | 0 |
| [trazado/tests/muralla.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/trazado/tests/muralla.rs) | 15 | 0 | 0 | 0 | 0 |
| [trazado/tests/trazado.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/trazado/tests/trazado.rs) | 22 | 0 | 0 | 0 | 0 |
| [vision/src/tests.rs](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/vision/src/tests.rs) | 13 | 0 | 0 | 0 | 0 |

## Anexo C · Inventario histórico completo

Copia de [BronzeAge_Inventario_Maestro.md](https://chatgpt.com/library?file_id=libfile_fde3_f-5c783d7d97ac8191aa0b554eefc8511c_f2d430e68c3c819195be4068c4731423&account_id=personal). Su estado corresponde al cierre de fase 0. Consultar el inicio de este documento para el estado actual.

# BronzeAge · Inventario maestro de auditoría

**Fase 0 · 19 de diciembre de 2026 · Solo inspección**  
[VRhino/BronzeAge · c3332d6](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499) · 25 crates de Rust · 206 837 líneas contabilizadas.

## Veredicto ejecutivo

Empezaría por una prueba de recuperación con una foto corrupta y una discontinuidad en el registro. Afecta a dos críticos de persistencia y permite detectar si el servicio puede anunciar un arranque correcto con estado incompleto. En paralelo conviene asegurar que el banco de pruebas ejecutó realmente cada escenario. Para comercio, el primer criterio es conservar la carga que ya estaba en un carro antes de asignarle una orden nueva.

| Medida | Resultado | Interpretación |
|---|---:|---|
| Registros históricos | 447 | 5 críticos, 83 altos, 233 medios y 126 bajos. Incluyen riesgos, deuda, documentación y posibles duplicados. |
| Con descripción | 407 | 5 críticos contrastados en esta consolidación, 402 títulos de revisiones previas con distinto grado de detalle. |
| Sin descripción recuperada | 40 | ENC-15 a ENC-22, VIS-04 a VIS-26 y TRA-24 a TRA-32. Mantienen su posición para poder reconciliarlos. |
| Decisiones históricas | 288 | 67 temas individualizados al final. Falta recuperar el detalle de D-001 a D-221. |
| Cambios y pruebas ejecutadas | 0 | Revisión estática. Los escenarios descritos son pruebas propuestas. |

Los niveles por crate proceden del recuento histórico. La atribución individual se reconstruye por orden de gravedad con las reclasificaciones conocidas de NUC-01 y TRA-05. Es provisional, sobre todo donde falta el texto. Las referencias a líneas señalan dónde empezar a revisar. Los registros históricos abreviados requieren contrastar el productor, el consumidor y las pruebas antes de intervenir. Ningún registro se da por resuelto.

## Críticos

### PER-01 y PER-02 · Dos criterios para elegir el punto de partida

**PER-01.** La recuperación busca una foto válida y puede retroceder a otra anterior. Al detectar un hueco, la vía revisada acumula avisos y devuelve el resultado. Revisar [lib · L117](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/persistencia/src/lib.rs#L117).

**PER-02.** La apertura del escritor deriva la secuencia del nombre de la foto más reciente. Su comprobación de huecos parte de ahí, por lo que puede omitir el tramo que necesitaría la recuperación. Revisar [registro · L240](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/persistencia/src/registro.rs#L240).

**Prueba común.** Preparar una foto válida en 100, una corrupta en 120 y entradas desde 121 sin el tramo 101 a 120. Comparar la base elegida por lector y escritor y comprobar si se permite aceptar órdenes. Repetir con todo el tramo disponible para distinguir una recuperación válida de una incompleta. Conservar los archivos originales durante el diagnóstico y comprobar PER-03.

**Cierre propuesto.** Estado y siguiente secuencia proceden de una cadena continua verificada. Si faltan eventos, impedir la escritura ordinaria hasta resolver el hueco. La política de recuperación parcial requiere decisión.

### NUC-02 · Reglas antes de la primera foto

El registro inicial identifica mundo, semilla e instante. La comprobación de reglas de la foto aún no protege ese intervalo. Ver [nucleo · L509](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo.rs#L509) y [estado · L1713](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/estado.rs#L1713).

**Prueba.** Ejecutar órdenes bajo reglas A, detener antes de la primera foto e intentar reproducir con reglas B. Comparar con A y repetir con foto. El arranque debe acreditar las reglas originales o advertir de la incompatibilidad antes de aplicar órdenes. NUC-01 queda alto porque el [panel.mjs · L223](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/scripts/panel.mjs#L223) conserva la semilla. Falta cubrir el arranque manual.

### COM-01 · Sustitución de carga residual

La llegada puede volver a activar el reparto. La selección de candidatos y la escritura de la carga son dos puntos distintos. Ver [viaje · L981](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/viaje.rs#L981), [viaje · L1007](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/viaje.rs#L1007), [caravana · L423](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/caravana.rs#L423) y [caravana · L727](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/caravana.rs#L727). El reparto manual merece la misma prueba por COM-02 en [caravana · L607](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src/caravana.rs#L607).

**Prueba.** Dejar tres unidades de cobre sin descargar por falta de espacio. Asignar trigo por cada vía y cancelar después. Comparar por recurso el total de origen, tránsito y destino antes y después, sin contar reservas dos veces. El cobre debe seguir localizado o tener una salida explícita autorizada. Acordar si se bloquea, se mezcla o se devuelve la carga.

### BASE-01 · Desbordamiento en la raíz entera

En [lib · L51](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/base/src/lib.rs#L51), el cuadrado del candidato siguiente puede desbordar aunque el resultado quepa. Para `i128::MAX` la raíz entera es 13 043 817 825 332 782 212. El cuadrado del siguiente entero supera el máximo. Se conserva la gravedad histórica. Falta demostrar si el dominio válido del mapa alcanza ese extremo.

**Prueba.** Comprobar cero, cuadrados exactos, vecinos y máximo en depuración y en versión optimizada. Verificar el límite mediante división para evitar el mismo desbordamiento en la prueba. Rastrear los límites que admiten mundo, rutas y encuentros antes de priorizar el impacto en partidas.

## Veredicto por crate

C, A, M y B indican gravedad crítica, alta, media y baja. La columna de comentarios muestra líneas contabilizadas con `//` sobre líneas totales del recuento histórico, con pruebas incluidas. La fase indica dónde se concentra la revisión. Los consumidores necesarios entran desde la primera prueba que los afecta.

| Código y fuente | C | A | M | B | Total | Comentarios / líneas | Fase | Veredicto |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| BASE · [base](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/base/src) | 1 | 3 | 6 | 4 | 14 | 40 / 375 | 2 | Revisar aritmética antes de cambiar reglas. |
| CON · [contrato](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/contrato/src) | 0 | 3 | 9 | 6 | 18 | 111 / 1114 | 5 | Definir identidad, versiones y acuses de mensajes. |
| COL · [cola](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/cola/src) | 0 | 2 | 5 | 5 | 12 | 30 / 386 | 2 | Probar orden estable e invalidación por generaciones. |
| PER · [persistencia](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/persistencia/src) | 2 | 6 | 9 | 5 | 22 | 142 / 1388 | 2 | Prioridad máxima en recuperación y secuencias. |
| MUN · [mundo](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/mundo/src) | 0 | 6 | 13 | 6 | 25 | 144 / 1469 | 3 | Verificar límites del mapa y parcelas reales. |
| RUT · [rutas](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/rutas/src) | 0 | 8 | 16 | 7 | 31 | 187 / 1398 | 3 | Contrastar geometría, costes y obstáculos. |
| ENC · [encuentros](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/encuentros/src) | 0 | 4 | 11 | 7 | 22 | 125 / 1031 | 3 | Contrastar intersecciones con recorridos reales. |
| VIS · [vision](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/vision/src) | 0 | 3 | 14 | 9 | 26 | 149 / 1066 | 3 | Comprobar bordes y visibilidad tras recuperar. |
| TER · [territorio](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/territorio/src) | 0 | 2 | 9 | 7 | 18 | 72 / 598 | 3 | Acordar fronteras antes de unificar consultas. |
| TRA · [trazado](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/trazado/src) | 0 | 5 | 18 | 9 | 32 | 442 / 3555 | 3 | Alinear huella física y estado económico. |
| OBJ · [objetos](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/objetos/src) | 0 | 0 | 6 | 4 | 10 | 193 / 1909 | 4 | Trazar el destino de cada pieza. |
| ASE · [asentamiento](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/asentamiento/src) | 0 | 3 | 10 | 5 | 18 | 1455 / 11855 | 4 | Comparar reserva, pago y devolución. |
| COM · [comercio](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src) | 1 | 4 | 8 | 4 | 17 | 1016 / 8445 | 4 | Asegurar la conservación de carga residual. |
| TEC · [tecnologia](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/tecnologia/src) | 0 | 1 | 7 | 2 | 10 | 435 / 3415 | 4 | Aislar identidad de reglas y formato de documentos. |
| POL · [politica](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/politica/src) | 0 | 2 | 6 | 4 | 12 | 557 / 4683 | 4 | Verificar cargos y autoridad tras cambios. |
| MIL · [militar](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/militar/src) | 0 | 3 | 7 | 4 | 14 | 707 / 5545 | 4 | Medir víveres en cada separación y repostaje. |
| MER · [mercenarios](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/mercenarios/src) | 0 | 0 | 9 | 3 | 12 | 315 / 2481 | 4 | Unificar precedencias de mando y contratos. |
| BAT · [combate](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/combate/src) | 0 | 3 | 11 | 4 | 18 | 670 / 5691 | 4 | Validar resultados antes de aplicar consecuencias. |
| SRV · [servidor](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/servidor/src) | 0 | 3 | 6 | 3 | 12 | 425 / 3796 | 5 | Revisar saturación y sustitución de sesiones. |
| ACC · [acceso](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/acceso/src) | 0 | 1 | 6 | 3 | 10 | 119 / 1083 | 5 | Evitar escrituras después de lecturas fallidas. |
| NUC · [nucleo](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src) | 1 | 9 | 26 | 13 | 49 | 14515 / 129988 | 5 | Coordinar recuperación, reloj y atomicidad desde las fases 1 y 2. |
| SVC · [servicio](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/servicio/src) | 0 | 2 | 5 | 3 | 10 | 139 / 1106 | 5 | Completar los respaldos y propagar fallos de cierre. |
| LAN · [lanzador](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/lanzador/src) | 0 | 5 | 5 | 2 | 12 | 164 / 1893 | 5 | Comprobar entrega y reintentos de principio a fin. |
| INF · [informe](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/informe/src) | 0 | 0 | 3 | 4 | 7 | 46 / 1076 | 1 | Conservar la biblioteca y revisar el ejecutable. |
| BCH · [batch](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src) | 0 | 5 | 8 | 3 | 16 | 1131 / 11491 | 1 | Reparar la medición antes de usarla para validar cambios. |
| **Total** | **5** | **83** | **233** | **126** | **447** | **23 329 / 206 837** | | |

## Cruces y orden de trabajo

Cada fila agrupa síntomas que se pueden investigar con una misma prueba. Los ID se conservan hasta saber si comparten causa. «Decidir» reserva la regla de juego para revisarla con Víctor. «Probar» indica que falta reproducir el resultado. «Parcial» señala una protección localizada en un consumidor.

| Fase y problema | Registros relacionados | Dependencia y criterio de cierre | Estado |
|---|---|---|---|
| 1 · Pruebas que pasan sin escenario | BCH-01, BCH-11, BCH-13, INF-01 | Ejecutar sin mundo, con mundo y con anomalía deliberada. Separar omitido, fallido y correcto en salida y artefactos. | Probar |
| 1 · Conclusiones de otra ejecución | BCH-02, BCH-14, INF-03, INF-04 | Vincular cada decisión a escenario, reglas, revisión y semilla. Una conclusión antigua debe quedar identificada. | Probar |
| 1 · Señales de economía | BCH-03, BCH-04, BCH-12, INF-02, COM-10 | Distinguir consumo, falta de suministro y cambio nutricional. Probar déficit y excedente sin redondear antes del umbral. | Decidir |
| 1 · Contadores al restaurar | BCH-05, BCH-06, NUC-49 | Comparar ejecución continua y partida con foto intermedia. Etiquetar totales de corrida y totales de proceso. | Probar |
| 2 · Cadena recuperable | PER-01, PER-02, PER-03, NUC-01, NUC-02, TEC-01, TEC-08 | Validar continuidad, identidad de reglas y semilla antes de abrir el escritor. Incluir reordenación del catálogo. | Probar |
| 2 · Confirmación de respaldo | NUC-03, NUC-04, SVC-01, SVC-02, SVC-03, ACC-01 | Simular fallo al escribir y al leer. Restaurar en carpeta vacía y verificar mundo, acceso e identidad. Propagar el fallo al operador. | Decidir |
| 2 · Tiempo, generación y restos | BASE-04, BASE-05, COL-01, COL-06, COL-07, MIL-02, ASE-06, NUC-05 | Comparar un avance grande y muchos pequeños, con pausa y restauración. Igualar orden, instante, recursos y restos. | Probar |
| 3 · Movimiento y observación | BASE-07, RUT-17, RUT-20, ENC-03, ENC-12, VIS-01, VIS-02, VIS-03 | Probar un vértice, un salto instantáneo y un cruce tangente. Acordar qué puede detectar y ver cada facción en el mismo instante. | Decidir |
| 3 · Geometría válida | MUN-02, MUN-07, RUT-01, RUT-05, RUT-06, TER-01, TER-03, SVC-05 | Cruzar un obstáculo con extremos fuera y permutar los ID de dos plazas equidistantes. Verificar suelo, paso y repostaje por separado. | Decidir |
| 3 · Construcción atómica | TRA-01, TRA-03, TRA-05, ASE-04, ASE-09, ASE-10, NUC-15 | Forzar fallo de colocación y comparar anclas, piezas, edificio económico y almacén. Repetir tras recuperar. | Parcial |
| 4 · Conservación económica | ASE-01, ASE-02, ASE-03, COM-01 a COM-07, MIL-01, MIL-03 | Registrar cada movimiento por recurso y propietario. Repetir con almacén lleno, costes duplicados, fracciones y cancelación. | Decidir |
| 4 · Autoridad | POL-01, POL-02, MER-01, MER-02, MIL-10 | Cambiar cargo entre propuesta y ejecución. Permutar mandos empatados y verificar quién firma y quién puede ordenar. | Parcial |
| 4 · Botín y equipamiento | OBJ-03, OBJ-06, BAT-02, BAT-13, NUC-26 | Rastrear pieza única con inventario lleno, equipo incompatible y facción sin plazas. Registrar todo descarte intencional. | Decidir |
| 4 y 5 · Resultado único | BAT-01, BAT-03, BAT-08, BAT-10, LAN-02 a LAN-07, NUC-06, NUC-35 | Interrumpir una trama, reconectar y duplicar el resultado. Validar desplegados, bajas, experiencia y un solo efecto por orden. | Probar |
| 5 · Saturación y reconexión | SRV-01 a SRV-03, NUC-07 a NUC-09, SVC-07, CON-03 | Saturar el repartidor, perder una respuesta y reconectar. Comprobar liberación de cupos, una sesión activa y progreso del núcleo. | Probar |
| 6 · Comentarios | TER-11, TRA-22, ASE-18, NUC-37 a NUC-39, BCH-14 | Contrastar cifras con constantes y pruebas. Revisar cada excepción con Víctor antes de editar. | Decidir |

### Matices que cambian el veredicto

- **Informe.** Los seis archivos Rust y el manifiesto comparados coinciden entre `958b93d` y `c3332d6`. Seis escenarios de batch utilizan la biblioteca. No se localizó una invocación automatizada del ejecutable independiente. La antigüedad de las fuentes y el uso de la biblioteca son compatibles. Mantendría la biblioteca y revisaría por separado la utilidad de la CLI. El ejemplo de separación de 30 frente a 60 exige revisar el escenario. Las conclusiones externas afectan a la ruta con `--decisiones`.
- **Batch.** Tiene actividad en `875cf91` del 16 de diciembre. Contrastar la ejecución opcional en [suite.mjs · L120](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/scripts/suite.mjs#L120), la nutrición en [poblacion · L315](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/asentamiento/src/poblacion.rs#L315) y el reinicio de contadores en [nucleo · L545](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo.rs#L545). Una caída de nutrición por sí sola resulta insuficiente para atribuir un déficit al trigo.
- **Territorio.** El primer ID puede decidir el suelo en [zonas · L235](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/zonas.rs#L235). El repostaje automático comprueba antes la facción propia. La frontera compartida por sí sola no demuestra repostaje rival.
- **Trazado.** En [urbanismo · L266](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/urbanismo.rs#L266) se considera inalcanzable el fallo con los parámetros habituales. Buscar primero una configuración admitida que lo provoque. La rama manual restaura una copia si falla en [construccion · L710](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/construccion.rs#L710). Eso reduce TRA-05 a medio. ASE-07 también queda acotado por el avance por minuto en [construccion · L386](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/construccion.rs#L386).
- **Militar.** Con 69,8 víveres, si salen 34 y el origen conserva capacidad 35, quedan 35,8 antes del límite. Hay que decidir el destino de 0,8. Para MIL-03 probar una necesidad de 0,4 con transferencia efectiva cero y comparar el progreso manual y automático.
- **Combate.** Separar la incoherencia cuantitativa de BAT-01 de la decisión sobre el Tesoro de BAT-02. La primera admite una prueba directa. La segunda necesita una regla sobre el objetivo y el ganador.

### Revisión pendiente del detalle espacial

Estas comprobaciones complementan los 40 huecos y quedan fuera del recuento. Evitan asignar a un ID antiguo una observación nueva por parecido.

- **Encuentros.** [lib · L53](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/encuentros/src/lib.rs#L53) construye tramos por pares. Un único vértice produce cero tramos. En [lib · L64](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/encuentros/src/lib.rs#L64) el salto instantáneo se trata expresamente como movimiento sin trayectoria. Revisar si ambos casos llegan desde rutas y qué comportamiento se desea.
- **Visión.** [lib · L272](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/vision/src/lib.rs#L272) compara distancias al cuadrado. [lib · L297](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/vision/src/lib.rs#L297) dimensiona la rejilla según la extensión total. Probar dos móviles muy alejados con límites válidos del mapa y medir memoria. Comprobar igualdad exacta del radio y concordancia con encuentros.
- **Trazado.** El contrato de reconstrucción de [lib · L6](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/trazado/src/lib.rs#L6) deriva suelo y red de piezas y recintos. Comparar ciudad original y restaurada, incluyendo puertas irregulares y casos donde el algoritmo rechazó la muralla.

## Política de comentarios

El recuento histórico equivale al 11,28 % de las líneas. Una reducción global de al menos el 99 % dejaría **233 líneas** y retiraría 23 096, si se conserva el mismo método de medición. Núcleo concentra 14 515, aproximadamente el 62,2 %. Recontar antes de editar, separando producción, pruebas, documentación pública, ejemplos ejecutables y comentarios internos. El total histórico no clasifica esos usos.

1. Marcar narración de sintaxis, fases antiguas, fechas editoriales y repeticiones de constantes como candidatos.
2. En cada decisión contraintuitiva preguntar qué fallo evita, qué regla expresa y qué cambiaría al quitarla. Registrar el motivo y el acuerdo antes de decidir si conservar, abreviar, trasladar a prueba o eliminar.
3. Proteger hasta esa revisión los contratos de persistencia, redondeo, desempate, orden, compatibilidad y concurrencia. Revisar también el efecto sobre documentación y pruebas de Rust.
4. Medir por crate y globalmente. Si las excepciones acordadas superan el objetivo, presentar el desfase para decidirlo juntos.

**Acuerdo previo identificado.** Conservar tanto los restos temporales como los de recursos. Falta precisar qué sucede al alcanzar un límite físico. No se asigna un número histórico sin evidencia.

## Decisiones para revisar juntos

Las entradas siguientes resumen temas pendientes de contraste. La numeración conserva el orden histórico. Una decisión puede afectar a varios registros. D-001 a D-221 quedan reservadas hasta recuperar su texto.

| ID | Crate | Qué hay que decidir |
|---|---|---|
| D-222 | nucleo | Suspender fotos si falla la crónica |
| D-223 | nucleo | Continuar sin fotos |
| D-224 | nucleo | Terminar el proceso si falla el registro |
| D-225 | nucleo | Mantener una réplica por repartidor |
| D-226 | nucleo | Comparar la huella cada 512 tandas |
| D-227 | nucleo | Separar la versión interior |
| D-228 | nucleo | Omitir versiones individuales al persistir |
| D-229 | nucleo | Aceptar una versión esperada futura |
| D-230 | nucleo | Responder a una orden duplicada sin referencias |
| D-231 | nucleo | Contabilizar importaciones al comprar |
| D-232 | nucleo | Destruir equipo incompatible |
| D-233 | nucleo | Destruir botín de una facción sin plazas |
| D-234 | nucleo | Saquear el Tesoro aun perdiendo |
| D-235 | nucleo | Excluir empates de contadores de era |
| D-236 | nucleo | Anular saqueos al mejorar el orden |
| D-237 | nucleo | Admitir sectores sin campamentos |
| D-238 | nucleo | Situar bandidos sin distancia mínima a pueblos y nodos |
| D-239 | nucleo | Sortear mercenarios sin equilibrar clases |
| D-240 | nucleo | Conservar la velocidad anterior de escolta |
| D-241 | nucleo | Completar inspecciones históricas con información actual |
| D-242 | nucleo | Tolerar precios antiguos |
| D-243 | nucleo | Compartir la reserva de nombres |
| D-244 | nucleo | Tratar fallos de incorporación automática |
| D-245 | nucleo | Conservar cuentas de flujo caducadas |
| D-246 | nucleo | Codificar metadatos en bits de carros |
| D-247 | servicio | Identidad alternativa de partidas antiguas |
| D-248 | servicio | Mantener identidad exterior al restaurar |
| D-249 | servicio | Continuar sin relieve |
| D-250 | servicio | Escoger el primer mundo alfabético |
| D-251 | servicio | Sincronizar el registro cada 50 ms |
| D-252 | servicio | Guardar el código de registro en memoria |
| D-253 | servicio | Separar respaldos de mundo y acceso |
| D-254 | servicio | Cargar configuración desde Markdown |
| D-255 | lanzador | Un proceso por batalla |
| D-256 | lanzador | Reutilizar proceso al revisar el ticket |
| D-257 | lanzador | Reenviar pendientes al reconectar |
| D-258 | lanzador | Confiar en el orden de acuses |
| D-259 | lanzador | Prescindir de persistencia del lanzador |
| D-260 | lanzador | Vencimiento sin resultado |
| D-261 | lanzador | Resolución numérica sin humanos |
| D-262 | lanzador | Resolución numérica ante caída inicial |
| D-263 | lanzador | Liberar sin castigo tras caída a mitad de batalla |
| D-264 | lanzador | Fijar bajas en 5/25 |
| D-265 | lanzador | Resolver empates a favor del defensor |
| D-266 | lanzador | Contar a todos los participantes |
| D-267 | lanzador | Terminar tras un rechazo |
| D-268 | lanzador | Cinco reintentos cada tres segundos |
| D-269 | lanzador | Declarar un segundo de duración |
| D-270 | informe | Conservar generador independiente |
| D-271 | informe | Aplicar margen del 20 % |
| D-272 | informe | Mantener BMP y Base64 manuales |
| D-273 | informe | Conservar ejemplos históricos en pruebas |
| D-274 | batch | Reducir escenarios de determinismo |
| D-275 | batch | Admitir pruebas sin mundo |
| D-276 | batch | Mezclar conclusiones manuales |
| D-277 | batch | Fijar fertilidad |
| D-278 | batch | Entregar materiales inmediatamente |
| D-279 | batch | Simular acarreo instantáneo |
| D-280 | batch | Avanzar niveles de facción artificialmente |
| D-281 | batch | Usar órdenes administrativas |
| D-282 | batch | Inyectar minerales artificialmente |
| D-283 | batch | Dividir requisitos tecnológicos |
| D-284 | batch | Permitir faltantes de cobre y estaño |
| D-285 | batch | Limitarse al combate numérico |
| D-286 | batch | Reconstruir núcleo a mitad de corrida |
| D-287 | batch | Devolver éxito con anomalías |
| D-288 | batch | Eliminar temporales después de fallos |

## Registro por crate

Todas las fichas permanecen abiertas. Para cerrar una, registrar el caso mínimo, el resultado observado, la regla acordada, el consumidor afectado, la prueba de regresión y la revisión que la supera. Para una decisión intencional, registrar también el motivo y el destino del comentario. Las filas con «Sin ficha» solo reservan la posición histórica.

### 1. base

Revisar aritmética antes de cambiar reglas. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/base/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| BASE-01 | C | Desbordamiento al comprobar el siguiente cuadrado en isqrt | [Contraste](#críticos) |
| BASE-02 | A | Distancia negativa al estrechar de i128 a i64 | Histórica |
| BASE-03 | A | Ampliación de precisión posterior a la resta | Histórica |
| BASE-04 | A | Pérdida de fracciones de milisegundo al reanclar Ritmo | Histórica |
| BASE-05 | M | Redondeo anticipado del reloj | Histórica |
| BASE-06 | M | Invariantes de los planes desprotegidas | Histórica |
| BASE-07 | M | Inconsistencia con vértices simultáneos | Histórica |
| BASE-08 | M | Desbordamiento en operaciones de redondeo | Histórica |
| BASE-09 | M | Reanudación del reloj sin comprobar su estado | Histórica |
| BASE-10 | M | Conversión insegura de vencimientos | Histórica |
| BASE-11 | B | Fórmula de división difícil de mantener | Histórica |
| BASE-12 | B | Generación aleatoria con límite cero | Histórica |
| BASE-13 | B | Cobertura insuficiente del determinismo | Histórica |
| BASE-14 | B | Duplicación de la búsqueda de tramos | Histórica |

### 2. contrato

Definir identidad, versiones y acuses de mensajes. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/contrato/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| CON-01 | A | Serialización/reconstrucción excesivas | Histórica |
| CON-02 | A | Comparación cuadrática | Histórica |
| CON-03 | A | Máscara duplicada puede borrar información | Histórica |
| CON-04 | M | Sincronización depende de hashes | Histórica |
| CON-05 | M | Dos sistemas de máscaras | Histórica |
| CON-06 | M | Parser Protobuf manual | Histórica |
| CON-07 | M | Huellas sin identidad | Histórica |
| CON-08 | M | Niebla sin validación | Histórica |
| CON-09 | M | Compresión aproximada | Histórica |
| CON-10 | M | Normalización oculta errores | Histórica |
| CON-11 | M | Campos desconocidos ignorados | Histórica |
| CON-12 | M | Datos hardcodeados | Histórica |
| CON-13 | B | Clonaciones | Histórica |
| CON-14 | B | Claves string | Histórica |
| CON-15 | B | Macro compactada | Histórica |
| CON-16 | B | Tests históricos gigantes | Histórica |
| CON-17 | B | Mínimo de tests hardcodeado | Histórica |
| CON-18 | B | Análisis de tráfico mejorable | Histórica |

### 3. cola

Probar orden estable e invalidación por generaciones. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/cola/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| COL-01 | A | Acumulación eventos invalidados | Histórica |
| COL-02 | A | Registro generaciones crece indefinidamente | Histórica |
| COL-03 | M | Clonación y ordenación de eventos descartados | Histórica |
| COL-04 | M | Restauración validaciones incompletas | Histórica |
| COL-05 | M | Despertares innecesarios del servidor | Histórica |
| COL-06 | M | Eventos en el pasado | Histórica |
| COL-07 | M | Prioridades retroactivas mismo instante | Histórica |
| COL-08 | B | Desbordamiento generaciones | Histórica |
| COL-09 | B | Prioridades números primitivos | Histórica |
| COL-10 | B | Benchmark poco representativo | Histórica |
| COL-11 | B | Métricas insuficientes | Histórica |
| COL-12 | B | Descripción desactualizada | Histórica |

### 4. persistencia

Prioridad máxima en recuperación y secuencias. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/persistencia/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| PER-01 | C | Recuperación incompleta que permite continuar la partida | [Contraste](#críticos) |
| PER-02 | C | Secuencia calculada utilizando una fotografía sin validar | [Contraste](#críticos) |
| PER-03 | A | Reparación destructiva durante la apertura | Histórica |
| PER-04 | A | Tratamiento incorrecto de errores de lectura de fotografías | Histórica |
| PER-05 | A | Escrituras parciales y errores durante un lote | Histórica |
| PER-06 | A | Recuperación completa del registro posterior en memoria | Histórica |
| PER-07 | A | Descompresión de fotografías sin límite explícito | Histórica |
| PER-08 | A | Crecimiento y reconstrucción del diario histórico | Histórica |
| PER-09 | M | Triple recorrido del diario durante el arranque | Histórica |
| PER-10 | M | Compactación mediante descompresión completa de fotografías | Histórica |
| PER-11 | M | Conservación de fotografías basada en cantidad y nombre | Histórica |
| PER-12 | M | Eliminación indiscriminada de archivos temporales | Histórica |
| PER-13 | M | Sincronización incompleta de metadatos del directorio | Histórica |
| PER-14 | M | Invariantes del diario protegidas parcialmente | Histórica |
| PER-15 | M | Duplicación silenciosa de secuencias | Histórica |
| PER-16 | M | Ausencia de garantía interna de escritor único | Histórica |
| PER-17 | M | Validación insuficiente de entradas del diario | Histórica |
| PER-18 | B | Implementación manual de CRC32 | Histórica |
| PER-19 | B | Copias innecesarias durante la lectura | Histórica |
| PER-20 | B | Números mágicos distribuidos por el formato binario | Histórica |
| PER-21 | B | Complejidad del método de paginación | Histórica |
| PER-22 | B | Operaciones innecesariamente costosas sobre vectores | Histórica |

### 5. mundo

Verificar límites del mapa y parcelas reales. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/mundo/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| MUN-01 | A | Parcelas cuya pertenencia geográfica al bosque no se valida | Histórica |
| MUN-02 | A | Coordenadas fuera del mundo consideradas válidas | Histórica |
| MUN-03 | A | Validación incompleta de relaciones entre entidades | Histórica |
| MUN-04 | A | Relieve fino construible sin validar | Histórica |
| MUN-05 | A | Clasificación heurística del mar | Histórica |
| MUN-06 | A | Descompresión de relieve sin límite previo | Histórica |
| MUN-07 | M | Validación incompleta del grafo de navegación | Histórica |
| MUN-08 | M | Reglas de balance económico hardcodeadas | Histórica |
| MUN-09 | M | Catálogo de recursos de alijos hardcodeado | Histórica |
| MUN-10 | M | Duplicación de operaciones geométricas | Histórica |
| MUN-11 | M | Operaciones de coma flotante en validaciones | Histórica |
| MUN-12 | M | Configuraciones capaces de provocar divisiones por cero | Histórica |
| MUN-13 | M | Desbordamientos en dimensiones y cálculos espaciales | Histórica |
| MUN-14 | M | Identificadores región insuficientemente validados | Histórica |
| MUN-15 | M | Terrenos anillos desconocidos | Histórica |
| MUN-16 | M | Capas comprimidas descomprimidas simultáneamente | Histórica |
| MUN-17 | M | Decodificación redundante paquete relieve | Histórica |
| MUN-18 | M | Índice espacial ríos potencialmente costoso | Histórica |
| MUN-19 | M | Instalación silenciosa relieve OnceLock | Histórica |
| MUN-20 | B | Función validación demasiadas responsabilidades | Histórica |
| MUN-21 | B | Repetición estructural capas agrícolas | Histórica |
| MUN-22 | B | Búsqueda lineal nombres región | Histórica |
| MUN-23 | B | Comparación cuadrática campamentos | Histórica |
| MUN-24 | B | Generación ineficiente SHA256 hexadecimal | Histórica |
| MUN-25 | B | Comentarios problemas codificación | Histórica |

### 6. rutas

Contrastar geometría, costes y obstáculos. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/rutas/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| RUT-01 | A | Obstáculos saltados | Histórica |
| RUT-02 | A | Rutas directas ignoran coste | Histórica |
| RUT-03 | A | Enganches como terreno llano | Histórica |
| RUT-04 | A | Falsos negativos por límite | Histórica |
| RUT-05 | A | Recorte omite segmentos con ambos extremos fuera | Histórica |
| RUT-06 | A | Un obstáculo por nodo presupone separación de 60 unidades | Histórica |
| RUT-07 | A | Costes/parámetros incompatibles | Histórica |
| RUT-08 | A | Velocidades inválidas silenciosas | Histórica |
| RUT-09 | M | Revisar admisibilidad junto a RUT-16 | Histórica |
| RUT-10 | M | Transitabilidad duplicada | Histórica |
| RUT-11 | M | Búsqueda lineal de vados | Histórica |
| RUT-12 | M | Suavizado artificial | Histórica |
| RUT-13 | M | Suavizado cuadrático | Histórica |
| RUT-14 | M | Red comercial completa | Histórica |
| RUT-15 | M | Posible colisión de claves de caché | Histórica |
| RUT-16 | M | Heurística no admisible por costes | Histórica |
| RUT-17 | M | Desconexión entre ruta y plan | Histórica |
| RUT-18 | M | Suavizado elimina vértices críticos | Histórica |
| RUT-19 | M | Desbordamientos en operaciones geométricas y temporales | Histórica |
| RUT-20 | M | Vértices diferentes con el mismo instante | Histórica |
| RUT-21 | M | Recorte de nodos basado en índices de puntos | Histórica |
| RUT-22 | M | Recorrido de todos los obstáculos por petición | Histórica |
| RUT-23 | M | Memoria de trabajo dimensionada sin validación | Histórica |
| RUT-24 | M | Penalizar un obstáculo no garantiza evitarlo | Histórica |
| RUT-25 | B | Función principal de búsqueda excesivamente extensa | Histórica |
| RUT-26 | B | Duplicación de consultas espaciales | Histórica |
| RUT-27 | B | Asignaciones temporales dentro de las búsquedas | Histórica |
| RUT-28 | B | Cálculo repetido de la heurística | Histórica |
| RUT-29 | B | Constantes de precisión y escala repetidas | Histórica |
| RUT-30 | B | Tests dependientes de artefactos externos | Histórica |
| RUT-31 | B | Concentración de responsabilidades en un único archivo | Histórica |

### 7. encuentros

Contrastar intersecciones con recorridos reales. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/encuentros/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| ENC-01 | A | La saturación aritmética puede ocultar encuentros | Histórica |
| ENC-02 | A | Desbordamiento en intercepciones | Histórica |
| ENC-03 | A | Desplazamientos de duración cero desaparecen | Histórica |
| ENC-04 | A | El margen fijo de la rejilla puede provocar un pánico | Histórica |
| ENC-05 | M | La persecución predice intercepciones en línea recta | Histórica |
| ENC-06 | M | Diferencia entre posición matemática y posición reportada | Histórica |
| ENC-07 | M | Reducción de precisión para evitar desbordamientos | Histórica |
| ENC-08 | M | Indexación duplicada al actualizar planes | Histórica |
| ENC-09 | M | Crecimiento de candidatos en zonas congestionadas | Histórica |
| ENC-10 | M | Eliminación lineal de entidades | Histórica |
| ENC-11 | M | Indexación mediante rectángulos delimitadores | Histórica |
| ENC-12 | M | Planes de un solo vértice sin representación | Histórica |
| ENC-13 | M | Duraciones y coordenadas limitadas únicamente por documentación | Histórica |
| ENC-14 | M | Velocidad mínima artificial en el consumidor de persecuciones | Histórica |
| ENC-15 | M | Pendiente de recuperar el texto original | Sin ficha |
| ENC-16 | B | Pendiente de recuperar el texto original | Sin ficha |
| ENC-17 | B | Pendiente de recuperar el texto original | Sin ficha |
| ENC-18 | B | Pendiente de recuperar el texto original | Sin ficha |
| ENC-19 | B | Pendiente de recuperar el texto original | Sin ficha |
| ENC-20 | B | Pendiente de recuperar el texto original | Sin ficha |
| ENC-21 | B | Pendiente de recuperar el texto original | Sin ficha |
| ENC-22 | B | Pendiente de recuperar el texto original | Sin ficha |

### 8. vision

Comprobar bordes y visibilidad tras recuperar. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/vision/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| VIS-01 | A | Dos mecanismos de visibilidad | Histórica |
| VIS-02 | A | Pérdida de precisión en el último instante observado | Histórica |
| VIS-03 | A | Recorte impreciso de trayectorias enemigas | Histórica |
| VIS-04 | M | Pendiente de recuperar el texto original | Sin ficha |
| VIS-05 | M | Pendiente de recuperar el texto original | Sin ficha |
| VIS-06 | M | Pendiente de recuperar el texto original | Sin ficha |
| VIS-07 | M | Pendiente de recuperar el texto original | Sin ficha |
| VIS-08 | M | Pendiente de recuperar el texto original | Sin ficha |
| VIS-09 | M | Pendiente de recuperar el texto original | Sin ficha |
| VIS-10 | M | Pendiente de recuperar el texto original | Sin ficha |
| VIS-11 | M | Pendiente de recuperar el texto original | Sin ficha |
| VIS-12 | M | Pendiente de recuperar el texto original | Sin ficha |
| VIS-13 | M | Pendiente de recuperar el texto original | Sin ficha |
| VIS-14 | M | Pendiente de recuperar el texto original | Sin ficha |
| VIS-15 | M | Pendiente de recuperar el texto original | Sin ficha |
| VIS-16 | M | Pendiente de recuperar el texto original | Sin ficha |
| VIS-17 | M | Pendiente de recuperar el texto original | Sin ficha |
| VIS-18 | B | Pendiente de recuperar el texto original | Sin ficha |
| VIS-19 | B | Pendiente de recuperar el texto original | Sin ficha |
| VIS-20 | B | Pendiente de recuperar el texto original | Sin ficha |
| VIS-21 | B | Pendiente de recuperar el texto original | Sin ficha |
| VIS-22 | B | Pendiente de recuperar el texto original | Sin ficha |
| VIS-23 | B | Pendiente de recuperar el texto original | Sin ficha |
| VIS-24 | B | Pendiente de recuperar el texto original | Sin ficha |
| VIS-25 | B | Pendiente de recuperar el texto original | Sin ficha |
| VIS-26 | B | Pendiente de recuperar el texto original | Sin ficha |

### 9. territorio

Acordar fronteras antes de unificar consultas. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/territorio/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| TER-01 | A | Frontera exacta compartida por dos facciones | Histórica |
| TER-02 | A | Recorte del disco que puede dejar huecos incluso fuera del alcance rival | Histórica |
| TER-03 | M | El ID del asentamiento desempata la pertenencia | Histórica |
| TER-04 | M | Operaciones previas a la conversión a i128 | Histórica |
| TER-05 | M | Contornos sin verificar cierre | Histórica |
| TER-06 | M | Tolerancia geométrica inconsistente | Histórica |
| TER-07 | M | División por cero en aristas degeneradas | Histórica |
| TER-08 | M | Unión de zonas cuadrática | Histórica |
| TER-09 | M | Precisión al elegir parcelas | Histórica |
| TER-10 | M | Barrido de nodos durante fundación | Histórica |
| TER-11 | M | Distancia de fundación comentada de 12 frente a 10 | Histórica |
| TER-12 | B | Comprobación de pertenencia duplicada | Histórica |
| TER-13 | B | Funciones geométricas con responsabilidades mezcladas | Histórica |
| TER-14 | B | Conversión de usize a u32 sin comprobar | Histórica |
| TER-15 | B | Estructuras públicas sin invariantes | Histórica |
| TER-16 | B | Criterio geométrico duplicado | Histórica |
| TER-17 | B | Nombres imprecisos en pruebas | Histórica |
| TER-18 | B | Historial de decisiones en comentarios | Histórica |

### 10. trazado

Alinear huella física y estado económico. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/trazado/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| TRA-01 | A | Alta económica aunque falle la colocación física | Histórica |
| TRA-02 | A | Reubicación pública sin validación geométrica local | Histórica |
| TRA-03 | A | Reconstrucción con validación parcial | Histórica |
| TRA-04 | A | Prueba de hash compara el valor consigo mismo | Histórica |
| TRA-05 | M | Proponer puede modificar anclas | Histórica |
| TRA-06 | A | Correcciones sucesivas de murallas | Histórica |
| TRA-07 | M | Una huella puede cerrar permanentemente un ancla | Histórica |
| TRA-08 | M | Reconstrucción temporal dependiente del orden y los ID | Histórica |
| TRA-09 | M | Huella colocada distinta de la solicitada | Histórica |
| TRA-10 | M | Errores de colocación convertidos en None | Histórica |
| TRA-11 | M | Posible pánico al fundar | Histórica |
| TRA-12 | M | Parámetros públicos con validación insuficiente | Histórica |
| TRA-13 | M | Clonaciones completas de ciudades | Histórica |
| TRA-14 | M | Reservas de memoria del tamaño de la rejilla | Histórica |
| TRA-15 | M | Ordenación completa para elegir un candidato | Histórica |
| TRA-16 | M | Validación cuadrática | Histórica |
| TRA-17 | M | Límite cero admite un primer paso | Histórica |
| TRA-18 | M | Ventana física independiente de la configuración | Histórica |
| TRA-19 | M | Conectividad validada según la rama | Histórica |
| TRA-20 | M | Pruebas de murallas filtran ciudades problemáticas | Histórica |
| TRA-21 | M | Garantías contradictorias sobre puertas irregulares | Histórica |
| TRA-22 | M | Documentación de LAYOUT_VERSION 3 frente a constante 7 | Histórica |
| TRA-23 | M | Conversiones y operaciones numéricas sin protección | Histórica |
| TRA-24 | B | Pendiente de recuperar el texto original | Sin ficha |
| TRA-25 | B | Pendiente de recuperar el texto original | Sin ficha |
| TRA-26 | B | Pendiente de recuperar el texto original | Sin ficha |
| TRA-27 | B | Pendiente de recuperar el texto original | Sin ficha |
| TRA-28 | B | Pendiente de recuperar el texto original | Sin ficha |
| TRA-29 | B | Pendiente de recuperar el texto original | Sin ficha |
| TRA-30 | B | Pendiente de recuperar el texto original | Sin ficha |
| TRA-31 | B | Pendiente de recuperar el texto original | Sin ficha |
| TRA-32 | B | Pendiente de recuperar el texto original | Sin ficha |

### 11. objetos

Trazar el destino de cada pieza. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/objetos/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| OBJ-01 | M | Desbordamiento potencial al calcular cobros de venta | Histórica |
| OBJ-02 | M | Conversión de cantidades y tiers sin comprobar rangos | Histórica |
| OBJ-03 | M | Una pieza forjada puede perder su identidad si figura como apilable | Histórica |
| OBJ-04 | M | Restauración de equipamiento sin validar compatibilidad | Histórica |
| OBJ-05 | M | El catálogo admite cofres con referencias de tipo incorrecto | Histórica |
| OBJ-06 | M | Errores de botín convertidos en objetos perdidos | Histórica |
| OBJ-07 | B | Clonación completa de inventarios para operaciones pequeñas | Histórica |
| OBJ-08 | B | Selección de una mejora dependiente del orden del catálogo | Histórica |
| OBJ-09 | B | Pérdida de precisión al comparar calidad relativa | Histórica |
| OBJ-10 | B | Historial editorial en comentarios | Histórica |

### 12. asentamiento

Comparar reserva, pago y devolución. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/asentamiento/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| ASE-01 | A | El pago admite costes duplicados que pueden dejar existencias negativas | Histórica |
| ASE-02 | A | Reserva económica calculada con un redondeo diferente al pago | Histórica |
| ASE-03 | A | Reembolsos que pueden devolver menos de lo cobrado | Histórica |
| ASE-04 | M | Resultado de pagos ignorado en algunas construcciones | Histórica |
| ASE-05 | M | Pérdida de recursos al reducir capacidad | Histórica |
| ASE-06 | M | Pérdida del resto oculto al completar el almacén | Histórica |
| ASE-07 | M | `avanzar_hasta` presupone un único paso de minuto | Histórica |
| ASE-08 | M | Simulación dependiente del orden interno de los sistemas | Histórica |
| ASE-09 | M | Propuestas de construcción con efectos secundarios | Histórica |
| ASE-10 | M | Creación económica y física de edificios separadas | Histórica |
| ASE-11 | M | Reconstrucción del almacén sin garantizar todas sus invariantes | Histórica |
| ASE-12 | M | Compromiso de murallas dependiente de validaciones externas | Histórica |
| ASE-13 | M | Estados especiales que omiten gran parte del ciclo económico | Histórica |
| ASE-14 | B | Costes representados como listas sin unicidad por recurso | Histórica |
| ASE-15 | B | Archivos con demasiadas responsabilidades | Histórica |
| ASE-16 | B | Fallos expresados con `Result<(), ()>` | Histórica |
| ASE-17 | B | Nombres y referencias heredadas de TypeScript | Histórica |
| ASE-18 | B | Documentación histórica mezclada con las reglas vigentes | Histórica |

### 13. comercio

Asegurar la conservación de carga residual. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/comercio/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| COM-01 | C | Reparto automático puede sobrescribir la carga residual | [Contraste](#críticos) |
| COM-02 | A | Reparto manual puede sustituir carga pendiente | Histórica |
| COM-03 | A | El redondeo por oro puede exceder la capacidad estimada | Histórica |
| COM-04 | A | Comisión sobre carga que no cabe | Histórica |
| COM-05 | A | Trueque sobre carga que no cabe | Histórica |
| COM-06 | M | Stock comprometido antes de una salida fallida | Histórica |
| COM-07 | M | Cancelación de caravanas con pérdidas por capacidad | Histórica |
| COM-08 | M | Acuerdos expirados que todavía admiten entregas | Histórica |
| COM-09 | M | Cumplimiento de trueques ponderado por cantidad física | Histórica |
| COM-10 | M | Una orden puede quedar cumplida sin entregar toda la cantidad | Histórica |
| COM-11 | M | Dependencia del orden de caravanas para el reparto | Histórica |
| COM-12 | M | Comprobaciones de transiciones distribuidas | Histórica |
| COM-13 | M | Dudas de conquista y caravanas en batalla todavía documentadas | Histórica |
| COM-14 | B | `caravana.rs` concentra 2.113 líneas | Histórica |
| COM-15 | B | Redondeos económicos dispersos | Histórica |
| COM-16 | B | Clonaciones de almacenes y colecciones completas | Histórica |
| COM-17 | B | Referencias históricas y comentarios narrativos | Histórica |

### 14. tecnologia

Aislar identidad de reglas y formato de documentos. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/tecnologia/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| TEC-01 | A | Los identificadores dependen de la indentación del documento | Histórica |
| TEC-02 | M | Límite físico de 64 tecnologías | Histórica |
| TEC-03 | M | Identificadores públicos que permiten desplazamientos inválidos | Histórica |
| TEC-04 | M | Parámetros enteros leídos mediante conversiones desde `f64` | Histórica |
| TEC-05 | M | Posible división por cero en la generación de aedas | Histórica |
| TEC-06 | M | Diferencia entre contadores y récords garantizada solo en debug | Histórica |
| TEC-07 | M | Umbrales de logros y contadores sin protección aritmética | Histórica |
| TEC-08 | M | Estado tecnológico persistido mediante posiciones de catálogo | Histórica |
| TEC-09 | B | Validación de reglas mediante `panic!` | Histórica |
| TEC-10 | B | Referencias históricas y constantes duplicadas | Histórica |

### 15. politica

Verificar cargos y autoridad tras cambios. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/politica/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| POL-01 | A | La salida de un ciudadano puede eliminar el cargo de embajador de otro | Histórica |
| POL-02 | A | Una propuesta de anexión puede sobrevivir a la pérdida de autoridad del proponente | Histórica |
| POL-03 | M | Creación de facciones con IDs existentes sin comprobación local | Histórica |
| POL-04 | M | Inserción de relaciones dependiente de índices externos coherentes | Histórica |
| POL-05 | M | Traslados políticos aplicados en múltiples etapas | Histórica |
| POL-06 | M | Errores ignorados durante la asignación del rey de una fusión | Histórica |
| POL-07 | M | Recuperación de estado político mediante índices redundantes | Histórica |
| POL-08 | M | Caducidad de propuestas con limpieza dependiente de operaciones futuras | Histórica |
| POL-09 | B | Agotamiento de sigilos resuelto con panic! | Histórica |
| POL-10 | B | Búsquedas repetidas sobre colecciones de facciones | Histórica |
| POL-11 | B | Orden de ciudadanía con significado funcional implícito | Histórica |
| POL-12 | B | Comentarios históricos | Histórica |

### 16. militar

Medir víveres en cada separación y repostaje. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/militar/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| MIL-01 | A | Separar puede truncar víveres en la columna de origen | Histórica |
| MIL-02 | A | Reanclaje temporal pierde fracciones | Histórica |
| MIL-03 | A | Repostaje manual puede dar progreso sin transferencia | Histórica |
| MIL-04 | M | Reducción de capacidad trunca existencias | Histórica |
| MIL-05 | M | Carga dependiente del orden de recursos | Histórica |
| MIL-06 | M | Reposición admite cantidades no positivas | Histórica |
| MIL-07 | M | Velocidad toma al héroe como alternativa | Histórica |
| MIL-08 | M | Nivel superior al límite físico | Histórica |
| MIL-09 | M | Dependencia de colecciones externas para comprobar pertenencia de escuadras | Histórica |
| MIL-10 | M | Diferencias entre sucesión militar pura y sucesión en el núcleo | Histórica |
| MIL-11 | B | Clonaciones completas de columnas | Histórica |
| MIL-12 | B | Cálculos repetidos de experiencia acumulada | Histórica |
| MIL-13 | B | Valores de balance en comentarios | Histórica |
| MIL-14 | B | Responsabilidades acumuladas en `columna.rs` | Histórica |

### 17. mercenarios

Unificar precedencias de mando y contratos. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/mercenarios/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| MER-01 | M | Empate de rango resuelto de forma distinta al firmar y ordenar | Histórica |
| MER-02 | M | Ataque admitido localmente y restringido por el núcleo | Histórica |
| MER-03 | M | Multiplicaciones de tarifa sin protección | Histórica |
| MER-04 | M | Índices de rango y escalón sin validar | Histórica |
| MER-05 | M | Monedas_por_oro puede valer cero | Histórica |
| MER-06 | M | Intervalo de reintento puede ser cero | Histórica |
| MER-07 | M | Nivel de contratación truncado a 255 | Histórica |
| MER-08 | M | Lealtad presupone días ordenados | Histórica |
| MER-09 | M | Limpieza diferida contratos | Histórica |
| MER-10 | B | Nombres sin límite explícito | Histórica |
| MER-11 | B | Orden implícito cargos licencias | Histórica |
| MER-12 | B | Valores históricos en comentarios | Histórica |

### 18. combate

Validar resultados antes de aplicar consecuencias. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/combate/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| BAT-01 | A | Se admiten 25 bajas con cero desplegados | Histórica |
| BAT-02 | A | Objetivos de Tesoro contradictorios permiten saqueo pese a derrota | Histórica |
| BAT-03 | A | Experiencia para escuadras sin desplegar | Histórica |
| BAT-04 | M | Héroe herido sin participar | Histórica |
| BAT-05 | M | Supervivencia y heridas evaluadas por separado | Histórica |
| BAT-06 | M | Desbordamiento en sumas | Histórica |
| BAT-07 | M | Validación desigual de tokens | Histórica |
| BAT-08 | M | Repetición de asignación identificada mediante una parte de sus datos | Histórica |
| BAT-09 | M | Resultados empatados utilizan un ganador ficticio | Histórica |
| BAT-10 | M | Orden de listas significativo para idempotencia | Histórica |
| BAT-11 | M | Validación cuadrática de algunas colecciones | Histórica |
| BAT-12 | M | `efectos_del_resultado` puede invocarse sin una validación previa | Histórica |
| BAT-13 | M | Reparto de botín favorece determinadas posiciones del listado | Histórica |
| BAT-14 | M | Diferencias de representación entre combate numérico y Unity | Histórica |
| BAT-15 | B | Responsabilidades acumuladas en `ciclo.rs` | Histórica |
| BAT-16 | B | Comparaciones repetidas sobre participantes | Histórica |
| BAT-17 | B | Valores de experiencia incrustados en comentarios | Histórica |
| BAT-18 | B | Historial editorial mezclado con contratos funcionales | Histórica |

### 19. servidor

Revisar saturación y sustitución de sesiones. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/servidor/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| SRV-01 | A | Las respuestas de crónica perdidas pueden consumir permanentemente huecos de órdenes | Histórica |
| SRV-02 | A | Una reconexión fallida puede dejar un héroe fantasma | Histórica |
| SRV-03 | A | Esperas al núcleo que pueden bloquear el ciclo de sesión | Histórica |
| SRV-04 | M | El reemplazo de sesiones depende de un timeout fijo | Histórica |
| SRV-05 | M | Cola de entrada del chat sin límite | Histórica |
| SRV-06 | M | Exploración global de sesiones para operaciones sociales | Histórica |
| SRV-07 | M | Retención indefinida de estructuras de chat por héroe | Histórica |
| SRV-08 | M | Identificación de héroes inspeccionando bytes de Protobuf | Histórica |
| SRV-09 | M | Pérdida silenciosa de actualizaciones de presencia social | Histórica |
| SRV-10 | B | Estadísticas contabilizadas antes de confirmar la escritura | Histórica |
| SRV-11 | B | Código de pruebas expuesto desde la biblioteca principal | Histórica |
| SRV-12 | B | Implementación HTTP manual y documentación histórica | Histórica |

### 20. acceso

Evitar escrituras después de lecturas fallidas. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/acceso/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| ACC-01 | A | Fallo de lectura tratado como vacío antes de compactar sesiones | Histórica |
| ACC-02 | M | E/S síncrona bajo bloqueo | Histórica |
| ACC-03 | M | Purga de caducadas solo al arrancar | Histórica |
| ACC-04 | M | Limpieza de intentos dependiente del tamaño de colección | Histórica |
| ACC-05 | M | Código de invitación modificado solo en memoria | Histórica |
| ACC-06 | M | Errores internos tratados como credenciales incorrectas | Histórica |
| ACC-07 | M | Identidad de sesión obtenida durante la conexión inicial | Histórica |
| ACC-08 | B | Código HTTP 429 con descripción incorrecta | Histórica |
| ACC-09 | B | Lectura manual de configuración Markdown | Histórica |
| ACC-10 | B | Demasiadas responsabilidades dentro de lib.rs | Histórica |

### 21. nucleo

Coordinar recuperación, reloj y atomicidad desde las fases 1 y 2. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| NUC-01 | A | Semilla de arranque reutilizada tras foto. El panel la conserva, la API no exige igualdad | [nucleo · L527](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo.rs#L527) |
| NUC-02 | C | Registro inicial sin huella de reglas antes de la primera foto | [Contraste](#críticos) |
| NUC-03 | A | Espera de respaldo no acredita escritura de foto | [nucleo · L1704](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo.rs#L1704) |
| NUC-04 | A | Apagado sin confirmación de foto ni del hilo | [nucleo · L1715](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo.rs#L1715) |
| NUC-05 | A | AvanzarHasta cierra la versión y rearma plazos con el instante anterior | [nucleo · L1601](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo.rs#L1601) |
| NUC-06 | A | Identificador vacío compartido por varias órdenes del mismo actor | [ordenes · L121](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/sesiones/ordenes.rs#L121) |
| NUC-07 | A | Repartidor saturado bloquea el envío síncrono del núcleo | [sesiones · L316](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/sesiones.rs#L316) |
| NUC-08 | A | Caída del repartidor puede provocar pánico en el emisor | [sesiones · L316](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/sesiones.rs#L316) |
| NUC-09 | A | Cola de fotos y crónica sin límite de mensajes | [nucleo · L497](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo.rs#L497) |
| NUC-10 | A | Compra en destino cuenta como importación antes de entregar | [mercado · L700](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/mercado.rs#L700) |
| NUC-11 | M | Concentración de responsabilidades en Comando | [comando · L92](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/comando.rs#L92) |
| NUC-12 | M | Clasificación de órdenes repartida entre varios métodos | [comando · L1138](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/comando.rs#L1138) |
| NUC-13 | M | Codificación y decodificación manuales deben evolucionar juntas | [comando · L1757](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/comando.rs#L1757) |
| NUC-14 | M | Lista manual de órdenes que bloquea una mudanza | [fundacion · L165](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/fundacion.rs#L165) |
| NUC-15 | M | Rechazar limpia marcas pero no revierte mutaciones arbitrarias | [nucleo · L1062](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo.rs#L1062) |
| NUC-16 | M | Bits del número de carros codifican clase y bando | [codec_batallas · L134](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/codec_batallas.rs#L134) |
| NUC-17 | M | Versiones de entidades sin poda identificada | [nucleo · L840](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo.rs#L840) |
| NUC-18 | M | Precalcular marchas en lotes mixtos puede usar un origen obsoleto | [nucleo · L1017](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo.rs#L1017) |
| NUC-19 | M | Comensales recorren héroes por plaza y minuto | [heroes · L142](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/heroes.rs#L142) |
| NUC-20 | M | Bandidos de descontento recorren campamentos por plaza | [bandidos · L370](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/bandidos.rs#L370) |
| NUC-21 | M | Contratos recorridos por plaza proyectada | [mercenarios · L275](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/proyeccion/mercenarios.rs#L275) |
| NUC-22 | M | Muestreo recorre sitios del mundo por sesión | [ambitos · L793](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/sesiones/ambitos.rs#L793) |
| NUC-23 | M | Búsqueda lineal del grupo de un héroe | [grupos · L66](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/grupos.rs#L66) |
| NUC-24 | M | Reintentos de conducta acumulables | [conducta · L97](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/contratos/conducta.rs#L97) |
| NUC-25 | M | Réplica completa por repartidor. Medir memoria | [sesiones · L215](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/sesiones.rs#L215) |
| NUC-26 | M | Armadura incompatible descartada al restaurar arma propia | [equipo · L233](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/sequito/equipo.rs#L233) |
| NUC-27 | M | Precio proyectado de reposición puede quedar antiguo | [propios · L512](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/proyeccion/propios.rs#L512) |
| NUC-28 | M | Inspección histórica completa campos con datos actuales | [propios · L551](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/proyeccion/propios.rs#L551) |
| NUC-29 | M | Velocidad de escolta no se recalcula con cada cambio de tropa | [escolta_mercenaria · L41](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/escolta_mercenaria.rs#L41) |
| NUC-30 | M | Plan futuro puede salir con velocidad previa | [escolta_mercenaria · L200](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/escolta_mercenaria.rs#L200) |
| NUC-31 | M | Ubicación de bandidos sin distancia definida a aldeas y nodos | [bandidos · L420](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/bandidos.rs#L420) |
| NUC-32 | M | Empates omitidos en contadores de Eras IV y V | [batallas · L1810](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/batallas.rs#L1810) |
| NUC-33 | M | Fallo de incorporación automática queda hasta otro aviso | [contigo · L320](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/sequito/contigo.rs#L320) |
| NUC-34 | M | Cuentas de flujo caducadas retenidas hasta otro intercambio | [mercado · L806](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/mercado.rs#L806) |
| NUC-35 | M | Respuesta duplicada sin referencias a entidades creadas | [comando · L4822](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/comando.rs#L4822) |
| NUC-36 | M | Versión esperada futura admitida | [nucleo · L1055](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo.rs#L1055) |
| NUC-37 | B | Historial de formatos retirados junto a BAN90 | [estado · L143](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/estado.rs#L143) |
| NUC-38 | B | Fases de desarrollo en documentación operativa | [lib · L1](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/lib.rs#L1) |
| NUC-39 | B | Fechas editoriales dispersas | [estado · L143](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/estado.rs#L143) |
| NUC-40 | B | Funciones de muchos argumentos con excepciones de Clippy | [flota · L355](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/flota.rs#L355) |
| NUC-41 | B | Plazos internos y configurables mezclados | [llamadas · L21](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/llamadas.rs#L21) |
| NUC-42 | B | Reserva común de nombres de pueblos y plazas agotable | [pueblos · L365](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/pueblos.rs#L365) |
| NUC-43 | B | Clases de mercenarios sorteadas sin equilibrar campamentos | [aparicion · L62](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/contratos/aparicion.rs#L62) |
| NUC-44 | B | Sectores sin campamento y sin reintento | [bandidos · L342](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/bandidos.rs#L342) |
| NUC-45 | B | Búsqueda social exige nombre elegido | [social · L31](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/social.rs#L31) |
| NUC-46 | B | Región omitida en la proyección del grupo | [propios · L278](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/proyeccion/propios.rs#L278) |
| NUC-47 | B | Justificaciones históricas dispersas entre módulos | [comando · L465](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/comando.rs#L465) |
| NUC-48 | B | Documentación de respaldo asociada a carpeta() | [nucleo · L1697](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo.rs#L1697) |
| NUC-49 | B | Huellas de auditoría dependientes de Debug | [auditoria · L15](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/nucleo/src/nucleo/auditoria.rs#L15) |

### 22. servicio

Completar los respaldos y propagar fallos de cierre. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/servicio/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| SVC-01 | A | Respaldo sin partida.id ni configuración completa para restaurar en otra carpeta | [admin · L117](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/servicio/src/admin.rs#L117) |
| SVC-02 | A | Error de apagado registrado sin llegar al código de salida | [main · L140](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/servicio/src/main.rs#L140) |
| SVC-03 | M | Mundo y acceso se copian en dos instantes | [admin · L126](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/servicio/src/admin.rs#L126) |
| SVC-04 | M | Error al leer relieve tratado como ausencia | [lib · L89](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/servicio/src/lib.rs#L89) |
| SVC-05 | M | Falta distancia_nodo en reglas.territorio exportadas | [datos · L85](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/servicio/src/datos.rs#L85) |
| SVC-06 | M | Selección alfabética si se entrega una carpeta con varios mundos | [lib · L41](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/servicio/src/lib.rs#L41) |
| SVC-07 | M | Espera administrativa sin plazo propio | [admin · L100](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/servicio/src/admin.rs#L100) |
| SVC-08 | B | Límites de chat y órdenes fijados al arrancar | [lib · L219](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/servicio/src/lib.rs#L219) |
| SVC-09 | B | Listado omite respaldos ilegibles | [admin · L106](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/servicio/src/admin.rs#L106) |
| SVC-10 | B | Parser de bloques usa panic y admite sobrescritura de nombres | [datos · L50](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/servicio/src/datos.rs#L50) |

### 23. lanzador

Comprobar entrega y reintentos de principio a fin. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/lanzador/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| LAN-01 | A | Try_send fallido deja mensajes pendientes hasta reconexión | [lib · L232](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/lanzador/src/lib.rs#L232) |
| LAN-02 | A | Ticket sin puerto pierde incorporaciones al faltar en batallas | [lib · L410](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/lanzador/src/lib.rs#L410) |
| LAN-03 | A | Reenvío de incorporaciones sin deduplicar secuencias | [lib · L313](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/lanzador/src/lib.rs#L313) |
| LAN-04 | A | Drain consume mensajes que no llegaron al reconectar | [rele · L242](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/lanzador/src/rele.rs#L242) |
| LAN-05 | A | Lectura de tramas parciales cancelable por select | [rele · L275](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/lanzador/src/rele.rs#L275) |
| LAN-06 | M | Acuses correlacionados por batalla y tipo, dependientes del orden | [lib · L351](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/lanzador/src/lib.rs#L351) |
| LAN-07 | M | Resultado marcado antes de decodificar | [rele · L344](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/lanzador/src/rele.rs#L344) |
| LAN-08 | M | Reglas ausentes convertidas en poder cero | [rele · L138](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/lanzador/src/rele.rs#L138) |
| LAN-09 | M | Resolución numérica paralela con bajas fijas | [rele · L136](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/lanzador/src/rele.rs#L136) |
| LAN-10 | M | Cierre sin esperar todas las tareas de proceso | [lib · L588](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/lanzador/src/lib.rs#L588) |
| LAN-11 | B | Argumentos con espacios divididos sin respetar comillas | [main · L39](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/lanzador/src/main.rs#L39) |
| LAN-12 | B | Espera FIFO con desplazamiento de vector | [lib · L341](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/lanzador/src/lib.rs#L341) |

### 24. informe

Conservar la biblioteca y revisar el ejecutable. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/informe/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| INF-01 | M | Faltan versión de reglas, revisión y escenario reproducible | [lib · L16](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/informe/src/lib.rs#L16) |
| INF-02 | M | Margen genérico para balance e invariantes | [lib · L187](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/informe/src/lib.rs#L187) |
| INF-03 | M | Resumen agrupa informativas y sin dato | [render · L147](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/informe/src/render.rs#L147) |
| INF-04 | B | Ejemplo histórico con separación de 30 unidades | [pruebas · L68](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/informe/src/pruebas.rs#L68) |
| INF-05 | B | Base64 y BMP implementados a mano | [imagen · L5](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/informe/src/imagen.rs#L5) |
| INF-06 | B | Barras buscan linealmente y toman el primer valor repetido | [graficos · L209](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/informe/src/graficos.rs#L209) |
| INF-07 | B | Ejecutable independiente sin invocación automatizada localizada | [main · L13](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/informe/src/main.rs#L13) |

### 25. batch

Reparar la medición antes de usarla para validar cambios. [Abrir código](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src)

| ID | Nivel | Observación | Evidencia |
|---|---|---|---|
| BCH-01 | A | Veinte pruebas pueden terminar con éxito sin ejecutar su escenario | [batch · L8](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/tests/batch.rs#L8) |
| BCH-02 | A | Decisiones opcionales sustituyen el resumen sin comprobar la corrida | [lib · L246](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/lib.rs#L246) |
| BCH-03 | A | Descenso de nutrición interpretado como déficit de trigo | [simpob · L424](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/simpob.rs#L424) |
| BCH-04 | A | El balance de cobre y estaño detecta exceso pero acepta cualquier falta | [simcom · L295](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/simcom.rs#L295) |
| BCH-05 | A | Tras la foto se reinician los contadores usados como totales | [simmil · L789](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/simmil.rs#L789) |
| BCH-06 | M | Huella poblacional parcial sin historial de consumo ni pueblos completos | [simpob · L591](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/simpob.rs#L591) |
| BCH-07 | M | Tiempo transcurrido presentado como CPU | [armarmil · L324](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/armarmil.rs#L324) |
| BCH-08 | M | Vector de acciones conserva las ya ejecutadas | [simmil · L516](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/simmil.rs#L516) |
| BCH-09 | M | Población aísla logística mediante entregas instantáneas y fertilidad fija | [simpob · L299](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/simpob.rs#L299) |
| BCH-10 | M | Potencia ausente en saqueos ganados sesga las muestras | [simmil · L2044](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/simmil.rs#L2044) |
| BCH-11 | M | Código de salida satisfactorio pese a anomalías | [main · L121](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/main.rs#L121) |
| BCH-12 | M | Redondeo anterior al semáforo | [armar · L25](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/armar.rs#L25) |
| BCH-13 | M | Validación de determinismo limitada a escenarios reducidos | [lib · L230](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/lib.rs#L230) |
| BCH-14 | B | Etiquetas BAN42 en métricas del motor BAN90 | [armarmil · L333](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/armarmil.rs#L333) |
| BCH-15 | B | Reducción de u64 a u32 sin comprobar rango ni cero | [main · L59](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/main.rs#L59) |
| BCH-16 | B | Escritura sucesiva de JSON, HTML y SVG sin publicación conjunta | [main · L117](https://github.com/VRhino/BronzeAge/blob/c3332d6a6af49c1a337fe5474fea0b51e6471499/crates/batch/src/main.rs#L117) |


# BronzeAge · Plan de pruebas y registro de continuidad

**22 de diciembre de 2026 · Revisión 47 · Auditoría cerrada · Responsable de decisiones de diseño: Víctor**

## Leer primero al retomar

- **Estado final.** Auditoría cerrada en main dc00f0c0. Queda abierto lo que lista el [inventario](Deuda_Tecnica_Fase_6.md): DT-32, DT-36 y DT-37 (en la próxima subida de formato), y los casos aplazados NUC-24 y LAN-11.
- **Recorrido de la fase 5.** QA fusionado en #115. PER-01 a 03 fusionados en #116. ACC-01 fusionado en #117. NUC-01 a 04 y SVC-01 a 04 fusionados en #118. Comercio y Desechar fusionados en #119. Batallas y lanzador fusionados en #120. SRV-01 a 04, SRV-09, NUC-05 a 08 y NUC-35 fusionados en [#121](https://github.com/VRhino/BronzeAge/pull/121) (3f584410). MUN-02 con RUT-10, RUT-01, RUT-04, RUT-05, MIL-03 y POL-01 fusionados en [#123](https://github.com/VRhino/BronzeAge/pull/123) (cdcdc1e0). LAN-08, PER-16 y SVC-05/06/09 fusionados en [#124](https://github.com/VRhino/BronzeAge/pull/124) (49680112); ASE-04 se conserva sin código. ACC-04, ACC-06, ACC-07 y ACC-08 fusionados en [#125](https://github.com/VRhino/BronzeAge/pull/125) (1428dbe3). DT-22 fusionada en [#126](https://github.com/VRhino/BronzeAge/pull/126) (2a1e853d). PER-04, PER-05 y PER-11 a 13 fusionados en [#127](https://github.com/VRhino/BronzeAge/pull/127) (04124da2). CON-08, CON-09 y SRV-08 fusionados en [#128](https://github.com/VRhino/BronzeAge/pull/128) (39a85811). DT-22 en revisión en [#126](https://github.com/VRhino/BronzeAge/pull/126) y PER-04, PER-05 y PER-11 a PER-13 en [#127](https://github.com/VRhino/BronzeAge/pull/127). CON-08, CON-09 y SRV-08 fusionados en [#128](https://github.com/VRhino/BronzeAge/pull/128) (39a85811). En revisión se añadió ebaedd35: el recorrido también lee las claves de los mapas (participación, aportes) y el payload de los hechos. [R46](R46/README.md) fusionada (main 7da7849e): líneas A en [#129](https://github.com/VRhino/BronzeAge/pull/129), B y C en [#130](https://github.com/VRhino/BronzeAge/pull/130), D en [#131](https://github.com/VRhino/BronzeAge/pull/131) y E en [#132](https://github.com/VRhino/BronzeAge/pull/132), sobre main 39a85811; suite con las cuatro juntas 3.172/0/18. Se conservan sin código LAN-12, COL-05, TRA-10, RUT-21 e INF-02. Tanda 2 (cambios de regla aprobados) fusionada en main 1a7bc7df (contrato 0.80.0: `Asentamiento.zona` con huecos, decisión de Víctor): RUT-02/03/24 en [#133](https://github.com/VRhino/BronzeAge/pull/133), TER-01/02/03 en [#134](https://github.com/VRhino/BronzeAge/pull/134), VIS-01 y ENC-12 en [#135](https://github.com/VRhino/BronzeAge/pull/135), COM-04/05 en [#136](https://github.com/VRhino/BronzeAge/pull/136), MIL-01, MER-01/07 y POL-02 en [#137](https://github.com/VRhino/BronzeAge/pull/137), BAT-03/04 en [#138](https://github.com/VRhino/BronzeAge/pull/138), BCH-02/11 y BASE-12 en [#139](https://github.com/VRhino/BronzeAge/pull/139); suite con las siete juntas 3.207/0/20 tras corregir la roja en #135 y el catálogo y la matriz en #137. LAN-R2 y D-233 quedan fuera: son funciones nuevas. [Acuerdos R34 y R36](Decisiones.md), [deuda D-233](Consolidacion.md), [criba](Criba_de_Casos.md) y [original](Plan_de_Pruebas_Original.md). Las rondas históricas conservan el estado que tenían al medirse. Los acuerdos posteriores prevalecen para las correcciones.
- **Desde R43.** Usar la [revisión de PR](Revision_de_PR.md) y el [inventario de deuda](Deuda_Tecnica_Fase_6.md) antes de empezar cada bloque. La primera aplicación está preparada para mundo, rutas, militar y política.
- **Referencia.** [VRhino/BronzeAge](https://github.com/VRhino/BronzeAge/tree/c3332d6a6af49c1a337fe5474fea0b51e6471499) en `c3332d6a6af49c1a337fe5474fea0b51e6471499`, coincidente con main al consultar. Si cambia la revisión, guardar los resultados por separado y revisar las diferencias antes de compararlos.
- **Alcance autorizado.** Entregar cada bloque en un PR separado desde main. Aplicar las [reglas de la casa](Criba_de_Casos.md#reglas-de-la-casa-para-las-fases-5-a-7) y los [acuerdos R36](Decisiones.md#r36--entrega-y-alcance-de-fase-5). Mantener intacta la referencia de fase 4 y registrar por separado los cambios de cada bloque.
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
| 2 | Línea base original con entorno, nombres, estados y registros archivados | Completada en c3332d6a |
| 3 | Una pasada por crate con auditoría, cambios de pruebas y ejecución | Primera pasada de 25 bloques. Acuerdos R34 |
| 4 | Batería ampliada congelada y comparación con el original | [Cerrada · R34](Resultados/fase4/) |
| 5 | Correcciones funcionales aisladas y verificadas | Cerrada · QA, PER, ACC-01 y primer bloque de núcleo y servicio fusionados. Comercio fusionado. Batallas y lanzador fusionados. Servidor y núcleo fusionados. Bloque 5 (mundo, rutas, militar, política) fusionado. Tanda 1 (R46) y tanda 2 (cambios de regla) fusionadas |
| 6 | Refactorización y limpieza de comentarios en cambios separados | Cerrada en main 4b667d77 (#142, #143, #144 y #146) |
| 7 | Validación integral contra ambas referencias y cierre | Fallos corregidos y fusionados en [#147](https://github.com/VRhino/BronzeAge/pull/147) (main 6a0458ef). Entrada masiva y dudas resueltas en [#148](https://github.com/VRhino/BronzeAge/pull/148) (main dc00f0c0). [Prueba de carga](Resultados/fase7/carga.md) hecha. Cerrada |

Esta tabla sustituye la numeración anterior. Las fases del anexo C son agrupaciones históricas por tema. La fase 3 actual recorre todos esos temas. La fase 6 mantiene el objetivo global del 99 % sujeto a las excepciones revisadas con Víctor.

### Orden local y seguimiento por crate

Orden propuesto para la fase 3. Empezar por los controles del lanzador QA-01 a QA-08 y la carga del mundo. En cada fila atender primero los críticos y altos. Probar el consumidor desde el primer caso que lo necesite. Si una prueba de núcleo resuelve un cruce anterior, enlazarla al revisar núcleo y evitar duplicarla. La columna de evidencia debe terminar con el identificador de corrida y el veredicto de la pasada.

| Orden | Crate | IDs históricos | Primer cruce a comprobar | Pasada de pruebas | Evidencia y veredicto |
|---|---|---|---|---|---|
| 1 | batch | BCH-01 a BCH-16 | Carga efectiva y omisiones con servicio y núcleo | Primera pasada con pendientes | BCH-R1 · 29 originales verdes y 9 nuevas rojas |
| 2 | informe | INF-01 a INF-07 | Semáforos y datos ausentes con batch | Primera pasada | INF-R1 · 24 verdes, 2 rojas |
| 3 | base | BASE-01 a BASE-14 | Raíz entera, reloj y extremos espaciales | Primera pasada | BASE-R1 · suite 14 verdes y 17 rojas, release 13 y 18 |
| 4 | cola | COL-01 a COL-12 | Generaciones y orden de eventos con núcleo | Primera pasada | COL-R1 · suite 22 verdes y 1 roja, release 19 y 4. En núcleo 3 rojas adicionales |
| 5 | persistencia | PER-01 a PER-22 | Foto corrupta, huecos y reapertura con servicio y núcleo | Primera pasada | PER-R1 |
| 6 | mundo | MUN-01 a MUN-25 | Límites y relaciones del mundo acordado | Primera pasada | MUN-R1 · fallos reproducidos |
| 7 | rutas | RUT-01 a RUT-31 | Costes, obstáculos y marcha en mapa real | Primera pasada | RUT-R1 · fallos reproducidos |
| 8 | encuentros | ENC-01 a ENC-22 | Planes instantáneos y persecución | Primera pasada | ENC-R1 · ENC-15 a 22 sin ficha |
| 9 | vision | VIS-01 a VIS-26 | Bordes, última observación y primer contacto | Primera pasada | VIS-R1 · VIS-04 a 26 sin ficha |
| 10 | territorio | TER-01 a TER-18 | Desempate, paso y repostaje con núcleo | Primera pasada | TER-R2 · B aprobada |
| 11 | trazado | TRA-01 a TRA-32 | Anclas, rechazo y reconstrucción con asentamiento | Primera pasada | TRA-R1 |
| 12 | objetos | OBJ-01 a OBJ-10 | Piezas únicas y botín con combate | Primera pasada | OBJ-R1 |
| 13 | asentamiento | ASE-01 a ASE-18 | Reserva, pago y devolución con trazado | Primera pasada | ASE-R1 |
| 14 | comercio | COM-01 a COM-17 | Carga residual automática y manual con núcleo | Primera pasada | COM-R2 · LOCAL-02 aprobado R34 |
| 15 | tecnologia | TEC-01 a TEC-10 | Identidad de reglas antes de la primera foto con núcleo | Primera pasada | TEC-R1 · NUC-02 reproducido |
| 16 | politica | POL-01 a POL-12 | Cambios de autoridad con mercenarios | Primera pasada | POL-R2 · POL-02 aprobada |
| 17 | militar | MIL-01 a MIL-14 | Separación, restos y repostaje con base | Primera pasada | MIL-R2 · reparto aprobado |
| 18 | mercenarios | MER-01 a MER-12 | Empates de mando con política y militar | Primera pasada | MER-R2 · MER-01 y MER-07 aprobadas |
| 19 | combate | BAT-01 a BAT-18 | Desplegados, bajas y objetivos con lanzador | Primera pasada | BAT-R2 · BAT-03 y BAT-04 aprobadas |
| 20 | contrato | CON-01 a CON-18 | Versiones y acuses con servidor | Primera pasada | CON-R2 · recomendaciones aprobadas |
| 21 | acceso | ACC-01 a ACC-10 | Errores de lectura y compactación con servicio | Primera pasada | ACC-R2 · recomendaciones aprobadas |
| 22 | servidor | SRV-01 a SRV-12 | Reconexión y saturación con núcleo | Primera pasada | SRV-R2 |
| 23 | lanzador | LAN-01 a LAN-12 | Reenvío y aplicación única con combate | Primera pasada | LAN-R2 |
| 24 | servicio | SVC-01 a SVC-10 | Restauración completa y fallos de cierre con persistencia | Primera pasada | SVC-R1 |
| 25 | nucleo | NUC-01 a NUC-49 | Cerrar cruces pendientes y verificar determinismo global | Primera pasada | NUC-R2 |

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

### Fase 3 · Primera pasada local del 19/12/2026

La referencia c3332d6a permanece intacta. Main avanzó a 8ce932ff con dos documentos de diseño del PR 113. Se repitieron 3 pruebas de catálogo y 119 de política con éxito. El cambio futuro de residencia queda fuera de esta auditoría. La rama auditoria/pruebas contiene los commits locales 4589a29b y b047c17e. Sólo cambian pruebas, incluidos módulos Rust exclusivos de test. Sin cambios de versión ni producción.

La [carpeta de evidencias](Resultados/fase3-8ce932ff/) conserva comandos, códigos y tiempos en pasos.jsonl. El entorno de la fase 2 se mantuvo con el artefacto acordado de semilla 42. Las mediciones solapadas no se usan como referencia de rendimiento.

- QA-R1 · node --test scripts/suite.test.mjs. En qa-final.out pasan QA-01, 05, 07 y 08. Fallan QA-02 (cero binarios), 03 (sin resumen), 04 (todo filtrado sin pedirlo) y 06 (una omisión contada como éxito y fallo). Código 1. La simulación se hace sobre una copia aislada del lanzador. Estos controles se ejecutan aparte de Cargo.
- BCH-R1 · cargo test --locked --profile suite -p batch --no-fail-fast -- --show-output. La ejecución válida es [confirmacion.out](Resultados/fase3-8ce932ff/confirmacion.out), con errores en confirmacion.err. Código 101. Los 29 nombres originales coinciden por binario y pasan. Nueve pruebas nuevas fallan en sus aserciones. Cero filtradas o ignoradas. El [detalle](Resultados/fase3-8ce932ff/resultados.csv) identifica las pruebas exactas. El intento anterior final.err dio LNK1104 al coincidir con el ejecutable de tecnología, por lo que se descartó y repitió. BCH-16 se ajustó para comprobar el error y el contenido del JSON sin depender de que el mensaje del sistema cite el nombre del archivo.
- BCH-MUNDO · negativos.cjs ejecutó los seis binarios de integración en carpetas aisladas. Los 60 rechazos de preparación son controles independientes del recuento funcional. El archivo acordado se selecciona por nombre y se valida con el cargador. No se alteró el mundo real.
- INF-CONTROL · 18 pruebas de la biblioteca original de informe aprobadas en informe.out. No se ha repetido todo el workspace tras ampliar batch.
- Decisiones de batch. La primera prueba de BCH-02 protegía el resumen frente a decisiones de otro sistema. Víctor documenta y guarda los resultados históricos por separado. El batch mide el motor actual. Revisar la retirada de --decisiones sin borrar documentos ni migrar datos. Retirada aprobada para la fase 5. BCH-11 aprobado por Víctor («1 aprobado»). En modo normal, generar el informe con anomalías devuelve éxito y muestra avisos. En modo estricto devuelve fallo y conserva el informe. Un error de ejecución falla en ambos modos. Implementación pendiente para la fase 5. No se ha aplicado ninguna de estas políticas a producción.

### Fase 3 · INF-R1 y decisión sobre BCH-02

Víctor aprobó «si lo aprobamos asi y continuamos». En fase 5 retirar --decisiones de batch y la mezcla de conclusiones externas en la ejecución actual. Conservar archivos históricos y permitir que informe siga mostrando resultados ya archivados. No migrar versiones. Actualizar los ejemplos de uso y adaptar las pruebas anteriores que invocan fundir_decisiones al retirar esa vía. Para BCH-11, preparar una anomalía propia de la simulación sin depender de --decisiones.

En d5716bb3 se sustituyó el caso provisional de mezcla por bch_02_el_batch_no_importa_decisiones_historicas. Acepta el control --semilla y falla porque --decisiones sigue disponible. Batch, biblioteca y binario, 9 aprobadas y 9 rojas. Sin repetir las integraciones ni el workspace completo. La corrida BCH-R1 anterior conserva la reproducción de la mezcla.

En ea2f0917 se ejecutó cargo test --locked --profile suite -p informe --no-fail-fast -- --show-output. Windows 11 y herramientas de la fase 2. De 26 pruebas pasan las 18 originales y 6 nuevas. Fallan 2 nuevas, sin ignoradas ni filtros. Las dos se repitieron individualmente con --exact, al igual que BCH-12. Códigos, tiempos y argumentos en [pasos.jsonl](Resultados/fase3-informe/pasos.jsonl), resultados en [informe.out](Resultados/fase3-informe/informe.out) y [batch.out](Resultados/fase3-informe/batch.out). El código 101 corresponde a pruebas fallidas. Sin cambios de producción.

| Caso | Comprobación | Resultado |
|---|---|---|
| INF-01 | Ida y vuelta JSON del ejemplo con mundo, semilla, días y parámetros | Verde. El esquema sigue sin exigir revisión, versión de reglas ni escenario completo. No se ha impuesto un formato nuevo. |
| INF-02 | 1,0004 frente al máximo 1 | Ámbar con margen genérico y rojo con margen cero. El control exacto es verde. BCH-12 sigue en rojo porque batch redondea antes. |
| INF-03 | Comparar el resumen de un cero informativo y una medición ausente | Rojo. El semáforo distingue los estados pero el resumen los agrupa. |
| INF-04 | Separación del ejemplo histórico | Verde. Conserva 30 u aunque la corrida reciente de territorio usa 60 u. |
| INF-05 | Comparar un BMP completo de 1 × 2 y probar dimensiones inválidas | Verde para orden BGR, filas y relleno. Rojo por desbordamiento de usize::MAX por 2 en imagen.rs:22. Caso directo de la función, sin demostrar que se alcance en una corrida ordinaria. |
| INF-06 | Dos barras con la misma categoría y escala fija | Verde como caracterización. Se muestra la primera. Invertir el orden cambia el dibujo. No se fijó una política nueva ni se midió rendimiento. |
| INF-07 | Ejecutable real sin argumentos, con ejemplo válido y con JSON inválido | Verde. Códigos 2, 0 y 1. Conserva el HTML previo ante JSON inválido. |

### Fase 3 · BASE-R1 · BASE-01 a BASE-14

En auditoria/pruebas se añadieron 22 pruebas de base (be940c63), una de militar (a79fe96d) y una de encuentros (5398b225). No hay cambios de producción. Se mantiene la referencia de fase 2. Windows 11 Pro x64, Rust y Cargo 1.100.1, mismo equipo. Ver [comparación por prueba](Resultados/fase3-base/base.csv) y [comandos, tiempos y códigos](Resultados/fase3-base/pasos.jsonl). Los registros definitivos de base son final-suite, final-dev y final-release, con extensiones .out y .err. Los anteriores son parciales de construcción de la batería.

En cada perfil se ejecutó cargo test --locked --profile PERFIL -p base --no-fail-fast -- --show-output. Los 9 originales pasan siempre. Suite y dev tienen 14 aprobadas y 17 fallidas sobre 31. Release tiene 13 aprobadas y 18 fallidas. Sin filtros ni ignoradas. Código 101. No sumar perfiles ni contar varios límites de una función como defectos independientes.

| Caso | Evidencia y control | Veredicto |
|---|---|---|
| BASE-01 | El límite 13 043 817 825 332 782 212 se verificó por división. Máximo i128, último cuadrado y los dos vecinos en procesos individuales. Los cuadrados inferiores y sus vecinos pasan. | Los cuatro extremos desbordan ya en x por x, lib.rs línea 56, en suite y dev. En release cada hijo fue detenido y recogido al superar cinco segundos. No se alcanzó el segundo producto en los perfiles comprobados. |
| BASE-02 | De origen a i64::MAX la distancia es correcta. A i64::MIN el cuadrado cabe y la raíz estrechada devuelve i64::MIN. | Rojo. El valor real 2^63 no cabe en Mil. Pendiente política de representación. |
| BASE-03 | Interpolar entre extremos debería dar −1 en el punto medio con truncado hacia el primero. Ritmo desde i64::MIN a cero debería producir 153722867280912. | Dos restas desbordan antes de ampliar. Release da i64::MIN y un ritmo con signo invertido. |
| BASE-04 | Dos mitades con el mismo consumo pierden el resto. Militar, 35 000 iniciales, 181 por minuto, reanclaje a los 30 s. | Saldo 34 820 frente a 34 819. Agotamiento a 11 602 376 frente a 11 602 210 ms. Retraso 166 ms en el consumidor, sin cambios de capacidad. |
| BASE-05 | Factor 1,5 y ancla (100,50), para mundo 52 devuelve pared 101 cuando el mundo sigue en 51. A factor 0,5 dos intervalos de 1 ms separados por pausa dan 0 frente a 1. | Dos rojos. Sesiones limita la espera a un mínimo de 1 ms. No se ha demostrado una ejecución anticipada de órdenes. |
| BASE-06 | Un plan descendente provoca la comprobación de depuración. Release lo acepta. Los vértices también son públicos. | Sólo rojo en release. Pendiente definir el rechazo sin imponer una forma de error. |
| BASE-07 | En un salto inicial posición X=0 y tramo X=10. En otro interior, a t=5 la rejilla obtiene X=5 y el plan X=15. Coinciden en t=4 y t=6. | Dos rojos. La rejilla usa la posición al calcular el punto de encuentro tras hallar el cruce. Convención aprobada en BASE-R2. No se demostró una batalla incorrecta. |
| BASE-08 | El techo de i64::MIN cabe y debe dar −9223372036854775000. | La negación desborda. Release devuelve −9223372036854775616. No se impone el resultado de redondeos fuera del dominio. |
| BASE-09 | Tras una pausa y reanudación válida, repetir reanudar hace retroceder 115 a 110. | Rojo en base. El núcleo rechaza la segunda orden si ya está activo. |
| BASE-10 | Tres casos con vecino representable válido. Estrechamiento del tiempo de cruce, suma del ancla y conversión a pared. | Devuelve Some(0), desborda al sumar o da una pared negativa. En release la suma también produce un vencimiento falso. None es la expectativa propuesta si el instante no cabe. |
| BASE-11 | Comparación con búsqueda por milisegundo, cuatro tasas de ambos signos y doce objetivos. | Verde en 48 combinaciones. Deuda de legibilidad sin fallo demostrado aquí. |
| BASE-12 | El límite 1 devuelve 0 correctamente. Con límite 0 devuelve igualmente 0 y avanza el estado del generador. | Rojo para la expectativa aprobada de no gastar azar. Incidentes ya evita sortear con candidatas vacías. Revisar llamadas con longitudes variables. |
| BASE-13 | Semilla 42, etapa movimiento, estado y cuatro valores de referencia calculados independientemente con enteros de 64 bits. Restauración tras dos extracciones. | Verde. El generador TypeScript usa otra anchura y algoritmo. No se exige igualdad entre ambos. |
| BASE-14 | Comparar tramo y posición en todos los milisegundos de un plan de tiempos crecientes y en los límites. | Verde. La duplicación de búsqueda queda para refactorización. El salto simultáneo se registra en BASE-07. |

Alcance espacial. Mundo descarta coordenadas fuera de la rejilla en celda. Rutas valida los extremos cuando tiene capa transitable. Encuentros documenta coordenadas menores que 2^26 y mundo de 2 667 000 por 2 000 000 milésimas. No se ha demostrado que una partida válida alcance BASE-01 ni que todas las entradas externas estén acotadas.

Cruces. En consumidores.out pasaron 425 pruebas de biblioteca entre comercio, encuentros, militar, mundo y rutas. Una ignorada de rutas y un fallo nuevo en militar. En rejilla.out, 12 controles originales de encuentros y el nuevo fallo. No sumar esas 12 otra vez. En reloj.out pasaron tres pruebas filtradas del núcleo. En movimiento.out pasó el caso exacto de persecuciones deterministas con reloj troceado. No se ejecutó todo el workspace.

### BASE-R2 · Decisiones aprobadas por Víctor

- BASE-07. «si se puede ir con tu propocision sin armar una sobre ingeniria del copon vamos con ella». Prioridad baja. En un empate temporal exacto, plan y rejilla deben usar el último vértice de ese instante. No agrupar tiempos distintos ni modificar el radio de 2 u. Basta ajustar la selección del vértice. No se demostró que cambiase el resultado de una batalla.
- BASE-12. «vamos con tu propuesta». Cuando la lista está vacía el consumidor omite el sorteo. Si llega un límite cero al generador, rechazarlo antes de avanzar su estado. Con la firma actual que devuelve u64, la prueba captura el rechazo mediante catch_unwind. Revisar los llamadores en la fase 5 para que una lista vacía normal no interrumpa una partida.

En los commits 396208b3 y 625ed945 se ajustaron tres pruebas existentes. Las dos de base fallan en suite y release y la de encuentros falla en suite, como se esperaba antes de corregir producción. Registros [suite](Resultados/fase3-base/decision-suite.out), [release](Resultados/fase3-base/decision-release.out) y [rejilla](Resultados/fase3-base/decision-rejilla.out). No sumar las repeticiones a BASE-R1.

### Fase 3 · COL-R1 · COL-01 a COL-12

Commits locales 9495eb67 (13 pruebas de cola) y 419b198e (5 pruebas de núcleo). Mismo equipo y entorno Rust de fase 2. Sólo pruebas. Ver [resultados individuales](Resultados/fase3-cola/resultados.csv) y [comandos, tiempos y códigos](Resultados/fase3-cola/pasos.jsonl). Los registros .out y .err se conservan por corrida.

En cola se ejecutó cargo test --locked --profile PERFIL -p cola --no-fail-fast -- --show-output. Los 10 casos anteriores pasan en los tres perfiles. Con las pruebas nuevas pasan 22 de 23 en dev y suite, 19 de 23 en release. En núcleo, perfil suite, pasan los 24 originales del binario nucleo y 2 de 5 en auditoria_cola. Sin filtros ni ignoradas en esos binarios. Los fallos devuelven 101. La corrida [foto](Resultados/fase3-cola/foto.out) sustituye el ensayo preliminar nucleo.out. No se repitió todo el workspace.

| Caso | Entrada y resultado | Tratamiento |
|---|---|---|
| COL-01 | Tras 10 000 cambios del mismo plan se mantienen 10 001 entradas hasta el plazo. Sólo se aplica la última y se descartan las demás. | Invalidación funcional correcta. Acumulación temporal medida, sin demostrar fuga permanente. |
| COL-02 | Tras invalidar y vaciar 4096 entidades, persisten 4096 generaciones. Las claves antiguas no reviven al restaurar. | No borrar generaciones sin probar que no quedan referencias antiguas. Falta medir retención en partidas largas. |
| COL-03 | Una carga instrumentada contó 1001 copias para conservar un evento vigente. Estado::serializar filtra tras volcar y ordenar. | Coste comprobado. No se ha medido el ahorro de una implementación alternativa. |
| COL-04 | Dos generaciones contradictorias para una entidad producen 3 o 2 según el orden. En release se acepta una secuencia ya reservada. En núcleo, tras validar el hash de ida y vuelta de la foto de control, se altera un solo campo en memoria. Se aceptan prioridad 0 y secuencia duplicada. La secuencia futura produce pánico en suite en vez de un error recuperable. | Fallos reproducidos. Comprobar en persistencia si la capa exterior impide la carga. No se modificaron partidas de usuario. |
| COL-05 | Antes de la foto la cola anuncia 120 y tras restaurar anuncia 150. A 120 no se aplica nada, a 150 ambas entregan la misma secuencia y terminan con el mismo hash. | Consulta prematura comprobada. No se midieron despertares reales del servidor. |
| COL-06 | La cola admite insertar 99 después de consumir 100. Una foto con reloj 151 conserva una cita a 150. | Caracterización. Nucleo::manejar toma el máximo del instante y la hora actual. No se demostró retroceso del mundo. |
| COL-07 | Una causa de prioridad 5 programa un evento de prioridad 1 cuando queda uno de 6. Salida 5, 1, 6. El control de núcleo procesa hambre antes de llegada en el empate de 60 000 ms. | Respeta causalidad y orden entre pendientes. No se propone reordenar lo ya aplicado. |
| COL-08 | Desde el penúltimo valor, en release las generaciones vuelven a cero y la siguiente secuencia también se reutiliza. En dev y suite las comprobaciones capturan el desbordamiento antes de la reutilización. | Dos fallos exclusivos de release. Los controles verdes con pánico capturado no acreditan recuperación limpia. Sin evidencia de agotamiento en uso ordinario. |
| COL-09 | Prioridades 0, 11 y 255 se rechazan al programar sin cambiar tamaño ni secuencia. Se admiten 1 y 10. | Verde. Restauración se trata en COL-04. |
| COL-10 | 100 oleadas, 10 000 altas, invalidaciones, empates y foto intermedia. La traza coincide con una lista ordenada de referencia. | Verde. Se amplió la prueba funcional de carga, sin imponer un umbral de velocidad. |
| COL-11 | Una eliminación deja el contador a 1. Al restaurar vuelve a 0 y la siguiente secuencia permanece en 2. | Contador local conforme a lo documentado. No interpretarlo como total histórico. |
| COL-12 | Diez prioridades insertadas en orden inverso salen de 1 a 10. | Cargo.toml y la primera descripción del §2 del reloj omiten la prioridad en la tupla. Corregir redacción en fase 6. |

Medición original medir_cola con release, semilla 1, un millón de operaciones por escenario, tres ejecuciones consecutivas. Millones de eventos por segundo en lote 2,49 / 2,27 / 2,11 y en régimen estacionario 5,82 / 5,18 / 5,81. Rango 2,11–2,49 y 5,18–5,82 respectivamente. No incluye invalidaciones ni fotos. Los datos no predicen el rendimiento de una partida real.

### Fase 3 · PER-R1 · Persistencia

Desde 419b198e en Windows local. Solo pruebas en 1e5f44e1 (persistencia), 0ffc7164 (núcleo) y bb05cb24 (servicio). Sin publicar. Datos sintéticos en directorios temporales. Las políticas quedan como expectativas pendientes de implementar.

- PER-01 y 02, decisión de Víctor. «Permitir solo consulta, sin guardar ni aceptar órdenes» si falta historial. Con historial completo se comprueba la recuperación automática.
- PER-03, decisión de Víctor. «Bloquear ante cualquier daño hasta revisión manual» en el registro, incluida la última entrada incompleta. Conservar los bytes.

26 pruebas nuevas distintas, 9 pasan y 17 fallan. Son comprobaciones, varias del mismo problema. Pasan las 18 originales de persistencia, 4 del archivo de servicio y 24 del archivo nucleo. Las dos mediciones se ejecutaron aparte. Sin batería global ni cortes eléctricos.

| Caso | Resultado y alcance |
|---|---|
| PER-01 | Foto 120 dañada antes de abrir. Con registro completo se reconstruye desde la 100 hasta t=120 con hash idéntico. Sin 101–120, queda 121 y se avisa del hueco. En t=99 el núcleo acepta cambiar el factor del reloj. Por red local la consulta devuelve 200, la orden de administrador se acepta y cambian archivos del mundo entre apertura y cierre. La prueba no atribuye cada cambio a una operación concreta. |
| PER-02 | Sin 121, con foto 120 válida el siguiente es 121. Al dañarla, el lector queda en 100 y el escritor sigue en 121. Admite guardar y escribir. |
| PER-03 | Abre y recorta sin bloqueo. Daño intermedio de 99 a 33 bytes y corte final de 98 a 66. |
| PER-04 | Directorio con nombre de foto tratado como corrupción. Simulación de error de lectura. |
| PER-05 | Obstruir segundo segmento y reintentar el lote deja A,A,B. |
| PER-06 | Se materializan 2048 entradas de 1024 bytes. Sin medir máximo de memoria. |
| PER-07 y 10 | Foto de 1 MiB de ceros y compactación con respaldo válido pasan. Por inspección, decode_all sin límite explícito y lectura completa durante compactación. Sin agotar memoria. |
| PER-08 y 09 | Reapertura y paginación correctas. Registro se abre dos veces más el recorrido para el índice. Una muestra de 100 000 entradas tardó 128 ms en abrir e indexar. Sin umbral de regresión. |
| PER-11 y 12 | Con retención de dos, la foto rota desplaza una válida. Al abrir se elimina notas.tmp ajeno. |
| PER-13 | Cierre normal correcto. Falta sincronización explícita del directorio por inspección. Durabilidad ante apagón sin demostrar. |
| PER-14 a 16 | Acepta claves 2,2,1. Con secuencia repetida conserva A y omite B. Dos escritores obtienen la secuencia 1. |
| PER-17 | Clave corta provoca pánico y se admite tipo 9. |
| PER-18 a 20 | Vector CRC32 conocido, formato binario e independencia de datos correctos. Copias y constantes son observaciones de código. |
| PER-21 y 22 | Páginas en ambos sentidos con 257 entradas de una misma clave pasan. Límite u64 máximo provoca pánico en ambos perfiles. Coste de remove(0) y retain sin aislar. |
| COL-04 | Control válido correcto. Prioridad cero introducida antes de guardar en una foto íntegra pasa la deserialización del estado. Es un fallo de validación lógica, distinto de corrupción física posterior. |

Evidencias en [resultados](Resultados/fase3-persistencia/resultados.csv) y [órdenes y códigos de salida](Resultados/fase3-persistencia/pasos.jsonl). Ejecutadas con cargo test --locked. Usar suite3 y release3 para persistencia (7 nuevas pasan y 14 fallan por perfil), medidas para las ignoradas en release, servicio2 (6/2), cola2 (0/1) y nucleo (24/0) para las integraciones en perfil suite. Cada identificador conserva .out y .err. Las ejecuciones previas son iteraciones de preparación. Siguiente bloque MUN-01 a MUN-25.

### Fase 3 · MUN-R1 · Mundo

Windows local, bb05cb24 a 91d140f5. Solo pruebas. [Resultados](Resultados/fase3-mundo/resultados.csv) y [comandos, tiempos y salidas](Resultados/fase3-mundo/pasos.jsonl). Ejecutado cargo test --locked -p mundo en perfiles suite y release. Cada identificador conserva .out y .err. Original dio 36/36. Tras ampliar, los 36 controles originales siguen verdes. De 26 pruebas nuevas, suite2 + real2 dan 10 correctas y 16 fallidas, release + prod dan 11 y 15. Son pruebas distintas, no defectos únicos. Las corridas suite y real son preliminares. En suite una masa de agua de prueba cubría un nodo de estaño y se desplazó para aislar MUN-05. Sin suite global.

Para real2 y prod se ejecutó el test generado aparte con --ignored --show-output y MUNDO_BIN apuntando al mundo c52c4bc4… de generador/salida/mundo. Semilla 42, 15 965 201 bytes. Se leyó también su relieve adyacente. Los hashes completos y los recuentos están en [real2](Resultados/fase3-mundo/real2.out). Las observaciones impresas de límites y referencias complementan las aserciones.

| Caso | Resultado y alcance |
|---|---|
| MUN-01 | Se admite una parcela con x negativa. El generador usa raíz de área dividida por pi para el radio equivalente. Quedan fuera del círculo 5693 de 13568 centros válidos. Todos dentro del mapa y con densidad positiva. Pendiente confirmar si exigir densidad. No aplicar el círculo como frontera. |
| MUN-02 | El ancho real de 2667 u se redondea a 667 celdas de 4 u. En x=2667 u e y=0 la consulta devuelve altura 39277. Sintético admite alijo en la franja sobrante. Contrastar con rutas. |
| MUN-03 | Se aceptan referencias de bandidos a bosque, campamento o veta inexistentes. Ninguna referencia así en el mundo acordado. |
| MUN-04 | El constructor público admite lado cero bajo la precondición de validación previa. El validador lo rechaza y servicio lo llama antes de construir. Riesgo de uso incorrecto de la API. |
| MUN-05 | Pasa el criterio actual de borde, vecindad y masas interiores de 1999 frente a 2000 celdas. No se propone cambiar el criterio compartido con el cliente. |
| MUN-06 | Se rechaza una tesela de 1 MiB para 18 bytes esperados. Por inspección decode_all expande antes de comprobar longitud. Los rásteres ordinarios sí acotan la salida. Sin agotar memoria. |
| MUN-07 | Se rechaza ID duplicado pero se admite nodo aislado externo. Ninguno externo en semilla 42. |
| MUN-08 y 09 | Reparto 5/25/70 y catálogo fijo de oro, madera, piedra y trigo. Pasan controles del reparto y de alijos. |
| MUN-10, 11 y 18 | La orilla rechaza 2799 milésimas y admite 2800 y 2801. Geometría con f64 y rejilla que recorre el rectángulo de cada tramo. Sin medición de coste ni fallo de precisión demostrado. |
| MUN-12 | Radio de parcela cero provoca división por cero y negativo se acepta. |
| MUN-13 | Ancho i64 máximo sin tamaño esperado provoca pánico en suite y rechazo en release. Con lado de tesela u32 máximo el cálculo desborda en suite y release acepta altura vacía. |
| MUN-14 y 22 | Se aceptan dos nombres para el mismo ID e ID 256 en una tabla para ráster u8. Búsqueda lineal por primer nombre. |
| MUN-15 | Se admite valor 255 en terreno y anillo fuera de los nodos de metal. |
| MUN-16, 20 y 21 | Capas comprimidas y expandidas coexisten al validar. La función reúne carga y validaciones con llamadas repetidas por cultivo. Pasan consultas diferenciadas de los cuatro cultivos. Sin medición de memoria máxima. |
| MUN-17 y 19 | Servicio valida y decodifica de nuevo. OnceLock conserva silenciosamente la primera instalación. Prueba de dos paquetes y lectura de una tesela real. |
| MUN-23 | Pasa separación de 600 u y se rechaza una milésima menos. Comparación de todos los pares por inspección. |
| MUN-24 y 25 | Vector estándar correcto. Formato hexadecimal por byte. Siete líneas con texto mal codificado en validar.rs. Sin cambios de producción. |

Próxima revisión de rutas RUT-01 a RUT-31. Conservar como pendientes las observaciones de coste sin medición.

### Fase 3 · RUT-R1 · Rutas

Windows local desde 91d140f5. Solo pruebas en 9136c36d y cfec2bb1. [Resultados](Resultados/fase3-rutas/resultados.csv) y [órdenes y códigos](Resultados/fase3-rutas/pasos.jsonl). Identificadores con .out y .err. Cargo test --locked, original 25 correctas de rutas, medidas 1 en release por separado. Tras ampliar, suite2 y release dan cada una 30 correctas y 14 fallidas con --include-ignored --skip mundo_real_mide y MUNDO_BIN apuntando al mundo c52c4bc4… de semilla 42. Suite fue preliminar. Columnas en perfil suite da 31 correctas y una fallida. Ninguna omisión interna anunciada. El aviso de variable t sin uso ya existía. No se lanzó el espacio de trabajo completo.

**20 pruebas nuevas distintas, 5 correctas y 15 fallidas** contando el cruce de núcleo una vez. Incluye expectativas propuestas pendientes de confirmar. Fallos de varias capas pueden compartir causa. La medición original resolvió 1000/1000 rutas con resultados idénticos en serie y paralelo. Una muestra de 21,855 ms por ruta en serie y 3,577 en paralelo. Se registraron 4990 tramos que no pasan libre, incluidos vados y diagonales. No implica 4990 errores.

| Caso | Resultado y alcance |
|---|---|
| RUT-01 | Una recta con extremos válidos atraviesa la esquina cerrada en (3925,3925) entre muestras. |
| RUT-02 y 03 | Directo 1000 frente a 2000 de capa. Enganche 1250 frente a 2500. Las pruebas comparan contra capa como propuesta. El código documenta llano en enganches. Pendiente política. |
| RUT-04 | Añadir cuatro candidatos aislados oculta el quinto conectado. La misma red sin esos candidatos admite camino. |
| RUT-05 | Un tramo que entra y sale del círculo antes de un vértice interior no se corta al primer cruce. |
| RUT-06 | Al invertir dos discos separados 8 u cambia el cruce. Caso sintético por debajo de la separación histórica de 60 u, sin demostrarlo con plazas reales. |
| RUT-07 y 08 | Coste cero en arista de longitud positiva pasa al camino. Ambas conversiones tratan velocidad cero y negativa como uno según contrato actual. Sin alterar ese contrato. |
| RUT-09 y 16 | Nueve pares sin descuento coinciden con Dijkstra. Con siete aristas de 999 y descuento del 50 %, la estimación 3496 supera el coste 3493. No se probó una elección subóptima en partida. |
| RUT-10, 11 y 30 | MUN-02 alcanza al núcleo. Rutas copia celdas y consulta vados linealmente. En 486/500 filas llega al límite oriental. En el [ensayo de marcha](Resultados/fase3-rutas/columnas.out), a y=2 u una columna llega a x=2666,5 y en escenario separado a 2667,5 con ancho 2667. Nuevos controles reales explícitos. Dos pruebas antiguas eligen el primer archivo por prefijo y pueden omitir si falta. |
| RUT-12, 13 y 18 | El suavizado conserva el vado en 150 nodos. Límite de 64 vértices por salto y búsquedas repetidas sobre sufijos y puntos por inspección. Sin aislar coste asintótico ni pérdida de vado. |
| RUT-14 y 15 | El mínimo recorre todos los pesos. Dos aristas desplazadas 0,4 u comparten clave por redondeo documentado. Sin demostrar daño de caché en juego. |
| RUT-17 y 20 | Reproduce BASE-07 en plan de rutas. En el empate inicial devuelve el primer punto. Se mantiene la decisión anterior de elegir el último en ese instante. Ejemplo extremo sintético, sin batalla demostrada. |
| RUT-19 | Salida un milisegundo antes del límite superior del rango. Pánico en suite y fin anterior a la salida en release. |
| RUT-21 | Al cortar antes del nodo 6 conserva el punto 5 pero pierde su ID. |
| RUT-22, 26 y 27 | Reutilizar escritorio tras 201 discos no arrastra obstáculos. Filtrado global, consultas espaciales repetidas y vectores temporales por inspección. |
| RUT-23 | Escritorio de un nodo con red de ocho provoca pánico. Uso incompatible de la API. |
| RUT-24 | En circuito con rodeo de coste 136000 demostrado bloqueando el nodo, el factor 50 elige atravesar la plaza con coste real 8000. La prueba toma como referencia provisional el último recurso documentado. Pendiente decisión. |
| RUT-25, 28, 29 y 31 | ruta_con mezcla preparación, búsqueda y reconstrucción. Se recalcula la heurística al extraer nodos. Escalas literales repetidas y responsabilidades concentradas en lib.rs. Revisión estática, sin refactorización ni atribución de tiempos. |

Siguiente cruce con encuentros, BASE-07 y RUT-17/20. Mantener el radio de interacción y distinguir tiempos iguales de instantes próximos.

### Decisiones posteriores a RUT-R1 y contraste geográfico MUN-01

Víctor aprobó «2) a» y «3) a». Sustituye el estado provisional de RUT-R1. Las pruebas existentes reflejan esas expectativas. Producción sin modificar.

- RUT-02 y RUT-03. Aplicar el coste real del terreno disponible en trayectos directos y enganches.
- RUT-24. Rodear las plazas intermedias siempre que exista alternativa. Permitir atravesar únicamente como último recurso.
- MUN-01 sigue abierta. [Comparador de los 2430 bosques](Resultados/Bosques-42.html) y [ejemplo del bosque 20](Resultados/Bosque-20.png). En una copia instrumental de generador/src/parcelas.ts se recogió la lista de celdas usada para cada masa de semilla 42. Se contrastaron con el artefacto c52c4bc4… las áreas, centros y radios de los bosques y los identificadores, asociaciones y centros de 13 568 parcelas. Todas en celdas de su propia masa y con densidad positiva. El círculo excluiría 5693. No se ha eliminado ninguna. La comprobación de densidad no acredita por sí sola el ID. Propuesta de comprobar pertenencia exacta al generar y validar en carga límites, referencia y densidad. Si se exige prueba independiente en servidor, exportar la asociación celda-bosque. Sin cambio de formato por ahora.

### Fase 3 · ENC-R1 y cierre de la decisión MUN-01

Windows local desde cfec2bb1. Solo pruebas, sin publicar. Estos acuerdos sustituyen el estado pendiente de revisiones anteriores.

- MUN-01. Víctor aprobó «validacion exacta en el generador y basica en el servidor». Comprobar las celdas del bosque propio en el generador. Al cargar, exigir referencia existente, centro dentro de los límites y densidad positiva. Sin imponer el círculo. En cadecac0 pasan 6 pruebas de generador, incluida la nueva de dos masas irregulares (node node_modules/vitest/vitest.mjs run src/__tests__/parcelas.test.ts desde generador). En d146a972 el control de densidad 1 fuera del círculo pasa. Fallan el rechazo de densidad 0 y el de parcela externa. Sin tocar el mapa o su formato.
- ENC-12. «Considerarla quieta desde ese instante hasta que reciba otro plan». El núcleo ya usa plan_quieto para columnas sin recorrido. Aplicar también a un vértice aislado de la rejilla, sin anticipar su aparición. BASE-07 sigue vigente para vértices simultáneos.

8f50ea8f añade 15 pruebas a encuentros. Pasan 7 y fallan 8 en suite2 y release. El fallo previo BASE-07 se reproduce aparte entre las 13 pruebas de biblioteca, 12 verdes. Núcleo pasa 19 pruebas de integración y su medición separada de 5000 columnas. [Resultados Rust](Resultados/fase3-encuentros/resultados.csv), [ejecuciones cargo](Resultados/fase3-encuentros/pasos.jsonl) y [generador](Resultados/fase3-encuentros/generador.txt). Cada corrida conserva .out y .err. Original corresponde al inicio del bloque y suite fue preliminar. Sin suite global.

| Caso | Evidencia y límites |
|---|---|
| ENC-01 | Tramos de 66 000 000 y 65 999 999 ms. A distancia inicial 5 u se pierde el único contacto en t=0 por saturación del cuadrado. El control de menor duración pasa. Dentro de las cotas documentadas. |
| ENC-02 | Presa a 5 u, velocidad 0,001 u/s y perseguidor a 5 u/s, radio cero. En tramo de 60 000 s la multiplicación desborda en suite. Release devuelve 60 000 000 ms en lugar de 1001. Control corto correcto. |
| ENC-03 | Se pierde el destino de un salto final y se detecta el punto descartado en un salto interior. Incluso con 0,001 u de salto a t=1000 ms, distancia final 2,001 u frente a radio 2 u. Sin batalla incorrecta demostrada. |
| ENC-04 | Dos huellas de 6,5 u y radio 2 u llegan al margen admitido de 15 u. La prueba de pánico esperado confirma la precondición al superarlo en una milésima con candidata presente. No consta que ocurra con parámetros de partida. |
| ENC-05 y 14 | El predictor usa la recta. A 10 u de una presa quieta, con radio 2, la velocidad cero no la alcanza y 0,001 u/s tarda 8 000 000 ms. Por inspección, calcular_seguimiento eleva la velocidad a 1 como mínimo y pide la ruta después. No se demostró orden inválida en núcleo. |
| ENC-06 | Una posición racional de 2000,5 milésimas aparece como 2000 y está fuera del radio. Se respeta el criterio matemático. |
| ENC-07 y 13 | La tangencia exacta pasa con duraciones coprimas incluso en una muestra de 200 millones de ms fuera de cotas. Sin garantía general. La reducción de precisión y los límites documentados requieren conservar controles. |
| ENC-08 a 11 | Reapuntar y eliminar 128 entidades no deja duplicados. Un rectángulo diagonal añade una candidata descartada en la fase exacta. Por inspección se reconstruye el índice de consulta y se busca linealmente al retirar. |
| ENC-12 | Tres rojos. Aparición, detección posterior y posición nueva al sustituir el plan. El control con plan_quieto funciona. |
| ENC-15 a ENC-22 | Ocho registros históricos sin ficha. No se les asignan requisitos ni se dan por verificados. |

Medición release con 10 000 móviles, 20 tramos y 1000 consultas. Al concentrarlos de 2667 × 2000 u a 600 × 600 u, las candidatas medias suben de 185,5 a 2177,6 y el tiempo medio de encuentros de 0,189 a 2,140 ms. Una muestra por escenario, sin umbral de regresión. En la prueba separada de 5000 columnas se registraron 10 338 encuentros en dos horas simuladas. El tiempo aislado de A* superó al de las órdenes en otra pasada, por lo que la resta publicada como cero no mide el coste de la rejilla.

Siguiente bloque VIS-01 a VIS-26. Cruzar última observación con el umbral exacto y el relevo de un plan de un solo vértice.

### Fase 3 · VIS-R1 · Visión

Windows local desde 8f50ea8f. Pruebas de vision en 6335b125 y de núcleo en ddc10e51. Los escenarios auxiliares de taberna y grupos admiten ahora activar el muestreo en las pruebas nuevas. Sin cambios de producción ni publicación.

**Decisión VIS-01.** Víctor indicó «Todos los que dan visión a la facción, incluidas plazas, aliados y Miradas activas. Excluir la visión personal de grupo». Se mantiene un aviso por par dirigido de facciones. Pendiente implementación tras revisar la batería.

| Caso | Resultado |
|---|---|
| VIS-01 | En semilla 42 se compararon la vista de F1 y los contactos del estado. Plaza, columna aliada y Mirada activa permiten ver a F3 sin registrar el contacto de F1. Con alianza solo aparecen (2,3) y (3,2). Pasan columna propia con aviso único, Mirada caducada y exclusión de visión personal de grupo. El generador de eventos y la proyección construyen sus observadores por separado. |
| VIS-01 y BASE-07 | Un punto permanece visible hasta su relevo. En salto inicial de 15 a 15,001 u el muestreo usa el primer vértice y mantiene la visibilidad en el instante compartido. |
| VIS-02 | Comparación con cálculo racional independiente por milisegundo. En un tramo corto cercano a la tangencia con radio 15 u, ultima_vez devuelve 0 en lugar de 101 ms. Tangencia exacta y una milésima más lejos correctas. |
| VIS-02 y VIS-03 | Salto sintético de 40 u sin tiempo transcurrido. La máscara marca 9 de 9 celdas y el centro queda observado en t=250 ms. La expectativa de no explorar el espacio intermedio es provisional hasta confirmación. En otro salto, la trayectoria recortada comunica x=14,994 u donde el plan da 0,714 u a t=714 ms. |
| VIS-03 | La salida cercana a tangencia también se recorta a 0 en vez de 101 ms. Con horizonte de 30 s y marcha de 30,001 u en 60 s se envían 30 000 frente a 29 999 ms. En un caso lento de 0,003 u en 60 s se obtienen 30 000 en vez de 20 000 ms. Dos campos visuales separados conservan la interrupción. Sin demostrar que se revele el destino completo. |
| VIS-04 a VIS-26 | 23 registros sin descripción en el documento original. Sin ficha recuperada en el historial local consultado. No se asignan requisitos ni se cuentan como verificados. |

**17 pruebas nuevas distintas, 7 verdes y 10 rojas** incluyendo la expectativa provisional. Una causa puede afectar a varias pruebas. Las 13 originales de vision, 15 de vista, 9 de niebla y 22 de espacial, grupos y taberna pasaron. También pasó la medición de vista. Sin repetir el workspace completo.

[Resultados](Resultados/fase3-vision/resultados.csv) y [órdenes, tiempos y códigos](Resultados/fase3-vision/pasos.jsonl). Cargo test --locked. final y release cubren vision, final_nucleo ejecuta grupos, taberna y espacial con --include-ignored en suite, release_nucleo repite solo los seis escenarios VIS-01 con --ignored. Estos seis requieren el mundo acordado. Mismos fallos en ambos perfiles. original, controles, vista y niebla son las referencias del bloque. suite y contacto son iteraciones preliminares. Cada identificador conserva .out y .err. En medir, una corrida release con el mundo acordado y 12 hilos dio 4,03 ms de mediana para 11 000 ojos y 10 000 móviles. En medicion la ronda de 30 perspectivas tardó 5,9 ms. Sin umbral de regresión.

Siguiente bloque territorio, TER-01 a TER-18.

### Fase 3 · TER-R1 · Territorio

Windows local desde ddc10e51. b8f9e219 añade pruebas de territorio y 5938dc3e añade integraciones de columnas. Sin publicación ni cambios de producción.

**Decisión TER-01 y TER-03.** Víctor indica «Línea neutral, sin privilegios territoriales ni repostaje automático. Se mantiene el paso y no se puede fundar encima». La prueba original frontera_reparte_por_radios todavía exige pertenencia doble en la tangencia. Se conserva para la línea base. Al implementar hay que reconciliar esa expectativa, la regla escrita y la prohibición de fundar aunque no haya dueño. Sigue permitido el solapamiento entre plazas de una misma facción.

| Caso | Resultado |
|---|---|
| TER-01 y 03 | Semilla 42, radios de 50 u, punto (1662836,595575) en milésimas. Al invertir las altas 183 y 186 el suelo pasa de F1 a F2. Ambas incluyen la línea. A una milésima de cada lado el propietario es estable. Una columna personal de F1 cruza y durante tres horas simuladas su cambio neto de víveres en milésimas es +21 en la línea, −1980 una unidad dentro del lado rival y +2021 al volver al lado propio. Se repite en ambos órdenes. La prohibición de fundar en el centro entre dos plazas a 120 u pasa. |
| TER-02 | [Comparativa a escala](Resultados/Frontera-TER-02.png). Radios 90 y 30, centros a 90 u, P=(68,40) respecto a la azul. Solo llega la azul y la regla de semiplano deja el punto neutral. En R1 se caracterizó el recorte anterior. Ver R2 para la decisión vigente. |
| TER-04 | Suma de radios artificiales i64 máximo y 2 desborda en suite y da falso en release. Fuera de parámetros de juego. Coordenadas extremas consultadas contra discos normales se rechazan correctamente. |
| TER-05 a 07 | Dos rectángulos separados 0,001 u se encadenan, con 0,002 u quedan separados. Sin verificación explícita de cierre. Un vértice repetido en una arista de longitud cero altera la unión de dos rectángulos. El control limpio pasa. Contornos de presentación, sin efecto demostrado en propiedad. |
| TER-08 | Unión de 16, 64 y 256 plazas separadas con 48 vértices. Una muestra release de 0,87, 2,07 y 12,86 ms. La búsqueda de vecinos recorre los demás polígonos por lado. Sin umbral de regresión. |
| TER-09 | A igual densidad, para dos centros de celdas a 8 u entre sí la distancia truncada empata y se elige el índice 0 aunque el 1 está más cerca. Pasa desempate de igual distancia y exclusión de ocupadas. |
| TER-10 y 11 | Se visitan 10 000 nodos si todos cumplen y solo uno si el primero incumple. Umbrales de 10 y 12 u respetados según parámetro, igualdad permitida. El núcleo y Economia_Construccion fijan 10. |
| TER-12 a 16 | Fundación y pertenencia coinciden en barrido lateral actual. Inspección de filtro de disco duplicado, reparto de responsabilidades geométricas, conversión de índice usize a u32 sin comprobación y estructuras públicas que admiten datos degenerados. Sin simular miles de millones de parcelas. |
| TER-17 y 18 | El nombre una_zona_recortada_deja_hueco corresponde a un punto que sí cubre el rival. Los ejemplos de 20 y 12 u usan parámetros sintéticos. Comentarios de cambios históricos y referencias desactualizadas pendientes de revisión. |

17 pruebas nuevas distintas, 10 pasan y 7 fallan en ambos perfiles. Pasan las 19 originales de territorio, 31 de columnas y 13 de la integración de territorio. Sin ejecutar todo el workspace. [Resultados](Resultados/fase3-territorio/resultados.csv) y [órdenes y códigos](Resultados/fase3-territorio/pasos.jsonl). Cargo test --locked. original y nucleo son controles. final y final_release son de territorio. final_nucleo incluye las dos nuevas pruebas del mundo acordado y excluye la anterior RUT-10. final_nucleo_release ejecuta solo las dos nuevas. Cada identificador conserva .out y .err. Los ensayos previos de frontera son de preparación. Se acortó la espera previa de 24 a 4 horas porque desaparecían plazas en el ensayo largo. Los casos finales verifican la permanencia de ambos radios.

### Fase 3 · TER-R2 · Recorte limitado al solape

Víctor elige B. Commit 932c4369. En (68,0) gana la roja. En (68,40) solo alcanza la azul y debe conservar el punto. Falla esta segunda condición. Se mantiene la línea neutral donde ambas llegan. Al implementar, revisar que la representación del contorno admita zonas no convexas y coincida con la pertenencia. En territorio se repitieron 15 pruebas en ambos perfiles, 9 pasan y 6 fallan. Las dos integraciones de núcleo siguen con el resultado de R1, sin repetir.

### Fase 3 · TRA-R1 · Trazado

Pruebas locales 8008477d y a1daeeca. Sin cambios de producción. Las 51 originales de trazado y los 54 controles de asentamiento y núcleo pasan en suite. De 11 nuevas pasan 4 y fallan 7. Las 10 de trazado dan el mismo reparto de 3 y 7 en release. La prueba económica solo se ejecutó en suite. No se ejecutó todo el workspace.

| Caso | Evidencia y límites |
|---|---|
| TRA-01 | Pasa. Un doble ofrece sitio para la vivienda manual y lo deniega al reservar. Sin alta, cobro, consumo de ID ni eventos. No cubre la ruta automática ni recuperación con anclas. |
| TRA-02 y 09 | Fallan. Reubicar sobre el Centro cambia las piezas. Se acepta un sitio de dos celdas para una vivienda de una, tras comprobar que sirve para la huella grande. Llamadas directas a la API, sin demostrar acceso desde órdenes normales. |
| TRA-03 y 12 | Fallan. La carga acepta ancho cero y un intervalo de filas de 8 a 3. |
| TRA-04 y 22 | Pasa el vector fijo de hash para semilla 0, sal x y contexto vacío, 0x338262d8f096398f. La prueba original sigue comparando consigo misma. La cabecera de lib.rs cita versión 3 y la constante vale 7. |
| TRA-05 y 07 | El contrato Sitios permite crear anclas persistentes al proponer. La prueba original confirma que al fallar una huella 2×2 se cierra el ancla aunque quepa 1×1. Comportamientos documentados, sin cambiar la regla. |
| TRA-06, 08 y 19 a 21 | Pasan las semillas 100 a 119 sin filtrar. Se verifica la red antes del intento. Solo 117 devuelve NoSePuedeCerrar. Las otras 19 tienen de una a cuatro puertas con aberturas de hasta dos celdas. Se comprueba acceso y conectividad tras amurallar y restaurar, con calles y caminos idénticos. Sin permutar IDs ni garantizar toda puerta irregular. |
| TRA-10 | Pasa la conservación de piezas y calles ante ID repetido. Se devuelve None aunque existe sitio. Se pierde el motivo. |
| TRA-11, 18 y 23 | Entradas sintéticas. Un Centro de 201×4 causa pánico al fundar. La ventana fija tiene 193 celdas por lado. La columna i32 máxima provoca desbordamiento en suite y acceso fuera de rango en release. No se ha demostrado con el catálogo habitual. |
| TRA-13 a 16 | Inspección de clones de ciudad, reservas por rejilla, ordenación de candidatos y recorrido de piezas previas por cada pieza al cargar. Sin mediciones ni umbral de regresión. |
| TRA-17 | Falla. Se crea el mismo puente de una celda con presupuesto uno y cero. |
| TRA-24 a 32 | Sin descripción recuperada. Se mantienen pendientes. |

[Resultados](Resultados/fase3-trazado/resultados.csv) y [órdenes y códigos](Resultados/fase3-trazado/pasos.jsonl). Los identificadores tra1 y tra2 son ensayos previos. Cada ejecución conserva .out y .err. Los fallos de auditoría quedan abiertos hasta la fase de corrección.

### Fase 3 · OBJ-R1 · Objetos y botín de combate

Commits locales 3e798517 y e622ed88. Solo pruebas. Cargo informa de 42 originales de objetos y 149 controles de núcleo satisfactorios en suite (77 batallas, 61 combate, 11 recompensas). Parte de los controles admite retorno temprano si falta el mundo real. Las dos integraciones nuevas usan retícula sintética. De 15 pruebas nuevas, 8 pasan y 7 fallan con los mismos casos en suite y release. Sin ejecutar todo el workspace.

| Caso | Resultado y alcance |
|---|---|
| OBJ-01 | Dos fallos con valores extremos. En suite hay pánico al multiplicar el precio por el porcentaje o al sumar al saldo después de retirar la pieza. En release se acepta la venta con saldo máximo y una ficha con precio i64 máximo paga cero en lugar de 4 611 686 018 427 387 903. Priorizar un cálculo con margen y comprobar el saldo antes de retirar la pieza. |
| OBJ-02 | Pasan los límites de tiers, cantidades, crisoles y capacidades revisados en los bloques JSON originales, y los controles sobre la carga actual. Inspección de conversiones as u8 y as u32 sin control de rango. Sin inyectar un documento alternativo en el cargador privado. |
| OBJ-03 | El equipo actual no es apilable. Con una ficha alterada se aceptan dos dagas forjadas con ID 17 y 18 en una única pila que solo conserva el primero. Con la ficha real un traslado rechazado y su reintento conservan ambos identificadores y cifras. |
| OBJ-04 | Restaurar el equipo anterior pasa. Se puede colocar una montura en el casco mediante llamada directa. La función presupone que recibe la pieza anterior del hueco. No se ha reproducido mediante una orden normal. |
| OBJ-05 | Los cofres actuales solo nombran monturas. El cargador comprueba existencia y suma de probabilidades. Al inyectar una referencia a crisol ya cargado, se consume el cofre y se devuelve una montura llamada crisol. |
| OBJ-06 | Una pila máxima devuelve error de cantidad sin mutar los inventarios. Al vencer a bandidos, un lote mayor que cualquiera de los dos inventarios se pierde entero según la regla actual. Una referencia desconocida inyectada después de cargar aparece en la misma lista de pérdidas. El crisol válido llega en ambos casos. No se ha demostrado una pérdida por catálogo inválido en las tablas actuales. |
| OBJ-07 | Se observan clones de mochila al equipar. Probada la conservación ante traslado fallido. Sin medición de coste. |
| OBJ-08 | Hay una montura por tier. Al introducir otra de tier III se elige la primera clave lexicográfica del BTreeMap. Cambiar solo el orden del documento no altera esa ordenación. |
| OBJ-09 | Un casco sintético ligeramente superior al 100 % y un torso al 100 % empatan por truncado a milésimas. Se elige antes el casco por el orden de huecos. La prueba exige comparar las fracciones exactas como propuesta de auditoría. Sin demostrar efecto en equipo habitual. |
| OBJ-10 | Inspección de fechas editoriales en datos.rs sobre enTienda y el juego de recluta. Sin cambio funcional. |

Las expectativas de rechazo de entradas inválidas y de precisión exacta son propuestas de auditoría pendientes de la fase de corrección. La prioridad recomendada es validar al cargar y conservar la identidad de las piezas. Sigue pendiente el escenario transversal con facción sin plazas.

[Resultados](Resultados/fase3-objetos/resultados.csv) y [órdenes y códigos](Resultados/fase3-objetos/pasos.jsonl). original y controles registran la línea base. final incluye los 42 originales. release recoge las 13 nuevas de objetos. combate1 y combate_release aíslan las dos integraciones. obj1 es un ensayo previo. Se conservan las salidas .out y .err.

### Fase 3 · ASE-R1 · Asentamiento

Commits locales 80ffa8c8 y bb333d14. Solo pruebas. Pasan 249 controles de asentamiento y 14 de urbanismo en suite. Las 18 pruebas nuevas dan 12 aciertos y 6 fallos iguales en suite y release. Dos integraciones sobre mundo c52c4bc4, semilla 7. Sin ejecutar todo el workspace.

| Caso | Resultado y alcance |
|---|---|
| ASE-01 y 14 | Con 10 de madera se autorizan y pagan dos líneas de 6, saldo −2. Costo es un vector. El catálogo cargado de edificios y mejoras no tiene líneas repetidas, negativas ni fraccionarias. No se ha demostrado el saldo negativo en una partida normal. |
| ASE-02 | Con 10 de madera, reserva de 8,5 y coste de 1,5, la validación autoriza la obra y el pago deja 8. Caso sintético. Se recomienda comprobar la reserva con el importe entero que realmente se cobrará. |
| ASE-03 | Una vivienda de prueba de 10,5 paga 11 y al quitarla de la cola con espacio recupera 10. La prueba propone devolver lo cobrado. Con los costes vigentes y el almacén lleno se respeta el tope y el segundo intento de devolución se rechaza. Cancelar obras ya iniciadas sigue otra regla. |
| ASE-04 | Sin madera se rechaza el barracón antes de consultar el suelo, sin efectos. La ruta manual y la automática no comprueban el resultado final de pagar después de validar. No se ha reproducido un alta gratuita por fallo de pago. |
| ASE-05 y 06 | Reducir la capacidad de 10 a 7 con 9,75 recorta a 7. Al entregar una unidad sobre 9,5 con tope 10 se pierde la fracción excedente. Ambas pérdidas están documentadas. |
| ASE-07 y 08 | El método de Asentamiento da un solo paso aunque se salten tres minutos. Difiere del avance minuto a minuto. No extrapolar al reloj del núcleo. Al coincidir un fin de obra con el minuto se obtiene el mismo estado y eventos al ejecutar fines, minuto y caducidad en orden. |
| ASE-09 y 10 | Con un doble que deniega la reserva después de crear el ancla se conserva solo la Plaza de Armas, sin cobrar y sin consumir el ID del proyecto. En núcleo se ocupan las dos cuadrillas, se encola un barracón, se comprueba el pago y se retira de la cola. Se recupera el saldo y se libera la pieza. El ancla permanece. Antes y después de retirar, las fotos recuperadas conservan los saldos y la correspondencia física y económica por ID y tipo. |
| ASE-11 | Una foto válida conserva restos de +0,25 y −0,25. Fallan dos casos directos con resto negativo sin existencias y cantidad por encima del tope. También falla la deserialización del núcleo como barrera de validación. Se inyectó una unidad por encima de la capacidad en una copia de una plaza real y se serializó de nuevo. Se acepta el exceso. Es una incoherencia interna simulada, sin alterar partidas en disco. |
| ASE-12 | La comprobación rechaza nivel cero. La función de compromiso directo admite un anillo vacío de nivel cero porque presupone validación previa. El núcleo comprueba nivel y trazo antes de comprometer. |
| ASE-13 | Una plaza destruida no termina una vivienda ni avanza la economía. Las pruebas originales de orden cubren las plazas tomadas y la reanudación. |
| ASE-15 a 18 | Inspección de responsabilidades en pueblos, orden y población. Pausar consumo devuelve Result<bool, ()>. Persisten nombres heredados como puedeIniciarConstruccion y notas fechadas en obras. Sin cambios editoriales ni refactorización. |

[Resultados](Resultados/fase3-asentamiento/resultados.csv) y [órdenes y códigos](Resultados/fase3-asentamiento/pasos.jsonl). original y urbanismo son controles. final incluye los 249 originales y 16 nuevas. nuc1 ejecuta las dos integraciones. release ejecuta las 18 nuevas. ase1 es un ensayo parcial. Se conservan las salidas .out y .err.

### Fase 3 · COM-R1 · Comercio

Commits locales 3ce713f5 y eaf50835. Solo pruebas. Pasan las 237 originales de comercio. En núcleo pasan los 74 controles de caravanas, comercio y llamar_caravana y los 13 originales de a_mano. Se mantiene ignorada la medición de 200 caravanas. Las 14 pruebas nuevas dan 10 aciertos y 4 fallos idénticos en suite y release. Algunos aciertos documentan comportamientos discutibles. Sin ejecutar todo el workspace.

**LOCAL-02 pendiente.** El ejército vuelve con cobre y el almacén lleno. La caravana queda disponible con el sobrante. Recomiendo omitirla en reparto automático y avisar al preparar un envío manual hasta descargarla en casa. La alternativa de intentar descargar primero necesita definir qué ocurre si solo cabe una parte. Las pruebas exigen conservación y respeto de capacidad sin imponer una política de reasignación.

| Caso | Resultado y alcance |
|---|---|
| COM-01 | Fallo crítico reproducido por órdenes del núcleo con el mundo real c52c4bc4. Al aceptar un trueque, la caravana deja de llevar 30 de cobre y pasa a llevar 10 de trigo. En almacenes y flota el cobre cae de 3230 a 3200 y el trigo se mantiene en 50. La selección admite una caravana con carga y la salida sustituye el contenido. |
| COM-02 | Dos fallos del núcleo. Preparar 10 de cobre con 30 a bordo deja 10 y descuenta 10 en origen. Preparar 500 de trigo conserva los 30 de cobre pero sale de la validación con 530 para 500 de capacidad efectiva. |
| COM-01, 02 y 07 | Cuarto fallo, escenario reducido. Origen con 100 de cobre y 20 de trigo, carro con 3 de cobre, destino vacío. Al cargar 10 de trigo, en automático desaparecen los 3 al partir y cancelar en tránsito se rechaza. En manual se conservan hasta cancelar, cuando se descartan por falta de espacio. Con carro vacío se conservan las 30 de trigo entre origen, tránsito y destino. En otra cancelación solo caben 3 de 10 y se pierden 7 según la regla actual. No permite repetir la devolución. |
| COM-03 | No se reproduce el exceso por redondeo del oro en 224 combinaciones de compra y venta, siete precios, ocho espacios y oro dentro o fuera del carro. Se comprueba el crecimiento neto cuando hay intercambio y la ausencia de cambios si no se sirve. No demuestra que siempre se sirva la cantidad máxima. |
| COM-04 y 05 | Dos facciones, semilla 7. El almacén de destino se llena antes de llegar. Se pierden 60 de cobre, se ingresan 64 de oro en comisión y el trueque se cumple. Coincide con las pruebas originales de liquidación por lo transportado. Decisión posterior en COM-R2. |
| COM-06 | Sin ruta se conserva el stock por ambas vías. Si se fuerza una caravana adjunta entre asignar y salir se rechaza la salida y quedan 20 de 30 en origen. La asignación ya había retirado 10. El núcleo publica el almacén antes de comprobar cada salida. No se demostró que esa transición intermedia ocurra en juego. |
| COM-08 y 09 | Entregar 100 de trigo sobre 90 pactadas deja pendiente el 10 % al faltar 10 de cobre. Prima la cantidad física. Tras vencer, entregar el cobre completa el acuerdo una única vez, como está previsto. |
| COM-10 | Compra de 3 de madera a 0,5 con 2 de oro apartados. Dos tomas de una unidad consumen un oro cada una. Se marca cumplida con una pendiente por agotamiento del presupuesto. Es la regla actual. |
| COM-11 a 13 | Al invertir dos candidatas sale la primera de la lista, sin duplicar la carga. Entrar dos veces en batalla se rechaza. La destrucción del único carro registra expresamente el cobre perdido. ruina.rs conserva dudas sobre escoltas y batalla. Pasan los controles de conquista y caída del destino durante la batalla. |
| COM-14 a 17 | Inspección de caravana.rs, 2113 líneas con pruebas, redondeos de mostrador, reparto y peajes, clones del almacén y de la caravana en núcleo y comentarios históricos. Sin mediciones de coste ni cambios de producción. |

[Resultados](Resultados/fase3-comercio/resultados.csv) y [órdenes y códigos](Resultados/fase3-comercio/pasos.jsonl). original, controles y mano0 son referencias previas. final y nucleo incluyen controles. release y nucleo_release aíslan las nuevas. mano1, nuc1 y flujo1 son ensayos previos. Los archivos .out y .err conservan los balances y errores.

### Fase 3 · COM-R2 · Entrega y beneficio económico

Decisión aprobada por Víctor para COM-04 y COM-05. El acuerdo y la reputación se reconocen por la mercancía que llega después de peajes. El exceso que no cabe se pierde. Solo lo almacenado debe alimentar el flujo neto, la comisión y Camino Real, respetando los demás requisitos. La experiencia comercial se revisará aparte. LOCAL-02 trata la reasignación de carga residual y sigue abierta.

Commit 8a643030. Se actualiza la prueba provisional del almacén lleno y se añade otra de recepción parcial en Era IV. Fallan ambas en suite y release. Con 60 de cobre perdidas el acuerdo se cumple y cada facción gana 5 de reputación, pero se generan 64 de oro en vez de cero. Con espacio para 20 de 60 se cuentan 60 para flujo y progreso, y se generan 64 de oro. La expectativa en ese escenario es 20 de flujo, 20 de progreso y 21 de oro. Pendiente aplicar la regla en producción y reconciliar las expectativas históricas.

### Fase 3 · TEC-R1 · Tecnología e identidad de reglas

Commits locales addbdad6 y 958a5a19. Solo pruebas. Pasan 89 originales de tecnología, 13 de la integración tecnologias y 24 controles de nucleo. De 15 pruebas nuevas de tecnología y recuperación pasan 7 y fallan 8 en ambos perfiles. Los ensayos de copia aislada y COM-R2 se cuentan aparte. No se ejecutó todo el workspace.

| Caso | Resultado y alcance |
|---|---|
| TEC-01 | Las 39 posiciones actuales quedan fijadas en una prueba. En copia aislada la prueba original las_cifras_son_las_del_documento pasa con el documento intacto. Cambiar solo la sangría de leva_comunal de dos a cuatro espacios aborta la carga. El buscador exige dos espacios exactos. |
| TEC-02 y 03 | Los 64 bits son independientes y el catálogo actual tiene margen para 25 entradas. El cargador exige como máximo 64. Al activar el índice 64 o quitar el 255 hay pánico en suite. En release afectan al primero y al último respectivamente. Llamadas directas con índices inválidos. |
| TEC-04, 05 y 09 | Los umbrales actuales son enteros positivos representables. El objetivo de aedas pasa con cero facciones y a ambos lados del umbral. El divisor cero causa pánico. En copia aislada, sustituir faccionesPorAeda de 3 por 0,5 en el JSON hace que el cargador lo convierta en cero. Al pedir el objetivo con una facción se divide por cero. Validar rango y parte entera al cargar. |
| TEC-06 | El máximo de 5 y 3 sigue siendo 5. Si después se llama por error a sumar con 3 sobre el récord, suite aborta y release lo eleva a 8. No se ha demostrado una llamada incorrecta normal. |
| TEC-07 | Tres unidades contadas de una vez o por milésimas coinciden. Al exceder u64 en un contador o en el producto de un umbral por plaza se aborta en suite y se vuelve a cero en release. Casos extremos. |
| TEC-08 | La foto conserva posiciones. En una prueba se permutan en memoria dos entradas después de fijar la huella de documentos. La adopción de metalurgia_cobre se interpreta como aleacion_bronce. Este ensayo aísla los índices y no prueba que una foto normal admita una modificación del documento incrustado. |
| NUC-02 | Dos órdenes en retícula temporal. Con reglas iguales se reproduce el mismo estado con y sin foto. Al cambiar únicamente batallas_en_unity se rechaza la recuperación con foto. Sin foto se acepta el registro y cambia el estado. Recomendación de corrección prioritaria, comprobar identidad de reglas antes de reproducir la primera orden. |
| TEC-10 | La cabecera de Conjunto aún menciona 26 tecnologías y tres Eras frente a 39 y cinco actuales. Referencias a TypeScript y constantes de reputación duplicadas con control de equivalencia. |

[Resultados](Resultados/fase3-tecnologia/resultados.csv) y [órdenes y códigos](Resultados/fase3-tecnologia/pasos.jsonl). original y controles son referencias. final y nucleo_completo incluyen controles. release y nucleo_release aíslan las nuevas. comercio y comercio_release corresponden a COM-R2. base, sangria y decimal usan una copia temporal del crate con dependencias locales y compilación offline, sin modificar el documento ni el código de producción del repositorio. decimal es una ejecución directa con salida y error en sus archivos .out y .err. com, com_release, nuc1 y nucleo son pasos intermedios.

### Fase 3 · POL-R1 · Política, autoridad y mercenarios

Commits locales 49ddf116 y 8ec9ff21. Solo pruebas. Pasan 119 originales de política y 90 controles de núcleo. De 18 pruebas nuevas pasan 10 y fallan 8 en suite y release. La prueba de rendimiento excluida por defecto se ejecutó por separado. Sin ejecutar todo el workspace.

Decisión posterior en POL-R2.

| Caso | Resultado y alcance |
|---|---|
| POL-01 | Dos fallos. Si el rey es su propio embajador, la salida de un ciudadano ajeno o el despido de un mercenario temporal elimina la embajada sin sucesión. Sigue siendo rey. Si se va el embajador, el cargo sí queda vacante correctamente. |
| POL-02 | Mundo real. F3 propone absorber F1 y cambia de rey. El anterior ya no es rey ni embajador. F1 acepta, su plaza pasa a F3 y termina su contrato mercenario. La foto conserva el resultado. En otro ensayo solo el nuevo rey puede retirar la propuesta. Una fusión sí revalida al rey. Tras relevar al embajador que firmó un contrato, el anterior no puede despedir y el nuevo sí. |
| POL-03 | Creación directa con ID repetido. El rey cambia de 10 a 99 y el índice aún atribuye 10 a esa facción. Sin reproducir por órdenes normales. |
| POL-04 | Reutilizar directamente el ID de la alianza entre 1 y 2 para una guerra entre 2 y 3 hace que la consulta entre 1 y 2 también informe guerra. No se demostró reutilización normal en núcleo. |
| POL-05 | Una batalla abierta impide aceptar sin alterar el estado. Al aceptar se hereda el vasallaje, se excluyen marcados y los índices reconstruidos coinciden. Al aumentar el cupo ocupado de 30 a 31 antes de aceptar la fusión se rechaza sin cambios. Al volver a 30 se permite y el mercenario no consume plaza. |
| POL-06 | La vía normal admite al rey elegido entre las dos facciones y rechaza al de una tercera. Inyectar una unión inválida directamente en fusionar deja a 30 como rey de una facción con ciudadanos 10 y 20. Se ignora el error de asignación. |
| POL-07 | Dos fallos al introducir una ciudadanía doble en datos locales y en una copia de estado serializada. El héroe figura en ambas listas pero el índice lo atribuye solo a la segunda. Sin alterar partidas reales. |
| POL-08 | La anexión está vigente hasta el instante anterior al límite. Se rechaza al vencer y su registro se conserva hasta que otra propuesta de la misma clase lo limpia. |
| POL-09 | Con catálogo sintético de ocho sigilos distintos se generan los ocho y el noveno intento provoca pánico. Sin evidencia de agotamiento del catálogo habitual. |
| POL-10 | Revisión de recorridos de nombres, propuestas y ciudadanos. El ensayo ignorado coste_de_una_fusion_grande pide 4002 ciudadanos y el límite de nivel 1 es 30. En release con BRONZEAGE_FUSION_COLUMNAS=14 se fusionan 30 en 0,19 ms en una muestra. Con 15 se rechazan 32 por faccion.llena. Las dos ejecuciones por encima del cupo no miden el coste de fusionar. |
| POL-11 y 12 | El trono respeta el orden de ingreso al reconstruir con los dos órdenes invertidos y omite temporales, permanentes y séquito. Si el heredero era embajador la vacante es correcta. Revisadas referencias históricas en faccion, propuestas y traslado. |

[Resultados](Resultados/fase3-politica/resultados.csv) y [órdenes y códigos](Resultados/fase3-politica/pasos.jsonl). original, controles y uniones son referencias. politica, nucleo y anex recogen la pasada final y los sufijos _release las pruebas nuevas en release. escala, escala14 y escala15 son mediciones separadas. nuc1, pol1, final y release son pasos previos. Los archivos .out y .err conservan la evidencia.

### Fase 3 · POL-R2 · Autoridad al aceptar

Víctor aprueba exigir que el proponente siga siendo rey o embajador de la absorbente al aceptar. En 90348c4b se actualiza la prueba provisional. Si el rey saliente es nombrado embajador, la anexión termina el contrato y persiste correctamente. Sin ambos cargos todavía se acepta indebidamente. Dos controles pasan y una prueba falla en cada perfil.

### Fase 3 · MIL-R1 · Militar

Pruebas en fd9440bd y 2cf75498. Sin cambios de producción. En suite y release se repite el resultado por perfil. Militar da 162 verdes y tres rojas. Columnas, consumo y guardas de mercenarios dan 49 verdes, dos rojas y tres ignoradas de TER y RUT. Antes de ampliar, militar ya fallaba en BASE-04. Los controles originales de columnas y consumo dieron 39 verdes y tres ignoradas.

| Caso | Evidencia y criterio |
|---|---|
| MIL-01 | En el campamento, Ana y Beto se unen. Tras un minuto tienen 69,952. Al separarse quedan 35 y 34. En militar puro también se pierden 0,999 partiendo de 69,999. Se propone conservar el reparto entero habitual y añadir a quien se va únicamente lo que desbordaría la capacidad de origen. En el ejemplo quedarían 35 y 34,952. Revisar la expectativa antigua que admite el recorte antes de corregir. |
| MIL-02 | Misma causa que BASE-04. Reanotar el consumo deja 34,820 en lugar de 34,819 y retrasa el hambre 166 ms. Contabilizar una vez. |
| MIL-03 | Tras 32 repostajes quedan 48 unidades de trigo. El siguiente mueve cero, se acepta y genera el aviso 33. En uniones.rs la llamada a avance es incondicional tras llenar. La prueba mide existencias, aceptación y avisos. Rechazar si el sobrante no alcanza una unidad antes de tocar el estado. |
| MIL-04 | con_capacidad recorta al bajar y no devuelve el exceso al subir. Sin uso productivo directo encontrado. MIL-01 pasa por fijar_viveres. |
| MIL-05 | Un trigo y una madera se conservan al invertir la inserción. BTreeMap decide el resto por orden de recurso, con prioridad fija. |
| MIL-06 | reponer_a_distancia acepta 1, 0 y −1. El núcleo filtra faltan <= 0 en orden y consulta. Endurecer la función interna. |
| MIL-07 | Una caravana más rápida que el héroe marca el paso. La velocidad personal es la alternativa documentada. |
| MIL-08 | El nivel puede subir tras el tope de atributos. Las dos formas de ganar experiencia coinciden. El diseño actual lo prevé. |
| MIL-09 | Una lista falsa transfiere la escuadra equivocada en la API pura. El núcleo deriva la lista del héroe y su contenedor. La orden de MIL-01 entrega las escuadras correctas. |
| MIL-10 | La capa militar ordena por antigüedad e ID. El núcleo aplica disponibilidad y condición mercenaria en sucesor_automatico. Pasan los controles de mercenarios_guardas. |
| MIL-11 | Revisadas las copias de uniones.rs para validar y separar. Coste sin medir. |
| MIL-12 | experiencia_para_nivel recompone la curva al subir. Mismo resultado por tramos y de golpe. Rendimiento sin medir. |
| MIL-13 | Comentarios con cifras en heroe.rs y columna.rs dependen del balance. Mantenimiento documental. |
| MIL-14 | columna.rs reúne uniones, reparto, formación, mando y consumo. Revisión estructural sin refactorización. |

[Resultados de referencia y finales](Resultados/fase3-militar/resultados.csv) y [órdenes y códigos](Resultados/fase3-militar/pasos.jsonl). El registro incluye intentos intermedios de compilación, argumentos de release mal expandidos y un ensayo de un segundo sin consumo observable. Para comparar usar pol, pol_release, mil_suite, militar_release, nucleo_suite y nucleo_release.

### Fase 3 · MIL-R2 · Reparto aprobado

Víctor aprueba mantener la parte entera de quien sale y añadirle solo el excedente que no cabe en origen. Con 69,952 quedan 35 y 34,952. La prueba b40aae45 comprueba ambas cantidades. En el caso de 69,999 el motor aún reparte 35 y 34 en ambos perfiles. Queda para producción tras revisar la batería.

### Fase 3 · MER-R1 · Mercenarios

Pruebas a95c004b y 65f810b4. Sin cambios de producción. Las 80 pruebas originales del módulo pasan en suite. Con las diez nuevas pasan 84 y fallan seis en cada perfil. En núcleo se ejecutaron los veinte binarios mercenarios_* y por separado la prueba nueva de MER-09. El resultado conjunto por perfil es de 199 correctas y dos fallos previos de política, POL-01 y POL-02.

| Caso | Evidencia y propuesta |
|---|---|
| MER-01 | Con general y gobernador de la misma plaza se registra el primero al firmar y el último al ordenar guardar. Invertirlos invierte el resultado. No cambia la plaza ni el rango. Para unirse al ejército del ordenante solo sirve general. Usar el primer cargo válido de máximo rango en ambas operaciones, conservando el orden del núcleo y filtrando antes por permisos. |
| MER-02 | comandante_ordena deja pasar el ataque. Después admite lo rechaza para el personal y el cedido. El núcleo aplica ambos filtros en contratos/mando.rs. No se demostró ataque indebido. |
| MER-03 | Valor propio sintético de 100 000 000 000 000 milésimas, nivel 255, rango 5 y permanente. El cálculo en i128 da 275 000 014 025 000 milésimas. En suite desborda al multiplicar y en release produce −1 701 147 079 000. Usar intermediarios amplios y verificar la conversión final. Sin reproducción ordinaria. |
| MER-04 | Rango y escalón 0, 6 o 255 provocan pánico al indexar. Prueba directa de API. Validar entradas. El escalón 0 de la licencia inicial significa sin licencia y debe seguir siendo válido en la ficha. |
| MER-05 | El cargador acepta monedasPorOro a cero. La conversión multiplica y daría cero. El catálogo actual usa 100. Exigir valor positivo. |
| MER-06 | Se aceptan por separado ceros en los reintentos de conducta, vuelta y Contigo. Cada ruta calcula t más el intervalo. Rechazarlos al cargar. No se ejecutó una simulación con reintento inmediato. |
| MER-07 | La tarifa aún sube de 254 a 255. En contratos/puerta.rs el nivel superior se limita a 255 antes del cálculo. Verificado en código. Recomiendo calcular con el nivel real salvo que se quiera un techo de precio. |
| MER-08 | La secuencia artificial de días 2, 1, 2 suma tres servicios. Ignorar fechas anteriores sin reiniciar contadores. Sin evidencia de retroceso en el reloj normal. |
| MER-09 | Mundo real con dos despidos. Al vencer, la entrada sigue almacenada y permite recontratar. El siguiente despido la elimina. Para valoraciones, fin.rs poda al insertar y renombre.rs filtra por fecha al leer. Mantener la limpieza diferida. |
| MER-10 | El catálogo admite un nombre de 4096 caracteres. La generación añade sufijos si hay coincidencias. Caso de configuración, sin imponer un máximo arbitrario. |
| MER-11 | Con las reglas actuales, ascender no reduce la licencia y nunca supera el escalón 5. El orden de cargos locales en puestos_de es general, gobernador, maestro de caravanas. Véase MER-01. |
| MER-12 | Revisados los comentarios de tarifas, plazos y cargos. Las cifras dependen de la tabla. Mantenimiento documental, sin cambio de balance. |

[Resultados](Resultados/fase3-mercenarios/resultados.csv) y [órdenes y códigos](Resultados/fase3-mercenarios/pasos.jsonl). Comparar final y final_release para el módulo, controles y controles_release para núcleo, poda y poda_release para MER-09. La ejecución prueba es intermedia.

### Fase 3 · MER-R2 · Prioridad y nivel real

Víctor aprueba priorizar al general sobre el gobernador si ambos son aptos, independientemente del orden de entrada. Aprueba calcular el precio con el nivel real. Pruebas 62918e4f y e51a0d76. Ambas fallan en suite y release. A equipo constante el contrato permanente cuesta 6.387 de oro a niveles 256 y 500. La progresión aprobada da 6.412 y 12.512 respectivamente. Se prueba el cálculo interno con un bot al que se fija el nivel, sin simular su progresión.

### Fase 3 · BAT-R1 · Combate

Pruebas 3bf1a6b3 y db03e4dd. Sin cambios en producción. Las 187 originales de combate pasan en suite. Con 11 nuevas, suite da 193 correctas y 5 fallos, release da 194 correctas y 4 fallos. La diferencia es BAT-06. Núcleo en batallas, batalla_unity, combate y sequito_batalla pasa de 164 correctas y un fallo previo OBJ-06 a 164 correctas y 5 fallos en ambos perfiles. Las 13 pruebas de lanzador pasan en suite.

Los resultados de batalla de los casos nuevos se inyectan en pruebas de Rust. El relé local y el simulador del lanzador rellenan desplegados con todos los autorizados. El lanzador puede reenviar resultados del proceso. No se ejecutó el servidor dedicado de Conquest ni se demostró que envíe los casos anómalos.

| Caso | Evidencia y recomendación |
|---|---|
| BAT-01 | Se admiten 25 bajas con cero desplegados y cinco con cuatro. El núcleo acepta la pérdida completa. Exigir muertos ≤ desplegados ≤ autorizados y conservar el cierre de supervivientes más muertos. |
| BAT-02 | El defensor gana y ambos bandos figuran como dueños del Tesoro. Los saldos de oro pasan de 50.610, 60.610 y 50.610 a 59.701, 42.427 y 59.701. Se activa la espera de saqueo. Rechazar el informe contradictorio antes de mutar. Conservar el saqueo legítimo cuando el atacante captura el Tesoro sin conquistar la plaza. |
| BAT-03 | El héroe participa con dos escuadras, una queda sin desplegar y recibe igualmente 4 puntos. En la capa pura también se asigna experiencia a la reserva sin dueño. Propuesta provisional de dar experiencia solo si se despliega al menos un soldado. |
| BAT-04 | El héroe que no participó ni desplegó tropas recibe cero experiencia pero sale herido por pertenecer al bando perdedor. Propuesta provisional de excluirlo de las heridas. |
| BAT-05 | El indicador explícito de derrota decide las heridas con independencia de la supervivencia. Sin ese dato se usa el bando. Mantener la distinción para quienes participaron. |
| BAT-06 | Con supervivientes i64::MAX y cinco bajas, suite interrumpe la suma y release rechaza el informe. Caso interno extremo. El relé usa u32. Comprobar la suma antes de comparar. |
| BAT-07 | En la asignación inicial se conservan dos tokens para un héroe. Al renovar solo queda el último. Rechazar duplicados dentro de un mensaje y permitir la renovación posterior. |
| BAT-08 | Mismos intento y servidor con puerto, revisión y tokens distintos devuelven SinCambios. El estado original queda intacto. Es la clave de repetición documentada. |
| BAT-09 | Al cambiar el ganador de relleno en empate no cambian heridos, experiencia, carros ni candados. Mantener el tratamiento explícito de empate. |
| BAT-10 | Reordenar filas tras aplicar devuelve OtroResultado sin mutar. Concuerda con la igualdad íntegra de Batalla_Unity_Ciclo §8.6. |
| BAT-11 | validar_resultado busca cada escuadra linealmente y carros vuelve a recorrer la lista por objetivo. Coste cuadrático por inspección, sin medición de latencia. |
| BAT-12 | efectos_del_resultado es pública y presupone validación. La vía aplicar_resultado valida primero. Un carro omitido se rechaza sin cambios. Valorar limitar la visibilidad. |
| BAT-13 | Con tres unidades y dos carros iguales se reparten dos y una. La prioridad de la primera posición está documentada y conserva el total. |
| BAT-14 | La resolución numérica calcula las bajas por fracción sobre efectivos y la experiencia por bando. Unity informa despliegue y supervivientes por escuadra. Los premios actuales son distintos por diseño. Sin equivalencia general demostrada. |
| BAT-15 | ciclo.rs reúne asignación, incorporación, salidas, cierre y bloqueos. Revisión estructural. |
| BAT-16 | Se repiten búsquedas de participantes, lado y salidas al validar y calcular efectos. Sin perfilado de coste. |
| BAT-17 | Mantener las cifras de experiencia en reglas y probar contra ellas. Los comentarios con cifras pueden quedar obsoletos. |
| BAT-18 | El documento de ciclo mezcla decisiones fechadas y contrato vigente. Separar el historial en una revisión documental posterior. |

[Resultados](Resultados/fase3-combate/resultados.csv) y [órdenes y códigos](Resultados/fase3-combate/pasos.jsonl). Original y controles son la referencia inicial. Final y final_release cubren combate. Nucleo y nucleo_release cubren los cuatro binarios. Sondeo repite los cuatro casos nuevos de núcleo y no se suma.

### Fase 3 · BAT-R2 · Despliegue y participación

Víctor aprueba exigir al menos un soldado desplegado para ganar experiencia de escuadra y excluir de las heridas a los héroes sin participación. En f5a180b6 se comprueban ambos límites. En suite y release pasan el caso de un soldado y el control BAT-05 para participantes. Fallan la reserva sin desplegar y el ausente que pierde por bando o figura expresamente derrotado. Pendiente aplicar en producción.

### Fase 3 · CON-R1 · Contrato

8e341ad9. Sin cambios en producción. Las 13 pruebas originales pasan en suite. Con las 12 nuevas hay 20 correctas y 5 fallidas en cada perfil. Pasan las 29 pruebas de servidor/sesion y las 11 de nucleo/ambitos en ambos perfiles, incluidas versiones incompatibles, causalidad de respuestas, secuencias y reconexión por foto o deltas. El servidor de pruebas usa un núcleo simulado y los ámbitos se comprueban por separado.

| Caso | Evidencia y criterio |
|---|---|
| CON-01 | Se serializa la entidad completa para agrupar campos y se reconstruye el mensaje. Cambiar solo el nombre en plazas sintéticas con 1, 64 y 512 fundadores deja 8 bytes de datos parciales frente a 13, 383 y 3.483 de entidad. No incluye envoltorio ni máscara. |
| CON-02 | envio recorre los campos de ambas huellas y vuelve a buscarlos linealmente por cada número. Coste cuadrático en campos distintos por inspección. La medición de CON-01 varía la longitud de un campo repetido y no demuestra esa complejidad. |
| CON-03 | Una delta construida con nivel repetido deja nivel 0 y versión 2 en lugar de nivel 2. La primera copia consume el dato y la segunda lo borra. Deduplicar al aplicar. El emisor genérico ya deduplica y las máscaras específicas enumeran una vez cada campo. No se reprodujo en tráfico habitual. |
| CON-04 | Los resúmenes por campo permiten omitir el envío de contenido idéntico. En 64 actualizaciones se contrastó el estado reconstruido directamente con la entidad completa. No se verificó equivalencia universal. |
| CON-05 | Coinciden las vías genérica y específica de campamento en 64 cambios de tablón y mercado, incluidas eliminaciones. |
| CON-06 | El lector manual opera sobre bytes generados por prost. El desglose coincide con el cuerpo para repetidos, cadenas de 0, 1, 127, 128 y 16.384 bytes y versión máxima. |
| CON-07 | Al reutilizar artificialmente la huella de A para B, idéntico salvo ID, envio responde Nada. En sesiones/ambitos.rs se indexa por clave de entidad. Mantener ese aislamiento y documentar o reforzar la precondición. |
| CON-08 | Sin foto inicial, aplicar niebla parcial causa pánico. Con un tramo válido seguido de otro fuera de rango, el primero ya modificó el destino al fallar. Validar base, dimensiones y todos los límites antes de copiar. Ante fallo, pedir foto sin avanzar versión. Alcance observado en el cliente de referencia. |
| CON-09 | Se reconstruyeron 1.152 combinaciones de tamaño y separación. En otro caso, dos máscaras de 149 bytes con tres tramos cada una, el parcial mide 318 bytes y la completa 312. El contenido coincide. Comparar tamaños codificados al elegir. |
| CON-10 | contenido ignora versiones de VISTA como se documenta. Las entidades originales difieren. El cambio de nivel sigue siendo detectable. Contrastar el estado sin normalizar cuando se evalúen versiones. |
| CON-11 | Una entrada futura de máscara se ignora sin impedir aplicar nivel. Mantener compatibilidad y distinguirlo de los campos duplicados. |
| CON-12 | El saludo del almacén de referencia fija versión 1, cliente de prueba y partida p1. Limitar esas constantes al entorno de pruebas. |
| CON-13 | aplicar clona destino y datos. El ensayo registra 200 envíos y 200 aplicaciones por tamaño en la salida de contrato_release. Tiempos orientativos sin umbral de rendimiento. |
| CON-14 | VISTA:a se omite de las versiones conocidas al reanudar. Las claves usan prefijos de texto en varias rutas. |
| CON-15 | La macro enumera campos y exige actualizar el literal al añadir uno. Mantener esa garantía al mejorar su legibilidad. |
| CON-16 | Se conservan las pruebas históricas de mensajes y se añade una batería independiente. |
| CON-17 | Hay 88 pares JSON y binario. Además del mínimo histórico de 70, se comprueba que cada archivo tenga su pareja. No detecta la desaparición simultánea de ambos. |
| CON-18 | El desglose suma exactamente el cuerpo de la plaza ensayada. El servidor supera su control de tráfico por mensaje, ámbito y cuenta. Separar carga útil y coste total de transporte al analizar. |

[Resultados](Resultados/fase3-contrato/resultados.csv) y [órdenes y códigos](Resultados/fase3-contrato/pasos.jsonl). Comparar contrato y contrato_release. Los intentos prueba, contraste, final y final_release son intermedios. [Mediciones release](Resultados/fase3-contrato/contrato_release.out).

### Fase 3 · CON-R2 · Criterios aprobados

Víctor aprueba deduplicar la máscara al aplicar, validar íntegramente la niebla antes de copiar y solicitar foto si falla, asociar las huellas a su entidad, elegir entre parcial y completa por tamaño codificado y medir antes de optimizar. Se mantienen las pruebas CON-R1 como referencia. Implementación pendiente de la fase de producción.

### Fase 3 · ACC-R1 · Acceso

Pruebas b792424e, e5dd1427 y dd8b1217. Solo pruebas, cuentas ficticias, archivos temporales y conexiones locales. En suite y release, acceso registra 17 correctas y tres fallos, servicio seis correctas y tres fallos, y el filtro HTTP de servidor tres correctas y un fallo. Dos fallos de servicio son previos de PER-01. ACC-01 aparece en dos capas. Los cinco fallos nuevos corresponden a cuatro problemas distintos.

| Caso | Evidencia y criterio |
|---|---|
| ACC-01 | Alta prioridad. En Windows se deniega lectura permitiendo reemplazo, tanto sobre sesiones como sobre cuentas, por separado. Acceso arranca, sustituye sesiones.jsonl e invalida la sesión incluso después de levantar el bloqueo y reabrir. También ocurre con el arranque completo del servicio y un bot registrado por HTTP. Un JSON completo inválido sí detiene la compactación. Las pruebas de bloqueo son específicas de Windows. |
| ACC-02 | Revisión de código. El bloqueo de estado cubre escritura y sync_data en alta, login y cierre, además de las copias del respaldo. Se verificó coherencia de copia y restauración. Sin medición de latencia ni de contención. |
| ACC-03 | Una sesión vencida ya no se acepta al llegar el instante límite. El respaldo conserva cuatro líneas de diario antes de reabrir. Al reabrir queda una sesión vigente y no reviven las caducadas ni las cerradas. La tabla en memoria filtra sin purgar al consultar. |
| ACC-04 | Con una racha vencida de cinco fallos y un intento nuevo, el contador queda en 6, 6 o 1 para mapas de 1, 4.095 y 4.096 entradas respectivamente. Se preparó el estado en memoria. Reiniciar la racha individual al vencer el minuto y separar la limpieza global. |
| ACC-05 | El cambio de invitación se aplica en caliente y el reinicio recupera la configuración inicial. Es el comportamiento documentado. Señalar la temporalidad en administración. |
| ACC-06 | Un registro ficticio con formato de clave dañado se clasifica como credenciales incorrectas. Distinguir internamente el fallo de datos, no cargarlo al contador del usuario y mantener una respuesta externa genérica. La prueba cubre el registro dañado, no una caída del trabajador. |
| ACC-07 | Tras cerrar el token, el cliente nuevo no entra. El WebSocket ya conectado conserva el canal y responde a ping. Es el comportamiento documentado. La prueba no verifica órdenes posteriores ni cambios de rol. |
| ACC-08 | El estado numérico es 429 y el formateador HTTP usa Internal Server Error. La prueba exige Too Many Requests. |
| ACC-09 | Un bloque ACCESO, duración positiva y coherencia con Config. El lector manual depende de las marcas y del formato del documento incluido al compilar. |
| ACC-10 | Revisión estructural. lib.rs concentra configuración, cuentas, persistencia, sesiones y HTTP. Separar por responsabilidad al intervenir en cada parte. |

**Recomendación ACC-01.** Distinguir una instalación nueva de un archivo existente inaccesible. Si no se puede leer el estado, interrumpir el arranque antes de recortar o reemplazar nada, indicar el archivo y conservar los originales. Evitar que la ausencia de cuentas con sesiones previas se trate como instalación nueva.

[Resultados](Resultados/fase3-acceso/resultados.csv) y [órdenes y códigos](Resultados/fase3-acceso/pasos.jsonl). Comparar final y final_release, svc y svc_release, http y http_release. La ejecución inicial servicio_release se interrumpió sin resultado registrado. La batería ampliada svc_release incluye sus ocho casos y el nuevo.

### Fase 3 · ACC-R2 · Acceso y conexión abierta

Víctor aprueba detener el arranque y preservar los archivos ante errores de lectura de acceso, distinguir instalación nueva, mantener el código temporal de invitación y explicarlo en administración. También aprueba las recomendaciones técnicas de ACC-R1 y revisar ACC-07 con servidor. Cambios de producción pendientes.

En 5407d4e2 se prueba con acceso real, cuenta temporal, WebSocket local y núcleo simulado. Tras invalidar el token, el canal ya abierto transmite una orden y recibe una delta y un resultado. La reconexión con ese token se rechaza. Esto demuestra el reenvío. No se comprobó la ejecución de una orden de juego real. Se recomienda cerrar las conexiones asociadas al token revocado y aplicar la salida normal del último socket, sin expulsar sesiones de otros tokens.

### Fase 3 · SRV-R1 · Servidor

Pruebas dbfa891d y 28bfa3f1. Sin cambios de producción. En cada perfil el servidor original dio 51 correctas y el fallo conocido ACC-08. La batería ampliada da 52 correctas y cinco fallos en servidor. En núcleo hay 21 correctas, dos fallos y una prueba de rendimiento ignorada por defecto (historial de 100.000 entradas). Los dos controles de ACC-07 pasan y describen el comportamiento vigente.

| Caso | Evidencia y criterio |
|---|---|
| SRV-01 | El actor real intenta entregar la crónica mientras las dos fotos ocupan los dos huecos. Tras una barrera del actor y el vaciado, el canal queda abierto sin respuesta. En un segundo ensayo WebSocket con un cupo único y pérdida simulada, dos órdenes se rechazan mientras los pings pasan. Entregar la crónica libera el cupo para la tercera. Evitar el descarte silencioso. Si no se puede entregar, cerrar la sesión lenta o devolver un error que libere ese cupo. |
| SRV-02 | Beto entra en Unity y otra conexión de la misma cuenta presenta un mundo incompatible. La primera se cierra por sustitución y la nueva recibe mundo_distinto. Ambas terminan y el héroe sigue en el mundo sin salida programada. Validar antes del relevo. Si ya no queda conexión, programar la caída habitual. |
| SRV-03 | Con cola del núcleo de capacidad uno, el segundo envío pendiente impide contestar un ping durante el segundo observado. El cliente y el servidor son reales, el receptor se mantiene sin consumir. Limitar la espera y permitir cancelación sin perder la causalidad. |
| SRV-04 | Con plazo de bienvenida de 12 segundos y la primera bienvenida pendiente, la segunda conexión llega al núcleo antes de la baja anterior al vencer los cinco segundos fijos. No continuar como si la baja estuviera confirmada. |
| SRV-05 | La entrada de Centralita usa un canal sin límite. Inspección, sin provocar agotamiento de memoria. Limitar la cola diferenciando chat prescindible de altas, bajas y cambios de ficha. |
| SRV-06 | Al poner una ficha se calculan dos conjuntos globales de conectados y se recorren sesiones para avisar. Consultar una ficha también recorre sesiones. Sin medición de coste. |
| SRV-07 | Se elimina la sesión al salir pero se conservan los contadores de ritmo por héroe. Podar solo los ya recuperados para que reconectar no adelante la recuperación. |
| SRV-08 | Un aviso con texto libre que menciona heroe-42 añade el nombre ficticio Dora al mensaje. El directorio busca patrones en los bytes. Usar referencias estructuradas y comprobar visibilidad. |
| SRV-09 | Se reserva la capacidad del canal de Ana mientras Beto se conecta. Tras liberar la cola y refrescar la ficha de Ana, la consulta individual encuentra a Beto pero falta la notificación de amigo conectado. Resincronizar la presencia tras una entrega fallida. |
| SRV-10 | La contabilidad de mensajes y bytes precede a feed y flush. Distinguir intentos de escrituras completadas. Comprobado en código, sin medir la diferencia en red. |
| SRV-11 | El módulo prueba es público y lo usan varias baterías y ejemplos. Revisar consumidores antes de aislarlo. |
| SRV-12 | HTTP manual con controles de orígenes, tiempos y clientes lentos. Se reproduce la descripción incorrecta del 429 de ACC-08. La revisión de documentación queda para mantenimiento. |

[Resultados](Resultados/fase3-servidor/resultados.csv) y [órdenes y códigos](Resultados/fase3-servidor/pasos.jsonl). Comparar srv y srv_release, nucleo y nucleo_release, acc y acc_release. La compilación base_nuc coincidió con la ampliación y ya incluyó los dos casos de núcleo. No se usa como referencia previa. Final y final_release son ensayos intermedios.

### Fase 3 · SRV-R2 · Decisiones

Aprobado validar la nueva sesión antes de sustituir la anterior, cerrar las conexiones asociadas al token revocado y mantener la desconexión ordinaria al salir la última sesión. Acotar esperas y desconectar al cliente que no pueda sincronizarse. Ver [decisiones](Decisiones.md). Pendiente implementación.

### Fase 3 · LAN-R1 · Lanzador

Pruebas en 4e198f94. En suite y release pasaron las 13 originales y después las 21 ampliadas por perfil. En suite también pasaron 8 de núcleo (batalla_unity) y 1 de combate (repetir el mismo resultado no altera el estado y uno distinto se rechaza). [Detalle](Resultados/fase3-lanzador/resultados.csv) · [Comandos y estados](Resultados/fase3-lanzador/pasos.jsonl).

Las ocho pruebas nuevas reproducen el comportamiento actual. Al corregir cada caso hay que invertir la expectativa y comprobar que falle en la versión anterior. Sin cambios de producción.

| Caso | Evidencia y alcance | Recomendación pendiente |
|---|---|---|
| LAN-01 | Canal de una plaza. El segundo envío queda pendiente. Al reconectar reaparecen ambos. | Reintentar al recuperar capacidad sin exigir reconexión. |
| LAN-02 | El mismo refuerzo se pierde mientras espera puerto y se conserva tras obtenerlo. | Guardarlo con el ticket en espera. |
| LAN-03 | Aceptada la batalla, dos envíos de la secuencia 1 generan dos entradas al proceso. | Deduplicar por batalla y secuencia, comprobando la revisión. |
| LAN-04 | Receptor local cerrado vacía la cola. En el relé, inspección de rele.rs confirma que drain consume incluso tras fallo. Falta inyectar corte WebSocket. | Quitar solo envíos confirmados y mantener el orden. |
| LAN-05 | Cancelar leer tras consumir el prefijo impide recuperar el ticket en un canal dúplex. | Mantener la lectura entre eventos. |
| LAN-06 | Repetir el mismo rechazo consume la segunda revisión y elimina la batalla. Se inyectó el duplicado localmente. | Identificar el intento en cada acuse. |
| LAN-07 | Inspección de rele.rs. Se marca resultado antes de validar Base64 y Protobuf. | Validar y entregar antes de marcar. |
| LAN-08 | Con poder 10 ganan 100 atacantes frente a 20 defensores. Sin reglas gana el defensor por empate a cero. | Conservar el ticket y avisar si faltan reglas. Evitar adjudicar una victoria artificial. |
| LAN-09 | Para los 100 atacantes las bajas pasan de 5 a 25 al cambiar ganador. No se demostró equivalencia con el motor. | Comparar escenarios con el motor antes de decidir si conservar esta resolución. |
| LAN-10 | Inspección de lib.rs. Al parar se aborta sesión y se pide terminar sin esperar todas las tareas. | Espera limitada y aviso de procesos pendientes. |
| LAN-11 | Inspección de main.rs. split_whitespace divide también espacios dentro de comillas en LANZADOR_ARGUMENTOS. | Admitir argumentos estructurados preservando la configuración actual. |
| LAN-12 | Al repetir b con revisión inferior detrás de c, c toma el puerto y b retrocede de revisión. remove(0) desplaza el vector. Sin medir coste. | Mantener posición y última revisión. Priorizar corrección de orden sobre rendimiento. |

### Fase 3 · LAN-R2 · Continuidad aprobada

[Acuerdo completo](Decisiones.md) en e80ba62f. Resolución numérica al 5 % y 25 %. En modo táctico con humanos, servidores redundantes y reinicio desde el ticket original al perder un nodo (opción A). Si están ocupados se espera turno. Si todos caen se detiene el mundo, se guarda, se avisa, se desconecta y se cierra la partida. No resolver automáticamente con números. Pendiente implementar y probar el ciclo completo.

### Fase 3 · SVC-R1 · Servicio

Pruebas en 5a223f60. [Resultados por prueba](Resultados/fase3-servicio/resultados.csv) · [Comandos y estados](Resultados/fase3-servicio/pasos.jsonl). Ejecución en Windows con artefacto real disponible para SVC-02 y SVC-04. Las dos pruebas que lo requieren salen sin ejecutar sus comprobaciones si falta. Los datos de partida usados son temporales.

| Perfil | Antes | Ampliada | Fallos |
|---|---|---|---|
| suite | 6 de 9 pasan | 15 de 18 pasan | 2 PER-01 y 1 ACC-01 |
| release | 6 de 9 pasan | 15 de 18 pasan | 2 PER-01 y 1 ACC-01 |

Las cuatro ejecuciones de servicio devolvieron 101. Los mismos tres fallos previos siguen abiertos. Con historial incompleto, tanto núcleo como servicio aceptan órdenes. Si sesiones.jsonl está bloqueado para lectura, el arranque incumple el criterio de preservación. Las nueve pruebas nuevas describen defectos actuales. Al corregirlos, invertir expectativas. Sin cambios de producción.

| Caso | Resultado observado | Recomendación pendiente |
|---|---|---|
| SVC-01 | Respaldo administrativo restaurado en carpeta vacía con arranque sintético idéntico. Recupera cuenta y sesión administrativa, pero falta partida.id y la identidad cambia a hash-de-prueba:42. El manifiesto omite el modo. El núcleo ya lo serializa y comprueba al leer la foto (estado.rs). | Incluir identidad y configuración necesaria sin secretos, referenciar artefactos por hash y verificar el modo y los tickets antes de aceptar clientes. |
| SVC-02 | Un directorio con nombre de segmento impide compactar. Servicio::parar devuelve el núcleo y el ejecutable real registra error al apagar pero sale con código 0. La prueba no acredita pérdida de la última foto. | Propagar el error al operador con salida fallida. Distinguir fallo de guardado de fallo de limpieza y validar el estado antes de reabrir. |
| SVC-03 | Núcleo simulado y acceso real. Una cuenta creada después del corte simulado del mundo aparece en el respaldo. | Coordinar un único corte para mundo, acceso e identidad. Publicar solo tras validar todas las partes. |
| SVC-04 | Con mundo real, una carpeta en la ruta del relieve se trata como ausencia. Un archivo leído con bytes inválidos sí devuelve error. | Distinguir ausencia opcional y error de lectura. Avisar de degradación. |
| SVC-05 | Cambiar distancia_nodo en una unidad interna conserva JSON y versión idénticos. | Exportar la regla efectiva e incluirla en la versión. |
| SVC-06 | Entre dos mundos se escoge el primero alfabético. La ruta explícita respeta la selección. | Ante ambigüedad exigir archivo concreto o hash de la partida. |
| SVC-07 | La consulta sigue pendiente a los 50 ms y termina al cerrar el canal. La inspección confirma que el método no fija plazo propio. | Acotar envío y respuesta. Ante respaldo en curso informar de su estado para evitar duplicados. |
| SVC-08 | Inspección en lib.rs. Chat de 200 caracteres, 0,5 mensajes/s con ráfaga 5 y región 0,2/s con ráfaga 1. Órdenes 2/s con ráfaga 20. Pasaron dos controles de ritmo del servidor en suite, sin verificar esos valores de arranque de extremo a extremo. | Conservar valores actuales y centralizar su definición. |
| SVC-09 | Al añadir un manifiesto truncado junto a otro válido, el listado responde 200 y solo muestra el válido. | Mostrar respaldo dañado sin ofrecerlo para restauración. |
| SVC-10 | Bloques duplicados conservan el último valor. JSON malformado provoca pánico capturado en prueba. | Rechazar duplicados y formatos inválidos con documento y bloque identificados. |

### Fase 3 · NUC-R1 · Núcleo

Pruebas en b4c7052f. [Criba de los 49 casos](Criba_de_Casos.md#núcleo--nuc-r1) · [Resultados](Resultados/fase3-nucleo/resultados.csv) · [Comandos y estados](Resultados/fase3-nucleo/pasos.jsonl). Los códigos 101 corresponden a pruebas fallidas. Las corridas se solapan y no se suman.

| Corrida | Pasan | Fallan | Omitidas | Salida |
|---|---:|---:|---:|---:|
| original | 297 | 13 | 4 | 101 |
| ampliada | 344 | 20 | 4 | 101 |
| equipo | 41 | 0 | 0 | 0 |
| foco | 3 | 8 | 0 | 101 |
| foco_release | 3 | 8 | 0 | 101 |
| reparto | 1 | 2 | 0 | 101 |
| reparto_release | 1 | 2 | 0 | 101 |

De los 20 fallos de la ampliada, 13 ya estaban en la original y siete son nuevos (01, 03, 04, 05, 06, 18 y 35). Reparto añade 07 y 08 por separado. De las diez pruebas añadidas, nueve fallan y pasa el control 36. NUC-02 ya tenía prueba en TEC-08.

Original mide 15 binarios de integración antes de añadir pruebas. Ampliada repite esos 15 y añade seis. Equipo cubre otros tres. Foco y reparto repiten selecciones concretas en suite y release. No equivalen a ejecutar todo el crate. Las pruebas nuevas de aceptación expresan la conducta propuesta, pendiente de decisión cuando afecta al contrato.

- NUC-01 a 04. Semilla distinta aceptada con foto, reglas distintas aceptadas sin foto y errores de escritura de foto que no llegan a respaldar ni apagar. El control de escritura pasa tras retirar el obstáculo. No se demuestra pérdida total del registro. Prioridad conjunta con PER y SVC.
- NUC-05 a 08 y 35. El historial retrocede tras un salto de reloj. Se acepta el primer ID vacío y se confunde el segundo con un reintento. El reintento de un alta pierde la referencia creada. Con receptor detenido o cerrado se reproduce bloqueo o pánico del emisor. Inyección controlada, no medición de incidencia en el servidor real.
- NUC-18. El lote mixto diverge de la serie. Solo se localizó uso de la API en ejemplo y pruebas. Mantener como extremo hasta decidir en fase 5. NUC-36 confirma la cota superior del contrato.
- Los otros casos se revisaron por código, documentación y pruebas relacionadas. Quedan en observación los que necesitan medir carga o demostrar una secuencia jugable. No se han modificado reglas, producción ni pruebas anteriores.

### R46 · Paralelización de los 26 casos funcionales

[Coordinación y fichas de ejecución](R46/README.md). Cinco líneas preparadas. A lleva la integración y B, C, D y E trabajan en entornos independientes. B y C comparten base, con integración en ese orden. El SHA común se fija tras verificar #128. Esta ronda no cambia el estado de resolución de los casos.

### R45 · Contrato y comunicaciones

CON-08, CON-09 y SRV-08 fusionados en [#128](https://github.com/VRhino/BronzeAge/pull/128) (39a85811). En revisión se añadió ebaedd35: el recorrido también lee las claves de los mapas (participación, aportes) y el payload de los hechos. Base 04124da2 de main. Contrato 0.79.1 y servidor 0.15.1, sin cambios de formato.

- **CON-08.** El almacén rechaza la niebla parcial sin base válida o con un tramo fuera de rango antes de modificar el ámbito. Un lote se detiene en el primer rechazo y conserva los mensajes anteriores. La recuperación de la foto corresponde al consumidor.
- **CON-09.** La estimación por tramo se sustituye por el tamaño Protobuf. En empate se conserva la niebla completa.
- **SRV-08.** Un aviso con heroe-42 adjuntaba el nombre Dora. Ahora solo cuentan las referencias estructuradas. Se conserva el primer envío por conexión y se reutilizan el descriptor, el recorrido de campos y el lector de identificadores. DT-24 registra el seguimiento.
- **Windows.** Suite final sobre c60deebb con 3.130 correctas, 0 fallos y 18 ignoradas en 158 binarios. Cuatro pruebas nuevas respecto a #127. [Evidencia por caso](Resultados/fase5-r45.csv).

### R44 · Sesiones de batalla y persistencia

DT-22 fusionada en [#126](https://github.com/VRhino/BronzeAge/pull/126) (2a1e853d, nucleo 0.125.2) y PER-04, PER-05 y PER-11 a PER-13 en [#127](https://github.com/VRhino/BronzeAge/pull/127) (04124da2, persistencia 0.4.0).

- **DT-22.** Al conectar antes del primer pulso, la bienvenida y la publicación repetían el ticket. El repartidor inicializa el seguimiento antes de atender sesiones. Con reloj pausado se reprodujo el duplicado en la base. La prueba nueva y la original pasaron juntas cinco veces consecutivas.
- **PER-04 y PER-05.** Un fallo de lectura se propaga. Si falla la escritura de un lote se exige reabrir el registro y continuar desde la última secuencia recuperada. La prueba fuerza el fallo tras A y recupera A y B una sola vez.
- **PER-11 y PER-12.** El cupo cuenta fotos válidas. Las dañadas se conservan para revisión y la limpieza solo afecta a temporales propios regulares. DT-23 recoge el coste pendiente de medir.
- **PER-13.** Tras renombrar se sincroniza el directorio en Unix. Windows usa MoveFileExW con reemplazo y WRITE_THROUGH. Se verificó el cierre normal con sustitución en Windows. Quedan sin verificar Unix y el corte eléctrico real.
- **Suite en Windows.** node scripts/suite.mjs en 158 binarios por rama. DT-22 con 3.121 correctas y persistencia con 3.125. Ambas con 0 fallos y 18 ignoradas. [Evidencia por caso](Resultados/fase5-r44.csv).

### R43 · Inventario para fase 6 y criterios activos en fase 5

Revisadas las PR #115 a #120 integradas y #121 en revisión. El [inventario](Deuda_Tecnica_Fase_6.md) conserva 447 casos, 161 candidatos y 40 sin ficha dentro de ese total. Incluye cortes de comentarios, atajos, coincidencias entre crates y controles de cierre. El acuerdo está en [Decisiones](Decisiones.md) y se aplica desde la próxima PR. Sin cambios del motor ni de los resultados de la suite.

### R42 · Cierre de batallas y entrega de servidor y núcleo

21 de diciembre de 2026. La [PR #120](https://github.com/VRhino/BronzeAge/pull/120) se integró en `abf881c9`. La [revisión final](https://github.com/VRhino/BronzeAge/commit/eb519e8e) documentó los campos de los envíos y las incorporaciones, añadió registros de fallo y reintento del relé y trasladó la prueba WebSocket a su módulo.

**SRV-01 a 04, SRV-09, NUC-05 a 08 y NUC-35.** [PR #121](https://github.com/VRhino/BronzeAge/pull/121) desde `fase5/servidor-nucleo` en `fe98b60d`. Servidor 0.14.0 y núcleo 0.124.0. **BAN92 requiere partida nueva**. Las partidas anteriores se conservan aparte, sin migración automática.

- SRV-01 y 03. La crónica espera capacidad sin detener al núcleo. Si falta respuesta al vencer el plazo de escritura (10 s por defecto), se cierra la sesión. Los envíos al núcleo tienen 250 ms para entrar en cola. La baja mantiene su orden.
- SRV-02 y 04. Un mundo incompatible se rechaza antes de expulsar al titular. La baja anterior precede al nuevo saludo. La presencia pasa al sucesor de Unity. Si este falla, se aplica la desconexión normal.
- SRV-09. La ficha compara la presencia actual con la última entregada al canal. Si se llena, se reintenta cada 250 ms sin esperar un cambio de ficha y se recalcula la diferencia vigente.
- NUC-05. Las órdenes que adelantan el reloj se registran en el origen y cierran versión y rearman plazos al alcanzar el destino.
- NUC-06 y 35. El contrato rechaza identificadores vacíos y el reintento de un alta conserva versión, tipo e identificadores originales dentro de la ventana por cuenta. Verificado tras reconexión y al reabrir una foto. Los 16 ejemplos de órdenes en contratos/golden usan identificadores de 1 a 64 bytes. No se ejecutaron clientes de repositorios externos.
- NUC-07 y 08. Ante saturación se condensan los pasos en una réplica actual y se envían fotos antes de los controles aplazados. Si cae el receptor o se agota la reserva, se sustituye el repartidor y sus sesiones deben reconectar. Ensayo controlado con la fila llena y el receptor cerrado, sin medición de frecuencia en producción.
- [Pruebas dirigidas](Resultados/fase5-srv/servidor.csv). Sobre la base fallaron diez pruebas trasplantadas y pasó el control del cupo. Comando con `CARGO_INCREMENTAL=0`, `cargo test --profile suite -p nucleo -p servidor --lib --test ambitos --test ordenes --test nucleo --test sesiones --test sesion --test chat --no-fail-fast -- nuc_05 nuc_06 nuc_07 nuc_08 nuc_35 srv_0`. Se añadieron controles de persistencia, crónica sin respuesta y presencia sin nueva ficha.
- Suite completa con `node scripts/suite.mjs`, mundo acordado y 157 binarios. 3102 aprobadas, 0 fallidas y 18 ignoradas. Las 3106 pruebas de la ejecución anterior conservan su estado al reconocer el traslado de la prueba LAN-04 del relé en la revisión de #120. Se incorporan 14 pruebas.

Siguiente bloque tras integrar, MUN-02 con RUT-10, RUT-01, RUT-04, RUT-05, MIL-03 y POL-01.

### R41 · Cierre de comercio y entrega de batallas y lanzador

21 de diciembre de 2026. La [PR #119](https://github.com/VRhino/BronzeAge/pull/119) se integró en `0d78c77c`. La [corrección final](https://github.com/VRhino/BronzeAge/commit/37392d63) quitó `perdido`, siempre cero, de los eventos de cancelación y regreso. Se mantienen `devuelto` y `a_bordo`.

**BAT-01, BAT-02 y LAN-01 a 06.** [PR #120](https://github.com/VRhino/BronzeAge/pull/120) desde `fase5/batallas-lanzador` en `0fe3bc62`. Combate 0.24.0, núcleo 0.123.0, contrato 0.79.0 y lanzador 0.6.0. Se conserva BAN91.

- El resultado se rechaza antes de aplicar bajas o saqueo si los muertos superan a los desplegados o aparece dos veces el Tesoro. Se mantiene la captura legítima del Tesoro sin conquistar la plaza.
- El lanzador vuelve a enviar al recuperar capacidad. Guarda los refuerzos sin puerto y entrega cada secuencia una vez por revisión. Una revisión nueva reemplaza la anterior con las incorporaciones vigentes que publica el núcleo.
- Una escritura fallida conserva el mensaje y los siguientes en orden. Se probó un fallo tras la primera escritura y un WebSocket cerrado sobre un canal dúplex, seguido de entrega en otro. La lectura parcial sobrevive a los eventos intermedios. El transporte no confirma la aplicación remota.
- Desplegar primero el motor. Devuelve `envio_id` en cada acuse y adjunta `ticket_revision` a cada incorporación. Un acuse repetido o fuera de orden no consume otra asignación. Las colas son volátiles. No cambian los porcentajes, la política de caída ni las deudas LAN-R2 y D-233.
- [Pruebas dirigidas](Resultados/fase5-bat/batallas.csv). Sobre la base fallaron diez pruebas trasplantadas con `cargo test --profile suite -p combate -p nucleo -p lanzador --lib --test batallas --no-fail-fast -- bat_01 bat_02 lan_0` y `CARGO_INCREMENTAL=0`. Se adaptaron al nuevo protocolo y se añadieron dos controles de transporte y orden de acuses.
- Suite completa con `node scripts/suite.mjs`, mundo acordado y 157 binarios. 3088 aprobadas, 0 fallidas y 18 ignoradas. Las 3094 pruebas de la ejecución anterior conservan nombre y estado. Siguen las dos sustituciones de persistencia ya registradas frente a fase 4. Sin servidor Unity externo.

Siguiente bloque tras integrar, SRV-01 a 04, SRV-09, NUC-05 a 08 y NUC-35.

### R40 · Cierre de núcleo y servicio, comercio y Desechar

21 de diciembre de 2026. La [PR #118](https://github.com/VRhino/BronzeAge/pull/118) se integró en `68d8abba`. La [corrección final](https://github.com/VRhino/BronzeAge/commit/76aaaa89) sincroniza el registro aunque falle la foto al apagar e intenta retirar el directorio si falla una copia. Si la apertura de relieve o partida.id devuelve NotFound por un enlace roto se trata como ausencia. Sigue siendo necesario el relieve esperado por BAN91.

**COM-01, COM-02, COM-07 y LOCAL-02.** [PR #119](https://github.com/VRhino/BronzeAge/pull/119) desde `fase5/comercio` en `e7e71aad`. Comercio 0.23.0, núcleo 0.122.0 y contrato 0.78.0. Se conserva BAN91. Aplicación de R34 y R36.

- El reparto excluye caravanas con carga y la preparación manual se rechaza antes de reservar recursos. Al cancelar en preparación se devuelve lo que cabe de cada recurso. El resto sigue a bordo. En tránsito se mantiene el rechazo. Al descargar o desechar la última línea se comprueban los trueques pendientes si está disponible y sin reserva manual.
- La orden 270, subcódigo 206/78, permite confirmar la destrucción de una cantidad exacta o todo un recurso sin compensación ni aviso. Se aplica al carro propio, al común por el Líder y a las caravanas de la flota por la autoridad logística de origen. Se bloquea en batalla. Vaciar no cambia la marcha. Al ordenar volver a una aparcada, solo vuelve al instante si no lleva carga ni escolta. La caravana de Fundación tiene una lógica independiente.
- [Comparación dirigida](Resultados/fase5-com/comercio.csv). Comando sobre la base con las pruebas trasplantadas, `cargo test --profile suite -p comercio --test flujo -p nucleo --test a_mano --no-fail-fast -- com_0` con `CARGO_INCREMENTAL=0`. Fallaron cinco y pasó el recorrido con vehículo vacío. En el mundo acordado el trueque redujo el cobre total de 3.230 a 3.200 y al cancelar faltaban las siete unidades que no cabían. Los dos casos nuevos de Desechar no existían sobre la base. También se ampliaron pruebas existentes de cancelación, reutilización, reintento, permisos, sesión, escolta y codificación.
- Windows 11 con mundo y relieve de semilla 42. `node scripts/suite.mjs`, 157 binarios, 3.076 aprobadas, 0 fallidas y 18 ignoradas. Frente a los registros de R39 se mantienen 3.086 nombres y estados y se añaden ocho aprobadas. Frente a fase 4 se mantienen 3.054 de las 3.056 originales y las otras dos se sustituyeron en PER-03. Tras recolocar un comentario del proto pasó `cargo check --profile suite -p contrato -p nucleo`.
- En los repositorios consumidores queda regenerar el contrato para TS, Conquest y BotsBrain y presentar la confirmación antes de enviar la orden. Ver contrato 05 §6 y coordinación 08.

Siguiente bloque después de la integración, BAT-01, BAT-02 y LAN-01 a 06. Se mantienen aparte la redundancia LAN-R2 y la captura de carros D-233.

### R39 · Cierre de ACC-01 y entrega conjunta de núcleo y servicio

20 de diciembre de 2026. [PR #117](https://github.com/VRhino/BronzeAge/pull/117) integrado en `149a7fa2`. La [corrección final](https://github.com/VRhino/BronzeAge/commit/d6873970) hace que en Linux un directorio sustituya al archivo durante la prueba. Permite probar lecturas fallidas incluso como root. No acredita `PermissionDenied` al abrir un fichero. No se verificó Linux en esta máquina. Un enlace roto se trata como ausente si la apertura devuelve `NotFound`.

**NUC-01 a 04 y SVC-01 a 04.** [PR #118](https://github.com/VRhino/BronzeAge/pull/118) desde `fase5/nucleo-servicio` en `91e7fffc`. Núcleo 0.121.0, servidor 0.13.0 y servicio 0.17.0. El lanzador solo adapta sus pruebas. **BAN91 requiere partida nueva.** No migrar automáticamente los datos antiguos. Conservarlos aparte y confirmar la configuración de origen con el operador.

- Antes, la semilla se verificaba al reproducir Inicio y las reglas al cargar foto. Ahora se comprueban mundo, formato, semilla, identificador, reglas, modo de batalla y relieve en ambas rutas. Si falta `partida.id`, se recupera del historial y se repone solo fuera de consulta. Si contradice al historial, se rechaza. Solo se puede arrancar sin paquete si la partida nació sin él. Hay que proporcionar los artefactos originales al restaurar.
- Se confirma la foto solicitada. Si falla el cierre se devuelve error hasta el proceso. El mundo permanece detenido durante la copia de acceso y se libera incluso si falla. La publicación del manifiesto se hace al final. Las carpetas incompletas no se listan. El control de coincidencia temporal usa núcleo simulado y acceso real. La restauración desde HTTP y la salida del proceso se prueban con el servicio real.
- [Comparación dirigida](Resultados/fase5-nuc/identidad.csv). Antes del cambio, 8 fallos y 2 controles correctos en pruebas comparables. El control adicional de compactación reproducía el éxito falso del método antiguo y ahora exige error. No se cuenta como fallo previo con el nuevo contrato. Otros dos controles añadidos después de la corrección cubren identidad y relieve, y la liberación al fallar la copia. Comando de reproducción sobre la base con las pruebas trasplantadas, `cargo test --profile suite -p nucleo --test nucleo -p servicio --test servicio --lib --no-fail-fast -- nuc_0 tec_08_nuc svc_0`, con `CARGO_INCREMENTAL=0`.
- En la primera pasada global, 83 pruebas usaban el preparador de mercenarios con semilla fija y una cambiaba el identificador después de abrir la partida. Se adaptaron los preparadores para usar la semilla guardada y fijar el identificador en la apertura. Se mantuvieron las expectativas de juego.
- Windows 11, mundo acordado de semilla 42 con relieve, `node scripts/suite.mjs`, 157 binarios. 3.068 aprobadas, 0 fallidas, 18 ignoradas. Frente a los registros de R38 se mantienen los 3.073 nombres y estados y se añaden 13 aprobadas. Frente a las 3.056 originales de fase 4 se mantienen 3.054 nombres y estados. Las dos sustituciones se hicieron en PER-03. Las pruebas de auditoría aplazadas siguen separadas.

Siguiente paso tras revisión e integración, COM-01, COM-02, COM-07 y Desechar según R36.

### R38 · Cierre de PER-01 a 03 y arranque de acceso

[PR #116](https://github.com/VRhino/BronzeAge/pull/116) integrado en `6e463d18`. La [corrección final](https://github.com/VRhino/BronzeAge/commit/ee23c437) sustituyó la recuperación sobre un almacén abierto por `Almacen::abrir_y_recuperar`. El modo queda fijado al abrir. Ya no se necesita comunicar un bloqueo posterior a escritores entregados. Para volver a evaluar el disco se cierra y se vuelve a abrir. Los consumidores del repo están adaptados. El administrador puede consultar `solo_consulta` en `GET /v1/admin/partida`. La [guía de recuperación](https://github.com/VRhino/BronzeAge/blob/6e463d18/Docs/Arquitectura/13_Mundo_Reactivo_Rust.md) explica la intervención manual. El motor mantiene el bloqueo ante una entrada dañada o incompleta.

**ACC-01.** [PR #117](https://github.com/VRhino/BronzeAge/pull/117) desde `fase5/acceso` en `72a5bf1a`. Acceso 0.5.0. Validar las líneas completas de ambos archivos antes de recortar cuentas o compactar sesiones. Se permite una carpeta nueva. Si hay sesiones y ninguna cuenta recuperable se bloquea el arranque. Un error de lectura señala el archivo. Con los permisos restaurados, el token previo sigue funcionando. La modificación se limita a los archivos de acceso. El servicio abre el mundo antes de abrir acceso.

- Windows 11. En la base de este PR, 4 de 5 controles fallaron. Pasaba la detección de una línea completa inválida. Fallaban las lecturas denegadas tanto en acceso como en servicio, la protección de una cola incompleta si el otro archivo era inválido y la ausencia de cuentas con sesiones previas. En la entrega pasan los cinco. [Evidencia nominal](Resultados/fase5-acc/acceso.csv).
- `node scripts/suite.mjs` en Windows 11 con el mundo acordado de semilla 42. Los 157 binarios suman 3.055 aprobadas, 0 fallidas y 18 ignoradas. Frente a la ejecución previa de persistencia, las 3.068 pruebas existentes conservaron nombre y estado y se añadieron los cinco controles de ACC-01. En la ejecución de `cargo test --locked --profile suite -p acceso -p servicio -p persistencia --no-fail-fast` pasaron 51 y se ignoraron dos mediciones, incluidas las comprobaciones del PR #116 entre las aprobadas.
- Linux pendiente de comprobación en la revisión independiente. Las dos pruebas de permisos requieren un usuario sin privilegios que reciba `PermissionDenied` al abrir un archivo temporal con modo 0200. Comando para repetirlas junto a los controles multiplataforma, `cargo test --locked --profile suite -p acceso --test acceso -p servicio --test servicio --no-fail-fast -- acc_01`. El equipo local carece de WSL, Docker y destino Rust Linux. No se ha modificado el entorno del usuario.

### R37 · Fase 5 · Fusión de QA y recuperación PER-01 a PER-03

20 de diciembre de 2026. El [PR #115](https://github.com/VRhino/BronzeAge/pull/115) se fusionó en `b7a5359e`. Se aceptó la simplificación opcional de la revisión de Linux. QA-04 delega el filtrado en libtest. Se retiraron el detector de un caso solo reproducible en simulación y cinco controles. Pasan los 11 restantes y los 156 binarios mantienen las 3.038 aprobadas y 18 ignoradas de la referencia. La rama de auditoría conserva el histórico de R35.

**Persistencia.** [PR #116](https://github.com/VRhino/BronzeAge/pull/116) desde `fase5/persistencia` en `50f751a3`. Versiones persistencia 0.2.0, núcleo 0.120.0 y servicio 0.16.0. No se modifica BAN ni se pide partida nueva. Alcance limitado a PER-01, PER-02 y PER-03.

- Antes del cambio, 6 de las 9 pruebas trasladadas desde auditoría fallaron. Al faltar 101 a 120 el servicio aceptó una orden en t=99 y cambió archivos. Sin entradas posteriores, la foto rota 120 permitía escribir en 121 desde el estado 100. Con corrupción se redujeron 99 bytes a 33 y con una entrada incompleta 98 a 66.
- Cinco pruebas de persistencia y una de núcleo exigían recortar el registro. Las seis fallaron sobre el motor original al invertir la expectativa según la decisión aprobada. La prueba de idempotencia conserva el control tras restauración manual. Se comprobó también que detectar el hueco con el almacén abierto bloquea las copias del escritor de fotos ya entregadas.
- Historial completo permite continuar. Con hueco se sirve el último estado contiguo sin abrir el diario ni el escritor. El tiempo no avanza, las órdenes se rechazan y el cierre no modifica el mundo. Las cuentas y sesiones funcionan aparte. Durante la consulta no se sirven páginas de la crónica histórica. Si no hay estado recuperable se evita crear una partida falsa. Una entrada dañada o incompleta bloquea hasta revisión manual.
- [Comparación nominal](Resultados/fase5-per/recuperacion.csv). Controles con `cargo test --profile suite -p persistencia --locked` y `cargo test --profile suite -p persistencia --test recuperacion -p servicio --test servicio --no-fail-fast -- per_` en la comprobación inicial. `node scripts/suite.mjs` en Windows 11 con el mundo acordado de semilla 42. De 3.038 aprobadas, 0 fallidas y 18 ignoradas en main a 3.050 aprobadas, 0 fallidas y 18 ignoradas en 157 binarios. Se cotejaron las 3.056 originales por nombre y estado teniendo en cuenta los dos cambios de nombre por la nueva política de bloqueo. Se añadieron 12 pruebas, seis de persistencia y seis de servicio y núcleo.

### R36 · Fase 5 · Primer PR y acuerdos de entrega

20 de diciembre de 2026. [PR #115](https://github.com/VRhino/BronzeAge/pull/115) desde `fase5/qa-ejecutor` en `0778f6a9` hacia `main` en `86725915`. Solo ejecutor y pruebas de Node. Revisión local realizada, revisión independiente en la nube pendiente al abrirlo. Los 16 controles contra el ejecutor original dan 9 aprobados y 7 fallidos. Los mismos controles pasan todos con el cambio. La comparación de R35 usaba los 8 controles iniciales antes de añadir otros 8.

En la rama del PR, `node scripts/suite.mjs` con semilla 42 terminó con código 0 en los 156 binarios. Las 3.056 pruebas coinciden por crate, binario, nombre y estado con la [referencia original](Resultados/base-c3332d6a/pruebas.csv). Pasaron 3.038 y quedaron 18 ignoradas. Entre `c3332d6a` y `86725915` solo cambió documentación. Las 370 pruebas adicionales de fase 4 permanecen en auditoría.

[Acuerdos de fase 5](Decisiones.md#r36--entrega-y-alcance-de-fase-5). Tras QA, preparar PER-01 a 03 desde main actualizado. Conservar las evidencias en auditoría. Desechar se implementará en esta fase con comercio. El [diseño LAN-R2](../Disenos_Por_Implementar/Redundancia_De_Batallas.md) queda para después.

### R35 · Fase 5 · Ejecutor de pruebas

20 de diciembre de 2026. Referencia `11de9127`, Node 24.20.0 en Windows 11. Cambios en [suite.mjs](../../scripts/suite.mjs) y [suite.test.mjs](../../scripts/suite.test.mjs). Sin cambios en Rust, datos de partida ni reglas de juego.

| Caso | Antes | Después |
|---|---|---|
| QA-02 | Cargo podía terminar bien sin producir binarios | Código 1 antes de limpiar registros, con diagnóstico |
| QA-03 | Un proceso sin resumen podía pasar con salida 0 | Código 1 si falta el resumen completo de libtest, incluso si el proceso terminó con éxito |
| QA-04 | Se aceptaba que todas las pruebas quedaran filtradas por accidente | Código 1 si todo queda filtrado sin pedirlo. Se admiten filtros de nombre, selección de ignoradas, exclusiones y binarios sin pruebas |
| QA-06 | Una omisión visible por falta de mundo sumaba un éxito y un fallo | Se descuenta del total aprobado y se añade al fallido. Con 3 aprobadas, 2 de ellas omitidas, y 1 fallo real queda 1 aprobada y 3 fallidas |

- `node --test scripts/suite.test.mjs` reprodujo los cuatro fallos con los ocho controles originales. Después pasaron 8 de 8 y, con los controles adicionales, 16 de 16. Los casos QA-01, 05, 07 y 08 siguieron en verde.
- `node scripts/suite.mjs` con el mundo acordado y 12 procesos simultáneos. Salida 1 por los 191 fallos conocidos. Los 173 binarios concuerdan con la [referencia congelada](Resultados/fase4/). Se contrastaron individualmente las 3.426 pruebas por crate, binario, nombre y estado. Se mantienen 3.206 aprobadas, 191 fallidas y 29 ignoradas. Sin altas, bajas ni cambios de estado en Rust.
- El recuento de QA-06 depende de que el aviso aparezca en la salida del proceso. Un retorno silencioso no se puede detectar por texto. Para listar pruebas sin ejecutarlas, usar Cargo con `-- --list` porque la suite exige un resumen de ejecución.
- Siguiente bloque recomendado según la [criba](Criba_de_Casos.md), PER-01 a PER-03 y sus consumidores en núcleo y servicio. Preservar el registro ante daños y diferenciar recuperación completa de consulta sin escritura.

### R34 · Congelación de la fase 4

[Informe y resultados nominales](Resultados/fase4/). Las 3.038 originales aprobadas y las 18 ignoradas mantienen su estado. Las 370 añadidas aportan 168 aprobadas, 191 fallidas y 11 ignoradas. De estas últimas, 4 pasan y 7 fallan con el mundo acordado. Revisar QA-02/03/04/06 al iniciar las correcciones. Producción sin cambios.

### R33 · Contraste de visión y captura

Ver [consolidación](Consolidacion.md) puntos 1, 3, 4 y 6. En el mundo acordado c52c4bc4 pasaron diez controles de núcleo en suite (5 de regreso y restricciones, 3 de combate numérico y 2 de batallas por objetivos). Nueva prueba vis_02_volver_a_base_no_explora_la_recta_del_regreso en entrar.rs, semilla 7, con el escenario de pruebas de entrada que reduce bandidos. Pasó en suite y release con --nocapture. El caso real y la trayectoria sintética comprueban situaciones distintas. No se cambió producción.

### NUC-R2 · Consolidación previa a la fase 4

Aprobados los [criterios de Núcleo](Decisiones.md) para identidad, guardado, reloj, reparto, órdenes y tratamiento del lote mixto. La evidencia NUC-R1 corresponde al comportamiento anterior a las correcciones. [Consolidación](Consolidacion.md) recoge el estado de las propuestas, verificaciones y referencias D-222 a D-288. Falta congelar la batería global.

### Registro vivo de casos y decisiones

Añadir una fila por caso o grupo que comparta exactamente la misma comprobación. Los escenarios siguientes son propuestas. Sustituir los guiones por nombres y evidencias reales al ejecutarlos.

| ID | Efecto o decisión | Prueba y control | Original / ampliada / corregida | Estado y evidencia |
|---|---|---|---|---|
| BCH-01 | El mundo es obligatorio en los seis binarios de integración | Con carpeta vacía el binario original de territorio aprobó 4 casos omitidos. La nueva preparación rechaza los 20 casos en cada una de tres carpetas aisladas. Con mundo real pasan los 20. | Ver evidencia | Corregido en pruebas. Ver antes.txt y negativos.jsonl |
| BCH-02 | Decisiones de otro sistema | El archivo real de territorio reemplaza el resumen militar y devuelve Ok. La fusión manual del mismo sistema sigue cubierta por las pruebas originales. | Sin caso / bch_02_* falla / pendiente | Rojo. Retirada aprobada. Nueva prueba de CLI en d5716bb3 |
| BCH-03 | Déficit de trigo | Con hambre acumulada y trigo disponible, la plaza consume 600 de 600 y registra un minuto de déficit. La nutrición baja por la ventana anterior. | Sin caso / bch_03_* falla / pendiente | Rojo. Revisar la definición de la métrica |
| BCH-04 | Balance de cobre y estaño | simcom.rs permite cualquier falta de ambos recursos. El escenario comercial ejecuta las reglas reales, pero no inyecta pérdidas. Separar consumo de lingotes por mejoras antes de exigir igualdad. | Ver evidencia | Inspección. Falta aislar pérdida injustificada |
| BCH-05 | Eventos tras restaurar | Seis plazas, un día y semilla 42. Misma huella final y misma foto antes y después de restaurar. El informe baja de 13 788 a 7 013 eventos. | Sin caso / bch_05_* falla / pendiente | Rojo. Cruzar con NUC-49 sin cambiar la semántica del contador de proceso |
| BCH-06 | Huella de población | Cambiar 15 minutos de consumo nulo por consumo completo deja la huella intacta. Variar nutrición una unidad sí la cambia. | Sin caso / bch_06_* falla / pendiente | Rojo para historial. Falta aislar los pueblos |
| BCH-07 | Etiqueta de CPU | El informe militar denomina CPU a una medida cuya nota y fórmula emplean tiempo de pared. | Sin caso / bch_07_* falla / pendiente | Rojo. Sin conclusiones de rendimiento |
| BCH-08 | Retención de acciones | simmil.rs programa índices sobre un vector creciente. Al extraer la cola se consulta el índice y se conserva la entrada. Los escenarios cortos no cuantifican la memoria retenida. | Ver evidencia | Inspección. Falta medir memoria según duración |
| BCH-09 | Logística y fertilidad | simpob.rs documenta entrega instantánea y fertilidad fija en el escenario de población. La prueba de población no valida trayectos del núcleo. | Ver evidencia | Límite explícito del modelo. Contrastar con núcleo |
| BCH-10 | Potencias en saqueos | nucleo/bandidos.rs omite poderBandido y defensa en caravana_saqueada. simmil.rs usa cero por ausencia y armarmil.rs filtra potencias nulas para los cocientes. | Ver evidencia | Inspección. Falta un par de saqueos equivalentes ganados y perdidos |
| BCH-11 | Anomalías y código de salida | La CLI de territorio con 20 facciones y dos días imprime Control BCH-11, inyectada mediante decisiones, y devuelve 0. No prueba una anomalía automática. | Ver evidencia | Comportamiento observado en cli.out y pasos.jsonl. Modo estricto aprobado para BCH-11. |
| BCH-12 | Redondeo del semáforo | El máximo 1 da verde en 1 y también en 1,0004. El exceso sin redondear cae en ámbar. | Sin caso / bch_12_* falla / pendiente | Rojo. Cruzar con informe |
| BCH-13 | Alcance del determinismo | lib.rs compara ejecuciones reducidas. Territorio comprueba 25 facciones y 2 días. Los controles de semilla de las pruebas cubren otros escenarios cortos. | Ver evidencia | Cobertura parcial. Sin extrapolar a corridas largas |
| BCH-14 | Formato de la foto | La métrica determinismo_foto indica BAN42. Los primeros cinco bytes de la serialización efectiva indican BAN90. | Sin caso / bch_14_* falla / pendiente | Rojo. Etiqueta sin editar |
| BCH-15 | Límites de argumentos | Se conserva 4 294 967 295. El analizador acepta también 4 294 967 296 en --dias, --plazas y --facciones. | Sin caso / bch_15_* falla / pendiente | Rojo. No se fija una política para cero |
| BCH-16 | Publicación de informes | Un directorio en el lugar del HTML fuerza error y el JSON anterior ya se ha sobrescrito. La prueba trabaja en una carpeta temporal propia. | Sin caso / bch_16_* falla / pendiente | Rojo. SVG pendiente |
| PER-01 y PER-02 | Foto corrupta antes de abrir | Completo y con hueco | PER-R1 / servicio2 / suite3 | Solo consulta si falta historial |
| BASE-01 | Límite superior de la raíz entera | base_01_* y vecinos | Sin caso / cuatro fallos / pendiente | BASE-R1, ver final-suite.err y final-release.out |
| COM-01 y COM-02 | Conservar cobre al reasignar una caravana | Reparto manual y automático, control con carro vacío | COM-R1 · falla en suite y release | Destino de carga por decidir |
| NUC-02 | Identidad de reglas antes de la primera foto | Cambiar solo reglas y comparar con reglas iguales | TEC-R1 · suite y release | Falla sin foto, con foto rechaza el cambio |

| Clave local | Pregunta para Víctor | Qué se puede comprobar mientras tanto | Respuesta, fecha y comentario asociado |
|---|---|---|---|
| LOCAL-01 | Si falta un tramo del registro, ¿se bloquea el arranque o se permite abrir en modo de diagnóstico sin escritura? | Continuidad, detección del hueco y conservación de archivos | Aprobada solo consulta ante hueco y bloqueo ante daño del registro (PER-01 a 03) |
| LOCAL-02 | Con carga residual, ¿se bloquea la nueva orden, se mezcla la carga o se devuelve el sobrante? | Contabilidad por recurso y propietario | Aprobado R34. Excluir hasta descargar o desechar |
| LOCAL-03 | Si se reduce la capacidad, ¿qué ocurre con el excedente fraccionario? | Medir el resto antes y después y distinguirlo de los redondeos | Aprobado recortar al tope sin avisos |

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

**Parte histórico · 19 de diciembre de 2026 · Transferencia al entorno local.** Referencia remota c3332d6. Sin cambios en producción ni tests. Ocho ensayos aislados del lanzador y censo estático disponibles. Ninguna ejecución Rust acreditada. Siguiente acción en la raíz local del repositorio: ejecutar `git rev-parse HEAD` y `git status --short`, comprobar el entorno y seguir la fase 2. Actualizar este parte al completar la primera corrida.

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
| BASE-RUST-01 | c3332d6a | Windows 11 | 156 binarios | 3038 aprobadas, 18 ignoradas, 0 fallidas | base-c3332d6a/pruebas.csv |
| BASE-DOC-01 | c3332d6a | Windows 11 | 25 crates | 0 pruebas documentales | base-c3332d6a/doc.out |
| BASE-MUNDO-01 | c3332d6a | Windows 11 | batch, nucleo y servicio | 1579 aprobadas, 15 ignoradas, sin avisos de omisión | base-c3332d6a/batch.out y visible/ |

### Registro local del 19 de diciembre de 2026

La referencia original queda archivada en [base-c3332d6a](Resultados/base-c3332d6a/). El árbol estaba limpio al inicio y al cierre. Cargo.lock conserva la misma huella. No se editaron pruebas ni producción. No se tomaron decisiones de diseño.

Windows 11 Pro x64, i7-9750H, 15,8 GiB de RAM, 494 GiB libres al inicio. Rust y Cargo 1.100.1, Node 24.20.0. El lanzador usó 12 procesos simultáneos y tardó 7 min 38 s según su resumen. Los comandos, tiempos y códigos figuran en pasos.jsonl. Cada paso conserva salida y errores en archivos .out y .err. La compilación avisó de una variable t sin uso en rutas/src/pruebas.rs, línea 492.

El [resumen por crate](Resultados/base-c3332d6a/resumen.csv) concuerda con el censo en los 25 crates. El [detalle](Resultados/base-c3332d6a/pruebas.csv) cruza lista, ignoradas y suite-registros por paquete, binario y nombre. Ninguna prueba filtrada ni sin resultado. Las 18 ignoradas siguen sin evaluar. Cargo no encontró pruebas de documentación.

El mundo acordado de semilla 42 pesa 15 965 201 bytes. Su SHA-256 independiente figura en hashes.json. Se repitió batch con --show-output y se lanzaron los 110 binarios originales de nucleo y servicio con la misma opción en grupos de hasta cinco, desde el directorio de cada crate. Se conservan los códigos en visible/pasos.jsonl. Las repeticiones coincidieron en resultados sin avisos de omisión. Pasó el caso de servicio que crea y conserva el héroe en el mundo real. Estos diagnósticos se solaparon y no sirven para comparar rendimiento.

El resultado describe la cobertura existente. Los defectos históricos y los falsos positivos del lanzador quedan pendientes de pruebas específicas en fase 3.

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

Inventario histórico. Consultar el [estado consolidado](Consolidacion.md) antes de reabrir decisiones. La numeración conserva el orden histórico. Una decisión puede afectar a varios registros. D-001 a D-221 quedan reservadas hasta recuperar su texto.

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



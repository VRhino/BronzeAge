# Fase 6 · Inventario de deuda técnica

**R43 · 21 de diciembre de 2026.** [Acuerdo](Decisiones.md#r43--deuda-técnica-y-próximas-entregas) · [Plan](Plan_de_Pruebas.md) · [Criba](Criba_de_Casos.md) · [Registro por caso](Resultados/fase6/inventario.csv) · [Plantilla de PR](Revision_de_PR.md)

Auditoría cerrada, ver el [repaso final](#repaso-final--22-de-diciembre). Esta fue la primera clasificación para fase 6. El corte integrado es [3f584410](https://github.com/VRhino/BronzeAge/tree/3f584410), tras la #121. Las ubicaciones de código de este documento corresponden a ese corte.

## Qué atender primero

1. **Evitar dos implementaciones de la misma regla.** Empezar por las claves de caminos y los lectores de parámetros. En cada caso identificar el dueño de la regla y los consumidores antes de decidir dónde compartirla.
2. **Revisar el código sin uso y simplificar responsabilidades.** Exigir evidencia de llamadas, exportaciones y consumidores externos antes de eliminar. Las mediciones de carga y copias preceden a cualquier optimización.
3. **Separar la limpieza de comentarios.** Conservar en el canon las decisiones vigentes y en pruebas los comportamientos delicados. Revisar las excepciones con Víctor.
4. **Demostrar equivalencia.** Comparar cada tanda con su base inmediata y con el registro de fase 4, teniendo en cuenta las diferencias funcionales aprobadas en fase 5. La validación integral se cierra en fase 7.

## Cobertura y seguimiento

El CSV conserva los 447 identificadores del registro histórico, su gravedad original y su línea en el plan R43. Hay **161 candidatos** en doce grupos. 75 requieren contraste con el código vigente, 59 necesitan medición, 25 revisión editorial y dos dependen del arreglo funcional MUN-02 y RUT-10. Los 246 restantes siguen su criba sin tarea estructural asignada. Otros 40 carecen de ficha (ENC-15 a 22, VIS-04 a 26 y TRA-24 a 32). Recuperar la evidencia antes de atribuirles un problema. La prioridad funcional de la criba prevalece.

Los candidatos de las PR y las coincidencias que siguen son vistas complementarias. Pueden coincidir con una misma fila del CSV. No sumar los recuentos. Las coincidencias de texto no demuestran por sí solas un antipatrón. No hay un censo exhaustivo de código muerto.

| Grupo | Área | Casos | Comprobación para cerrar |
|---|---|---:|---|
| D01 | Planes y geometría | 8 | Mismos puntos, tiempos simultáneos, tangencias y fronteras |
| D02 | Transitabilidad y consultas | 9 | Paridad entre mundo, ruta y orden. Incluir vados y última celda |
| D03 | Lectura de parámetros | 11 | Mismos datos válidos, huellas y diagnósticos de bloques inválidos |
| D04 | Economía y estados | 11 | Conservación de recursos, permisos, orden y empates idénticos |
| D05 | Contratos y órdenes | 17 | Vectores del contrato, rechazos, determinismo y compatibilidad por modo |
| D06 | Persistencia y recuperación | 6 | Vectores CRC, lectura de foto, registro, corrupción y paginación idénticos |
| D07 | Sesiones y responsabilidades | 7 | Contrato HTTP y WebSocket estable, cierre y reintento sin fugas |
| D08 | Código prescindible y pruebas | 8 | Evidencia de consumidores o retirada aislada con cobertura equivalente |
| M01 | Copias y memoria | 19 | Comparación antes y después, mismo hash, aislamiento y resultados |
| M02 | Consultas y recorridos | 30 | Mismos candidatos, orden, desempate y coste medido con la misma semilla |
| M03 | Colas y carga | 10 | Carga reproducible, recuperación sin perder respuestas ni alterar FIFO |
| E01 | Comentarios y contratos | 25 | Destino documentado, ejemplos comprobados y excepciones acordadas |

Actualizar el CSV por identificador estable. Cada tarea pasa de su estado inicial a «En curso» y luego a «Resuelta», «Conservar» o «Aplazada». Rellenar `pr_seguimiento` y `evidencia_cierre` con enlace, prueba o medición y motivo. Una tarea aplazada mantiene una condición para retomarla. No regenerar el CSV sobre decisiones ya tomadas. Para un hallazgo nuevo sin caso histórico usar el siguiente DT disponible en las tablas de este documento. Mantener su fuente, control, estado y enlace de cierre. Quien prepara la PR actualiza el registro y quien revisa comprueba su evidencia.

## Qué dejaron las PR de fase 5

La columna central recoge trabajo ya realizado. La última recoge el seguimiento propuesto al revisar el código, incluso cuando la revisión de GitHub no dejó comentarios. Ninguna fila reabre automáticamente un fallo funcional.

| ID y origen | Ya resuelto o reutilizado | Pendiente y criterio de cierre |
|---|---|---|
| DT-01 · [#115](https://github.com/VRhino/BronzeAge/pull/115) | QA-04 delega el filtrado en libtest. Se eliminaron la rama inalcanzable y cinco simulaciones en 49260c57. | **Verificar** QA-06 y RUT-30. [suite.mjs](https://github.com/VRhino/BronzeAge/blob/3f584410/scripts/suite.mjs#L123) detecta omisiones visibles. Localizar retornos silenciosos por artefacto ausente y probar ausencia y presencia antes de retirar la detección. |
| DT-02 · [#116](https://github.com/VRhino/BronzeAge/pull/116) | Recuperación y apertura coordinadas. Se retiró Almacen::recuperar en ee23c437. | **Medir** PER-06, 09, 10, 19, 21 y 22 en registro y diario. Contar pasadas, bytes y pico al abrir y paginar. Mantener la diferencia entre registro autoritativo y crónica derivada. Probar daño, hueco y solo consulta. |
| DT-03 · [#117](https://github.com/VRhino/BronzeAge/pull/117) | La validación de archivos precede al recorte. Existe un lector genérico [leer_lineas](https://github.com/VRhino/BronzeAge/blob/3f584410/crates/acceso/src/lib.rs#L296). | **Medir** ACC-02 y 03, duración del bloqueo durante E/S y retención tras caducidad. **Contrastar** ACC-09 y 10 con DT-09. Conservar archivo ilegible y enlace roto como controles. |
| DT-04 · [#118](https://github.com/VRhino/BronzeAge/pull/118) | Inicio y foto comparten cabecera. La revisión corrigió sincronización al apagar y limpieza de copias fallidas. | **Contrastar** NUC-13, 37, 48 y SVC-10. Revisar pares de lectura y escritura, versiones y reglas de respaldo con BAN92. Verificar identidad, relieve, apagado y fallo de copia. Trasladar historial antes de limpiar. |
| DT-05 · [#119](https://github.com/VRhino/BronzeAge/pull/119) | Comercio y núcleo usan puede_volver_al_instante. La revisión eliminó perdido, siempre cero. | **Contrastar** COM-12, 14 y 15 entre caravana.rs y flota.rs. Revisar límites de responsabilidad entre carga y autorización. **Medir** COM-16. Proteger balances con carga parcial, cancelación, regreso y Desechar. |
| DT-06 · [#120](https://github.com/VRhino/BronzeAge/pull/120) | Relé y proceso de prueba comparten marco::mensajes. Se correlacionan acuses y se conserva la cola fallida. | **Medir** LAN-12, desplazamiento de Vec al sacar el primero en [lib.rs](https://github.com/VRhino/BronzeAge/blob/3f584410/crates/lanzador/src/lib.rs#L381). Conservar orden al repetir ticket o cambiar revisión. Contrastar LAN-09 sin unificar las reglas de bajas. Falta validación con Unity externo. |
| DT-07 · [#121](https://github.com/VRhino/BronzeAge/pull/121) | Integrada en 3f584410. Reparto recuperable, traspaso de presencia, reintento de avisos y referencias persistidas. La revisión independiente (45d211dd) sustituyó la espera propia de 250 ms a la cola del núcleo por timeout_hola y retiró de Desechar la comprobación de peticion_id vacía, ya hecha por la validación general. | **Medir** NUC-25, SRV-05 a 07. Pico por réplica, cola de chat, barrido de sesiones y contadores tras bajas. Comparar carga y reconexión con receptor parado o perdido. Revisar simetría de Recordada en BAN92. Contrastar clientes externos. |

LAN-R2 y D-233 mantienen su calendario de diseño. Tampoco se incorporan a limpieza las nuevas reglas funcionales, los casos extremos descartados o las migraciones de partidas.

## Reutilización entre crates y dentro de ellos

[Coincidencias y ubicaciones](Resultados/fase6/coincidencias.csv). Hay 14 grupos de cuerpos iguales en distintos crates. Revisar también equivalencias con nombres distintos. No crear un crate común por defecto ni introducir ciclos o dependencias de dominio para ahorrar unas líneas.

| ID | Hallazgo y estado | Decisión que comprobar |
|---|---|---|
| DT-08 | **Duplicación confirmada** en [comercio](https://github.com/VRhino/BronzeAge/blob/3f584410/crates/comercio/src/red_caminos.rs#L13) y [rutas](https://github.com/VRhino/BronzeAge/blob/3f584410/crates/rutas/src/lib.rs#L57). entero y clave_arista aplican el mismo redondeo y ordenan extremos. | Ambos dependen de base. Evaluar una sola función pura, conservando las API y sin cambiar precisión. Probar inversión, negativos, medias unidades y pesos de caminos. Vincular con RUT-29. |
| DT-09 | **Duplicación confirmada** de num en asentamiento, comercio, militar, política y tecnología. Coinciden también entero en catálogo y tecnología, y los adaptadores bloque de comercio y militar. | Revisar [bloque_de](https://github.com/VRhino/BronzeAge/blob/3f584410/crates/asentamiento/src/datos.rs#L26) antes de escribir otro lector. Comparar acceso y objetos. Mantener semántica de errores, datos ausentes, enteros, duplicados y huella. No arrastrar asentamiento a acceso solo para leer JSON. |
| DT-10 | **Duplicación confirmada** de ahora_ms en seis lugares de acceso, servidor y lanzador. Dos variantes por las rutas de importación. | Reutilizar primero dentro de cada crate. Evaluar una función común para tiempo de pared con la misma unidad y tratamiento previo a UNIX_EPOCH. Mantener separado el reloj simulado. |
| DT-11 | **Contrastar** densidad_parcela, puestos_de_mercado, hueco_al_mejorar y reclasificar_torres en batch y núcleo. | Distinguir adaptadores de rasgo que delegan en la misma urbe de reglas realmente repetidas. Comparar escenarios y semillas. Mantener independientes los controles que comprueban al motor. |
| DT-12 | **Contrastar** sumar en comercio y militar, y BASE-14 en [base](https://github.com/VRhino/BronzeAge/blob/3f584410/crates/base/src/lib.rs#L94). | Comprobar tipos de carga y cantidades no positivas. Para posicion_en y tramo_en probar tiempos iguales y extremos antes de compartir la búsqueda. |
| DT-13 | **Contrastar** error HTTP en acceso y servicio, var en lanzador y servicio, default en política y tecnología. | Igual texto puede servir a tipos y contratos diferentes. Comparar códigos y cuerpo, espacios de configuración y reglas de inicio. Conservar implementaciones locales si extraerlas complica dependencias. |
| DT-14 | **Verificar uso** de INF-07, utilidades de prueba SRV-11, mínimos CON-17 y ramas antiguas. | Buscar en todos los targets, características, scripts, documentación, consumidores públicos y repos externos disponibles. Registrar rutas de uso y evidencia negativa. No eliminar por ausencia de llamadas locales. |
| DT-15 | **Resuelta** en [#122](https://github.com/VRhino/BronzeAge/pull/122), fusionada en e71c5558, revisión R43 de #115 a #121. Formato de foto escrito a mano en 37 pruebas y dos mensajes (#118, #121), autorización de cargo en origen copiada de llamar a casa en Desechar (#119) y cuarta copia de la lista de ids en las peticiones recordadas (#121). | Al integrar, comprobar `nucleo::FORMATO`, `exigir_cargo_en_origen` y `Escritor`/`Lector::lista_u64` sin otras copias. Mismos rechazos y mismo formato BAN92. |
| DT-16 | **Comentarios.** estado.rs guarda en 81 líneas `/// BAN25` a `BAN92` el historial de cada formato de foto. #118 y #121 añadieron dos. | En fase 6 trasladar el historial a la documentación de persistencia y dejar en el código solo el formato vigente. |
| DT-17 | **Contrastar.** La lista de formatos antiguos de la prueba de cargos crece con cada subida. La comprobación de cantidad positiva se repite cuatro veces en a_mano.rs, una de ellas de Desechar (#119), y otra en andamiaje.rs. | Generar en la prueba los formatos anteriores a partir de `FORMATO`. Para la cantidad, vincular con D04 y conservar los códigos y textos de rechazo. |
| DT-18 | **Contrastar** con MIL-03 ([#123](https://github.com/VRhino/BronzeAge/pull/123)). El repostaje automático en la zona (`Nucleo::repostar_en_la_zona`) redondea la oferta hacia arriba por unidades y no se revisó contra la regla de unidad entera de `Repostar` y `RepostarEnAvanzada`. | Probar sobrante menor que una unidad con una y varias columnas candidatas: sin progreso ni movimiento falso, mismo orden por id. |
| DT-19 | **Verificar uso** tras POL-01 ([#123](https://github.com/VRhino/BronzeAge/pull/123)). `politica::Salida::sucesion` y `embajador_vaciado` solo se leen en pruebas: el núcleo no emite hecho de sucesión ni de embajada vacante al dejar la Facción o al acabar un contrato. | Decidido por Víctor (21-12): quitarlos. `dejar` y `quitar` devuelven solo la Facción; las pruebas comprueban el Rey y el Embajador de la Facción. Sin cambio de comportamiento ni de contrato. |
| DT-20 | **D02 pendiente** tras MUN-02 y RUT-10 ([#123](https://github.com/VRhino/BronzeAge/pull/123)). La rejilla tiene dos dueños: `Mundo` y la copia a bits de `rutas::Transitable` (ambos con el límite real), y `coste_recto` sigue muestreando cada media celda (RUT-02). Sin prueba de un vado junto al borde del mundo. Aviso ajeno en rutas/src/pruebas.rs:492 (`t` sin usar). | Comparar en fase 6 un solo propietario de rejilla y costes, con el mismo rendimiento de rutas en lote. Añadir el control de vado en la última celda. **Resuelta** en [#144](https://github.com/VRhino/BronzeAge/pull/144) (main dc1c1c51): `mundo::Rejilla` compartida por `Arc`, mismas 3.000 rutas (hash bd0802587bfeb94a) y control del vado en la última celda. |
| DT-21 | **Copia** tras SVC-06 ([#124](https://github.com/VRhino/BronzeAge/pull/124)). La búsqueda del mundo acordado por su hash está escrita seis veces: `batch/src/geo.rs:47`, `nucleo/tests/comun/real.rs`, `nucleo/src/nucleo/tomada.rs:132`, las pruebas de rebeldes y de levantamiento y `servicio/tests/servicio.rs` (`mundo_real`). | Un único lector del acordado para pruebas y batch. Mismas pruebas sobre el mundo real antes y después. |
| DT-22 | **Resuelta** en [#126](https://github.com/VRhino/BronzeAge/pull/126) (main 2a1e853d, nucleo 0.125.2). En #124 y #125 la bienvenida y la primera publicación podían duplicar el ticket. | Inicializar el seguimiento con la réplica antes de atender conexiones. La prueba con reloj pausado falla sobre 1428dbe3 y cubre la reconexión. |
| DT-23 | **Coste de retención** en [#127](https://github.com/VRhino/BronzeAge/pull/127). Cuando se supera el cupo, la poda valida y descomprime las fotos. Las dañadas se conservan para revisión manual. | Medir el tiempo de guardado y el espacio usado con fotos grandes y dañadas antes de optimizar. Mantener el número de respaldos válidos. |
| DT-24 | **SRV-08 y D07** en [#128](https://github.com/VRhino/BronzeAge/pull/128). La selección de referencias depende del nombre de campo y recorre el descriptor para cada mensaje. | Al ampliar el contrato, cubrir cada referencia nueva con una prueba de entrega. Medir el coste en tráfico de fotos y deltas antes de añadir índices. |
| DT-25 | **BASE-04 y MIL-02** en [#130](https://github.com/VRhino/BronzeAge/pull/130). Reanclar con el mismo ritmo ya no pierde nada, pero un cambio real de ritmo aún trunca la fracción de milésima. | Guardar el resto en `Ritmo` (y en la foto) si una medida muestra una deriva que se note en partida. **Conservar**, decidido por el autor (22-12). |
| DT-26 | **ENC-03, VIS-02 y VIS-03** en [#130](https://github.com/VRhino/BronzeAge/pull/130). La rejilla, `ultima_vez` y `tramo_visible` ya saltan los saltos del plan; `interceptar`, `primera_salida` y `Tramo::del_plan` siguen con su trato anterior. | Llevar el mismo trato a esas tres al tocarlas, con una prueba de salto en cada una. **Aplicada** en [#146](https://github.com/VRhino/BronzeAge/pull/146): decidido por el autor (22-12), un héroe solo se teletransporta al volver a la base, así que ningún plan da saltos y la auditoría de las pruebas lo vigila. No hace falta llevar el trato a las tres funciones. |
| DT-27 | **BCH-16** en [#132](https://github.com/VRhino/BronzeAge/pull/132). `shortcut:` en `batch::escribir`: si falla un renombrado a mitad, la entrega puede quedar mezclada. | Publicar por carpeta (escribir en una carpeta nueva y renombrar la carpeta) cuando otro proceso lea el directorio mientras escribe el batch. |
| DT-28 | **Fallo hallado en la ola 1** ([#142](https://github.com/VRhino/BronzeAge/pull/142), línea b). `Acceso::entrar_desde` mira los fallos antes de Argon2 y los apunta después: 50 logins simultáneos con clave mala desde la misma IP se prueban todos con tope 5. | Cambia comportamiento: decide el autor. Contar el intento antes de verificar la clave y probar la ráfaga. **Resuelta** en #143 (main a6eb2b97): el intento se apunta antes de Argon2 (acceso 0.7.0). Límite: con 5 claves malas a medio verificar, la buena desde la misma IP y nick espera al freno. |
| DT-29 | **Fallo hallado en la ola 1** (línea a). La auto-construcción (`asentamiento/src/necesidades.rs`) levanta Armería, Fundición o Curtiduría con `receta: None`, mientras `anadir_manual` pone `receta_de_partida`. Incumple Economia_Construccion §5.3. | Cambia comportamiento: decide el autor. Prueba con una segunda Armería automática en una plaza que trabaja arma de cobre. **Resuelta** en #143 (main a6eb2b97, asentamiento 0.46.0). |
| DT-30 | **Fallo hallado en la ola 1** (línea e). El validador acepta un vado con el punto fuera de la rejilla (contrato 06 §2 dice que se rechaza): en `(41, 11,999)` de un mundo 42×12, `Mundo::pisable_en` da `false` y `rutas::Transitable::en` da `true`. Ningún mundo generado lo produce. | Rechazarlo en `validar.rs`. Ligado a DT-20. **Resuelta** en #143 (main a6eb2b97, mundo 0.9.0). El mundo acordado sigue válido. |
| DT-31 | **Prueba intermitente** en `nucleo/tests/ambitos.rs` (la plaza que cae en ruinas), vista dos veces en el PC con carga. Conectaba 3 segundos antes de la caída: si la conexión tardaba más, la plaza ya no existía. | **Aplicada** en #143: un minuto de margen. Cerrar si no vuelve a fallar en las suites de Windows de la ola 2. |
| DT-32 | **Lectura del formato anterior** en #143 (NUC-28). `nucleo::FORMATO_ANTERIOR` y `Lector::ban92` leen BAN92, excepción a «solo se lee el vigente», para no pedir partida nueva. | Quitar la constante, el campo, su rama en `proyeccion::mercenarios::del_informe` y la prueba en la próxima subida de formato. |
| DT-33 | **Crónica perdida sin aviso**, vista en [#144](https://github.com/VRhino/BronzeAge/pull/144) (ya pasaba antes). Si el hilo de fotos muere, `volcar_cronica` tira los apuntes pendientes sin decirlo; la foto siguiente sí devuelve error. | Avisar una vez por consola al fallar el envío, cuando se toque la persistencia. **Aplicada** en [#146](https://github.com/VRhino/BronzeAge/pull/146). |
| DT-34 | **Restos de Clippy** tras [#144](https://github.com/VRhino/BronzeAge/pull/144): `pausar_consumo -> Result<bool, ()>`, `contrato::Envio::Parcial` (3.720 bytes), una variante grande en nucleo.rs, cuatro funciones con demasiados argumentos y `needless_update` en `orden!`. | Cambian firmas entre crates. Quitarlos al tocar cada función; el lint no deja que suban. **Resuelta** en [#147](https://github.com/VRhino/BronzeAge/pull/147) (main 6a0458ef): de 9 avisos quedan 2 en `encargos.rs`, que se conservan (un solo llamante; agrupar los argumentos se lee peor). |
| DT-35 | **Citas históricas** tras [#144](https://github.com/VRhino/BronzeAge/pull/144): siete notas fechadas de Mechanics nombran funciones que ya no existen (acoso de bandidos, `Bloqueo::FaltaAldea`, `Autoriza::CargoEnElSitio`...) y `Mecanicas a desarrollar.md` §78 repite el recorte del lugar, ya implementado. | Revisarlas con los casos de texto que quedan y dejar solo la regla vigente. **Aplicada** en [#146](https://github.com/VRhino/BronzeAge/pull/146). |
| DT-36 | **Dos atajos caducados** en `nucleo/src/codec_batallas.rs` (el bando, la clase y la clase de fundación van en bits altos de otro campo). Su condición era «la próxima subida de formato» y ya han pasado varias. | Darles campo propio en la próxima subida de formato, junto con DT-32. |
| DT-37 | `comercio::Caravana::de_campamento` no se pone a cierto en ningún código de producción (solo pruebas y códec). | Quitarlo en la próxima subida de formato, tras comprobar que ningún diseño aprobado lo espera. |

## Ola 1 · [#142](https://github.com/VRhino/BronzeAge/pull/142)

Ocho líneas por crates sobre main 11bd6213, sin cambio de comportamiento. Suite en Windows 3.217 bien, 0 mal, 44 ignoradas. Estado de cada caso en el [registro](Resultados/fase6/inventario.csv) con `pr_seguimiento` #142.

Fusionada en main 575a8b0f el 21-12.

- **Resueltas:** DT-01, DT-06, DT-08, DT-09, DT-10 (uno por crate), DT-12, DT-13 (error HTTP), DT-16, DT-17, DT-19 y DT-21.
- **Conservar con medición o búsqueda:** DT-02, DT-03, DT-05, DT-07, DT-11, DT-13 (`var`), DT-14, DT-23, DT-24 y DT-27. DT-18 se probó: no hay fallo.
- **Decidido por el autor (21-12):** DT-20 opción B (un solo dueño de la rejilla en `mundo`, `rutas` sin copia, sin cambiar el muestreo de `coste_recto`) y comentarios opción B (quitar el 99,7 %: quedan los `shortcut:` y unas 8 líneas de invariantes; las descripciones de rechazos se escriben a mano en 07_Catalogo y la prueba solo comprueba códigos y constantes). Se hacen en la ola 2.
- **Antes de la ola 2 (decidido por el autor):** arreglar DT-28, DT-29, DT-30 y NUC-28 en una PR: [#143](https://github.com/VRhino/BronzeAge/pull/143), fusionada en main a6eb2b97 el 21-12.
- **Sin tocar, cambian comportamiento:** DT-25 y DT-26.

## Ola 2 · [#144](https://github.com/VRhino/BronzeAge/pull/144)

Sobre main a6eb2b97, sin cambio de reglas. Fusionada en main dc1c1c51 el 22-12.

- **Comentarios (opción B):** de 22.817 líneas a 59. El código queda igual símbolo a símbolo; las decisiones que solo vivían en comentarios pasan a los documentos y el formato de la foto a `Docs/Arquitectura/Formato_De_Foto.md`.
- **Rejilla (DT-20, opción B):** un solo dueño en `mundo`.
- **Clippy y conversiones (win32):** avisos 212 → 9, resultados tirados 119 → 0, determinismo 66 → 26, conversiones 1.196 → 1.095. Ninguna de las corregidas daba un resultado malo con datos válidos.
- **Se quedan sin medir:** los `HashMap` de rutas (`Atraccion`), encuentros, trazado, vista, lugar, viaje y cola. En ninguno el orden llega al resultado.
- **Casos de texto:** 15 resueltos; quedan COL-12, TER-17, ASE-17, TEC-10 e INF-04.

## Cola · [#146](https://github.com/VRhino/BronzeAge/pull/146)

Fusionada en main 4b667d77 el 22-12.

- **Ficheros partidos:** NUC-11, RUT-25 y RUT-31. Comparados línea a línea con el original: solo se mueven.
- **Casos de texto:** COL-12 y TER-17 corregidos, ASE-17 y TEC-10 ya resueltos en la ola 2, INF-04 se conserva.
- **Quedan abiertas:** DT-32 (en la próxima subida de formato). DT-34 se cerró en la fase 7.
- **Aplazadas con condición:** NUC-24 y LAN-11. BCH-13, SVC-07 y RUT-22 se cierran en la fase 7.

## Fase 7 · [#147](https://github.com/VRhino/BronzeAge/pull/147)

Base main 4b667d77. Informes de cada línea en [Resultados/fase7](Resultados/fase7/). Fusionada en main 6a0458ef el 22-12. La prueba de carga llevó a #148. Fase cerrada.

- **Pruebas que no estaban en main (292):** 117 ya cubiertas, 24 traídas (cada una falla al romper su regla), 87 se conservan como extremo, 59 descartadas con motivo y 5 eran fallos (MUN-01, CON-03 y CON-07).
- **Casos sin ficha (ENC-15 a 22, VIS-04 a 26, TRA-24 a 32):** sin texto original no se les asigna requisito. Se revisaron enteros sus tres crates y quienes los usan; lo hallado lleva identificador propio (A1-F1 a F5 y A2-F1 y F2).
- **Decisiones (53):** 40 cumplidas, 4 sin prueba, 4 sin documentar, 2 sin cumplir (MUN-01 y CON-03, arregladas en #147) y 3 pendientes a propósito.
- **Caídas:** 20 apagones forzados y 41 arranques con daños; ninguna orden confirmada perdida ni repetida. P-F1 (un reenvío podía contestar «rechazada») arreglado en #147.
- **BCH-13:** las seis simulaciones largas, dos veces en Windows y una en Linux. Las seis dan el mismo resultado entre corridas y entre sistemas.
- **Entrada masiva** ([#148](https://github.com/VRhino/BronzeAge/pull/148), main dc00f0c0): los 2.000 cayendo y volviendo tres veces seguidas hundían al servidor más de 5 minutos (p95 hasta 83 s, 6,8 GB). Ahora se recupera en 1-2 minutos (peor p95 15 s, 3,6 GB). La misma PR aplica las [decisiones](Decisiones.md) del 2026-12-22 y guarda el mundo cada 1.000 entradas (39 ms de parada por guardado).
- **Carga con 2.000 sesiones** ([informe](Resultados/fase7/carga.md)): hilo principal al 5 %, p95 de 14-49 ms, memoria estable en 1,9-2,3 GB. Apagado con todos dentro 1,5-2,2 s, arranque menos de 1 s y 11 s tras matarlo.
- **SVC-07 y RUT-22:** se conservan. La consulta administrativa tarda 1-34 ms y el respaldo 235-250 ms con los 2.000 dentro. Las marchas tardan 3,8 ms de media, esperas incluidas.
- **NUC-24:** sigue aplazada. Los bots no contratan héroes mercenarios y no hay citas de contrato que medir.
- **Sin explicar:** 74 de 2.000 bots no se dieron de alta en la primera entrada (conexión cortada). No se repite con 300 altas a la vez. Retomar si le pasa a un jugador.

## Repaso final · 22 de diciembre

La rama entera contrastada con main dc00f0c0. El registro tenía 185 casos sin estado final. Ahora los 447 lo tienen: 147 resueltos, 258 conservados, 40 cerrados sin ficha y 2 aplazados. Los dos que halló abiertos se arreglaron en [#149](https://github.com/VRhino/BronzeAge/pull/149) (main 3c85bf60).

- **NUC-32, resuelto.** En un empate subían las batallas libradas y no los contadores de batalla de las Eras IV y V. Ahora suben los que no dependen de quién gana, y `Tecnologia_Aedas.md` lo dice.
- **LAN-07, resuelto.** `rele.rs` daba por recibido un resultado ilegible y la batalla quedaba parada hasta su plazo. Reproducido con el proceso real. Ahora lo apunta, saca a los héroes sin castigo y termina.
- **NUC-15, conservado.** En las 1.570 pruebas de `nucleo` ninguna orden rechazada cambia la huella del mundo. El control positivo sí se detecta.
- **NUC-09, 26, 27, 31, 33, 42 y 44, conservados.** El motivo está en el registro.
- **Diseños pasados a main en [#149](https://github.com/VRhino/BronzeAge/pull/149).** La redundancia de servidores de batalla (LAN-R2) va a `Disenos_Por_Implementar`, entrada 95. Los carros capturados sin plaza (D-233, [consolidación](Consolidacion.md)) van a `Ideas a diseñar.md`, entrada 96.

## Comentarios y atajos

| Corte | Archivos Rust | Líneas | Líneas de comentario | De ellas, Rustdoc |
|---|---:|---:|---:|---:|
| [Antes de #115](Resultados/fase6/comentarios-86725915.csv) | 485 | 206840 | 23073 | 16169 |
| [Integrado hasta #120](Resultados/fase6/comentarios-abf881c9.csv) | 487 | 208349 | 23077 | 16166 |
| [Integrado hasta #121](Resultados/fase6/comentarios-3f584410.csv) | 487 | 208843 | 23089 | 16168 |

Aumento neto de 16 líneas en el corte de trabajo. Núcleo suma 14440. El objetivo global del 99 % del plan sigue sujeto a las excepciones revisadas con Víctor. El recuento histórico de 23329 líneas y su referencia de 233 restantes se mantienen como históricos. Congelar de nuevo al terminar fase 5 con un único método. No interpretar la cuota como permiso para borrar contratos, ejemplos o justificaciones.

[Atajos con ubicación](Resultados/fase6/atajos.csv). Se encontraron 55 comentarios Rust y uno del ejecutor. La coincidencia adicional en frontera_mercenarios.rs es una prueba que busca la cadena. Revisar motivo y condición de retirada de cada atajo. Si sigue vigente, conservar la justificación corta. Antes de retirar una decisión sensible de persistencia, orden, concurrencia, compatibilidad o redondeo, enlazar el canon o la prueba y acordar la excepción si procede.

### Cómo repetir las mediciones

Desde la raíz de la rama de auditoría, sustituir el commit por el que se desea inspeccionar. El [script](Resultados/fase6/medir.mjs) lee objetos Git y emite CSV sin modificar archivos.

```sh
node Docs/Auditoria/Resultados/fase6/medir.mjs 3f584410
node Docs/Auditoria/Resultados/fase6/medir.mjs 3f584410 --atajos
node Docs/Auditoria/Resultados/fase6/medir.mjs 3f584410 --coincidencias
```

Se cuentan archivos .rs versionados bajo crates y líneas cuyo primer texto es //, sin comentarios al final de código ni bloques. Rustdoc y cercas de ejemplos son subconjuntos. src incluye pruebas internas. Separarlas por módulo antes de editar. El detector textual compara nombre y cuerpo de al menos 45 y hasta 5000 caracteres con firma en una línea y cierre a la misma sangría. No resuelve tipos, macros o alias. Los resultados son pistas para revisión manual. Los CSV de recuento son fotos por commit, no sustituyen al registro de decisiones.

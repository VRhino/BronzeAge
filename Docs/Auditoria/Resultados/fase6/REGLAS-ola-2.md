# Fase 6 · Ola 2 · Reglas comunes de los agentes

Motor Rust de BronzeAge. Trabajas en UNA línea, en tu propia copia de trabajo, creada desde `origin/claude/fase6-ola2-1797893000` en la rama `ola2/<línea>`. El orquestador integra, sube las versiones, pasa el lint y la suite. El material está en la rama `origin/claude/fase6-ola2-material` (se lee con `git show`).

Lo ya hecho en la base: los comentarios se quitaron todos con un script que demuestra que el código es idéntico a main; quedan los `shortcut:` y seis invariantes. El catálogo de rechazos (`Docs/Coordinacion/07`) se escribe a mano.

## Para todos

- Lee antes `CLAUDE.md`, `.claude/skills/ponytail/SKILL.md` (nivel full) y `Docs/Coordinacion/09_Lint_Propio.md`.
- **Sin cambio de comportamiento**: reglas, contrato, formato de la foto, orden de los hechos, redondeos y hash del estado iguales. Si encuentras un fallo real, NO lo arregles: va al informe con un caso concreto.
- **Ni un comentario nuevo.** Solo vale `// shortcut: <límite>, <cuándo mejorarlo>` (una coma detrás del límite, en una línea). Tampoco `#[allow(...)]` nuevos para callar un aviso.
- Solo tocas los ficheros de tu línea. Lo que pida otra línea, al informe.
- **No subas versiones** ni toques `lint-base.json`, `Cargo.lock` ni `proto/`: lo hace el orquestador.
- No uses `git stash`, `cargo clean` fuera de tu copia, `git push`, rebase ni cambio de rama. No lances la suite ni `cargo test --workspace`.
- Un commit por tema, mensaje `F6 ola 2 <línea>: <qué cambia>`, terminado con las líneas de autoría que te dé el orquestador. `git diff --check` limpio.

## Líneas de código (c1 a c7)

| Línea | Ficheros |
|---|---|
| c1 | crates asentamiento, tecnologia, comercio |
| c2 | crates militar, mercenarios, objetos, politica, combate |
| c3 | crates mundo, rutas, base, territorio, trazado, encuentros, vision |
| c4 | `crates/nucleo/src/nucleo/**` y `crates/nucleo/src/nucleo.rs` si existe |
| c5 | el resto de `crates/nucleo/src/**` y `crates/nucleo/examples/**` |
| c6 | `crates/nucleo/tests/**` |
| c7 | crates acceso, servidor, servicio, lanzador, persistencia, cola, contrato, informe, batch |

En `lint-base.json`, `clippy.<sistema>.cuentas`, están las cuentas por fichero. Saca los avisos con `cargo clippy -p <crate> --all-targets --message-format short` y los `-W` que usa `scripts/lint.mjs`. Un commit por regla y en este orden:

1. **12-clippy.** Arregla todos los avisos. Si el arreglo que propone Clippy empeora la lectura, explícalo en el informe y déjalo.
2. **13-resultado-tirado** (`let _ =` sobre un `Result`). Mira caso por caso:
   - si el fallo importa (se pierde un dato, un mensaje o un cierre), propágalo o avisa como ya hace ese fichero; si eso cambia el comportamiento, NO lo hagas y va al informe;
   - si no importa (receptor cerrado, `write!` a un `String`), usa la forma que no lo tira: `push_str`/`format!`, `.ok();` o una función que no devuelva `Result`.
3. **15-determinismo.** Un `HashMap`/`HashSet` que se RECORRE en un crate con estado pasa a `BTreeMap`/`BTreeSet`, con una prueba si el orden podía llegar al resultado (y entonces cuéntalo: era un fallo). Uno que solo se consulta por clave pasa también a `BTree*` si no está en un camino caliente; si lo está, se queda y se anota en el informe con el motivo o la medida. `SystemTime::now` solo en el borde (servidor, acceso, lanzador), nunca en el estado.
4. **14-conversion** (`as` que trunca o pierde el signo). **No es una limpieza mecánica: el objetivo no es llegar a cero.**
   - Arregla donde salga mejor código: tipo correcto en origen, `From`/`into()`, `unsigned_abs`, `try_from` donde el valor viene de fuera (contrato, foto, fichero, red) y hoy se truncaría en silencio.
   - Si el valor está acotado y el arreglo solo añade `try_from(...).unwrap()` o ruido, déjalo: la base del lint ya impide que crezca.
   - Nunca cambies un redondeo ni metas un `unwrap`/`expect` alcanzable desde una orden o un mensaje.
   - Si un truncamiento es alcanzable de verdad y arreglarlo cambia lo que responde el motor, al informe como fallo.

**Solo c3, primero que nada, DT-20 opción B (decidida por el autor).** Un solo dueño de la rejilla en `mundo`: un tipo propio dentro de un `Arc` con los bits de «se pisa», el coste, el índice de vados y el tamaño. `Mundo::transitable_en`, `coste_en`, `en_vado` y `pisable_en` delegan en él; `rutas::Transitable` se queda con el `Arc` y con `libre` y `coste_recto`, sin copia propia. `Rutas::desde_mundo(&m)` y el resto de la API quedan igual. `coste_recto` sigue muestreando igual. Criterio: las pruebas de `rutas` y `mundo` en verde sin tocar lo que comprueban, y las mismas rutas exactas que en la base sobre el mundo acordado (prueba o medición `#[ignore = "mide: ..."]` que ya existe: `coste_de_la_rejilla`). Commit aparte.

Pruebas: `cargo test -p <tus crates>`; c1 a c3 pasan además `cargo test -p nucleo` al final si cambian una firma pública; c4 y c5, `cargo test -p nucleo`; c6, los ficheros que toquen. El mundo acordado tiene que estar en `generador/salida/mundo/` o las pruebas se omiten en silencio.

## Líneas de documentos (d1 a d5)

Tu material es `material/<línea>.md` (d3 y d4 van en dos partes, `a` y `b`, un agente cada una): los comentarios de producción que contaban una decisión, una fecha, un redondeo, un orden, una fórmula o un formato, con su fichero y su línea en main `a6eb2b97` (`git show a6eb2b97:<fichero>` para verlos en su sitio). **Tu trabajo es que ninguna decisión vigente se pierda.** No tocas código.

| Línea | Crates | Documentos de destino |
|---|---|---|
| d1 | asentamiento, tecnologia, comercio, trazado | Economia_Construccion, Tecnologia_Aedas, Comercio_Caravanas, Murallas, Orden_Publico |
| d2 | militar, mercenarios, politica, combate, objetos | Heroe_Y_Tropa, Mercenarios_Por_Contrato, Diplomacia_Facciones, Batalla_Unity_Ciclo, Combate, Objetos |
| d3 | `nucleo/src/nucleo/**` | el documento de Mechanics de cada sistema, Reloj_Y_Eventos, Proyecciones_Y_Autorizacion |
| d4 | resto de nucleo, servidor, servicio, persistencia, acceso, lanzador, cola, contrato | Arquitectura/13, Coordinacion/05 y 08, Proyecciones_Y_Autorizacion y el nuevo `Docs/Arquitectura/Formato_De_Foto.md` |
| d5 | mundo, rutas, territorio, vision, encuentros, base, batch, informe | Generacion_Del_Mundo, Movimiento_Ejercitos, Niebla o Vision, Reloj_Y_Eventos, Coordinacion/06 |

1. Para cada bloque, busca la decisión en `Docs/` (por comportamiento y por cifra, no solo por palabras).
2. Si ya está, nada. Si falta y **sigue siendo verdad en el código de hoy** (míralo), añádela en su sección, en una frase, con la fecha si la tenía. Si el comentario contradice el documento, manda lo que hace el código; si no está claro cuál vale, al informe como duda, sin tocar.
3. No copies explicaciones de implementación, historia de versiones ni justificaciones. Una regla de juego sí; «se hace así porque antes…» no.
4. `Docs/Game/` solo si contradice a Mechanics. Nunca toques los bloques `<!-- parametros:... -->` ni `<!-- eventos -->`: el código los lee. Nada en `Docs/Auditoria/`.
5. d4, parte de los códecs: escribe `Formato_De_Foto.md` con el formato **vigente** de cada códec (campos y tipos en orden), sin historial, y enlázalo desde Arquitectura/13 §6. El historial de formatos ya está allí.
6. Al acabar, `cargo test -p nucleo --test catalogo` y las pruebas de los crates que leen los documentos que hayas tocado (`git grep include_str`).

## Informe final (en español, breve)

1. Qué has hecho, por regla o por documento, con cifras (avisos antes y después, o decisiones revisadas, ya escritas y añadidas).
2. Fallos reales encontrados y dudas, cada uno con su caso concreto y su fichero.
3. Lo que se queda y por qué.
4. Commits (hash y título) y el resultado de las pruebas.

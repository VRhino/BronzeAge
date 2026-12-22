# Fase 7 · Validación integral · Reglas comunes de los agentes

Motor Rust de BronzeAge. Trabajas en UNA línea, en tu propia copia de trabajo (worktree) creada desde `origin/main` en la rama `fase7/<línea>`. El orquestador revisa, integra, sube versiones, pasa lint y suite y abre la PR. Este documento y `referencia.csv` están en la rama `origin/claude/fase7-material` (se leen con `git show`). La auditoría está en `origin/auditoria/pruebas` (también con `git show` o con un worktree aparte, solo lectura).

## Para todos

- Lee antes `CLAUDE.md`, `.claude/skills/ponytail/SKILL.md` (nivel full), `Docs/Coordinacion/09_Lint_Propio.md` y, de la auditoría, `Docs/Auditoria/Decisiones.md` y las filas de tus casos en `Resultados/fase6/inventario.csv`.
- **Esto valida, no arregla.** Si encuentras un fallo real de producción, NO lo corrijas: al informe, con un caso concreto (entrada, resultado de hoy, resultado esperado y por qué), y con una prueba que lo reproduzca escrita en el informe, no en un commit. La única línea que toca producción es `clippy`.
- No des por fallo lo que el autor ya decidió conservar (`Conservar` en el inventario, o en `Decisiones.md`). Si dudas de cuál es la regla, mandan `Docs/Mechanics/` y luego el código, y va al informe como duda.
- **Ni un comentario nuevo.** Solo vale `// shortcut: <límite>, <cuándo mejorarlo>`. Tampoco `#[allow(...)]`.
- No subas versiones ni toques `lint-base.json`, `Cargo.lock`, `proto/` ni `Docs/Auditoria/`.
- No uses `git stash`, `git push`, rebase ni cambio de rama. No lances la suite ni `cargo test --workspace`. Solo `cargo test -p <tus crates>`.
- El mundo acordado (`generador/salida/mundo/mundo-c52c4bc4*.bin`) tiene que estar en tu copia: sin él las pruebas del mundo real se omiten en silencio.
- Para solo los procesos que abras tú. No toques las partidas de Víctor, ni sus puertos (3999, 4000, 5173, 5174, 5176, 7878, 8790), ni su copia principal.
- Un commit por crate o por tema: `F7 <línea>: <qué>`, con las líneas de autoría que te dé el orquestador. `git diff --check` limpio.

## Líneas

### r1, r2 y r3 · Las pruebas de la auditoría

La fase 4 congeló 3.426 pruebas (3.056 originales y 370 añadidas). `referencia.csv` lista las que en main no están igual y en verde: `movida` (hay otra con el mismo nombre en otro sitio) o `ausente`. El código de las añadidas está en `origin/auditoria/pruebas`.

| Línea | Crates |
|---|---|
| r1 | base, mundo, rutas, territorio, trazado, vision, encuentros |
| r2 | nucleo, contrato, servidor, servicio, lanzador, acceso, persistencia, batch, informe |
| r3 | asentamiento, tecnologia, comercio, militar, mercenarios, objetos, politica, combate, cola |

Cada fila de tus crates acaba con UN veredicto:

1. **cubierta**: main ya comprueba lo mismo. Nombra la prueba de main y léela para confirmarlo; no vale que se parezca el nombre.
2. **traer**: sigue siendo cierta, pasa en main y nada la cubre. Cópiala al fichero de pruebas que ya use ese crate, adaptada a las API de hoy, y comprueba que falla si se rompe la regla. No crees ayudas nuevas si el crate ya las tiene. No traigas pruebas que solo fijan un detalle interno, un mensaje o algo imposible en el juego: eso es `descartar`, con motivo.
3. **conservar**: falla en main porque el autor decidió dejar ese comportamiento. Cita el caso del inventario o la decisión.
4. **descartar**: la regla cambió, comprueba algo que ya no existe o no vale la pena. Una línea de motivo.
5. **FALLO**: falla en main y nadie decidió dejarlo así. Al informe, con el caso completo.

Las `original` ausentes necesitan además la PR que las quitó o cambió (`git log -S`). Entrega `Fase7/<línea>.csv` (crate;binario;prueba;veredicto;evidencia) en la carpeta de informes, no en git, y las cuentas por veredicto. Cada fila de la referencia aparece una vez.

### a1 y a2 · Los 40 casos sin texto

De ENC-15 a 22, VIS-04 a 26 y TRA-24 a 32 solo quedan el número y la gravedad: el texto se perdió. No intentes adivinarlo. Se revisa el crate entero de nuevo.

- **a1**: `encuentros` y `vision`, con sus consumidores en nucleo (`lugar`, `viaje`, `proyeccion`, `sesiones/ambitos`).
- **a2**: `trazado`, con sus consumidores (`urbanismo`, `asentamiento`, el SVG de batch).

Lee cada función y busca: resultado malo, borde (vacío, cero, último, mismo instante, límite exacto del radio, borde del mundo), desborde alcanzable, orden que dependa del `HashMap`, desacuerdo con Mechanics, coste que crezca mal con 2.000 jugadores y prueba que falte en una regla delicada. Contrasta con ENC-01 a 14, VIS-01 a 03 y TRA-01 a 23 para no repetir. Cada hallazgo se confirma con una prueba que falla hoy. Sin caso concreto no hay hallazgo. Si falta la prueba de una regla que hoy se cumple, añádela.

### s · Simulaciones completas (BCH-13)

En release, con la semilla 42 y los días y cantidades por defecto: territorio, poblacion, comercio, militar, politica y tecnologia (`cargo run --release -p batch -- <sistema> --salida <dir>`).

1. Dos corridas de cada sistema en main, en procesos distintos. Compara todos los ficheros de salida. Lo único que puede variar son los tiempos medidos. Cualquier otra diferencia es un FALLO.
2. Una tercera con la semilla 7 (dos veces los sistemas que tarden menos de 10 min) para no depender de una sola semilla.
3. Las mismas seis en el motor de antes de la auditoría, `c3332d6a`, en otra copia. Tabla de métricas que cambian, y cada cambio explicado por una regla aprobada en la fase 5 (`Decisiones.md`, las PR 115 a 146). Lo que no se explique va al informe como duda.
4. Anomalías y semáforos: los que hoy salgan y antes no.
5. Guarda la huella final de cada corrida: el orquestador las compara con las de Linux.

Los procesos de batch de uno en uno o de dos en dos.

### p · Caídas y recuperación

Con el binario `servicio` en release, en una carpeta y un puerto propios, y con cuentas y actividad reales por su contrato (mira `crates/servicio/tests/servicio.rs` para el arranque y las llamadas):

1. Matar el proceso a la fuerza en medio de órdenes, 20 veces en momentos distintos. Al volver, ninguna orden confirmada se pierde y ninguna se aplica dos veces.
2. Registro cortado, con un byte cambiado, foto dañada, foto ausente, respaldo dañado y mundo equivocado: cada uno acaba como dicen PER-01 a 03, NUC-01, 02 y SVC-04.
3. Respaldo en caliente, restaurarlo en una carpeta vacía y seguir jugando desde ahí con la misma huella.
4. Dos servidores sobre la misma carpeta: el segundo no arranca y no toca nada.
5. Apagado normal con órdenes en la cola.
6. Reproducir el registro entero desde el principio da la misma huella que la foto.

Los guiones quedan en la carpeta de informes, no en git, salvo una prueba pequeña que falte de verdad.

### d · Las decisiones del autor

Cada acuerdo de `Decisiones.md`, `Consolidacion.md` y la tabla de decisiones de `Criba_de_Casos.md`: tabla con acuerdo, dónde está en el código (fichero y función), qué prueba lo vigila y dónde lo dice Mechanics. Cada fila es `cumplida`, `cumplida sin prueba`, `cumplida sin documentar`, `no cumplida` o `pendiente a propósito` (LAN-R2 y D-233 lo están). Repasa también los 55 `shortcut:` del código: los que ya no describan lo que hace el código o cuya condición ya se cumpla.

Puedes corregir en `Docs/Mechanics/` y `Docs/Game/` lo que contradiga al código, solo si la regla está decidida. Nunca los bloques `<!-- parametros:... -->` ni `<!-- eventos -->`.

### clippy · DT-34

Los restos que nombra DT-34 en `Docs/Auditoria/Deuda_Tecnica_Fase_6.md`: `pausar_consumo -> Result<bool, ()>`, la variante grande de `contrato::Envio`, la de `nucleo.rs`, las funciones con demasiados argumentos y `needless_update` en `orden!`. Sin cambio de comportamiento, ni de contrato, ni de foto. Si un arreglo empeora la lectura o toca muchos ficheros sin ganar nada, se deja y se explica. Pruebas de los crates tocados y `cargo test -p nucleo`.

### carga · 2.000 sesiones (SVC-07, RUT-22, NUC-24)

Va sola cuando las demás hayan acabado, sin otra cosa pesada en el PC. Se encarga aparte.

## Informe final de cada agente (en español, breve)

1. Qué se ha comprobado, con cifras.
2. FALLOS, de más a menos grave, cada uno con su caso concreto. Si no hay, dilo.
3. Dudas que tiene que decidir el autor, en lenguaje de juego, sin jerga.
4. Lo que no se pudo comprobar y por qué.
5. Commits (hash y título) y resultado de las pruebas.

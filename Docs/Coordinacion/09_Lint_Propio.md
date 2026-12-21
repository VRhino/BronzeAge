# 09. El lint propio

Reglas que convierten en comprobación automática los errores que encontró la auditoría de 2026 (fases 5 y 6) y las reglas de la casa, para que no se repitan ni se propaguen (decisión del autor, 2026-12-21). Lo lanza `node scripts/lint.mjs` y, antes de compilar, `node scripts/suite.mjs`: si algo empeora, la suite no arranca.

## Cómo funciona

- **Trinquete.** Lo que ya había al crearlo está contado en `lint-base.json` (por regla y por fichero o grupo). Falla solo lo que aparece nuevo o crece. Lo que se arregla se apunta con `node scripts/lint.mjs --bajar-base`, que nunca sube una cuenta. La fase 6 baja la base hacia cero.
- **Contra main.** Las reglas 1 y 5 comparan con `git merge-base HEAD origin/main` (cambios sin commit incluidos); las 7 y 11 solo avisan, y solo de lo que se toca.
- **Clippy.** Las reglas 12 a 15 salen de `cargo clippy --workspace --all-targets`, con `clippy.toml` para lo prohibido. Su base va por sistema (`linux`, `win32`), porque el código con `cfg(windows)` solo se compila en Windows. Sin base para el sistema, o con otra versión de Clippy, esas reglas solo avisan hasta que alguien revise y lance `node scripts/lint.mjs --rehacer-base` en esa máquina (reescribe las reglas propias y la base de Clippy de ese sistema: el cambio se ve en el diff de `lint-base.json`).
- **Producción y pruebas.** Cuentan como pruebas `tests/`, `benches/`, `examples/`, los `pruebas.rs` y lo que va tras `#[cfg(test)]`.

## Las reglas

| N.º | Regla | De dónde sale |
|---|---|---|
| 1 | Ningún fichero `.rs` gana líneas de comentario, salvo las `shortcut:` | Regla del autor del 2026-12-20; R43; comentarios añadidos en la fase 5 |
| 2 | Un `shortcut:` dice `shortcut: <límite>, <cuándo mejorarlo>` | `CLAUDE.md` (2026-11-27) |
| 3 | Sin historial en los comentarios (`BANnn`) | DT-16 |
| 4 | El formato de la foto (`b"BANnn"`) solo en `crates/nucleo/src/estado.rs`; el resto usa `nucleo::FORMATO` | DT-15, DT-17 |
| 5 | Si cambia el código de un crate (fuera de pruebas y comentarios), sube su versión en el mismo cambio; un cambio de `proto/` sube `contrato` | `CLAUDE.md` (2026-10-31) |
| 6 | Sin copias: una función libre con el mismo nombre en varios crates, el mismo cuerpo de función en varios sitios o la misma macro en varios ficheros | DT-08, DT-09, DT-10, DT-15, DT-21 |
| 7 | Aviso: una `pub fn` que solo usan las pruebas | DT-19, PER (#116) |
| 8 | Una prueba que no tiene el mundo no vuelve sin decir «se omite» (la suite lo detecta y lo cuenta) | QA-06, DT-01 |
| 9 | `#[ignore]` solo para medir: `#[ignore = "mide…"]` o `#[ignore = "medición…"]` | Pruebas ignoradas que nunca corrían (revisión del 20-12) |
| 10 | Una cola no es un `Vec` con `self.….remove(0)`: va en `VecDeque` | LAN-12, DT-06 |
| 11 | Aviso: un `Tipo::nombre` citado en Mechanics o Coordinación que no está en el código | Repaso de docs de la tanda 2 |
| 12 | Los avisos de Clippy por defecto y del compilador | El repo nunca pasaba Clippy |
| 13 | `clippy::let_underscore_must_use`: un resultado tirado sin mirarlo | PER-01 a 03, ACC-06 |
| 14 | `clippy::cast_possible_truncation` y `clippy::cast_sign_loss` en producción | MER-07, BASE-04 |
| 15 | Determinismo: `std::time::SystemTime::now` (en todo el motor) y `HashMap`/`HashSet` en producción de los crates que deciden el estado (todos salvo acceso, servidor, servicio, lanzador, batch, informe y contrato) | DT-10; hash del estado y mundo acordado |

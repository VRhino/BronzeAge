# F7 clippy · restos de DT-34

## Comprobado
- DT-34: arreglados 7 de los 8 avisos de Clippy propios que nombra. Sin cambio de comportamiento, contrato (`proto/`) ni foto. 10 ficheros, en el índice, sin commit (aviso del orquestador).
  - `pausar_consumo`: `Result<bool, ()>` pasa a `Option<bool>` (`None` = no es un bien de consumo).
  - `contrato::Envio::Parcial` y `Paso::Peticion` (nucleo.rs): variante grande con `Box`.
  - `apertura_de_intento` y `apertura_de_levantamiento` leen ellas de la plaza lo que antes les pasaba el llamante; `apertura_contra_rebeldes` recibe `&Ocupada`. `Ocupada` pasa a `pub(super)`.
  - `orden!` (pruebas): dos brazos en vez de `..Default::default()`.
- `cargo test --no-fail-fast -p nucleo -p asentamiento -p contrato`: 1862 pasan, 0 fallan, 19 ignoradas, 0 «se omite». Registro: `f7\tmp-clippy\clippy_pruebas.log`.
- `node scripts/lint.mjs` (compila todo el workspace con `--all-targets`): solo 3 errores, los de regla 5 por versiones sin subir (asentamiento 0.46.1, contrato 0.80.1, nucleo 0.127.2). Avisos de regla 7 en nucleo, de funciones que no he tocado.

## Se deja
- `cambiar_encargo` (encargos.rs, 8 argumentos): tiene un solo llamante y agrupar pide un struct o una tupla solo para callar el aviso, o repasar `p.comando` dentro con un `unreachable!`. Lee peor y no gana nada.
- No nombrados en DT-34: `enum_variant_names` en encargos.rs (`FalloAjeno`) y los tres `large_enum_variant` del código que genera prost (no cuentan en el lint).

## Lint propio (sin tocar lint-base.json)
Regla 12, base win32 (linux tiene las mismas cifras):

| Fichero | Base | Ahora |
|---|---|---|
| contrato/src/parcial.rs | 1 | 0 |
| asentamiento/src/obras.rs | 1 | 0 |
| nucleo/src/nucleo/batallas.rs | 3 | 0 |
| nucleo/src/nucleo.rs | 1 | 0 |
| nucleo/src/sesiones/ordenes/pruebas.rs | 1 | 0 |
| nucleo/src/nucleo/encargos.rs | 2 | 2 |

Total 9 → 2. Ninguna otra regla sube. Tras integrar: `node scripts/lint.mjs --bajar-base`.

## FALLOS
Ninguno.

## Dudas para el autor
Ninguna.

## Aparte
- `el_cliente_lento_se_descarta_sin_bloquear_el_mundo` (nucleo/tests/sesiones.rs:167) falló una vez en la primera pasada, con 9 agentes compilando. Pasó solo y en la segunda pasada completa. Parece sensible a la carga; no lo he investigado.
- Antes del aviso de la carpeta temporal compartida dejé un guion en `/tmp/c.py` (solo contaba avisos). El resultado está confirmado por `lint.mjs`.

## No comprobado
Suite completa y Linux (no me tocan).

## Commits pendientes (los hace el orquestador)
Ficheros de otra sesión con cambios míos, ya hechos antes del aviso: `crates/contrato/src/parcial.rs` y `crates/nucleo/src/nucleo.rs` (van juntos con sus llamantes: `sesiones/ambitos.rs` el primero).

`F7 clippy: restos de DT-34 (Option en pausar_consumo, Box en dos variantes, menos argumentos en las aperturas de batalla)`
- crates/asentamiento/src/obras.rs, crates/asentamiento/tests/ordenes.rs
- crates/contrato/src/parcial.rs
- crates/nucleo/src/nucleo.rs, nucleo/{batallas,construccion,levantamiento,rebeldes}.rs, sesiones/ambitos.rs, sesiones/ordenes/pruebas.rs

Versiones sugeridas (sin cambio de comportamiento, tercer número): asentamiento 0.46.2, contrato 0.80.2, nucleo 0.127.3.

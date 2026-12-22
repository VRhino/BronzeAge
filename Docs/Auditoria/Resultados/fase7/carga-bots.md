# Bots adaptados a main (4b667d77, contrato 0.80.1)

Copia: `f7\carga-bots`. Parche: `informes\carga-bots.patch` (contra BronceAgeBotsBrain a117fad; `git apply --check` pasa; finales LF). No incluye `Cargo.toml` (en la copia apunta `contrato` a `carga-main`); al aplicarlo, el motor al que apunte el repo real ha de ser ese main. No se sube la versión del crate de bots (0.5.0).

## Cambios

Rompían la compilación:
- Préstamo retirado: el campamento ya no pide ni repone préstamo; repone la leva propia mermada con `ReclutarEnCampamento` (1 oro por soldado). Si el servidor lo rechaza, el bot sale con lo que tiene mientras dura la espera (antes no salía sin la leva entera; ahora sin oro se quedaría parado).
- Reclutar en la plaza: las levas ahora son suyas, así que no cuentan como «escuadra propia» para frenar el reclutamiento por el ascenso (si contaran, ningún bot reclutaría hasta tener los pesants).
- `en_zona`: recorre todos los contornos con par-impar (prueba con hueco y segundo borde).
- `Almacen::aplicar` devuelve ahora `bool`: si rechaza una niebla, se vacía el almacén y se reconecta.

No la rompían, pero fallaban callados:
- `ElegirReceta.insumo` es ahora el producto: `vino|cerveza|aceite|aceiteSesamo` (antes uva, cebada…: `receta.desconocida`).
- El oro de reclutar va por `RECLUTAMIENTO_ORO_POR_BANDA`; la clave vieja ya no existe y el bot creía que era gratis.

## Pruebas
- `cargo check --all-targets`: limpio. `cargo test --lib`: 49 bien, 1 ignorada.
- `con_el_fondo_compra_la_caravana_y_funda` contra el servidor release de carga-main: pasa (copia en `tmp-carga`, puertos 4733-4734).
- Humo con `partida` (30 bots, 3 días de mundo, puerto 4731): 10 `ReclutarEnCampamento` aceptados, 0 rechazados, ninguna orden retirada. No es una medida.

No ejercitado contra servidor: recetas, reclutar en plaza y zona (en el humo no se fundó ninguna plaza). No se corrieron las demás pruebas de `tests/`.

## Pendiente (no tocado)
- Armería, fundición, curtiduría y gran fundición trabajan ahora **una sola receta** y el bot no la elige: se quedan con la de nacimiento (armería: arma de madera). Frenará bronce y tropas altas en partidas largas; no afecta a una prueba de carga corta.
- En el humo, `ComprarEnCampamento` dio `mercenarios.sin_oro` 251 veces (34 aceptadas): compra materiales del fondo con cualquier oro > 0. La lógica no cambia con este parche; suma ruido a la carga. También 51 `ruta.imposible` en `MarcharA`.
- Fiestas, `Desechar`, grupos y chat: el bot no los usa.

## Para 2.000 bots
- Servidor ya compilado: `f7\carga-datos\target\release\bronzeage-servidor.exe`; mundo c52c4bc4 en `f7\carga-datos\mundo`. Variables: `BRONZEAGE_DIRECCION=127.0.0.1:4730`, `BRONZEAGE_MUNDO`, `BRONZEAGE_DATOS` (carpeta nueva), `CODIGO_REGISTRO_BOTS`.
- Bots (`cargo run --release` en carga-bots): `BOTS_SERVIDOR=127.0.0.1:4730`, `BOTS_TOTAL=2000`, `BOTS_HORARIO=siempre`, `BOTS_DIAS_LLEGADA` cerca de 0, `BOTS_ALTAS_SIMULTANEAS=64` (por defecto 16), `BOTS_REGISTRO` en una carpeta de la medida. Sin `BOTS_TRAZA`.
- `BOTS_CADA_MS` (300000) es tiempo de mundo: sin acelerar el reloj cada bot piensa cada 5 min reales (≈7 pensadas/s en total, carga muy baja). Para cargar, bajarlo o acelerar el reloj, y decir cuál en la medida.
- El motor crea además mercenarios por cada humano (30 bots dieron 60 héroes): el mundo tendrá bastantes más de 2.000.
- Registro de bots nuevo para cada partida (con otro mundo se niega a arrancar).

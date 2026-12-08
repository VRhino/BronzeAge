# Medida de carga del motor

Implementado el 2026-11-05 (pedido del autor: ver el rendimiento en los playtest sin afectar a producción). El código
está en `crates/nucleo/src/sesiones/carga.rs`; los contadores de red, en `servidor::MetricasRed`.

## Qué mide

El motor tiene dos clases de hilo y cada una mide su propio trabajo: el **hilo principal** (el único que escribe el
mundo: aplica las órdenes y lo avanza) y los **repartidores** (cada uno con su réplica del núcleo y sus sesiones:
reparten deltas, vistas, etc.). Se mide en **ventanas de 10 s de pared**. Al cerrar cada ventana, el hilo principal
junta lo suyo con lo de todos los repartidores, escribe una línea `carga:` en el registro del servidor, la guarda como
la última (la que da `GET /v1/admin/carga`) y vuelve a cero.

Tiene dos niveles:

- **Lo básico.** Está encendido salvo que el servidor arranque con `BRONZEAGE_CARGA=0`. Cuesta un par de lecturas
  del reloj por mensaje de cada hilo y unos contadores atómicos por mensaje de red.
- **El detalle.** Está apagado hasta que la administración lo enciende en caliente. Añade el tiempo de cada fase,
  las órdenes por tipo, las órdenes rechazadas, las sesiones con el canal a medio llenar y una línea JSON por ventana en
  `<partida>/carga.jsonl` (junto a la carpeta `mundo/` de la partida).

Encender o apagar cualquiera de los dos empieza una ventana nueva. Con lo básico apagado no se mide nada y el
detalle tampoco corre.

## La línea del registro

```
carga: actor ocupado 42.5 % (repartidores 61.0 58.3 %; vistas 119.3 %); 180 órdenes en 10 s, p50 3.1 ms, p95 9.8 ms, p99 14.2 ms, la más lenta 22.4 ms; hasta 6 esperando en la fila; 120 sesiones, 118 con VISTA; red 85.3 KB/s
```

## Rutas de administración

Las dos piden un administrador, como el resto de `/v1/admin/`.

| Ruta | Cuerpo | Respuesta |
|---|---|---|
| `GET /v1/admin/carga` | ninguno | `{ activo, detalle, cada_s, ultima }` |
| `POST /v1/admin/carga` | `{ activo?, detalle? }`, booleanos | igual que el `GET`, ya con el cambio |

- `activo` es lo básico y `detalle` el detalle. `cada_s` es la duración de la ventana (10).
- `ultima` es la última ventana cerrada, o `null` si aún no se ha cerrado ninguna desde que arrancó o desde el último
  cambio.
- Un campo que no sea booleano da 400 `datos_invalidos`. Otro método da 405. Si el núcleo no contesta, 503.

## La ventana

```json
{
  "hasta_ms": 1762339200000,
  "segundos": 10.0,
  "actor_ocupado_pct": 42.5,
  "repartidores_ocupado_pct": [61.0, 58.3],
  "vistas_pct": 119.3,
  "muestreos_por_s": 4.3,
  "ordenes": 180,
  "ordenes_por_s": 18.0,
  "orden_ms": { "media": 3.6, "p50": 3.1, "p95": 9.8, "p99": 14.2, "max": 22.4 },
  "fila_maxima": 6,
  "sesiones": 120,
  "vistas": 118,
  "descartadas_por_canal_lleno": 0,
  "replicas_rehechas": 0,
  "red": {
    "mensajes_por_s": 512.0,
    "kb_por_s_crudos": 310.4,
    "kb_por_s_enviados": 85.3,
    "compresion": 0.275,
    "escrituras_lentas": 0,
    "tramas_recibidas_por_s": 20.1,
    "kb_por_s_recibidos": 1.2
  },
  "detalle": {
    "fases_ms": { "mundo": 120.0, "derechos y deltas": 40.0, "fuera del registro": 2.0, "vistas": 3120.0, "alijos": 80.0, "entregar": 15.0, "batallas": 0.5, "aplicar órdenes": 300.0, "repetir": 210.0 },
    "ordenes_por_tipo": [ { "tipo": "MarcharA", "n": 90, "media_ms": 4.1, "max_ms": 22.4, "total_ms": 369.0 } ],
    "canales_medio_llenos": 0,
    "rechazos": [ { "tipo": "MarcharA", "codigo": "orden.no_disponible", "n": 12 } ]
  }
}
```

| Campo | Qué es |
|---|---|
| `hasta_ms` | cuándo se cerró la ventana, en ms desde 1970 (pared) |
| `segundos` | lo que duró de verdad la ventana |
| `actor_ocupado_pct` | parte de la ventana en que el hilo principal estuvo trabajando (aplicar órdenes, avanzar el mundo, peticiones). Cerca de 100 es que no da abasto |
| `repartidores_ocupado_pct` | lo mismo de cada repartidor, por su índice (repartir, poner al día las `VISTA`, repetir en su réplica lo que aplicó el hilo principal). Cerca de 100 en uno es que ese no da abasto |
| `vistas_pct` | la parte de la ventana que se fue en poner al día las `VISTA` y los alijos del `HEROE`, sumando todos los repartidores: con varios puede pasar de 100, porque es trabajo total (incluido en el ocupado de cada repartidor) |
| `muestreos_por_s` | las veces por segundo que un repartidor puso al día las `VISTA` de sus sesiones (el máximo entre repartidores; cada uno muestrea en su propio instante dentro de los 250 ms, para no disputarse los núcleos): 4 por el muestreo de 250 ms con el reloj a ×1 (hasta el 2026-12-08, además una por cada cambio del mundo que no venía de una orden: con 2.000 bots eran 17) |
| `ordenes`, `ordenes_por_s` | las órdenes de jugador atendidas |
| `orden_ms` | lo que tardó cada orden, desde que el hilo principal la saca de su fila hasta que el repartidor de la sesión deposita su resultado (incluye la espera entre los dos hilos) |
| `fila_maxima` | cuántos mensajes llegó a haber esperando al hilo principal a la vez |
| `sesiones`, `vistas` | sesiones abiertas y cuántas tienen una `VISTA` abierta, sumando todos los repartidores |
| `descartadas_por_canal_lleno` | mensajes que no cupieron en el canal de una sesión (cliente que no lee) |
| `replicas_rehechas` | cuántas veces se rehízo la réplica de un repartidor en la ventana |
| `red.mensajes_por_s` | mensajes enviados a los clientes |
| `red.kb_por_s_crudos`, `red.kb_por_s_enviados`, `red.compresion` | bytes antes y después de comprimir, y su razón |
| `red.escrituras_lentas` | escrituras que no acabaron en `timeout_escritura`; la sesión se cierra por cliente lento |
| `red.tramas_recibidas_por_s`, `red.kb_por_s_recibidos` | lo que llega de los clientes |
| `detalle.fases_ms` | tiempo total de cada fase en la ventana: `mundo` (avanzar la simulación), las fases del reparto y `aplicar órdenes` (del hilo principal), y `repetir` (lo que tarda cada repartidor en repetir en su réplica lo que aplicó el hilo principal, sumado entre repartidores) |
| `detalle.ordenes_por_tipo` | las diez órdenes de más tiempo total, por el nombre de su cuerpo del contrato, juntando todos los repartidores |
| `detalle.canales_medio_llenos` | sesiones con el canal de salida a medio llenar o más (la suma de los máximos de cada repartidor) |
| `detalle.rechazos` | las veinte órdenes rechazadas más frecuentes, por tipo de orden y código del rechazo, con `n` |

## Cómo leerla

- `actor_ocupado_pct` cerca de 100: el hilo principal no da abasto (órdenes y mundo).
- Un valor de `repartidores_ocupado_pct` cerca de 100: ese repartidor no da abasto; sube `BRONZEAGE_REPARTIDORES`.
- Un repartidor muy ocupado con `vistas_pct` alto: el coste es el reparto de las `VISTA` (lo medido en el análisis de
  escalado del 2026-11-05).
- `orden_ms.p95` alto con `fila_maxima` alta: las órdenes esperan detrás de otro trabajo del hilo principal.
- `canales_medio_llenos` o `escrituras_lentas` por encima de cero: el cuello está en la red o en clientes lentos, no
  en el motor.

## El modo tráfico

Implementado el 2026-12-07 (pedido del autor: ver cada segundo de qué está hecho lo que el motor manda a los
clientes, para comprobar cada optimización con datos reales). El código está en `crates/servidor/src/trafico.rs`;
la pestaña «Tráfico» del AdminClient lo lee cada segundo.

Está **apagado** hasta que la administración lo enciende en caliente, y apagado cuesta una lectura atómica por
mensaje. Encendido, cada mensaje que sale por la sesión (`Emisor::encolar`, el único punto de salida) se desglosa
con `servidor::desglose` y se suma en contadores **acumulados**: solo crecen desde que se encendió, nunca vuelven a
cero solos. Quien lee guarda la lectura anterior y saca la diferencia, así que valen varios lectores a la vez y
cualquier ventana. Encenderlo estando apagado pone todo a cero y fija `desde_ms` (encenderlo otra vez estando encendido no
toca nada, para no borrar lo que mide otro lector); apagar lo deja quieto (se puede seguir leyendo).

De cada clave se cuentan mensajes, bytes en crudo (antes de comprimir) y bytes enviados (lo que salió, con zstd si
la trama se comprimió). Una trama comprimida no se puede partir: sus bytes enviados se reparten entre sus partes en
proporción a sus bytes crudos.

Lo que se sabe de cada cuenta (su rol, su héroe y si está conectada) se apunta siempre, al conectar y al
desconectar, para que al encenderlo ya se sepa quién hay. El héroe es el de su última `Bienvenida`: el jugador que
crea su héroe sin reconectar sale sin héroe hasta que reconecta.

### Rutas

Piden un administrador, como el resto de `/v1/admin/`. Las atiende el servicio leyendo `MetricasRed` directamente,
sin pasar por el actor del núcleo.

| Ruta | Cuerpo | Respuesta |
|---|---|---|
| `GET /v1/admin/trafico` | ninguno | los acumulados (abajo) |
| `POST /v1/admin/trafico` | `{ activo }`, booleano | igual que el `GET`, ya con el cambio |

Un `activo` que no sea booleano da 400 `datos_invalidos`; otro método, 405.

### La respuesta

```json
{
  "activo": true, "desde_ms": 1765130000000, "ahora_ms": 1765130060000,
  "total": { "mensajes": 51200, "crudo": 18400000, "enviado": 5100000 },
  "por_mensaje": [ { "tipo": "Delta", "mensajes": 50000, "crudo": 18000000, "enviado": 5000000 } ],
  "por_ambito": [ { "ambito": "VISTA", "forma": "delta", "mensajes": 48000, "crudo": 17000000, "enviado": 4700000 } ],
  "por_entidad": [ { "ambito": "VISTA", "forma": "delta", "entidad": "EJERCITO", "n": 210000, "quitas": 3000, "mensajes": 47000, "crudo": 9000000, "enviado": 2500000 } ],
  "extras": [
    { "ambito": "VISTA", "forma": "delta", "parte": "niebla", "mensajes": 46000, "crudo": 6000000, "enviado": 1700000 },
    { "ambito": null, "forma": null, "parte": "nombres", "mensajes": 900, "crudo": 40000, "enviado": 12000 }
  ],
  "por_campo": [ { "ambito": "FACCION", "forma": "delta", "entidad": "ASENTAMIENTO", "campo": "almacen", "mensajes": 3000, "crudo": 700000, "enviado": 350000 } ],
  "jugadores": [
    { "cuenta": "victor", "rol": "humano", "heroe_id": "heroe-7", "conectada": true, "mensajes": 260, "crudo": 90000, "enviado": 25000,
      "por_ambito": { "VISTA": { "mensajes": 240, "crudo": 85000, "enviado": 23000 }, "otros": { "mensajes": 20, "crudo": 5000, "enviado": 2000 } } }
  ]
}
```

| Campo | Qué es |
|---|---|
| `activo`, `desde_ms`, `ahora_ms` | si cuenta, desde cuándo acumula (0: nunca se encendió) y cuándo se leyó, en ms desde 1970 (pared) |
| `total` | todo lo que salió hacia los clientes |
| `por_mensaje` | por el `case` del cuerpo: `Bienvenida`, `Foto`, `Delta`, `ResultadoOrden`, `Pong`, `Revocado`, `Aviso`, `Error`, `Batalla`, `Cronica` |
| `por_ambito` | las `Foto` (`forma: foto`) y `Delta` (`forma: delta`) de cada ámbito (`HEROE`, `FACCION`, `ASENTAMIENTO`, `CAMPAMENTO`, `VISTA`, `BATALLA`, `ADMIN`) |
| `por_entidad` | dentro de cada ámbito y forma, cada clase de entidad (`TipoEntidad`): en una `Foto`, el tamaño de cada `Entidad`; en una `Delta`, el de cada `Cambio`. `n` es cuántas entidades o cambios, `quitas` cuántos `QUITA`, `mensajes` en cuántos mensajes salió |
| `extras` | dentro de cada ámbito y forma: `niebla`, `eventos` y `resto` (la cabecera, el ámbito, las versiones y las marcas de campo y longitud de cada parte). Aparte, `nombres`: los `nombres_heroes` que la sesión añade al final de los mensajes |
| `por_campo` | dentro de cada ámbito, forma y clase de entidad, cada campo de primer nivel de la entidad con su nombre del `proto/` (2026-12-07, para repartir los datos por ventana del cliente): sus bytes con su marca y su longitud, `mensajes` en cuántos mensajes viajó. Por clase, los campos suman la entidad sin su envoltorio (`contrato::campos`) |
| `jugadores` | por cuenta, acumulado aunque reconecte: `rol` (`humano` = cliente Unity o TS, `bot`, `admin` o `batalla`), su héroe, si está conectada, el total y su reparto por ámbito (lo que no es de un ámbito, en `otros`) |

Las partes de un mensaje suman sus bytes: por ámbito y forma, `por_entidad` + `extras` = `por_ambito`; y
`total` = `por_mensaje` sumado = `jugadores` sumado + lo que salió antes de identificar la cuenta (errores del
saludo).

### Cómo leerlo

- Pide dos lecturas y divide la diferencia por la de `ahora_ms`: eso es el ritmo por segundo de esa ventana.
- `enviado / crudo` es la compresión. Una parte que pesa mucho en crudo y poco en enviado se comprime bien; para
  ahorrar red, mira `enviado`.
- Para comparar un cambio, graba la misma ventana antes y después (la pestaña «Tráfico» tiene «Grabar», que da las
  medias en JSON).
- El banco `crates/nucleo/tests/carga.rs` imprime el mismo desglose (con la misma función) en su escenario fijo de
  500 sesiones, sin red. Desde el 2026-12-08 tiene además `entrar_y_salir_de_campamentos_con_muchas_sesiones`: lo
  que le cuesta al actor que un jugador salga de su campamento y vuelva a entrar con 200 jugadores en 10
  campamentos, 200 en uno y 1.000 en 10
  (`cargo test --release -p nucleo --test carga entrar_y_salir -- --ignored --nocapture`).
- Para medir sin la página: `BRONZEAGE_NICK=<admin> BRONZEAGE_CLAVE=<clave> node scripts/medir-trafico.mjs [servidor] [segundos] [salida.json]`
  lee cada segundo durante N segundos (120 por defecto) y escribe las medias por segundo de todo, el reparto por bot
  y la serie de cada segundo. Las medidas se guardan fuera de git, en `target/medidas-trafico/`.

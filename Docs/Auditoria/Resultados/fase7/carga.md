# Fase 7, línea carga: 2.000 bots contra el servidor en Windows

Medido el 2026-12-22 en el PC de Víctor (16 hilos, 63 GB). Servidor y bots corrieron en la misma máquina, en release, con el puerto 127.0.0.1:4730 y el mundo acordado c52c4bc4. Había 4 repartidores y el reloj iba a ×1. El detalle de `/v1/admin/carga` estaba encendido y las ventanas eran de 10 s.

- **Servidores.**
  - 8e907ab6 (servidor 0.18.2, núcleo 0.128.0): la punta de claude/fase7-1797906114.
  - 42940521 (núcleo 0.128.1): primer arreglo del atasco.
  - 9f64128e (servidor 0.19.0, núcleo 0.129.0): la cabeza de claude/fase7-atasco-1797928593.
- **Bots.** Uso la copia aparte `f7\carga-bots`, que es BotsBrain a117fad con `contrato` de la rama. Le añadí una sola cosa, `BOTS_RAMPA_S`, que reparte en el tiempo la vuelta de los bots ya dados de alta. Corren en dos procesos: uno de 1.946 bots (semilla 1) y otro de 54 (semilla 2). Ver «Altas».
- **Herramientas** (en `carga/`):
  - `medir.py` lee la ventana cada 10 s y la CPU y RSS de los procesos.
  - `resumir.py` resume una corrida y la pasa a csv.
  - `porminuto.py` resume por minuto.
  - `pilas.py` saca pilas con DbgHelp y la PDB del servidor; es un muestreador propio, porque la herramienta del 08-12 no apareció.
  - `rafaga.py` lanza las ráfagas de altas.
  - `ciclo.sh` hace el régimen y luego las tres vueltas seguidas.
  - `leer-cola` está fuera de git: abre una copia de la partida y cuenta las citas de la cola.
- **Configuración del 08-12.** No dejó su configuración de bots, solo `paso7-rep4-2000.json`. Uso `BOTS_CADA_MS=300000`, el de por defecto.

## Resumen

1. **Fallo grave: el atasco al volver a entrar.**
   - **Qué pasa.** Con 8e907ab6, si los 2.000 bots se van y vuelven de golpe sobre un servidor que ya va atrasado, el servidor se hunde y no se recupera solo:
     - las órdenes tardan 20-80 s de p50 y hasta 212 s;
     - la fila del principal se llena (1.025);
     - se rehacen réplicas sin parar (hasta 50 por minuto);
     - el RSS sube de 2,2 a 6,8-8,1 GB;
     - las sesiones oscilan entre 30 y 2.000 porque los bots se caen por tiempo.
   - **Arreglo.** 9f64128e lo resuelve. Con la misma prueba (tres vueltas seguidas a los 60 s), el RSS no pasa de 3,6 GB, las réplicas rehechas se quedan en 12-15 por minuto y se recupera en ~1 min.
2. **Régimen con 2.000.** El servidor va holgado.
   - Escenario 1 (8e907ab6, 300000): actor 5,4 %, repartidores ~31 %, p95 49 ms.
   - Escenario 2 (9f64128e, 60000): actor 5,2 %, repartidores ~13 %, p95 14 ms.
   - El límite no es el proceso de bots, que va al 120 % de CPU de 1.600.
3. **Comparación con el 08-12.** Hoy hay 5-6 veces más órdenes por segundo (34-41 frente a 6,6) y unas 8 veces más red por sesión. Por orden, el actor cuesta menos que entonces (1,3-1,6 ms frente a 4,4). Por sesión, los repartidores cuestan 3-7 veces más. Ver la tabla.
4. **SVC-07.** `GET /v1/admin/partida` tarda 1-34 ms y un respaldo 235-250 ms. Con el respaldo, el p95 de su ventana va de 51 a 103 ms, cuando la mediana de las demás ventanas es 57 ms, y el máximo de 234 a 307 ms. Frenan poco.
5. **NUC-24.** No se puede medir con esta carga. Los bots no contratan héroes mercenarios (`ComprarEnCampamento` solo compra tropa), y en la cola del mundo hay 0 citas de contrato en las cuatro partidas leídas.
6. **Apagado y arranque.**
   - Apagado limpio con 2.018 sesiones dentro: 2,2 s (8e907ab6). Con 1.721 dentro: 1,5 s (9f64128e).
   - Rearranque: escucha en 0,7-0,8 s, en la misma versión (642123 y 650327).
   - Ojo: el Ctrl+C por consola no le llegó al primer servidor y lo tuve que matar; recuperó bien la copia, con arranque en ~11 s. Después lo apagué escribiendo `parar` en su entrada.
7. **Altas.**
   - En la primera rampa (8e907ab6, partida vacía, 64 altas a la vez), 74 de 2.000 bots no nacieron. El servidor les cortó la conexión HTTP de `/v1/registro` (25) y `/v1/sesiones` (45) con el error 10053.
   - Con un guion suelto (300 altas y sus sesiones, 64 a la vez) no se pierde ninguna. Lo probé tres veces contra un servidor vacío, con 8e907ab6 y con 9f64128e, y tres veces contra 9f64128e con ~1.700 sesiones dentro: p95 0,17-0,20 s.
   - El registro de los bots no lleva hora, así que no sé cuándo cayó cada uno ni si fue en ráfaga. Los bots también se desconectan con 10053 «al pensar»: 283-317 por vuelta. Apunta al lado de los bots (un solo proceso con 2.000 conexiones), no al servidor.
8. **Fotos y registro.**
   - `foto_ahora()` (60086c8b), sobre una copia de la partida de los 2.000: mediana 39,4 ms, máximo 42,4 ms en 10 llamadas.
   - Las `foto-*.zst` pesan 1,40-1,48 MB.
   - El registro escribe ~29 entradas/s en régimen (de 143.242 a 153.242 en 347 s) y ~15,5 entradas/s durante el hundimiento.

## Escenario 1: régimen a 300000 (8e907ab6), 10 min

Son 61 ventanas, de 09:04 a 09:14, con 1.868-2.016 sesiones (media 1.958). Está en `carga/esc1.csv` y en `carga/esc1-resumen.txt`.

| Medida | Hoy | 08-12 |
|---|---|---|
| actor | 5,4 % (máx 6,5) | 2,9 % |
| repartidores | 31,0-31,4 % (máx 40,8) | 4,5-4,9 % |
| vistas | 61 % | 8,7 % |
| órdenes/s | 40,9 (32-52) | 6,6 |
| orden p50 / p95 / p99 / máx | 4,5 / 49 / 119 / 313 ms | 2,5 / 13,2 / 30,5 / 114 ms |
| fila máxima | 10 (máx 23) | 2,9 (máx 5) |
| red | 1.612 KB/s, 6.279 mensajes/s | 186 KB/s, 997 mensajes/s |
| CPU servidor | 234 % | 92 % |
| RSS servidor | 2.272 MB (2.220-2.373) | 1.355 MB |
| descartes / réplicas rehechas | 66 / 0 | 0 / 0 |

Fases (ms por segundo de pared): vistas 596, repetir 180, derechos y deltas 96, fuera del registro 51, entregar 22, aplicar órdenes 21, alijos 16, mundo 14.

Órdenes por tipo, con el número, la media y el máximo en ms. Son cuentas por abajo: cada ventana solo guarda las diez de más tiempo.
- MarcharA: 10.041, 10,6, 313.
- SalirDelCampamento: 3.946, 13,6, 234.
- EntrarEnCampamento: 3.874, 13,8, 227.
- VaciarCarro: 2.070, 9,8, 301.
- UnirseEnCampo: 1.938, 14,0, 277.
- SepararseDelEjercito: 1.817, 12,2, 254.

Rechazos: 673 de 24.968 órdenes. Los más frecuentes:
- `MarcharA ruta.imposible`: 497.
- `ComprarEnCampamento mercenarios.sin_stock`: 77.
- `UnirseEnCampo columna.lejos`: 61.

La CPU de los bots de esta corrida no vale: solo se midió uno de los dos procesos. En las demás corridas va al 115-140 % y ocupa ~6 GB.

## Escenario 2: ritmo 5 veces mayor (BOTS_CADA_MS=60000, 9f64128e), 10 min

Entraron con 2 min de rampa y medí desde los 5 min. Son 48 ventanas, con 1.528-1.721 sesiones (media 1.693). Está en `carga/esc2.csv` y en `carga/esc2-resumen.txt`.

- **Carga:** actor 5,2 % (máx 15), repartidores 12-13 % (máx 16), vistas 18 %, 33,8 órdenes/s.
- **Órdenes:** p50 2,2 ms, p95 13,9 ms, p99 41 ms, máx 227 ms; fila 9 (máx 52); descartes 4; 0 réplicas rehechas.
- **Red:** 1.143 KB/s y 4.983 mensajes/s.
- **Procesos:** el servidor va al 169 % de CPU con 1.940 MB de RSS, sin crecer. Los bots van al 119 % de CPU con 5,8 GB.
- **Fases (ms/s):** vistas 169, repetir 126, derechos y deltas 45, fuera del registro 33, aplicar órdenes 26, mundo 12,5.
- **Órdenes por tipo** (número, media y máximo en ms):
  - MarcharA: 7.406, 3,8, 227.
  - EntrarEnCampamento: 2.414, 4,5, 82.
  - SalirDelCampamento: 2.249, 5,1, 102.
  - VaciarCarro: 1.571, 2,0, 77.
- **Rechazos:** 442 de 16.241. `MarcharA ruta.imposible` 317, `ComprarEnCampamento mercenarios.sin_stock` 102.

Bajar BOTS_CADA_MS a la quinta parte no sube las órdenes por segundo: hay menos que en el escenario 1, que pilló el arranque de la partida. Así que el ritmo lo marca el juego (marchas, campamentos), no el plazo de pensar. El límite no es el proceso de bots. El ritmo no bajó por sí solo a 7-11 órdenes/s en ninguna corrida, así que no hay medida a ese ritmo.

## Coste por orden y por sesión, frente al 08-12

| | 08-12 | Escenario 1 | Escenario 2 |
|---|---|---|---|
| sesiones | 2.001 | 1.958 | 1.693 |
| órdenes/s | 6,6 | 40,9 | 33,4 |
| actor, ms por orden | 4,39 | 1,33 | 1,60 |
| repartidores, ms/s por sesión | 0,094 | 0,638 | 0,321 |
| vistas, ms/s por sesión | 0,043 | 0,313 | 0,114 |
| red, KB/s por sesión | 0,093 | 0,824 | 0,682 |

El actor cuesta menos por orden que el 08-12. Lo que sube es el reparto por sesión: hay más órdenes y más cambios que repartir, y la mayor parte está en las vistas.

## El atasco al volver a entrar

### Cómo apareció

Pasó en la partida de la medida (8e907ab6, `carga-datos-147`). Tras una hora en marcha, paré los 2.000 bots de golpe y los volví a lanzar al momento, con BOTS_CADA_MS=60000. Hay 51 ventanas en `carga/reconexion.jsonl` y `reconexion.csv`, y las pilas en `carga/pilas-atasco.txt`.

- **Sesiones.** Suben a ~1.750 en 2 min (10-15 por segundo). Los bots caen por tiempo y bajan a 50-200. Vuelven a ~1.460 y caen otra vez.
- **Medias.** Actor 42 % (máx 98). Repartidores 126-138 % (máx 410, por rayon). Vistas 115 %. 16 órdenes/s.
- **Órdenes.** p50 24 s, p95 50 s, máx 148 s. Fila máxima 1.025.
- **Pérdidas.** Descartes 3.082, réplicas rehechas 196, escrituras lentas 9, `canales_medio_llenos` 0.
- **Memoria.** El RSS va de 2,2 a 7,4 GB.
- **Fases (ms/s).** Vistas 1.116, repetir 357, mundo 173 (de ~0,4 a ~3 s por ventana), derechos y deltas 40.
- **Al parar los bots.** Con 0 sesiones, el servidor siguió minutos con el actor al 23 % y órdenes de 18 s en la fila.

Pilas de los repartidores durante el atasco (30 s, 521 muestras en las que corrían). Inclusivas:
- `Mesa::sincronizar` 48 %, `ambitos::reanudable` 32 %, `Mesa::repartir` 28 %.
- `collect` de Perspectiva/Vista (rayon) 15 %, `Mesa::avanzar` 14 % (12 % propio), `ambitos::foto` 13 %.
- `proyeccion::propios::proyectar` 11 %, `interior::campamento` 10 %, `CampamentoVisto::de` 9 %, `campamento_por_dentro` 9 %.
- `urbanismo::planta_de_campamento` 8 %, `mpsc find_block` de Encargo 7 %, `Mesa::reconciliar_vistas` 6 %.

El montón (`RtlAllocate/Free/Size/ReAllocateHeap`) suma ~50 % inclusivo.

### Vuelta de golpe con BOTS_CADA_MS=300000 (8e907ab6)

Se hunde igual, así que la causa es entrar todos a la vez, no el ritmo. Son 57 ventanas, en `carga/vuelta300.csv`.

- **Sesiones:** 1.986 → 1.355 → 1.632 → 859 → 1.290 → 395 → 160 → 738 → 32.
- **Carga:** actor 50 % (máx 91), repartidores 158-186 % (máx 546), 18,7 órdenes/s.
- **Órdenes:** p50 20 s, p95 62 s, máx 212 s; fila 1.025.
- **Pérdidas:** descartes 3.136, réplicas rehechas 307.
- **Memoria:** RSS de 3,3 a 8,1 GB.

### Desde una copia limpia (la partida de los 2.000 copiada con el servidor parado)

| Prueba | 8e907ab6 | 42940521 |
|---|---|---|
| vuelta de golpe, 60000, 10 min: sesiones medias | 1.740 | 1.776 |
| actor / repartidores | 5,2 % / 16-17 % | 5,0 % / 17-17,5 % |
| p50 / p95 / p99 / máx | 5,6 / 30 / 65 / 920 ms | 7,0 / 35 / 74 / 1.563 ms |
| descartes / rehechas / RSS | 90 / 0 / 1,5-2,1 GB | 71 / 0 / 1,5-2,1 GB |
| matar y volver sin reiniciar, 5 min: ventanas malas | 3 (p95 1,9 / 6,5 / 5,8 s) | 2 (p95 5,2 / 1,7 s) |
| después | p95 23-53 ms | p95 22-56 ms |
| rehechas / descartes | 9 / 518 | 6 / 141 |

Desde una copia limpia ninguno se hunde, y los dos se recuperan en 20-30 s. El hundimiento necesita un repartidor que ya vaya atrasado. En todas las vueltas, las sesiones bajan de 2.019 a ~1.300 y vuelven a subir, por las desconexiones 10053 de los bots.

### Tres vueltas seguidas a los 60 s tras 10 min de régimen (BOTS_CADA_MS=300000)

Está en `carga/cicloA-porminuto.txt` y `carga/cicloF-porminuto.txt`. Cada fila da las sesiones, el RSS en MB, el actor máximo en %, la fila máxima, las réplicas rehechas, el p95 máximo en ms y los descartes.

**8e907ab6** (régimen: 2.013 sesiones, p95 14-29 ms, RSS 2,0-2,2 GB):

| hora | ses. | RSS | actor | fila | rehechas | p95 | descartes |
|---|---|---|---|---|---|---|---|
| 10:53 (1.ª) | 2.017 | 2.224 | 43 | 420 | 6 | 5.222 | 587 |
| 10:54 (2.ª) | 1.454 | 3.790 | 47 | 892 | 37 | 22.854 | 1.151 |
| 10:56 (3.ª) | 1.741 | 6.787 | 52 | 1.025 | 50 | 38.992 | 1.343 |
| 10:57 | 1.632 | 5.301 | 50 | 875 | 27 | 72.956 | 1.091 |
| 10:58 | 834 | 5.524 | 26 | 23 | 2 | 67.985 | 593 |
| 10:59 | 1.044 | 3.345 | 25 | 97 | 20 | 83.403 | 253 |
| 11:00 | 1.781 | 6.389 | 57 | 76 | 20 | 7.971 | 5 |
| 11:01 | 1.785 | 5.608 | 34 | 51 | 2 | 6.705 | 0 |

Al parar los bots, con 0 sesiones, se vació en ~20 s: actor del 12 % al 2,8 %, RSS 2,2 GB. Las pilas de ese momento (`carga/pilas-ceroA.txt`) solo muestran esperas, así que no confirman ni descartan `Nucleo::replica` ni `recuperar_fila`. La vuelta de A con pilas durante el hundimiento no la hice: el coordinador la dejó opcional.

**9f64128e** (régimen: 2.019 sesiones, p95 19-30 ms, RSS 2,1-2,2 GB):

| hora | ses. | RSS | actor | fila | rehechas | p95 | descartes |
|---|---|---|---|---|---|---|---|
| 11:14 (1.ª) | 2.019 | 2.268 | 29 | 254 | 12 | 9.601 | 357 |
| 11:15 (2.ª) | 590 | 3.590 | 30 | 947 | 13 | 15.107 | 1.229 |
| 11:16 (3.ª) | 1.516 | 3.348 | 34 | 472 | 15 | 11.458 | 91 |
| 11:17 | 1.629 | 2.324 | 17,5 | 20 | 0 | 1.357 | 164 |
| 11:18-11:22 | 1.733-1.867 | 2.385-2.497 | 6-8 | 8-13 | 0 | 61-177 | 0-33 |

## SVC-07: partida y respaldo con los 2.000 dentro (8e907ab6)

Peticiones cada 25 s, en 24 ventanas (`carga/svc07.out`, `carga/svc07.csv`). Los respaldos ocupan 15-16 MB cada uno.

| Petición | Tarda | p95 de su ventana | máx de su ventana |
|---|---|---|---|
| GET partida | 34,1 / 1,2 / 33,3 ms | 41 / 44 / 41 ms | 156 / 183 / 180 ms |
| POST respaldos | 239 / 235 / 250 ms | 103 / 51 / 83 ms | 256 / 234 / 307 ms |

En las demás ventanas, la mediana del p95 es 57 ms y la del máximo 194 ms.

## NUC-24

Leí la cola del mundo fuera del servidor (`leer-cola`, sobre copias) en cuatro puntos:
- los respaldos r-1797927339528 (versión 359.774) y r-1797927390004 (versión 368.014);
- el final de la copia B (714.545) y el de la copia A (783.165).

Las colas tienen 4.671-8.806 sucesos y 0 descartados. En las cuatro hay 0 citas de contrato y 0 de `Conducta`. Esta carga no puede ver NUC-24: hace falta un escenario con héroes mercenarios contratados.

## Rampa de entrada (8e907ab6, partida vacía)

Hay 108 ventanas, con 83 → 1.931 sesiones a ~1 por segundo (`BOTS_DIAS_LLEGADA=0,01`). Está en `carga/rampa.csv`.

- **Carga:** actor 3,5 % (máx 10), repartidores 11 % (máx 28), 47,5 órdenes/s (máx 100).
- **Órdenes:** p95 12 ms (máx 42), máx 491 ms (`CrearFaccion`).
- **Procesos:** el servidor sube a 2,1 GB y llega al 262 % de CPU; los bots a 5,7 GB.

## Lo que queda abierto

- **Por qué 74 bots no nacieron en la primera rampa.** No se reproduce con el guion suelto. Haría falta poner la hora en el registro de los bots.
- **NUC-24.** Necesita un escenario con mercenarios contratados.
- **Confirmar con pilas que A gasta el tiempo en `Nucleo::replica` durante el hundimiento.** No se hizo.

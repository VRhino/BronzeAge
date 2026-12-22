# Fase 7 · línea s · Simulaciones completas (BCH-13)

Main = 4b667d77. Antes = c3332d6a. Mundo c52c4bc4. Release. Salidas en `informes\s\<motor>-<semilla>-<pasada>\<sistema>\`, huellas y tiempos en `informes\s\huellas.csv`.

## 1. Qué se ha comprobado

- Main, semilla 42, los seis sistemas dos veces en procesos distintos: **los seis iguales**. Solo cambian los tiempos medidos (`pared_total`, `pared_corrida`, `pared_control`, `pared_por_dia`, `cpu_por_dia`, `us_por_*`, `viabilidad_tiempo`) y, por ellos, el texto del HTML. Métricas, series, mapa, SVG y huella idénticos.
- Main, semilla 7: los seis una vez y `poblacion` (el único de menos de 10 min) dos, también iguales salvo tiempos.
- Antes, semilla 42: territorio, poblacion, comercio, politica y tecnologia completos. **militar no termina** (se comparó a 10 días).
- No se corrió la semilla 7 en el motor de antes (no la pide el punto 3).

### Huellas finales de main (para comparar con Linux)

| sistema | semilla 42 (dos pasadas iguales) | semilla 7 |
|---|---|---|
| territorio | 1b70f239d6ebbc82… | 785d9dbb4502a2b2… |
| poblacion | f324bd01ae460599 | 6563e3f3a5cf17fd (dos iguales) |
| comercio | 0d3244e6c63cdbf8… | fd965a03568036c3… |
| militar | 922b218f8e0e41e1… | c2387756f55fbf98… |
| politica | f681038c93b955d9… | d2cd79059c09a125… |
| tecnologia | d577ac62ab7b9139… | 3fe8f4c35d72db28… |

## 2. Antes frente a main (semilla 42)

Las huellas cambian en todos (cambió el formato de foto, BAN91+), así que no sirven entre motores. Para atribuir los cambios grandes se compiló `batch` en commits intermedios (árbol sacado con `git archive`, sin tocar ramas) y se corrió militar a 10 días.

| Sistema | Métrica | Antes → main | Explicación |
|---|---|---|---|
| territorio | rechazos `fuera_del_mapa` | 2857 → 2871 (los otros tres bajan 14 en total) | MUN-02 (#123): la franja este deja de ser válida |
| territorio | hasta la primera plaza; eventos | 21,89 → 21,902; −4 | arrastre de lo anterior |
| poblacion | ninguna (solo huella y dos notas) | — | formato de foto |
| comercio | viaje mediano / p90 / máximo | 3,951/13,402/13,402 → 3,982/13,506/13,506 min | RUT-02/03/24 (#133) |
| comercio | aristas / escalón camino | 1562/165 → 1564/171 | ídem |
| militar, politica, tecnologia | `eventos` | militar 10 d 614 581 → 1 222 718; politica 1,81 → 3,72 M; tecnologia 2,70 → 5,25 M | BCH-05 (#132): ahora suma los de antes de la foto de media corrida. Con #131 eran 612 404, con #132 1 222 133. No es coste nuevo |
| militar (10 d) | asedios / conquistas | 26/21 → 7/7 en #123 → 2/2 en #133 | #122 da 26/21 igual que antes; #123 (MUN-02, RUT-01/04/05/10, MIL-03, POL-01) 7/7; #133 (RUT-02/03/24) 2/2. A 20 días main lleva 24/24; a 30, 66/64 |
| politica (30 d) | asedios / conquistas | 25/24 → 6/6 | atribuido por analogía a las rutas (bisección solo en militar) |
| politica (30 d) | pueblos saqueados; desertores; trigo a víveres | 29 → 0; 3041 → 8048; 10 183 → 607 | arrastre; **sin atribuir por separado** (duda 1) |
| tecnologia (42 d) | asedios / conquistas / persecuciones | 48/46/1052 → 9/9/356 | ídem |
| tecnologia | alianzas / guerras / paces / tributo | 137/58/80/90 560 → 76/33/22/16 329 | arrastre de menos guerra; sin atribuir por separado |
| tecnologia | compras a Aedas; Carros de guerra; Arquería palacial | 2 → 0; día 4,1 → 8,1; día 6,1 → 11,2 | arrastre |
| tecnologia | `inv_rechazos` | 0 → 5 | ver fallo 1 |

## 3. Semáforos y anomalías

- Nuevo hoy: `tecnologia` semilla 42, «Órdenes de los bots rechazadas que tenían que aceptarse» (5). Con semilla 7 no sale.
- Los demás rojos ya salían antes: comercio (viajes por obra, acarreo perdido y nominal, columnas que vuelven) y poblacion (nivel 2, sitio para Viviendas).
- `pared_total` cambia de color según la carga del PC (politica main: 1198,8 s verde y 1201,1 s rojo en dos pasadas iguales). Los tiempos no son comparables entre motores: había otros agentes compilando.

## FALLOS

### 1. (Leve, herramienta `batch`, no el juego) el bot de refundación pide una Caravana que ya tiene

- Entrada: `batch tecnologia --semilla 42` en main.
- Hoy: 5 rechazos `refundacion.ya_tiene_caravana` entre t=3 564 000 000 ms y el final; anomalía «Invariante incumplido» (con `--estricto 1` la corrida falla).
- Esperado: 0 rechazos; el bot no debe pedirla.
- Por qué: la Facción 43 ya tiene la caravana 310 en `Adjunta(108090)`: la columna del héroe 404, estacionada fuera mientras el héroe está de visita dentro del campamento 3, sin escuadras. `pol_refundar` (`crates/batch/src/simmil/pol.rs`, búsqueda de `ya`) solo mira `SituacionFundacion::Disponible`; el núcleo (`fundaciones_de`, `nucleo/fundacion.rs`) cuenta cualquier situación y rechaza bien. El bot tampoco vuelve a recoger esa columna.
- Las dos líneas son iguales en c3332d6a: el hueco es viejo, la trayectoria de hoy lo destapa.
- Reproductora: la orden de arriba (unos 15 min). No se ha escrito una prueba unitaria.

### Cosa del motor de antes, ya arreglada (no es fallo de main)

`batch militar` en c3332d6a no termina: entre los días 10 y 20 la memoria crece sin freno (44 GB a los 78 min; a 20 días, cortado a 8 GB). #122 con 20 días también pasa de 8 GB; #123 termina. Lo arregló alguno de los arreglos de mapa y rutas de #123 (no se aisló cuál).

## Dudas para el autor

1. En las simulaciones largas los bots guerrean mucho menos que antes: a 30 y 42 días, entre cuatro y cinco veces menos plazas conquistadas, menos alianzas, paces y tributo, y ningún pueblo saqueado en la de política. Lo primero que cambia son los asedios al entrar las rutas nuevas (rodear plazas, pagar el terreno), que están aprobadas. ¿Es la consecuencia que esperabas, o quieres que se mire antes de dar la fase por buena?

## Lo que no se pudo comprobar

- militar a 30 días contra el motor de antes (no termina).
- Atribución regla a regla de politica y tecnologia: solo se bisecó militar a 10 días.
- Linux: lo compara el orquestador con las huellas.

## Commits y pruebas

Ninguno: no hay cambios en el repositorio (worktrees `s` y `antes` sin tocar). No se han pasado pruebas de `cargo`. Scripts en `informes\s\correr.sh` y `tmp-s\`.

## Bajada de conquistas, asedios y saqueos: cifras

Todo sale de los `informe.json` ya medidos, semilla 42. Antes = c3332d6a. Ahora = 4b667d77. Política es a 30 días, tecnología a 42. Militar se compara a 10 días: a 20 y 30 no hay informe del motor de antes.

### Guerra y diplomacia, antes → ahora

| Cifra | Política | Tecnología | Militar 10 d |
|---|---|---|---|
| Asedios abiertos (= combates de asedio) | 25 → 6 | 48 → 9 | 26 → 2 |
| Plazas conquistadas | 24 → 6 | 46 → 9 | 21 → 2 |
| Plazas distintas conquistadas | 7 → 2 | 7 → 2 | 6 → 1 |
| Pueblos saqueados | 29 → 0 | 20 → 21 | 0 → 0 |
| Recursos saqueados (u) | 3935 → 0 | 3078 → 3966 | 0 → 0 |
| Guerras declaradas | 79 → 38 | 58 → 33 | 9 → 8 |
| Guerras activas al final | 9 → 2 | 12 → 1 | 9 → 8 |
| Alianzas | 90 → 65 | 137 → 76 | no se mide |
| Paces | 126 → 25 | 80 → 22 | no se mide |
| Vasallajes | 60 → 22 | 48 → 21 | no se mide |
| Tributo pagado (u) | 72 171 → 19 269 | 90 560 → 16 329 | no se mide |
| Rupturas | 69 → 50 | 119 → 63 | no se mide |
| Rebeliones | 27 → 10 | 24 → 6 | no se mide |
| Combates entre columnas | 268 → 244 | 641 → 179 | 301 → 286 |

Militar, solo ahora: a 20 días, 24 asedios y 24 conquistas; a 30 días, 66 y 64.

El saqueo de pueblos solo desaparece en política. En tecnología se mantiene (20 → 21).

### Intentos frente a conseguidos, antes → ahora

| Cifra | Política | Tecnología | Militar 10 d |
|---|---|---|---|
| Asedios abiertos | 25 → 6 | 48 → 9 | 26 → 2 |
| De ellos, conquistas | 24 → 6 | 46 → 9 | 21 → 2 |
| Asedios resistidos | 1 → 0 | 2 → 0 | 5 → 0 |
| Asedios descartados tras inspeccionar | 2266 → 857 | 2997 → 1437 | 2340 → 2413 |
| Persecuciones iniciadas | 497 → 373 | 1052 → 356 | 584 → 618 |
| Persecuciones cumplidas | 370 → 295 | 850 → 277 | 444 → 484 |
| Salidas al mapa | 50 299 → 49 831 | 71 493 → 71 774 | 16 779 → 16 741 |

- Los bots salen al mapa casi lo mismo. Lo que baja es cuántos asedios abren.
- En militar a 10 días los descartes casi no cambian (2340 → 2413) y los asedios sí (26 → 2).
- No se mide cuántas marchas se ordenaron ni cuántas llegaron. Tampoco los intentos de saqueo de pueblo: solo los saqueos hechos.

### Rechazos, antes → ahora

El JSON solo guarda los 15 rechazos más frecuentes de cada corrida (serie `rechazos`). Un código que falta puede haber ocurrido menos veces.

| Orden y código | Política | Tecnología | Militar 10 d |
|---|---|---|---|
| `MarcharA: ruta.imposible` | 3379 → 3424 | 4889 → 4908 | 197 → 164 |
| `Perseguir: ruta.imposible` | 33 → 16 | 138 → 10 | 6 → 3 |
| `ConvocarEjercito: almacen.sin_existencias` | 772 → 1545 | 1981 → 1188 | 379 → 315 |
| `MovilizarEjercito: almacen.sin_existencias` | 749 → 1509 | 2083 → 1216 | 340 → 358 |
| `ConvocarBatida: almacen.sin_existencias` | 8103 → 9697 | fuera de los 15 | 835 → 880 |
| `UnirseAEjercito: salida.sin_escuadras` | 394 → 566 | 866 → 884 | 196 → 219 |
| `Repostar: repostar.sin_existencias` | 1688 → 1600 | 1147 → 853 | 327 → 309 |
| `PartirConvocatoria: convocatoria.no_puede_salir` | fuera de los 15 → 143 | fuera de los 15 | fuera de los 15 |
| `Atacar: combate.solo_un_ejercito` | fuera de los 15 | fuera de los 15 | 22 → fuera de los 15 |
| `Atacar: combate.sin_heroe_sano` | fuera de los 15 | fuera de los 15 | fuera de los 15 → 30 |

- No hay ningún código de asedio, saqueo o conquista entre los 15 primeros. Sus rechazos no están medidos aparte.
- `MarcharA: ruta.imposible` casi no cambia. No explica por sí solo la bajada.

### Asedios de militar a 10 días, commit a commit

| Corrida | Commit | PR | Asedios | Conquistas |
|---|---|---|---|---|
| `antes-42-d10` | c3332d6a | #112 (antes) | 26 | 21 |
| `bis-abf881c9` | abf881c9 | #120 | 26 | 21 |
| `bis-3f584410` | 3f584410 | #121 | 26 | 21 |
| `bis-e71c5558-10` | e71c5558 | #122 | 26 | 21 |
| `bis-cdcdc1e0` | cdcdc1e0 | #123 | **7** | 7 |
| `bis-d66b740a` | d66b740a | #130 | 7 | 7 |
| `bis-b1778d29` | b1778d29 | #131 | 7 | 7 |
| `bis-7da7849e` | 7da7849e | #132 | 7 | 7 |
| `bis-a6c961d1` | a6c961d1 | #133 | **2** | 2 |
| `bis-97f4f677` | 97f4f677 | #134 | 2 | 2 |
| `bis-ddf4179c` | ddf4179c | #135 | 2 | 2 |
| `s-42-d10` | 4b667d77 | #146 (main) | 2 | 2 |

- 26 → 7 entra con #123 (entre e71c5558 y cdcdc1e0).
- 7 → 2 entra con #133 (entre 7da7849e y a6c961d1).
- A 20 días: #123 (`bis-cdcdc1e0-20`) da 23 asedios y 23 conquistas; main da 24 y 24. `bis-e71c5558-20` (#122) no dejó informe.

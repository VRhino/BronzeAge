# Mechanics — cómo funciona lo que ya está implementado

Esta carpeta describe, **con la precisión suficiente para implementarlo**, el comportamiento del juego. **Desde el 2026-10-13 describe el diseño de la reconstrucción en Rust** (mundo reactivo sin tick, calibración de distancias, guerra logística, ejércitos sin vuelta a casa): el comportamiento del servidor TypeScript, tal como era, está en `typescript-final:Docs/Mechanics/`. Cada documento lleva una nota de «Reescrito» que dice qué cambió. **Desde el 2026-10-19 los bloques `parametros:*` de los documentos del sistema militar (héroe y tropa, movimiento, combate, niebla y ciclo de batalla) son los valores vigentes de la reconstrucción**, no una copia de `constants.ts` (decisión del autor al empezar el sistema 4): el código Rust los lee tal cual. Nace el
2026-10-09 por decisión del autor: las reglas de trazado y de murallas vivían solo en el código y en documentos de diseño narrados como historia,
y una migración habría perdido lo que el código sabe.

## Qué es cada carpeta de documentación

| Carpeta | Responde a | Ejemplo |
|---|---|---|
| `Docs/Game/` (canon) | **Qué reglas rigen y por qué**, en el lenguaje del juego | «la empalizada se abre en el nivel 2» |
| `Docs/Mechanics/` (esta) | **Cómo se calcula exactamente**: datos, algoritmos, orden, fórmulas, casos límite | «el anillo es la capa de vecindad 4 exterior a la región dilatada» |
| `Docs/Coordinacion/` | Contrato con los clientes: comandos, eventos, proyecciones, modelo de datos compartido | `GET /jugador/partidas` |
| `Docs/Arquitectura/` | Cómo está organizado el servidor | tick, sesiones, persistencia |
| `Consideraciones/` | **Por qué se decidió así**: decisiones, planes, mediciones, historia. Se consulta, no se implementa desde ahí | `typescript-final:Consideraciones/Murallas_Definicion.md` |

Si el canon y `Mechanics` se contradicen, gana `Mechanics` (decisión del autor, 2026-10-17: es la última fuente de la verdad) y el canon está desactualizado: se corrige el canon. Si es el código el que no cumple `Mechanics`, se anota en [`Divergencias.md`](Divergencias.md) hasta resolverlo.

## Regla de trabajo (decidida el 2026-10-09)

> **Todo cambio de comportamiento actualiza su documento de `Mechanics` en el mismo commit.**

- Las cifras no se escriben a mano: viven en bloques `<!-- parametros:NOMBRE -->`. En los documentos de los sistemas ya reconstruidos en Rust el bloque **es** la fuente de verdad y el crate correspondiente lo incrusta (`include_str!`) y lo lee; en el resto todavía copian `src/constants.ts` y la prosa dice qué valor es el vigente.
- Lo que **no** es una cifra (un algoritmo, un orden, una excepción) lo tiene que tocar quien cambia el código; no hay test que lo detecte.
- Lo que queda obsoleto en `Consideraciones/` se **borra** cuando su contenido pasa aquí (decisión del autor): no se mantienen dos versiones.

## Estructura de cada documento

1. **Alcance y fuentes** — qué cubre, qué módulos, y el commit contra el que se verificó.
2. **Modelo de datos** — entidades y campos, con sus invariantes.
3. **Algoritmos** — paso a paso, en el orden en que corren, con pseudocódigo donde el texto no baste.
4. **Parámetros** — bloques sincronizados con `constants.ts`.
5. **Invariantes** — lo que siempre debe ser cierto (y qué test lo vigila).
6. **Casos límite y decisiones que parecen raras** — con el porqué.
7. **Divergencias** — qué difiere del canon o de lo que dice el diseño.

**Versión del balance** (`BALANCE_VERSION`, la que publica `/balance` para que un cliente sepa cuándo invalidar lo que guardó):

<!-- parametros:BALANCE_VERSION -->
```json
14
```
<!-- /parametros -->

## Qué NO está aquí (todavía)

- **El generador de números aleatorios y su semilla** (decisión del autor, 2026-10-09: anotado, fuera de alcance). Los sistemas que lo usan lo indican, pero para
  una migración **bit-idéntica** de las simulaciones habrá que especificarlo aparte (`createRng`/`restaurarRng`, `worldgen`).
- Los textos de presentación y la interfaz: son de los clientes.
- **La Maravilla de la Era V**: el canon la define a medias y no está ni documentada ni implementada. Lo demás de las Eras IV y V (Eras, tarifas, tecnologías, contadores, hitos y épicas) está en [`Tecnologia_Aedas.md`](Tecnologia_Aedas.md) e implementado.

## Índice

| Documento | Estado | Cubre |
|---|---|---|
| [`Trazado_Urbano.md`](Trazado_Urbano.md) | ✅ 2026-10-09 | rejilla, huellas, red de calles, colocación de edificios, anclas, perfiles |
| [`Murallas.md`](Murallas.md) | ✅ 2026-10-09 | recintos: trazo, puertas y torres, obra, mejora, ampliación, defensa, mantenimiento, daño |
| [`Cerco.md`](Cerco.md) | ✅ 2026-12-22 | el cerco, única forma de asediar una ciudad: hora de asalto, plantar, campamento y su comida, turno, asalto, brechas y salidas, finales, cuándo se levanta y qué ve cada uno |
| [`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md) | ✅ 2026-10-13 (reescrito para el mundo reactivo) | salir, rutas y velocidad, víveres y hambre, perseguir, repostar, caravanas adjuntas, unirse/separarse/formar, volver a casa, inspección |
| [`Combate.md`](Combate.md) | ✅ 2026-10-10 | `atacar`, resolución numérica, quién entra con más héroes que plazas (humanos primero), encuentros, caravanas, bandidos, asedio, conquista, desalojo, heridos |
| [`Economia_Construccion.md`](Economia_Construccion.md) | ✅ 2026-10-10 | fundación y zona, almacén, producción y recetas, cola de obras y auto-construcción, mejoras, población y hambre, mantenimiento, nivel de asentamiento y su ascenso, políticas económicas |
| [`Reloj_Y_Eventos.md`](Reloj_Y_Eventos.md) | ✅ 2026-10-13 (reescrito para el mundo reactivo; sustituye a `Tick.md`) | reloj de mundo, cola de eventos, qué pasa a ritmo, evento o muestreo, desempate del mismo instante, una orden, batallas, desconexión, generador aleatorio |
| [`Niebla_De_Guerra.md`](Niebla_De_Guerra.md) | ✅ 2026-10-11 | rejilla de lo explorado, ojos y alcance, memoria de la Facción, exploración sin bandera, visión compartida, regla de cada cosa en la proyección, Miradas e Informes |
| [`Tecnologia_Aedas.md`](Tecnologia_Aedas.md) | ✅ 2026-10-11 | logros del servidor y sus contadores, Eras, aparición por hito, adopción, campamentos de mercenarios, Aedas itinerantes (revelar y vender), residentes y épicas, crónica |
| [`Comercio_Caravanas.md`](Comercio_Caravanas.md) | ✅ 2026-10-11 | precio de referencia y comisiones, trueque (propuesta, reparto automático, entrega, vencimiento), flota de caravanas (cupos, carros, animales, escolta, lanzamiento y programación, aparcada), viaje, rutas (grafo, A*, peajes, red de caminos), mercado de plaza (órdenes y mostrador), mercado de mercenarios, ruinas |
| [`Diplomacia_Facciones.md`](Diplomacia_Facciones.md) | ✅ 2026-10-11 | Facción (crear, entrar, salir, cargos, nivel, reputación, capital, sigilo), residencia y puerta, alianza/vasallaje/guerra/paz/rebelión/tributo, Liga y Gran Rey, anexión y fusión (traslado), derrota, títulos, máximo de miembros por nivel y tope de permanentes |
| [`Generacion_Del_Mundo.md`](Generacion_Del_Mundo.md) | ✅ 2026-10-12 | `generarMapa` (orden y consumo del generador, ruido, elevación y borde, terreno, bioma, fertilidad, regiones, ríos, bosques, yacimientos), la fachada `Mapa` (stock, regeneración, coste, Leñeras), colocación de campamentos de mercenarios y alijos, aparición y acoso de bandidos |
| [`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md) | ✅ 2026-10-12 | el héroe (crear, progresión, monedas, herido), Liderazgo, loadouts, guarnición y su cupo, orden de escuadras, la escuadra (modelo, vistas, nivel, chatarra) y reclutar tropa en una plaza (condiciones, coste, efecto) |
| [`Objetos_Del_Heroe.md`](Objetos_Del_Heroe.md) | ✅ 2026-11-12 | objetos del héroe: catálogo (`OBJETOS`), clases (`CLASES_HEROE`) y botín (`BOTIN_OBJETOS`), con sus comprobaciones al cargar; mochila y almacén de objetos, equipo y clase del arma, atributos, equipo inicial, equipar y quitar, tienda, forja, consumibles y tirar una tabla (reglas puras del crate `objetos`) |
| [`Orden_Publico.md`](Orden_Publico.md) | ✅ 2026-12-13 | orden público, fases 1 a 4: el medidor de la plaza (`ORDEN_PUBLICO`), sus factores, los efectos del estado en la producción que no es comida y en el crecimiento, el límite al conquistar, quién lo ve y el aviso de cambio de estado; los campamentos interiores (fundacionales y de descontento: aparición, ubicación, dispersión, factor `campamentos`); el saqueo de caravanas, que sustituye al acoso; la resistencia civil y la ocupación rebelde (efectos, cadencias, intento de ocupación, «Recuperar» y el ataque de un enemigo a una ocupada); el levantamiento popular (convocatoria, cancelación, batalla) y la plaza tomada (qué se congela, qué órdenes se rechazan, deterioro, «Retomar», bonificación al retomar y conquista de una tomada), con sus hechos y el contrato 0.68.0 |
| [`Grupos_Y_Chat.md`](Grupos_Y_Chat.md) | ✅ 2026-12-16 | grupos, amigos y chat (entrada 93): el grupo de hasta 5 héroes (`GRUPO`: invitar, pedir entrar, salir, expulsar, pasar el mando, caducidad perezosa, salir del mundo, no atacarse ni combatir enfrentados, +10 % fijo de experiencia por estar en grupo y ojos del grupo), amigos y bloqueados (`SOCIAL`), y el chat por canales de la centralita del servidor (región, plaza, Facción, grupo, privado, batalla y bando; límites, padrón, nada se guarda), con lo que ve cada uno |
| [`Fundacion_Y_Refundacion.md`](Fundacion_Y_Refundacion.md) | ✅ 2026-10-12 | Caravana de Fundación (coste, lanzar desde una plaza, fundar, desarmar, caducar y volver sola, devolver), nombres de ciudades y refundación desde un campamento (fondo, aportar, retirar, comprar) |
| [`Presencia_Y_Convocatoria.md`](Presencia_Y_Convocatoria.md) | ✅ 2026-10-12 | dónde está un héroe (los cuatro sitios y el diagrama de transiciones), salir/entrar de plazas y campamentos, guarnecer, marchar, conectarse/desconectarse, fijar la puerta y vetar, y la convocatoria (ejército en preparación: convocar, unirse, petición, partir todo-o-nada) |
| [`Campamentos_Mercenarios.md`](Campamentos_Mercenarios.md) | ✅ 2026-10-12 | índice de todo lo del campamento (dónde está cada cosa) y lo nuevo: población de reclutas, reclutar y su precio, las levas del héroe y la planta |
| [`Mercenarios_Por_Contrato.md`](Mercenarios_Por_Contrato.md) | ✅ 2026-11-01 | mercenarios del motor contratados por plazas y por jugadores (entrada 85, 2026-12-03: nacen sin cuenta, el motor los mueve, sin economía propia): ciudadanía con marca, tablón, firma y tarifa, órdenes y su rango, guardas, fin del contrato, renombre, valoración, rangos, leva propia, premios, licencia y medallas, y lo que ve cada uno; el Séquito (entrada 82, 2026-12-02): servicio personal de un héroe jugador, renovación y avisos, entrega de recursos, equipo y loadout elegidos por el comandante, cesión, Mando y lealtad |
| [`Proyecciones_Y_Autorizacion.md`](Proyecciones_Y_Autorizacion.md) | ✅ 2026-10-12 | roles técnicos y superficies, el camino de un comando, los predicados de pertenencia, **la matriz de los 122 comandos**, qué proyecta el servidor a cada audiencia (administración, jugador sin y con héroe, eventos, crónica) y los canales de tiempo real (eventos y vistas de foto + delta) |
| [`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md) | ✅ 2026-10-12 | cuándo se abre una batalla de Unity, el ticket congelado y su contrato v1, el candado y lo bloqueado, plazos y vencimientos, unirse (a qué bando), los cinco mensajes de Conquest (asignación, inicio, tokens, salida, resultado con su checklist e idempotencia), aplicar el resultado (heridos, conquista, carro, chatarra, XP, reputación) y lo que se cuenta |
| [`Misiones.md`](Misiones.md) | ✅ 2026-10-27 | misiones de héroe, plaza y Facción: catálogo, contadores en origen, reclamar, proyección |
| [`Misiones_Textos.md`](Misiones_Textos.md) | ✅ 2026-10-27 | títulos y textos de cada misión y nombre de cada contador; van en `GET /v1/datos`, fuera de la huella y de la foto |
| [`Comandos_Parametros.md`](Comandos_Parametros.md) | ✅ 2026-10-13 | forma de `params` de los 122 comandos (base de los mensajes de orden del contrato 05) |
| [`Divergencias.md`](Divergencias.md) | ✅ vivo | lo que el código y el canon dicen distinto |

No queda ningún documento pendiente de la lista inicial.

## Artefactos visuales

Cada documento nuevo lleva un artefacto HTML interactivo en [`artefactos/`](artefactos/) (también publicado como página privada): [`presencia_y_convocatoria.html`](artefactos/presencia_y_convocatoria.html) y [`campamentos_mercenarios.html`](artefactos/campamentos_mercenarios.html) y [`batalla_unity_ciclo.html`](artefactos/batalla_unity_ciclo.html) (un simulador del ciclo de una batalla, a qué bando te unes y qué cambia al terminar) y [`permisos_y_proyecciones.html`](artefactos/permisos_y_proyecciones.html) (la matriz de los 122 comandos con un simulador de perfil, el camino de una orden, lo que ve cada observador y un laboratorio de deltas). Los datos de los que salen de código (la planta, los precios) se generan con el motor; las cifras sueltas llevan la fecha en el pie.

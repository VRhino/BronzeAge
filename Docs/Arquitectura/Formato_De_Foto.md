# Formato de la foto

La foto del estado y las entradas del registro de órdenes se escriben con un formato binario canónico, escrito a mano: su orden de campos es fijo porque `hash_estado` es el sha256 de estos mismos bytes. Este documento da el formato **vigente** (`nucleo::FORMATO`, en `crates/nucleo/src/estado.rs`) de cada códec, campo a campo y en orden. El historial de formatos está en [Arquitectura/13 §6](13_Mundo_Reactivo_Rust.md#6-persistencia-y-recuperación); aquí no hay historia.

Si este documento y el código se contradicen, manda el código (`crates/nucleo/src/codec*.rs`). Cada estructura se desestructura **entera** (sin `..`): un campo nuevo de un crate deja de compilar hasta que se decide cómo se guarda.

## 1. Primitivos (`codec.rs`)

Todo es *little endian*. En las listas de campos, `·` separa campos y `n × x` es una lista de `n` elementos `x`.

| Tipo | Bytes |
|---|---|
| `u8`, `u16`, `u32`, `i32`, `u64`, `i64` | 1, 2, 4, 4, 8, 8 |
| `bool` | un `u8` (0 o 1) |
| `texto` | `u32` con los bytes, y los bytes UTF-8 |
| `punto` | `x i64 · y i64` |
| `opt_i64`, `opt_u64` | `bool · valor` (el valor se escribe siempre, 0 si no hay) |
| `bytes` | `u64` con los bytes, y los bytes |
| `lista_u64` | `n u64 · n × u64` |
| `{n u64 · n × x}` | una lista: la cuenta es un `u64`, acotada al leer por los bytes que quedan (una cuenta absurda no reserva memoria) |
| `{n u32 · n × x}` | una lista con la cuenta en `u32` (se dice cuando es así) |

Los tipos, recursos y estados enumerados van por su índice en el enum (`Tipo as u8`, `Recurso::indice`).

## 2. La foto entera (`Estado::serializar`)

> **`BAN103` (2026-12-25, avisos de la ausencia).** Partida nueva. La sección de ausencia lleva al final los avisos guardados para cada jugador ausente (§3.17).
>
> **`BAN102` (2026-12-25, cuenta de cada ruta).** Partida nueva. El encargo de cada caravana lleva la cuenta de sus últimos siete días (§3.3).
>
> **`BAN101` (2026-12-25, armas de asedio).** Partida nueva. Cambia respecto a `BAN100`: cada cerco guarda, tras `reconquista`, sus armas `escalas u32 · arietes u32 · torres u32 · armando opt{arma u8 (0 escalas, 1 ariete, 2 torre), lista_en i64}` y el contexto de un asedio, las que van al asalto (§3.6).
>
> **`BAN100` (2026-12-25, calle mayor elegida al fundar).** Partida nueva. Cada fundación pendiente lleva el eje elegido (§3.11). La cabecera pasa de cinco a seis bytes.
>
> **`BAN99` (2026-12-24, trazado de ciudades nuevo).** Partida nueva. Cambia respecto a `BAN98` la ciudad de cada plaza (§3.2: parámetros, frente de cada pieza, agua del sitio y puente) y, en la plaza congelada de una batalla, el frente de cada edificio (§3.6).
>
> **`BAN98` (2026-12-24, rediseño del 23-12 y fronteras).** Un solo número nuevo por toda la tanda: partida nueva. Cambia respecto a `BAN97`: desaparecen los acuerdos de trueque, las políticas activas y las misiones recurrentes y su tablón; entran las decisiones de ciudad, el primer trato del día por pareja, el tablón de encargos (§3.14), los plazos de abandono (§3.17), la actividad de participación (§3.13), las ciudades activas por Era (§3.9), la rama y los capítulos saltados del tutorial (§3.12), `reclutas`, `admisión` y `busca` de cada Facción (§3.8), `fuera_desde` y la medalla del héroe (§3.4), `arrasado` de recintos y edificios, el fin del saqueo de un pueblo, la tregua de cobro y el nivel récord de la plaza (§3.2), la reconquista y el arrasamiento del cerco, y el contorno recordado de una plaza en la memoria (§3.7).

```
cabecera
version u64 · ahora i64 · factor_milesimas u32 · pausado bool · rng u64 · siguiente_id u64
columnas{n u64 · n × columna}                              §3.1 (codec_columna)
asentamientos{n u64 · n × asentamiento}                    abajo
yacimientos{n u64 · n × (nodo u32, stock i64, vacio_desde opt_i64)}
contactos{n u64 · n × (plaza u64, plaza u64)}             pares (menor, mayor) de plazas de Facciones distintas cuyas zonas se tocaron
comercio · militar · combate · cercos · batallas           §3.3, §3.4, §3.5, §3.6
memoria                                                    §3.7
política                                                   §3.8
fundación                                                  §3.11
titulos_en opt_i64
tecnología                                                 §3.9
era_en opt_i64
aedas itinerantes · residentes                             §3.9
precios_en opt_i64 · precios_rearmar u8 · precios{u8: 0 ninguna · 1 n u64 · n × (recurso u8, i64)}
forzadas{n u64 · n × u64}                                  columnas en marcha forzada
misiones · participación · actividad · encargos            §3.12, §3.13, §3.14
contratos                                                  §3.10
contactos_vision{n u64 · n × (u32, u32)}
grupos · ausencia · social                                 §3.15, §3.17, §3.16
generaciones{n u64 · n × (entidad u64, generación u32)}
siguiente_secuencia u64 · eventos{n u64 · n × evento}      la cola
vistos{n u64 · n × (actor texto · peticiones{n u64 · n × recordada})}
```

**Cabecera** (la misma en la foto y en la entrada inicial del registro): `"BAN"` y el número del formato como seis bytes ASCII (`BAN103`) · `hash del mundo texto` · reglas `{viveres_bajos_pct u32 · limite_idempotencia u64 · batallas_en_unity bool · territorio{radio_inicial i64 · techos{n u32 · n × i64} · crecimiento_por_edificio i64 · separacion_plazas i64 · exclusion_campamento i64 · distancia_nodo i64} · huella de las reglas de economía texto}` · `semilla u64 · id_partida texto · hash_relieve texto`. La entrada inicial añade después `instante inicial i64`. Una foto de otro mundo, de otras reglas (huella, batallas en Unity incluida) o de otro formato se rechaza. Excepción (2026-12-26): las huellas de los núcleos 0.145.0 y 0.146.0 se admiten, porque desde el primero solo cambian las formaciones de cada tropa, el botín y los anillos de bandidos y el precio de las levas, y desde el segundo, los emblemas y colores que se añaden al sigilo; la foto siguiente ya lleva la de hoy. Al leerla, los bandidos de nivel 3 de los anillos pasan al 1.

**Asentamiento** (en el orden de su id): `id u64 · facción u32 · posición punto · fundado_en i64 · radio i64 · parcelas{n u32 · n × u32} · versión u64 · economía (§3.2) · ciudad (§3.2) · protegida_hasta, conquistada_hasta, ocupada_hasta: 3 × opt_i64 · puerta{cerrada_a opt_u64 (máscara de grupos) · vetados{n u64 · n × u64}} · cargos: un opt_u64 por cada cargo de `politica::CARGOS`, en su orden · nombre texto · capital_de opt_u64 · de_la_faccion_desde i64 · resto_tributo i64 · permite_reabastecer_aliados bool · almacen_cerrado_a_ciudadanos bool · reclutamiento_cerrado_a_ciudadanos bool · fundadores{n u64 · n × u64} · forja{aliados, neutrales, enemigos: 3 × (abierta bool, recargo_pct u32) · fondo i64} · estilo{era u8, grado u8}`.

**Evento de la cola**: `instante i64 · prioridad u8 · secuencia u64 · entidad u64 · generación u32 · carga`, y la carga es una etiqueta `u8` con su contenido: 0 llegada · 1 umbral `i64` · 2 externa `generador u16, tipo u16, a u64, b u64` · 3 minuto · 4 comercio `suceso u8, aplazos u8` · 5 reputación `cita u8` · 6 salida del mundo · 7 militar `suceso` · 8 encuentro `otra u64, otra_generacion u32` · 9 combate `suceso` · 10 batalla `suceso` · 11 fin de obras · 13 fundación caduca · 14 fundación llega · 15 títulos · 16 era · 17 tecnología (conocimiento) · 18 tecnología (campamento) · 19 aeda · 22 residentes · 23 precios · 24 encargo · 43 medalla · 44 encargo automático · 46 participación · 50 relevo · 51 abandono · 52 ruina · 53 revisión · 25 contrato `suceso u8` (0 vence, 1 vence orden, 2 leal, 3 vence cesión, 4 aviso, 5 volver, 6 conducta, 7 seguir, 8 vence elección). Solo se escriben los eventos de la generación vigente de su entidad.

**Petición recordada** (idempotencia, las últimas `limite_idempotencia` de cada actor): `id texto · versión u64 · tipo u8` y, si `tipo ≠ 0`, `creadas lista_u64`; con `tipo`: 0 ninguno, 1 ejército, 2 asentamiento, 3 héroe, 4 escuadra, 5 caravana, 6 convocatoria, 7 campamento de bandidos, 9 orden de mercado, 10 pueblo, 11 avanzada, 12 loadout, 13 parcela, 14 edificio (`plaza u64` detrás), 15 recinto (`plaza u64`), 16 incorporación (`batalla u64`), 17 mirada, 18 facción, 19 propuesta, 20 aeda, 21 cerco, 22 encargo.

## 3. Los códecs

### 3.1 Columnas (`codec_columna`)

Una columna (`Ejercito`):

```
id u64 · facción opt_u64 · tipo u8 (0 personal, 1 ejército) · líder u64
política u8 (0 rechazar, 1 aceptar, 2 preguntar)
estado u8 (0 marchando, 1 estacionada, 2 apartada por una batalla)
participantes{n u64 · n × (héroe u64, unido_en i64)}
peticiones{n u64 · n × (héroe u64, pedido_en i64, expira_en i64)}
formación_expira_en opt_i64
escuadras{n u64 · n × u64}
carga{n u64 · n × (recurso u8, cantidad i64)}
víveres{valor i64, t0 i64, por_minuto i64, máximo opt_i64, mínimo opt_i64}
posición punto
plan{generación u32 · n u32 · n × (punto, instante i64)}
velocidad_fija opt_i64
caravanas_adjuntas{n u32 · n × u64}
persiguiendo opt_u64 · en_batalla bool
plan_en_pausa{hay bool · desde i64 · velocidad i64 · plan{generación u32 · n u32 · n × (punto, instante i64)}}
versión u64
```

Las columnas en marcha forzada no se guardan aquí: van en la lista `forzadas` del final del estado.

### 3.2 Economía de la plaza y su ciudad (`codec_economia`, `codec_ciudad`)

Los almacenes guardan unidades enteras (cantidad múltiplo de 1000) y el **resto oculto** de sus flujos por minuto, en `(−1000, 1000)`. `N` es el número de recursos del catálogo; un «almacén N ×» es una entrada por recurso en su orden.

Economía de una plaza:

```
fundado_en i64 · nivel u32 · medidor{valor i64, racha u32, nivel_actual u32}
población{pesants, artesanos, nobleza: i64 (habitantes enteros)
          · restos 3 × i64 (milésimas de habitante, uno por clase)
          · nutrición i64 · recuperando bool
          · historial{n u64 · n × (consumido i64, necesidad i64)}
          · cesta{n u64 · n × (recurso u8, comido i64, cobertura i64)}}
almacén{N × (cantidad i64, capacidad i64, resto i64)}
decisiones{n u64 · n × (nivel u32, id texto)} · vía_rápida bool
edificios{n u64 · n × edificio} · pueblos{n u64 · n × pueblo} · avanzadas{n u64 · n × avanzada}
recintos{n u64 · n × recinto}
ingresos_acarreo{n u64 · n × (recurso u8, hora i64, cantidad i64)}
siguiente_edificio u32
ascenso{opt: nivel_objetivo u32, iniciado_en i64, completa_en i64}
recetas_pausadas{n u64 · n × recurso u8} · consumo_pausado{n u64 · n × recurso u8}
política_alimentaria u8 (índice de PoliticaAlimentaria) · política_alimentaria_cambiada_en opt_i64
auto_pausada bool · reserva_manual N × i64 · ocupado bool
tomada{opt: desde i64, suelo_poblacion i64, nivel_reservado u32} · retomada_hasta opt_i64
ultima_fiesta{opt: fiesta u8, desde i64} · tesoro_sin_saqueo_hasta opt_i64
tesoro_vacio bool · agravios{n u64 · n × (agravio u8: 0 saqueo, 1 caravana destruida, 2 caravana saqueada · en i64)}
completados_pendientes u32 · destruido bool · ultimo_minuto i64
tendencia{almacén N × i64 · población 3 × i64 · producido N × i64 · consumido N × i64
          · comida_poblacion N × i64 · comida_guarnicion N × i64
          · necesidad_poblacion i64 · necesidad_guarnicion i64 · saciedad i64}
orden{efectivo i64, minutos_bien u32, objetivo i64, estructural i64, sin_incidentes i64,
      factores{n u64 · n × (id texto, puntos i64)}, guarnicion i64, requerida i64}
```

La tendencia («+N/min») es lo del último paso de minuto.

Un **edificio**: `id u32 · tipo u8 · estado u8 · completa_en opt_i64 · prioridad i64 · nivel_interno u8 · mejora{bool, nivel u8, completa_en i64} · danado bool · fuente{u8: 0 ninguna, 1 nodo, 2 parcela; u32} · pausado_por_almacen bool · buey bool · receta{bool, recurso u8}` (la receta activa de la bodega y la prensa). La etiqueta 1 de la fuente fue la del nodo de un edificio (ya no existe): queda sin usar y se rechaza al leer.

Un **pueblo**: `id u64 · tipo u8 · sitio{u8: 0 nodo → u32; 1 punto → punto, fertilidad i64, cultivo u8} · nivel u32 · estado{u8: 0 pendiente → requerido y entregado, cada uno n u64 · n × (recurso u8, i64); 1 en obra → completa_en i64; 2 activo} · mejora{opt: estado} · rebaño{opt: especie texto, cabezas i64} · almacén{N × (cantidad i64, capacidad i64, resto i64)} · carro opt_u64 · lleno bool · nombre texto · incidente`.

Una **avanzada**: `id u64 · posición punto · etapa u8 (0 atalaya, 1 fuerte, 2 ciudadela) · estado{u8: 0 en construcción, 1 operativa, 2 en ruinas → invulnerable_hasta opt_i64} · obra{opt: tipo u8 (0 construir, 1 mejorar, 2 reparar) · requerido y entregado, cada uno n u64 · n × (recurso u8, i64) · completa_en opt_i64} · almacén{N × (cantidad i64, capacidad i64, resto i64)} · incidente`.

Un **incidente** (de un pueblo o una avanzada): `u8` — 0 ninguno; 1 resistencia → `desde i64`; 2 ocupación → `desde i64 · gravedad u8 · nivel_plaza u32`.

Un **recinto** de muralla: `id u32 · nivel u8 · celdas{n u64 · n × (col i32, row i32, clase u8: 0 muro, 1 puerta, 2 torre)} · red_de_puertas{n u64 · n × (col i32, fila i32, camino bool)} · tras_pieza u32 · avance i32 · mejora{opt: nivel u8, avance i32} · siguiente_celda_en opt_i64 · comprometido_en i64 · completado_en opt_i64`.

La **ciudad** de la plaza (`codec_ciudad`) guarda lo único persistente; el suelo ocupado y la red de calles se **derivan** al leer (`Ciudad::desde_partes`). Los recintos **no se guardan** aquí: viven en la economía de la plaza y la ciudad los recibe ya proyectados (`asentamiento::recintos::proyeccion`) al leerla.

```
layout_version u32 · semilla u64
parámetros{largo_fila_min i32, largo_fila_max i32, radio_afueras_min_ul i32, ancho_banda_afueras_ul i32,
           separacion_minima_anclas i32, separacion_seguridad_anclas i32, porcentaje_libre_del_nucleo i32,
           hileras_maximas i32, reserva_del_mercado i32, largo_calle_mayor i32, largo_maximo_de_puente u32,
           explanada_de_puerta i32, ancho_calle i32,
           cap_corredor_urbano u16, cap_corredor_afueras u16, fondo_manzana i32,
           radio_inicial_ul i32, crecimiento_por_edificio_ul i32, maximo_por_nivel_ul 5 × i32,
           viviendas_iniciales u32}
piezas{n u64 · n × pieza}   (en su orden de construcción)
agua: bool y, si la hay, {mar bool · puente_hecho bool · celdas bytes}   (un bit por celda de la ventana de 193 × 193, por filas)
```

Una pieza: `id u32 · tipo u16 · categoría u8 · rol u8 · rect{col i32, row i32, ancho i32, alto i32} · rotado bool · frente u8`. Frente: norte 0, este 1, sur 2, oeste 3. Categoría: Afueras 0, Genérico 1, Residencial 2, Industria 3, Militar 4, Mercado 5, Cívico 6. Rol: Normal 0, Centro 1, Ancla primaria 2, Ancla de saturación 3.

Una foto con otra `LAYOUT_VERSION` se **rechaza** (las huellas y la red se derivan de la geometría y se reinterpretarían en silencio), y también unos parámetros con los que la geometría dividiría por cero o no avanzaría (`largo_fila_min < 1`, `largo_fila_max < largo_fila_min`…): una foto así está corrupta.

### 3.3 Comercio (`codec_comercio`)

```
siguiente_orden u64 · siguiente_caravana u64
libro{órdenes{n u64 · n × orden} · historial{n u64 · n × orden}}
flota{n u64 · n × caravana}
reputación{n u64 · n × (facción u32, valor i64, t0 i64, alianzas u32)}
última caravana{n u64 · n × (plaza u64, instante i64)}
red{aristas{n u64 · n × (x0, y0, x1, y1: 4 × i64)}
    · rutas{n u64 · n × (origen u32, destino u32, facción u32, aristas{n u64 · n × arista}, último lanzamiento i64)}}
primer_trato{n u64 · n × (menor u32, mayor u32, día i64)}
mercenarios{contadores{carga} · repone{carga} · repone_en i64
            · stock{n u64 · n × (campamento u32, carga)} · pulso opt_i64}
rutas de acarreo{n u64 · n × (pueblo u64, facción u32, puntos{n u64 · n × punto},
                  costes{n u64 · n × i64}, paradas{n u64 · n × (ciudad u32, distancia i64)})}
carros libres{n u64 · n × (plaza u64, carros{n u64 · n × (tipo u8, animal u8)})}
llamadas a casa{n u64 · n × (caravana u64, por u64, vence i64)}
caravanas perdidas{n u64 · n × (plaza u64, perdidas{n u64 · n × (caravana u64, nombre texto, tipo u8,
                   causa u8, posición punto, carga, carros u32, en i64)})}
flujo neto{n u64 · n × (menor u32, mayor u32, recurso u8, desde i64, valor i64)}
importado{n u64 · n × (plaza u64, recurso u8, desde i64, valor i64)}
```

El carro (`suministro`) y las caravanas adjuntas de cada columna viajan con la columna; la residencia, el almacén personal y el cupo diario de cada comprador, con su héroe (§3.4).

- **Carga**: `n u64 · n × (recurso u8, cantidad i64)`.
- **Orden de mercado**: `id u64 · plaza u32 · tipo u8 · recurso u8 · cantidad i64 · cumplida i64 · precio i64 · apartado i64 · comision_propia i64 · comision_ajena i64 · creado_en i64 · expira_en i64 · estado u8 · a_cambio bool`.
- **Caravana**:

```
id u64 · tipo u8 · origen u32 · destino opt_u64 · contenido{carga}
carros{n u64 · n × (tipo u8, animal u8: 255 ninguno)}
estado u8 · posición punto · ruta{n u64 · n × punto} · costes{n u64 · n × i64}
plan{bool · generación u32 · n u32 · n × (punto, instante i64)}
peajes{n u64 · n × (ciudad u32, progreso i64)}
escalas{n u64 · n × (plaza u32, entra i64, sale i64)}
prepara_hasta opt_i64
escolta{n u64 · n × (id u64, héroe u64, liderazgo i64)}
escolta_mercenarios{n u64 · n × héroe u64}
reservada_manual bool · en_creacion bool · anfitriona opt_u64 · antes_de_batalla u8 (255 ninguno) · pausada_desde opt_i64
encargo{bool · modo u8 · destino u32 · salir_en opt_i64 · parada del origen · parada del destino
        · vueltas u32 · punta u8 · fase u8 · fin_paso opt_i64 · cancelado bool · inicio_paso opt_i64
        · detener bool · llego_en opt_i64 · mas{n u64 · n × (plaza u32, parada)} · tramo u8
        · trocado{carga} · dias{n u64 · n × (día i64, vueltas u32, entregado{carga}, cobrado i64, pagado i64)}
        · robos{n u64 · n × (en i64, punto, carga)}}
nombre texto · ultima_salida i64 · protegida_hasta opt_i64
```

- **Parada**: `recoger{n u64 · n × (recurso u8, cantidad i64, precio_max opt_i64)} · esperar_existencias bool · dejar{n u64 · n × (recurso u8, tope opt_i64, precio_min opt_i64)} · desechar_sobrante bool`.
- **Paradas de después del destino** de una orden de encargo (`mas_escribir`): `n u64 · n × (plaza u64, parada)`.

### 3.4 Estado militar (`codec_militar`)

```
héroes{n u64 · n × héroe}
convocatorias{n u64 · n × convocatoria}
reclutas{n u64 · n × (campamento u32, población i64, en i64)}
eligieron{n u64 · n × (campamento u32, cuántos u32)}
nombres{n u64 · n × (héroe u64, texto)}
aspectos{n u64 · n × (héroe u64, aspecto)}
```

El **aspecto**: `femenino bool` y cabeza, pelo, barba y cejas como `texto`. Las relaciones viven en el estado político (§3.8) y las tecnologías de las Facciones, en el de tecnología (§3.9).

Un **héroe**:

```
id u64 · cuenta texto · facción opt_u64 · controlador u8 (0 humano, 1 bot) · liderazgo_base i64
presencia{ubicación · desconecta_en opt_i64 · fuera bool}
residencia{u8: 0 ninguna, 1 plaza, 2 campamento · u32}
nivel u32 · experiencia i64 (acumulada, en milésimas) · puntos de atributo i64
puntos repartidos{atributos} · equipo · mochila{inventario} · almacén de objetos{inventario}
consigna{n u64 · n × pieza}
loadouts{n u64 · n × (id u64, nombre texto, escuadras{n u64 · n × u64}, activo bool)}
monedas i64 · herido_hasta opt_i64 · víveres i64 · ración_en opt_i64
almacén personal{carga} · cupo{día i64 · carga}
columna opt_u64 · carro{carga} · sintético bool
informes{n u64 · n × informe}
plazas recordadas{n u64 · n × (plaza u32 · visto_en i64 · almacén{carga}
                  · cola{n u64 · n × (id u32 · tipo u8 · nivel u8 · completa_en opt_i64)}
                  · guarnición{n u64 · n × u64})}
residencia_cambiada_en opt_i64
alijos abiertos{n u64 · n × u32, en orden}
volver_a_base_en opt_i64
politica_al_volver opt{bool · política u8}
escuadras{n u64 · n × escuadra}
```

- **Convocatoria**: `id u64 · facción u32 · lugar{u8: 0 plaza, 1 campamento · u32} · líder u64 · política u8 · integrantes{n u64 · n × (héroe u64, unido_en i64, selección)} · peticiones{n u64 · n × (héroe u64, pedido_en i64, expira_en i64, selección)} · creada_en i64`. Una **selección**: `escuadras{n u64 · n × u64} · carga{carga}` (el orden de las escuadras es el de salida y de combate).
- **Ubicación**: `u8 · payload` — 0 plaza (`u32`), 1 columna (`u64`), 2 campamento (`u32`), 3 desconectado (`punto`), 4 dentro de un pueblo extractor, 5 dentro de una avanzada, 6 en una caravana (cada una con su id).
- **Escuadra**: `id u64 · héroe u64 · tropa u8 (índice del catálogo) · origen u8 (0 pesants, 1 artesanos, 2 nobleza) · plaza_origen opt_u64 · cantidad i64 · nivel u8 · experiencia i64 · moral{valor i64, t0 i64, por_minuto i64, máximo opt_i64, mínimo opt_i64} · contenedor{u8 · u64} · en_guarnicion bool · reserva_batalla opt_u64 · formación u8`. Contenedor: 0 campamento, 1 columna, 2 escolta de una caravana, 3 fuera, 4 avanzada, 5 pueblo, 6 guarnición de una plaza de su Facción donde no reside. Formación: la familia elegida, por su posición en `FORMACIONES`; si no es de esa tropa, vale la primera de las suyas (0 al nacer).
- **Informe de inspección**: `objetivo{u8: 0 columna, 1 caravana, 2 plaza · u64} · visto_en i64 · expira_en i64 · donde punto · contenido{u8 · payload}`:
  - 0 columna: `facción opt_u64 · héroes{n u64 · n × (héroe u64, nivel u32, herido_hasta opt_i64, mercenario bool · si lo es: contratado bool · texto · ficha bool · si hay ficha: rango u8 · renombre u32 · grados bytes)} · escuadras{n u64 · n × avistada}`.
  - 1 caravana: `escoltada bool · recursos{n u64 · n × u8}`.
  - 2 plaza: `facción u32 · héroes (como arriba) · guarnición{n u64 · n × avistada} · recintos{n u64 · n × (nivel u8, celdas{n u64 · n × (col i32, fila i32, clase u8)}, avance u32)}`.
  - Una **avistada**: `tropa u8 · cantidad i64 · nivel u8 · héroe u64`.

  El mismo contenido es la defensa de un Informe de plaza de la taberna (§3.7). Un **objetivo** de inspección o persecución se escribe como `u8` (0 columna, 1 caravana, 2 plaza) y la id.
- **Atributos**: `fuerza, destreza, armadura, vitalidad: 4 × i64`. **Cifras por daño**: `perforante, cortante, contundente: 3 × i64`.
- **Equipo**: `arma{pieza} · casco, torso, guantes, pantalones, botas y montura: 6 × (bool · pieza si lo hay)`.
- **Inventario**: `capacidad u32 · casillas{n u64 · n × (casilla u32 · pieza · cantidad u32)}`.
- **Pieza**: `objeto texto · forjada bool` y, si lo es, `id u64 · cifras{u8: 0 arma (atributos · daño · penetración), 1 armadura (atributos · defensa · salud i64)}`.

### 3.5 Combate con números (`codec_combate`)

```
bandidos{n u64 · n × campamento} · siguiente_bandidos u64
reaparecen{n u64 · n × (plaza u64, en i64)}
anillos{n u64 · n × (campamento u32, en i64)}
descontento{n u64 · n × (plaza u64, ancla opt_i64, reintento_en opt_i64, aparece_en opt_i64, dispersa_en opt_i64)}
incidentes{n u64 · n × (plaza u64, resistencia_en opt_i64, ocupacion_en opt_i64, liberacion_en opt_i64)}
levantamientos{n u64 · n × (plaza u64, batalla_en opt_i64, en_calma_hasta opt_i64)}
guarniciones{n u64 · n × (pueblo u64, escuadra, repone_en opt_i64)}
avanzadas{n u64 · n × (avanzada u64, elegidas{k u64 · k × (escalón u8, tropa u8)}, escuadras{k u64 · k × escuadra}, repone_en opt_i64)}
huérfanas{n u64 · n × avanzada}
destruidos{n u64 · n × (héroe u64, k u64, k × instante i64)}
encuentros{n u64 · n × (Facción menor u32, Facción mayor u32, k u64, k × instante i64)}
```

Es el orden en que se escriben (`avanzadas` antes que `destruidos`). Un **campamento de bandidos**: `id u64 · posición punto · nivel u8 · origen{u8 · u64} · bosque opt_u64 · ultimo_saqueo opt_i64`, con el origen 0 plaza, 1 anillo, 2 veta, 3 administración, 4 fundacional, 5 descontento. Una escuadra, como en el estado militar (§3.4); una avanzada, como en la economía de la plaza (§3.2).

### 3.6 Batallas de Unity (`codec_batallas`)

También sirve a las órdenes del registro que traen un mensaje del servidor de batalla.

```
batallas{n u64 · n × batalla}
```

- **Batalla**: `id u64 · estado u8 (0 convocando, 1 asignada, 2 en curso, 3 aplicada, 4 cancelada, 5 fallida) · iniciada_por u64 · punto · ticket · incorporaciones{n u64 · n × (secuencia u32, lado u8, participante)} · salidas{n u64 · n × (héroe u64, motivo u8, derrotado bool, en i64)} · bloqueo · expira_en i64 · convocatoria_hasta opt_i64 · iniciada_en opt_i64 · aplicada_en opt_i64 · cerrada_en opt_i64 · asignación opt{bool · asignación} · asignada_en i64 · resultado opt{bool · resultado} · procedencias 2 × opt{bool · punto}` (de dónde llegaban el atacante y el defensor, para el recorte del lugar). Lado: 0 atacante, 1 defensor.
- **Ticket**: `revisión u32 · contexto · duración_máxima i64 · atacante bando · defensor bando · plaza opt{bool · plaza}`.
- **Plaza congelada** (un asedio, un levantamiento o una retoma): `layout_version u32 · unidades_por_celda u32 · edificios{n u64 · n × (id u32, tipo texto, centro punto, ancho u32, alto u32, nivel_interno u8, estado u8: 0 en cola, 1 en construcción, 2 activo, dañado bool, receta: bool y, si la hay, texto; buey bool, mejorando bool, frente u8)} · recintos{n u64 · n × (id u32, nivel u8, celdas{n u64 · n × (col i32, fila i32, clase u8)}, brechas{n u64 · n × (desde u32, celdas u32)})} · radio_ul i32 · calles y caminos{n u64 · n × (x i32, y i32, ancho i32, alto i32)} · nivel u32 · era u8 · grado u8 · ascenso: bool y, si lo hay, (nivel_objetivo u32, avance u32) · por_levantar{celdas}`.
- **Contexto**: `tag u8` y, según él:
  - 0 asedio: `plaza u32 · cerco u64 · fase u8 (0 única, 1 Murallas, 2 Interior) · con_muralla bool · puerta_abierta bool · escalas u32 · arietes u32 · torres u32`.
  - 1 campo abierto: `punto, solitarios bool`.
  - 2 caravana: `caravanas · punto · modalidad u8 (0 disputa, 1 aguante)`.
  - 3 campamento de bandidos: `campamento u32 · punto`.
  - 4 saqueo de pueblo: `pueblo u64 · punto`.
  - 5 avanzada: `avanzada u64 · etapa u8 (0 atalaya, 1 fuerte, 2 ciudadela) · punto`.
  - 6 saqueo de caravana: `campamento u32 · nivel u8 · caravanas · punto · modalidad u8 (0 disputa, 1 aguante)`.

  Las `caravanas` en juego son `{n u64 · n × (caravana u64, carros u64, lado u8, clase u8: 0 comercial, 1 fundación)}`.
- **Bando**: `facción opt_u64 · capacidad u64 · participantes{n u64 · n × participante} · sin_héroe{n u64 · n × escuadra}`.
- **Participante**: `héroe u64 · facción opt_u64 · controlador u8 (el de §3.4) · escuadras{n u64 · n × escuadra}`.
- **Escuadra de batalla**: `id u64 · tropa u8 · dueño opt_u64 · efectivos i64 · nivel u8 · experiencia i64 · moral i64 · formación u8 · formaciones u32` (nivel, experiencia y moral, del instante de abrir; la formación elegida y la máscara de las familias permitidas al abrir, por posición en `FORMACIONES`).
- **Bloqueo**: `ejércitos{n u64 · n × u64} · caravanas{n u64 · n × u64} · asentamiento opt_u64 · campamento opt_u64 · pueblo opt_u64 · avanzada opt_u64`.
- **Asignación**: `intento texto · servidor texto · revisión u32 · instancia{host texto, puerto u16, protocolo texto} · tokens{n u64 · n × (héroe u64, token texto, expira_en i64)}`.
- **Resultado**: `id texto · revisión u32 · intento texto · inicio i64 · fin i64 · ganador u8 (2 = empate) · razón u8 (0 objetivos capturados, 1 aniquilación, 2 tiempo agotado, 3 rendición, 4 todos asegurados) · objetivos{n u64 · n × (id texto, capturado_por u8: 0 atacante, 1 defensor, 2 nadie)} · por_escuadra{n u64 · n × (escuadra u64, desplegados, supervivientes, muertos, xp: 4 × i64)} · por_héroe{n u64 · n × (héroe u64, participó bool, sobrevivió bool, xp i64, derrotado u8: 0 no, 1 sí, 2 ausente)} · versión_servidor texto · carros_perdidos{n u64 · n × texto}`.

### 3.7 Memoria de la niebla (`memoria`)

```
rejilla{hay bool · columnas u64 · filas u64 · tamaño i64}
exploración{n · n × (facción u32, bytes)}
personal{n · n × (héroe u64, bytes)}
fichas{n · n × (facción u32 · m · m × (sitio, datos, conocido_en i64))}
vigías{n · n × (columna u64, desde i64, radio i64)}
sitios{n · n × (sitio, desde i64)}
miradas{n · n × (id u64, facción u32, origen, centro, radio i64, comprada_en i64, expira_en i64, libre_en i64)}
informes{n · n × (facción u32 · m · m × (plaza u64, nivel u32, posición, conocido_en i64,
          edificios{k · k × (tipo u8, en_obra bool, nivel u8, hay bool, sitio)}, defensa))}
informes de región{n · n × (facción u32, región u8, tipo u8: 0 plazas, 1 órdenes, comprado_en i64)}
```

Las cuentas `n`, `m` y `k` son `u64`. `exploración` y `personal` son máscaras de bits sobre la rejilla de celdas. `sitio = (clase u8: 0 plaza, 1 pueblo, 2 avanzada; id u64)`. `datos = (facción u32, posición, nivel u32, radio i64, estado u8: 0 activo, 1 en obra, 2 en ruinas, nombre texto)`. `origen = (0 plaza u64 | 1 campamento u32)`. El `sitio` de un edificio va en milésimas de unidad local, y la `defensa`, como el contenido de un informe de inspección (§3.4).

### 3.8 Política (`codec_politica`)

```
facciones{n u64 · n × facción}
salidas{n u64 · n × (héroe u64, instante i64)}
relaciones{n u64 · n × relación}
propuestas{n u64 · n × propuesta}
títulos{n u64 · n × (título u8 · poseedor u32 · valor i64)}   (el título, por su posición en TituloId::TODOS)
mayor_desaparecida u32
```

- **Facción**: `id u32 · nombre texto · sigilo{forma, campo, emblema, color_primario, color_secundario, color_emblema, orla, color_orla: 8 × texto} · rey opt_u64 · embajador opt_u64 · capital_designada_en opt_i64 · experiencia i64 · ciudadanos{n u64 · n × u64} (en orden de ingreso) · solicitudes{n u64 · n × u64} · derrota{u8: 0 ninguna, 1 por una Facción (· u32), 2 colapso} · admite_otras_en_ataques bool · marcas{n u64 · n × (héroe u64 · marca u8: 0 temporal, 1 permanente, 2 Séquito)} · prestigio i64`.
- **Relación**: `id u64 · tipo u8 (0 vasallaje, 1 alianza, 2 guerra) · a u32 · b u32 · tributo · creada_en i64 · estado u8 (0 activa, 1 rota) · rota_por opt_u64 · rota_en opt_i64 · paz_propuesta_por opt_u64`; un **tributo** es `hay bool · recurso u8 · cantidad_por_minuto i64`.
- **Propuesta**: `id u64 · clase{u8: 0 relación (pacto u8: 0 alianza, 1 vasallaje · a u32 · b u32 · tributo), 1 anexión (absorbente u32 · absorbida u32), 2 fusión (a u32 · b u32 · nombre texto · rey u64)} · propuesta_por u64 · creada_en i64 · expira_en i64`.

### 3.9 Tecnología, Aedas itinerantes y residentes (`codec_tecnologia`)

Tecnología del mundo:

```
era u8 · era_desde i64 · contadores{36 × u64} · restos{36 × u64}
logros{n u64 · n × opt_i64}
plazas_al_cumplir{n u64 · n × u32}
primeros{n u64 · n × (opt: facción u32, en i64)}
cantadas u64
por_faccion{n u64 · n × (facción u32, aparecidas u64, adoptadas u64, reveladas u64)}
```

Las tecnologías van por índice del catálogo (el orden del bloque `TECNOLOGIAS`, que fija la huella de las reglas) y los conjuntos, como mapas de bits. `plazas` (N de los umbrales por plaza) es derivado y no se guarda: lo rehace el núcleo con el espacio.

**Aedas itinerantes**, en el orden de su número: `n u64 · n × (id u32, posición, en opt_u64, hasta opt_i64, destino opt_u64, plan (opt: el de §3.1), recientes{n u64 · n × u32})`.

**Aedas residentes**: `siguiente u32 · aedas{n · (id u32, plaza u32, facción u32, llegada i64, épica opt: (tecnología u8, capítulo u8, hechos u32, último opt_i64, claves{n · clave}))} · espera{n · (plaza u32, i64)} · cumplidas{n · (facción u32, u32)} · citas{n · (plaza u64, i64)}`. Una clave es su etiqueta (`u8`, el orden de `Clave`) y sus campos en orden.

### 3.10 Contratos de mercenarios (`codec_contratos`)

```
ofertas{n u64 · n × (héroe u64 · campamento u32 · desde i64)}
contratos{n u64 · n × contrato}
fichas{n u64 · n × (héroe u64 · ficha)}
esperas{n u64 · n × (mercenario u64 · contratante · hasta i64)}
terminados{n u64 · n × (mercenario u64 · contratante · firmado_por u64 · renombre u32 · palabra bool · valorable_hasta i64 · valorado bool)}
cesiones{n u64 · n × (mercenario u64 · a u64 · por u64 · hasta i64 · aceptada bool)}
mando{n u64 · n × (comandante u64 · xp u32)}
prioridad_sequito{n u64 · n × (comandante u64 · m u64 · m × mercenario u64)}
lealtad{n u64 · n × (comandante u64 · mercenario u64 · valor u8 · dia i64 · servicio bool · victorias u8 · renovaciones u8)}
renovacion_auto{n u64 · n × (mercenario u64 · días u8)}
fijado{n u64 · n × (mercenario u64 · prestadas{m u64 · m × (hueco u8 · propia{presente bool · pieza si lo está})} · loadout opt_u64)}
contigo{n u64 · n × (mercenario u64 · anadido bool · previa{bool · orden} · cita opt_i64)}
elecciones{n u64 · n × (mercenario u64 · decide u64 · plaza opt_u64 · candidatas{m u64 · m × (hueco u8 · pieza)} · vence i64)}
```

La **pieza** es la de §3.4, y el `hueco` es el de `codec_militar::hueco_a_u8`.

- **Contratante**: `u8` — 0 Facción (`u32`); 1 héroe, el comandante de un Séquito (`u64`).
- **Contrato**: `mercenario u64 · contratante · ámbito{u8: 0 personal, 1 plaza · u64} · trabajo u8 (su posición en Trabajo::TODOS: 0 temporal, 1 permanente, 2 servicio personal) · objetivo · plazo{bool · u8} · firmado_por u64 · puesto{bool · puesto: sin él, el contrato personal} · firmado_en i64 · vence opt_i64 · campamento_base u32 · orden{bool · orden} · fin_aplazado{u8: 0 ninguno, 1 plazo, 2 despido, 3 plaza perdida, 4 sin ciudadanos, 5 Facción perdida} · renombre u32 · cedido_a opt_u64 · devolucion_aplazada bool · retenido_hasta opt_i64 · juramentado bool`.
- **Orden**: `tipo u8 (0 guardar, 2 atacar, 3 unirse; el 1 está retirado) · objetivo · dada_por u64 · puesto{bool · puesto: sin él, la orden inicial del contrato} · dada_en i64 · vence opt_i64 · unido bool`.
- **Objetivo**: `u8` — 0 plaza, 1 pueblo, 2 avanzada, 3 caravana, 4 bandidos, 5 ejército, 6 convocatoria (cada uno con un `u64`); 7 Facción (`u32`); 9 héroe (`u64`). El 8 está retirado.
- **Puesto**: `u8` — 0 Rey, 1 Embajador; 2 General, 3 Gobernador, 4 Maestro de Caravanas (con `plaza u64`).
- **Ficha**: `renombre u32 · rango u8 · premios u8 · contadores{n u64 · n × (medalla u8 · u32)} · grados{n u64 · n × (medalla u8 · u8)} · historial{firmados, terminados, despidos, buenas, malas: 5 × u32} · leva_recibida bool`, con la medalla por su posición en `Medalla::TODAS`.

### 3.11 Fundación (`estado_fundacion`)

```
caravanas{n u64 · n × caravana}
fondos{n u64 · n × (campamento u32 · mercancías)}
pendientes{n u64 · n × (columna u64 · vence i64 · calle u8 (0 sin elegir, 1 norte-sur, 2 este-oeste) · preguntas{m u64 · m × (héroe u64, respuesta u8)})}
```

- **Mercancías**: `{n u64 · n × (héroe u64 · carga{n u64 · n × (recurso u8, cantidad i64)})}`.
- **Caravana de Fundación**: `id u64 · facción opt_u64 · titular u64 · origen · posición punto · contenido{carga} · aportes{mercancías} · situación · caduca_en opt_i64`.
- **Origen**: `u8` — 0 plaza (`u64`), 1 campamento (`u32`), 2 ninguno.
- **Situación**: `u8` — 0 disponible, 1 adjunta a una columna (`u64`), 2 retornando (`plan`, el de §3.1).
- **Respuesta** de una pregunta de mudanza: `u8` — 0 sin responder, 1 no, 2 sí.

### 3.12 Misiones únicas (`misiones`)

```
catálogo texto                                             el catálogo entero como JSON
dueños{n u64 · n × (dueño · contadores{m u64 · m × (nombre texto, u64)} · cumplidas{k u64 · k × u16} · reclamadas{k u64 · k × u16})}
```

El catálogo viaja dentro de la foto (se reconstruye con las reglas militares al leer) y las misiones cumplidas y reclamadas van por su índice en él; un índice fuera del catálogo se rechaza. El **dueño** es una etiqueta `u8` con su `u64`: 0 héroe, 1 asentamiento, 2 Facción (el `u32` ensanchado). Los dueños van ordenados por clase (héroe, asentamiento, Facción) y, dentro de cada una, por id.

### 3.13 Participación (`participacion`)

```
plazas{n u64 · n × (plaza u64 · héroes{m u64 · m × (héroe u64, participación u64)})}
```

### 3.14 Tablón de encargos (`codec_encargos`)

En este orden: `encargos{n u64 · n × (id u64 · dueño · objetivo · cantidad i64 · puestos u32 · hasta i64 · paga{monedas i64, medallas_heroe u32, medallas_unidad u32, planos_2 u32, planos_3 u32} · texto · autor u64 · cargo u8 · facción u32 · pagadora u64 · obra bool · cerrado bool · aceptaciones{n u64 · n × (héroe u64, avance i64, cumplida bool, cobrada bool, sacado i64, desde opt_i64)})}`, los cupos de lo cobrado, lo sacado por héroe, ciudad y recurso, el día de cada héroe, desde cuándo una plaza no tiene ninguno, los cupos de lo prometido, las filas de clasificación de cada cerco, la experiencia contada del día y el fondo publicado de cada plaza. El objetivo es una etiqueta `u8`: 0 porte, 1 material, 2 escolta, 3 limpieza, 4 guarnición, 5 ataque, 6 salida, 7 asalto.

### 3.15 Grupos (`grupos`)

```
grupos{n u64 · n × (id u64 · jefe u64 · miembros{m u64 · m × u64})}      miembros en orden de ingreso
invitaciones{n u64 · n × (grupo u64, de u64, para u64, vence i64)}
solicitudes{n u64 · n × (grupo u64, héroe u64, vence i64)}
```

Los grupos van por id; invitaciones y solicitudes, en el orden en que se hicieron.

### 3.17 Ausencia (`estado_ausencia`)

```
abandonos{n u64 · n × (facción u32, desde i64, caída bool)} · revisión_en opt_i64
buzones{n u64 · n × (héroe u64 · desde u64 · avisos{m u64 · m × (versión u64 · código texto · datos bytes)})}
```

`desde` es la versión en que empezó su última ausencia; `datos`, el `EventoDominio` del contrato ya codificado. Los avisos van por orden de llegada.

### 3.16 Social (`social`)

```
héroes{n u64 · n × (héroe u64 · amigos · recibidas · enviadas · bloqueados)}
```

Cada una de las cuatro listas es `lista_u64` (en orden ascendente de héroe) y van siempre las cuatro, en ese orden.

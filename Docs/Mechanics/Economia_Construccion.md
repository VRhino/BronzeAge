# Economía y construcción de un asentamiento

Cómo nace un asentamiento, qué produce, cómo se construye y se mejora, cómo crece y come su gente, qué cuesta mantenerlo y cómo sube (o baja) de nivel. Es el
sistema que corre **dentro de cada asentamiento, con un paso de un minuto por plaza y los fines (obra, mejora, ascenso) en su instante exacto**; lo que ocurre entre asentamientos (comercio, caravanas) y la guerra están en otros documentos.

- **Reescrito el 2026-10-13** para el mundo reactivo: §1 pasa de «orden dentro del tick» a ritmos y eventos, el crecimiento de población es continuo (sin redondeo estocástico) y se añaden los pueblos extractores y la calibración (§14). Las fórmulas «por tick» de las demás secciones son **ritmos por minuto**, idénticos; donde el texto diga «cada tick» léase «continuamente, con eventos en los umbrales». El «cómo funcionaba» por tick está en `typescript-final:Docs/Mechanics/Economia_Construccion.md`.
- **Corregido el 2026-10-22** ([`Economia_Por_Minuto_Definicion.md`](../../Consideraciones/Economia_Por_Minuto_Definicion.md)): la economía **no** es continua. Sustituye al plan de «economía continua», descartado ese día. Se queda **un paso de un minuto por plaza** (producción, consumo, recaudación, mantenimiento, población y evaluación de la auto-construcción) y solo lo que el jugador nota va en su instante exacto: el inicio de una obra encargada a mano (al clic), el fin de obra, de mejora y de ascenso, y la caducidad de política. La población es **siempre entera**, con un resto oculto, y el hambre sigue D7 y D8 (§9.2). Donde el texto de abajo diga «ritmo» o «continuo» (reescritura del 2026-10-13) léase «por minuto»; §1 y §9 están al día.
- **Corregido el 2026-10-24** (decisión C3b, [`Calibracion_Sistema4_Decisiones.md`](../../Consideraciones/Calibracion_Sistema4_Decisiones.md)): **todo lo almacenado va en enteros**. Los almacenes guardan unidades enteras y los flujos por minuto llevan un resto oculto por recurso (§4); lo discreto se redondea hacia abajo y los costes hacia arriba.
- **Equilibrio del arranque y la progresión (2026-12-16, decisión del autor).** Rehace los tiempos y los costes de la subida de la plaza 1 a la 5 y mete en la economía lo que faltaba para sostenerla: obras de plaza 1 más cortas y un cupo de talleres en la plaza 1 (§6.5, §6.7), cuatro talleres de una receta (§5.3), materias raras que dan los extractores y piden las recetas (§5.2, §5.3), la cesta de la plaza y el factor de impuestos (§9.2b, §9.3), el Tesoro y el oro que se protege o se paga de mantenimiento (§9.4, §10.1), la fundación con empuje (§3), el ascenso sin Era y con cesta (§11.2) y el consumo de acompañamiento al doble (§9.2). Las cifras están en los bloques `parametros` de cada sección; la prosa de abajo explica la regla y remite a ellos. Lo que toca a otros sistemas (saqueo del oro, acuñado del comercio, bandas y sueldo de la tropa, fiestas) está en [`Combate.md`](Combate.md) §8.1, [`Comercio_Caravanas.md`](Comercio_Caravanas.md) §3.5, [`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md) §12.1 y [`Orden_Publico.md`](Orden_Publico.md) §11.
- **Verificado contra:** `d406eed` (2026-10-10) y revisado el 2026-10-11 con las decisiones del usuario sobre las divergencias (piezas gratuitas, almacén lleno, Gran Fundición, reembolso de dañados, sin líneas de producción).
- **Módulos:** `src/engine/construction.ts` (≈1.870 líneas: cola de obras, auto-construcción, producción, recetas, mejoras, comandos manuales),
  `settlement.ts` (fundación y viabilidad), `almacen.ts` (primitivas de almacén), `asentamientoQuery.ts` (cupos, mano de obra, progreso de nivel),
  `population.ts` (crecimiento, comida, impuestos), `mantenimiento.ts` (coste, medidor, nivel operativo, ruinas), `ascenso.ts` (subida de nivel),
  `politicas.ts` (factores), `zones.ts` (zona de influencia), `tropas.ts` (`reservaDeTrigo`), `world/mapa.ts` (nodos, bosques, regeneración),
  `session/comandos/construccion.ts` y `ascenso.ts` (comandos).
- **Canon:** Doc 4 (4.1 población, 4.2 construcción y catálogo, 4.3 almacén, 4.4 decisiones de la ciudad, 4.5 mantenimiento y nivel), Doc 1.2–1.3 (zona y fundación).
- **Fuera de alcance aquí:** la colocación sobre la rejilla (dónde cae cada edificio) → [`Trazado_Urbano.md`](Trazado_Urbano.md); los recintos → [`Murallas.md`](Murallas.md);
  la guarnición y las tropas (`avanzarMantenimientoTropas`, reclutar) → combate/militar; el comercio; el orden global del tick; la fertilidad y los nodos del mapa
  (los genera `worldgen`, aquí son una caja negra: `fertilidadEn`, `bosque`, `stock`).

> **Unidades.** La economía de una plaza avanza de **un minuto de mundo** en un minuto (el evento recurrente `Carga::Minuto`, con la fase de su fundación): toda tasa «por minuto» se aplica entera en cada paso, y un cambio a mitad de minuto (edificio terminado, decisión, reclutamiento) cuenta el minuto entero en el paso siguiente. Los tiempos de obra, mejora, ascenso y política son **instantes de fin con su propio evento** (§1).

## 1. Cómo corre un asentamiento (un paso por minuto y fines exactos)

Decidido por el autor el 2026-10-22 ([`Economia_Por_Minuto_Definicion.md`](../../Consideraciones/Economia_Por_Minuto_Definicion.md)): la economía no se convierte en curvas continuas (cuesta ~5 s de CPU por día con 1.000 plazas y no afecta a la experiencia). Se corrige solo lo que el jugador nota.

| Qué | Cuándo |
|---|---|
| Gastos y entradas discretas: órdenes (pagar obra o mejora, reclutar, comprar), caravanas, entregas, botín, saqueo, acarreo | al instante de la orden o del evento |
| **Inicio de una obra encargada a mano**, si hay cuadrilla libre | **al instante de la orden** |
| **Fin de obra, de mejora y de ascenso** | **en su instante exacto**, con una cita propia en la cola (`Carga::FinDeObras`, prioridad 1: antes del paso de minuto del mismo instante) |
| **Cuadrilla liberada y siguiente obra de la cola** | **en el mismo instante del fin** |
| Producción, extracción, recetas, consumo de comida, recaudación, mantenimiento, guarnición, pueblos | en el paso de minuto |
| Evaluación de necesidades de auto-construcción, mejoras automáticas, arranque de las obras comprometidas | en el paso de minuto |
| Población (crecimiento y muertes) | en el paso de minuto, **siempre entera** (§9) |
| Orden público (el medidor de la plaza) | al **empezar** el paso de minuto, antes que lo demás ([`Orden_Publico.md`](Orden_Publico.md) §1); una plaza tomada por los rebeldes solo come y se deteriora (§10.5) |

> **Implementado en Rust (2026-10-18; fines exactos y población entera, 2026-10-22).** Reglas puras en `crates/asentamiento` (población, almacén, producción, obras, auto-construcción, mantenimiento, ascenso, decisiones); su estado y su reloj en `crates/nucleo`: `economia.rs` (mapa, yacimientos y sitios sobre el mundo real, compartidos con el batch), `codec_economia.rs` (serialización para el hash y las fotos), `nucleo/construccion.rs` (el paso, las citas y las órdenes) y `nucleo/zonas.rs` (la zona crece con cada edificio completado). Cada plaza avanza con un evento recurrente `Carga::Minuto` (prioridad 2, fase = su instante de fundación). **Fines exactos:** cada obra, mejora o ascenso que empieza programa una cita `Carga::FinDeObras` en su `completaEn` (la programa `anotar_sucesos` a partir de `ObraIniciada`, `MejoraIniciada` y `AscensoIniciado`, que ahora llevan `completaEn`), con la generación de la plaza (la ruina las descarta), no son recurrentes y desaparecen al cumplirse. La cita llama a `Asentamiento::cumplir_fines` (obras, mejoras, ascenso y, si acabó una obra o una mejora, el arranque de la cola con la cuadrilla recién libre), y el núcleo agranda la zona por los edificios completados en ese mismo instante. Son idempotentes: una cita que llega con la plaza ya cambiada (una conquista descartó el ascenso, `FijarNivelAsentamiento` también) no encuentra nada que cumplir. Quien no tiene cola (pruebas y batch) usa `Asentamiento::avanzar_hasta`, que cumple los fines de `(ultimo_minuto, t]` en su instante y da el paso. Una **mejora que espera hueco** (la Granja) conserva su cuadrilla y la reintenta el paso de minuto. Población, almacén y medidor cambian el hash pero no la versión del mundo; esta solo sube si el paso o la cita dejan algo discreto (obra, mejora, ascenso, decisión, hambruna, déficit...) o cambia la zona. La foto es `BAN14`. Parte del `Exterior` sigue fija en el núcleo (un ciudadano, capital sin distancia); la fertilidad es la de la zona desde la paridad P8 (2026-10-27, §5); la tecnología de la Facción, la ración de la guarnición y los factores de la ocupación ya vienen de sus sistemas.
>
> **Implementado en Rust (2026-10-22, murallas, segunda tanda).** Los recintos de muralla son parte de `Asentamiento` (`recintos`, ver [`Murallas.md`](Murallas.md)): `Exterior.recinto_nivel` desaparece y el nivel del mejor recinto con integridad ≥ 1 sale de ellos (el gate del nivel 4 de `bloqueos_de_ascenso`; una mejora o una ampliación en obra no lo quita); `upkeepDeRecintos` entra, sin escala, en `coste_mantenimiento` (el paso de mantenimiento, la reserva de §6.3 y la solvencia del ascenso); y el Paso 8 (`avanzarObraDeRecintos`) corre en el paso de minuto como reintento (tras la auto-construcción y con la reserva del paso) y, sobre todo, en la cita de cada celda (`Carga::FinDeObras`, con la reserva calculada en ese instante). No ocupa cuadrilla ni cola. Desde la tercera tanda también retoma la **reparación** de un recinto dañado por una conquista: `conquistar_plaza` levanta ya la primera celda y deja la cita de la siguiente ([`Murallas.md`](Murallas.md) §9.6).

**Desempate del mismo instante** (prioridad de tipo, [`Reloj_Y_Eventos.md`](Reloj_Y_Eventos.md) §2): el fin de una obra, mejora o ascenso va **antes** del paso de minuto de la plaza (el edificio terminado cuenta ese minuto, como siempre: `completar_obras` iba primero); la población come antes que las tropas; la recaudación usa la población ya crecida; el oro recaudado paga el mantenimiento del mismo instante; una ruina deja de existir para el comercio y los ejércitos de ese instante.

**Auto-construcción:** `evaluarNecesidades` (§6.2) corre en el paso de minuto, con el estado al empezar el paso, y compromete proyectos (pagados, en cola) que arrancan en el paso siguiente si hay cuadrilla. Una obra encargada **a mano** no espera: arranca en el instante de la orden.

**Consecuencias sobre los pasos de §6:**
- Una obra encargada a mano arranca **en el instante de la orden** si hay cuadrilla libre; una comprometida por la auto-construcción en el paso *t* arranca en *t+1 min* (o antes, si una cuadrilla se libera a mitad del minuto); termina en `completaEn = inicio + duración`, en ese instante.
- La medida de cuadrillas (§6.1) usa el estado **en el instante del evento**; una obra o una mejora que termina libera su cuadrilla en ese mismo instante y la **siguiente obra de la cola** (por prioridad) arranca entonces. **Ruptura de paridad con el TypeScript, decidida por el autor:** allí el Paso 2 medía las cuadrillas «al empezar el tick» y una obra que acababa no liberaba hueco hasta el tick siguiente (`ocupadasAlEmpezar`).
- La experiencia de Facción por edificio completado y por ascenso se aplica **al ocurrir** el evento.
- Los recintos ven su obra (Murallas §5) como cualquier otra obra de fin programado: una cita por celda.

## 2. Modelo de datos

```
RecursoAlmacenado = { cantidad, capacidad }          Asentamiento.almacen: Record<RecursoTipo, RecursoAlmacenado>
```

47 tipos de recurso (`RECURSOS_TIPO`; desde el 2026-12-16, con cinco raros más, abajo): madera, piedra, trigo, cobre, estano, oro, piel, hierro; intermedios (lingoteCobre/Estano/Bronce/Hierro, cuero, cueroCurtido,
cueroCalidad); equipo (armaMadera/Cobre/Bronce/BronceCalidad/Hierro/HierroCalidad, armaduraBasica/Intermedia/Bronce/BronceCalidad, carroGuerra); chatarra (Cobre/Bronce/Hierro);
y **la comida de la tanda 69** (harina, pan, carne, leche, queso, uva, aceituna, vino y aceite), **la de las zonas húmedas** (cebada, cerveza y sésamo, 2026-11-09) y el **aceite de sésamo** (`aceiteSesamo`, el 42, 2026-11-12, entrada 74) y, desde el 2026-12-16, **cinco materias raras** (`alumbre`, `cobreArsenical`, `casiteritaPura`, `hierroMeteorico` y `pielDeToro`: las dan los extractores y las piden las recetas de calidad, §5.2 y §5.3; no se comen ni se gastan en mantenimiento). El aceite son dos bienes: `aceite` es el **aceite de oliva** («Aceite de oliva»; el id no cambia, para no tocar a los bots ni a los clientes que ya lo leen) y `aceiteSesamo`, el **aceite de sésamo** («Aceite de sésamo»). **Todos** nacen en el almacén (cantidad 0 o inicial, capacidad 800 desde el 2026-11-05, antes 400) para que la capacidad exista desde el principio.

> **Implementado en Rust (2026-12-02, entrada 83): la `piel` sustituye a `livestock`.** El ganado deja de ser un recurso de almacén: son solo las cabezas del rebaño de la aldea ganadera (§14.0). El recurso `piel` ocupa su sitio en la lista (siguen siendo 42 y el mismo orden; el nombre `livestock` desaparece de almacenes, carros, mercados, campamentos, comercio y órdenes) y sale de sacrificar las cabezas del rebaño, junto a la carne. La piel la gasta la Curtiduría (§5.2, §14.1) y la Maravilla (§14.1). **Pide partida nueva** (huella de las reglas y foto): el ganado de una partida en curso desaparece sin convertirse en nada.

```
Edificio = {
  id, tipo, posicion, ambito: 'asentamiento'|'mapa' (por defecto 'asentamiento'),
  estado: 'en_cola' | 'en_construccion' | 'activo',
  completaEn?       solo en_construccion: instante en que pasa a activo (fecha absoluta)
  prioridad?        score con que se comprometió; ordena el arranque de obra
  fuenteId?         bosque (leñera) que explota (los nodos los explotan solo los pueblos extractores; desde el 2026-12-02 ningún edificio lleva fuente de nodo)
  nivelInterno?     ausente = 1
  mejora?           { nivelObjetivo, completaEn } mientras se mejora (sigue 'activo' y produciendo)
  danado?           un saqueo lo dejó en cola para reconstruir (§8)
  pausadoPorAlmacenLleno?   solo informativo (§5.5)
  rotado?, frente   geometría (Trazado_Urbano.md)
}
```

Campos de `Asentamiento` que usa este documento:

| Campo | Significado |
|---|---|
| `nivel` | **Nivel alcanzado**: sube al terminar una obra de ascenso y **baja al arrasar o abandonar la ciudad** (§11.5). Fija el techo de población y el radio máximo de zona. |
| `nivelActual` | **Nivel operativo**: sube y baja con la salud del mantenimiento, nunca por encima de `nivel`. Decide qué se puede construir/mejorar y qué materiales cobra el mantenimiento. |
| `rachaMantenimientoSano` | Ticks seguidos con el mantenimiento pagado entero (ausente = 0). |
| `medidorMantenimiento` | 0–100, nace en 100. |
| `nutricionPoblacion` | 0–100, ausente = 100. |
| `poblacion` | `{ pesants, artesanos, nobleza }`, más (Rust) los restos, la nutrición, la marca de recuperación y el historial de cobertura de los últimos 15 minutos (§9.2). |
| `radioPotencial` | Cantidad de tierra de la ciudad: sin vecinos ni agua tiene π·r² (§3.1). |
| `ascenso?` | `{ nivelObjetivo, iniciadoEn, completaEn }` — obra de ascenso en curso. |
| `autoConstruccionPausada?`, `recetasPausadas?` (recursos), `reservaManual?` (por recurso, 0–`reservaManualMaxima`) | Controles del jugador. |
| `extractoresTicksSinCupo?` | Contador anti-inanición por tipo de extractor (§6.2). |
| `ocupacionHasta?`, `protegidaHasta?` | Ventanas tras una conquista o una fundación. |
| `orden`, `tomada?`, `retomadaHasta?` | El orden público de la plaza (efectivo, hacia dónde va y sus factores), si los rebeldes la tienen tomada (`desde`, el suelo de su población y el nivel reservado) y hasta cuándo dura el factor de haberla retomado ([`Orden_Publico.md`](Orden_Publico.md) §1, §10). |
| `cargos` | `gobernadorId, tesoreroId, generalId, maestroObrasId, maestroCaravanasId` (el Sacerdote desapareció el 2026-12-05). |
| `politicaAlimentaria`, `politicaAlimentariaCambiadaEn?` | La política alimentaria de la plaza (`bonanza`, `normal`, `austeridad` o `racionamiento`; `normal` al fundar) y el instante de su último cambio (ausente: el primer cambio es libre). Van en la foto (§9.2). |

## 3. Fundación (`fundarAsentamiento`)

Validaciones, en este orden (cada una lanza `FundacionInvalidaError`):

1. Entre 1 y `FUNDACION.maxJugadoresFundacionGrupal` (5) héroes fundadores.
2. La posición está dentro del mapa.
3. `posicionLibreParaFundar`: el punto no es tierra de nadie más (`fundacion.dentro_de_zona`: cae en la tierra de cualquier Facción, también la propia; o está a menos de `ZONA_INFLUENCIA.nucleoCiudad` + `sitio` (19 u) de algo construido por **otra** Facción, o a menos de `sitio` (4 u) de unas ruinas de avanzada sin dueño) y está **a `FUNDACION.separacionPlazas` (60) o más de cualquier plaza** (Doc 1.0a; `fundacion.cerca_de_plaza`). El motor lee las cifras del territorio de los bloques (`ZONA_INFLUENCIA`, `FUNDACION.separacionPlazas`, `MERCENARIOS.radioExclusionFundar`). **Y lejos de los nodos** (2026-11-23): el punto ha de estar a `FUNDACION.distanciaMinimaANodo` (10) o más de **todo nodo de recurso** del mapa, explotado o no (`fundacion.cerca_de_nodo`; a 10 exactos se funda), para que la ciudad, que llega a 6,27 u de radio con muralla, no se levante encima de una mina. Es la última comprobación de la posición, después de los campamentos.
4. El terreno no es `cima`, ni `agua`, ni una celda **no transitable** del artefacto (río sin vado, pendiente: la plaza quedaría incomunicada). En Rust las tres comprobaciones de terreno van antes que las de zona y distancia.
5. La Facción existe y no ha llegado al tope de fundación `calcularCapFundacion(nivel de Facción)` (cuenta los asentamientos que ya tiene).

`exigirPuertaDeFundacion` (mínimo de fundadores `FUNDACION.minFundadoresParaFaccionNueva`, ciudadanía previa `exigeCiudadaniaPrevia`) es una función aparte para fundar una **Facción
nueva**; hoy está abierta (1 fundador, sin ciudadanía previa).

Estado inicial:

```
id            = 'asentamiento-<nº de asentamientos existentes>-<round x>-<round y>-t<floor(fundadoEn / 60000)>'
                (el minuto de mundo lo hace único si se refunda donde cayó otro; el id es además la semilla del trazado urbano)
nivel = nivelActual = 1;  rachaMantenimientoSano = 0;  medidorMantenimiento = 100
radioPotencial = ZONA_INFLUENCIA.radioInicial   (§3.1)
poblacion      = { pesants: POBLACION.pesants.inicial, artesanos: 0, nobleza: 0 }
almacen[tipo]  = { cantidad: FUNDACION.materialesIniciales[tipo] ?? 0, capacidad: ALMACEN.capacidadInicialPorRecurso }   (los 29 tipos)
edificios      = centroUrbano (0,0) + FUNDACION.viviendasIniciales viviendas + 1 granja, todos 'activo' y de ámbito 'asentamiento',
                 colocados con sitioEnBarrio sobre una ciudad que solo tiene el centro (ids: 'edificio-<id>-centro-urbano', '-vivienda-inicial-<i>', '-granja-inicial')
cargos         = todos null;  casasCompradas = fundadores;  decisiones = []
protegidaHasta = fundadoEn + OCUPACION.proteccionMinutos         (nace protegida un día, como una plaza recién conquistada)
```

**La fundación con empuje (2026-12-16, decisión del autor).** La plaza nace con `POBLACION.pesants.inicial` pesants y `FUNDACION.viviendasIniciales` viviendas (§14.3, §14.4), y durante las primeras horas de `POBLACION.empujeFundacion.duracionHoras` tiene **empuje**: el factor de impuestos vale 1 (§9.3, sin mirar la cesta) y los pesants crecen con `empujeFundacion.tasaCrecimientoPesants` en lugar de `pesants.tasaCrecimientoBase` (§9.1). Al acabar el empuje vuelve la regla de siempre. La proyección lo enseña en `Asentamiento.empuje_hasta_ms` (campo 89), ausente cuando ya no hay empuje. El coste de la caravana que funda y el de la refundación están en [`Fundacion_Y_Refundacion.md`](Fundacion_Y_Refundacion.md).

A la Facción se le quita `derrotadaPor` (quien vuelve a tener un asentamiento ya no está derrotado), cada fundador recibe ciudadanía, se borran sus solicitudes de ingreso y, **si la Facción ya tenía
algún asentamiento**, gana `NIVEL_FACCION.xp.fundacion` de experiencia (el primero no: es nacer, no crecer). La fundación no cobra nada al almacén (el gasto es el de la caravana de fundación, fuera de aquí). La plaza nace con el orden público en `inicial` (30) y, dentro de su zona, con hasta 3 campamentos de bandidos fundacionales de nivel 1 ([`Orden_Publico.md`](Orden_Publico.md) §1, §6.1).

**Viabilidad** (`Nucleo::viabilidad`, solo lectura, **no impide** fundar): con un sitio que no se pueda fundar, rojo y su motivo. Si se puede, se calcula la tierra que la ciudad **tendría de verdad, con los vecinos de ahora** (§3.1), y en ella se cuentan las parcelas libres de bosque y los nodos de piedra: con las dos cosas en la tierra del radio inicial, verde; si falta alguna, ámbar.

**Plaza condenada.** El aviso cuenta además las parcelas libres y su madera potencial en la tierra que la ciudad tendría con el **techo del nivel 1**, también con los vecinos de ahora; sin ninguna o con menos de `MADERA_MINIMA_POTENCIAL`, la plaza «caerá en ruinas» (`InformeViabilidad.condenada`).

> **Rendimiento en Rust (2026-10-24):** `Nucleo::viabilidad` cuenta parcelas y piedra con la rejilla de 10 u del mapa (`economia::Mapa::parcelas_en` y `piedra_en`, la misma que usa la construcción) en lugar de recorrer el mundo entero: solo mira lo que cae hasta donde llega la tierra en línea recta desde la ciudad, que es lo único que `en_zona` puede aceptar, así que el resultado es idéntico (prueba `la_rejilla_cuenta_lo_mismo_que_el_recorrido_lineal` y misma huella del `batch territorio`). No cambia ninguna regla. Medido en el `batch territorio` (400 Facciones × 30 días, tres corridas alternas): la llamada baja de ~800 µs a ~5 µs, el tiempo en `viabilidad` de 136-155 s a 0,7-1,0 s y la pared del escenario de 250-271 s a 92-121 s; lo que queda es la economía de las plazas (16,8 millones de eventos).

### 3.1 Zona de influencia: la tierra según el terreno

> **Implementado en Rust (2026-12-24, rediseño del 23-12)**: crate `crates/territorio` (`friccion.rs`, `campo.rs`, `tierra.rs`, `linde.rs`) y `crates/nucleo/src/nucleo/tierra.rs`. Pruebas: `rehecho_por_partes_es_igual_que_calcularlo_entero_y_no_depende_del_orden` y las demás de `crates/territorio/src/tierra/pruebas.rs`.

**La regla que lo ordena todo:** lo que funciona empuja o sujeta, y además ve ([`Niebla_De_Guerra.md`](Niebla_De_Guerra.md)). La frontera **no tiene memoria**: depende solo de lo que está en pie ahora, así que lo que avanza al construir retrocede al perderlo.

**La base de la ciudad.** `radioPotencial` es una **cantidad de tierra** (π·r²), no una distancia. Nace con `radioInicial` (24) y **crece solo por obra, nunca por tiempo**: cada edificio completado la agranda `crecimientoPorEdificioCompletado` (2), sin pasar del **techo de su nivel** (`radioMaximoPorNivel`: 30 / 50 / 70 / 80 / 90); subir de nivel solo levanta el techo. No se encoge: ni al arrasar ni al abandonar la ciudad (§11.5). La construcción llama a `AgrandarZona` al completar cada edificio; el ascenso, a `FijarNivelAsentamiento`.

**Celdas y coste.** La tierra se reparte en celdas de 1 u. Entrar en una cuesta `coste³ + 1,2 × bosque`, con 30 más si la pisa un río, y como mínimo 1; el agua no se pasa (`ZONA_INFLUENCIA.terreno`, §14.3). La ciudad llega primero a la tierra que menos cuesta alcanzar andando desde ella (Dijkstra de 8 vecinos). Su **alcance** es el coste de la celda número π·r² en ese orden, y cada punto se mide por su **proporción**: lo que cuesta llegar a él partido por el alcance. Hasta 1 está dentro.

**Las construcciones también empujan.** Los pueblos, aldeas y avanzadas son piezas de la provincia de su ciudad, con su propio radio (`ZONA_INFLUENCIA.empuje`: pueblo 8, aldea 10, atalaya 12, fuerte 18, ciudadela 24) y la misma cuenta.

**Quién se lleva cada celda.**

1. Gana la proporción más baja de todas las piezas que funcionan y llegan: esa es la Facción (empate, la de número menor).
2. **Provincia:** entre las **ciudades** de esa Facción que llegan a la celda, la de proporción más baja. Si no llega ninguna, es de la plaza de la construcción que la ganó (empate, la ciudad de posición menor). Las ciudades de la misma Facción se reparten así la tierra, sin solaparse.
3. **Sitios guardados**, por encima de lo anterior: primero las `nucleoCiudad` (15) u de cada ciudad, pase lo que pase; fuera de ellas, las `sitio` (4) u de cada construcción, funcione o no. Donde se pisan dos, manda el más cercano.
4. El agua no es de nadie. Un trozo de tierra de una Facción sin ninguna pieza suya dentro no es de nadie. Una bolsa sin dueño de menos de `bolsaMaxima` (160) celdas se la queda la provincia que más la rodea.

**Qué funciona.** La ciudad funciona si no está tomada por los rebeldes ni abandonada ([`Orden_Publico.md`](Orden_Publico.md) §10, §11.5). Un pueblo o aldea funciona si está activo, sin ocupar y sin un saqueo en las últimas 12 horas (§14); una avanzada, si está operativa y sin ocupar (mientras se mejora, sigue con la etapa de antes). Con la ciudad tomada o abandonada, **tampoco funciona nada suyo**: la ciudad conserva sus 15 u y sus construcciones sus 4 u, sin empujar ni sujetar. No hace falta guerra para morder tierra ajena, también de una Facción aliada, ni hay tope a lo que varias Facciones pueden morderle a una ciudad. La protección de una ciudad recién fundada o conquistada tampoco lo frena: conserva sus 15 u como cualquiera. Una Leñera conserva su parcela aunque la tierra retroceda y la deje fuera.

**Contacto.** La primera vez que se tocan las tierras de dos plazas de Facciones distintas sale `zona.frontera` (datos `faccionA`, `faccionB`; punto: el borde común) y se anota la pareja en `Estado.contactos`; no se repite aunque el contacto se deshaga. La pareja se borra al caer la plaza.

**Consultas y dibujo.** `Nucleo::en_zona(plaza, punto)` mira la celda del punto y `Nucleo::lazos_zona(plaza)` da el contorno (`Asentamiento.zona`, en lazos: exteriores y huecos), que sigue el borde de las celdas. `Asentamiento.base_por_nivel` (solo para la Facción dueña) lleva, por cada nivel alcanzado, el contorno que tendría la base a su techo sin vecinos. El cliente puede preguntar cómo quedaría la frontera con una avanzada o una ciudad nueva (`pedir_frontera`, que no cambia nada). La tierra es un derivado: no va en la foto ni en el hash, se rehace al cargar y por partes al cambiar lo construido.

## 4. Almacén

- `agregarRecurso(a, r, n)`: `cantidad = min(capacidad, cantidad + n)`. `agregarRecursoConSobrante` además devuelve lo que no cupo.
- `descontarRecursos`: resta sin comprobar; un resultado entre −1e-9 y 0 se redondea a 0 (ruido de coma flotante); uno más negativo se deja negativo (lo vigila el test de invariantes).
- `tieneRecursos`: todos los recursos del coste con `cantidad ≥ coste`.

> **Economía entera (decisión C3b del autor y dudas EE-1/EE-2, 2026-10-24; implementado en Rust ese día, foto `BAN27`).** El almacén guarda **solo unidades enteras** (múltiplos de 1.000 milésimas). **Regla (EE-1): lo que se mueve se redondea hacia abajo; lo que se cobra, hacia arriba.** Hay dos formas de mover (`asentamiento::Almacen`):
> - **Discreta** (`agregar`, `quitar`, `poner`, `devolver`): entran o salen unidades enteras, **redondeando hacia abajo** lo que llega con fracción (lo que no cabe o la fracción se pierde). Un **coste** (`tiene`, `pagar`) se cobra por línea **redondeado hacia arriba**: un coste fraccionario (la reparación al 50 %, una política) nunca sale más barato. El reembolso de una obra quitada de la cola va hacia abajo.
> - **Flujo por minuto** (`producir`, `consumir`): producción de granjas, Leñeras y extractores, extracción de los pueblos, recetas (producto e insumos; los insumos de una receta se redondean hacia arriba a la milésima), comida de la población y de la guarnición, mantenimiento y recaudación. Cada recurso lleva un **resto oculto** en `(−1000, 1000)` milésimas, como la población entera (§9.1): positivo, una unidad a medio entrar; negativo, una unidad a medio consumir. Lo exacto es lo guardado más el resto. Una unidad **entra cuando el resto la completa y sale cuando se completa su consumo** (EE-2), no al empezar a consumirse: con 10 y un consumo de 0,5 por minuto sale una unidad cada dos minutos. El resto no se descarta al cambiar de signo (producción y consumo del mismo recurso se compensan en él); en N minutos entra o sale exactamente la suma entera. El flujo se para en la capacidad (`hueco = capacidad − exacto`), así que «almacén lleno» (§5.5) es `hueco = 0`.
> - **Lo que se ve y lo que se mueve.** Lo que se ve (`Almacen::visible`, la proyección del interior y lo que un héroe recuerda de la plaza) es lo guardado, con la unidad que se está consumiendo. Lo que se mueve, se comercia, se carga o se paga (`Almacen::cantidad`) es lo que hay entero de verdad: lo guardado sin esa unidad empezada (puede ser una menos que lo que se ve). Lo que **lee** la economía para decidir (cobertura del mantenimiento, suministro de comida, insumos de una receta) usa lo exacto. La reserva (§6.3) se compara con lo que se mueve.
> - **Cuentas en ppm.** Un factor es un entero en ppm (1,0 = 1.000.000) y una cantidad, un entero en milésimas. Un decimal del documento pasa a ppm o a milésimas **redondeado al más cercano**. El producto de dos factores (`a × b / 1,0`) y el cociente (`a × 1,0 / b`) se redondean **al más cercano, con las mitades alejándose de cero**: así los errores de una cadena de factores no se acumulan siempre hacia el mismo lado.
> - La **tendencia** «+N/min» del interior (4H T3c) es el neto **exacto** del paso (con el resto), no el salto de las unidades, para que el contador no oscile entre +0 y +1.
> - La foto guarda, por recurso, cantidad, capacidad y resto (`codec_economia`). La auditoría de cambios (`BRONZEAGE_AUDITAR_CAMBIOS=1`) y el batch comprueban en cada versión que **ninguna cantidad almacenada** (almacenes, carros, caravanas, almacén personal, existencias, lo pactado y entregado de un trueque, las órdenes del mercado) tenga fracción (`Nucleo::fracciones_almacenadas`).
> - Diseño y reparto por operación: `Economia_Entera_Plan.md` (retirado el 2026-11-23; sigue en git).
- `ampliarCapacidad(a, r, extra)`: `capacidad = max(0, capacidad + extra)` y `cantidad = min(cantidad, capacidad)` (lo que no cabe se pierde).
- **Capacidad por edificio** (`aplicarCapacidadDeEdificio`, `signo` ±1): el Almacén suma `signo × capacidadPorRecursoAdicional` (600) a **cada recurso que exista**; el Granero suma `signo × capacidadTrigo[nivel]` (4.000 / 6.000 / 8.000 / 12.000) al trigo. El Tesoro suma `signo × capacidadOro` del nivel (20.000 / 60.000 / 150.000, §9.4) al oro. **Los almacenes van al doble desde el 2026-11-05** (decisión del autor: se quedaban cortos): la base de la plaza `ALMACEN.capacidadInicialPorRecurso` 800 (antes 400), el Almacén +600 (antes +300; el tope de Almacenes por nivel no cambia), el Granero ×2 (antes 2.000 a 6.000), el almacén local de pueblos y aldeas 1.000 (antes 500), el de las avanzadas 4.000 el fuerte y 20.000 la ciudadela (antes 2.000 y 10.000) y el almacén personal del héroe 2.000 (antes 1.000; `Comercio_Caravanas.md` §9.2). Caravanas, carros y víveres no cambian.
  Se suma al **entrar en servicio** (obra o reconstrucción terminada) y se resta al dejar de estarlo (daño de un saqueo). Una mejora de Granero suma el **delta** entre niveles.
- Tope de Almacenes por nivel operativo: `NECESIDADES.maximoAlmacenesPorNivel[nivelActual]`, contando los de **cualquier estado**. Tope de Viviendas: §6.5.

## 5. Producción

Cada edificio `activo` produce cada tick, **en el orden del array `edificios`** (importa si el almacén se llena a mitad del recorrido). Todas las cantidades se añaden con tope de capacidad y, si no caben, la producción **se pausa** (§5.5). El orden público de la plaza multiplica la producción de lo que **no es comida** —la Leñera, los extractores de los pueblos y los talleres que no son de comida—, de 0,8 a 1,1 según su estado; las granjas, las aldeas (también la ganadera), el Molino, el Horno, la Quesera, la Bodega y la Prensa quedan exentos, y un pueblo en resistencia o ocupado rinde menos o nada ([`Orden_Publico.md`](Orden_Publico.md) §3, §8.1). Una plaza tomada no produce.

### 5.1 Mano de obra

No hay asignación por edificio: hay una demanda agregada.

```
trabajadoresRequeridosTotal   = Σ EDIFICIO_CATALOGO[tipo].trabajadoresRequeridos   de los edificios ACTIVOS de tipo granja, cantera, lenera, mina, minaCobre, minaEstano, minaHierro, corral
                                (el valor del tipo, no el del nivel interno; un extractor con el nodo agotado sigue contando)
ratioManoObra                 = trabajadoresRequeridosTotal ≤ 0 ? 1 : min(1, pesants / trabajadoresRequeridosTotal)

trabajadoresTransformacion    = Σ niveles[nivelInterno].trabajadoresRequeridos   de los ACTIVOS fundicion, curtiduria, armeria, carpinteria, granFundicion y, en Rust desde la tanda 69, molino, horno, quesera, bodega y prensa
ratioManoObraArtesanos        = trabajadoresTransformacion ≤ 0 ? 1 : min(1, artesanos / trabajadoresTransformacion)
```

La Gran Fundición cuenta como los demás talleres (sus 12 artesanos). **Desde el 2026-12-07** (decisión del autor) la plaza enseña los dos ratios y lo que piden en `Asentamiento.mano_de_obra` (contrato 0.47.0: ratios en ppm, requeridos en milésimas y, aparte, los pesants que piden sus pueblos y aldeas, que en Rust se suman a `trabajadoresRequeridosTotal` junto con los del Molino y el Horno), a quien ve su interior (`Asentamiento::mano_de_obra`). Los pesants que sobran (`pesants − trabajadoresRequeridosTotal`) son el pool de reclutamiento (`poblacionDisponibleParaReclutar`):
pesants → el excedente; artesanos → `artesanos − trabajadoresTransformacion` (≥ 0); nobleza → toda.

### 5.2 Extractores y granjas

| Edificio | Producción por tick | Notas |
|---|---|---|
| Granja | `produccionTrigoDeGranja(nivelInterno) × fertilidadZona × ratioManoObra × factorProduccionTrigo` | `produccionTrigoDeGranja` = `niveles[nivel].produccionBaseTrigo`: **5,333** (2/3 de 8 desde el 2026-12-17, decisión del autor: con la fertilidad 0,75 da 4 en vez de 6, y el trigo de la plaza sostiene unos 400 habitantes en vez de los 600 del tope del nivel 1, para que el jugador busque otras fuentes de comida; 8 desde el 2026-12-05, Comida y logística; eran 80), y la Granja **no sube de nivel** (decisión del autor del 2026-11-11: un solo nivel y 2/3 de los 120 de antes; del 2026-10-27 al 2026-11-11 tenía cuatro niveles, 120/180/240/360, el doble de las del TypeScript, 60/90/120/180). Las granjas de las aldeas llevan la suya desde el 2026-12-05 (`cultivos.<cultivo>.produccion`, trigo 8; §14.0) |
| Leñera | `produccionBaseMadera × bosque.densidad × ratioManoObra` | no usa fertilidad ni tecnología; si el bosque no existe, no produce. `produccionBaseMadera` = **8** desde el 2026-11-01 (antes 5; nota de abajo) |
| Cantera, Mina (oro), Mina de cobre / estaño / hierro, Corral (en Rust, todos fuera de la ciudad: la Cantera y las minas solo en un pueblo extractor, §14, la Cantera desde el 2026-11-01; el Corral, solo en la aldea ganadera desde el 2026-10-27, §14.0, que no usa esta fórmula: desde el 2026-12-02 ya no tiene producción base y no extrae de ningún nodo) | `mapa.extraer(nodo del pueblo, produccionBase × ratioManoObra × factorTecnologia)` | rinde piedra, oro, cobre, estaño, hierro. Solo si el nodo tiene stock. `produccionBase` = **10** en la Cantera y en las cuatro minas desde el 2026-11-09 (antes oro 4, cobre 5, estaño 3 y hierro 5; nota de abajo) |

> **Una parcela produce más (decisión del autor del 2026-11-01).** Con el bosque en manchas del generador (`Generacion_Del_Mundo.md` §8) hay parcelas por todo el mapa, pero menos juntas: junto a los campamentos, una plaza nueva tiene ahora 2 parcelas libres en la zona de su techo del nivel 1 (10 u), donde antes lo normal eran 4. El autor no quiere más parcelas juntas: las 4 parcelas son todo el espacio inicial de una plaza, así que tenerlas debe ser raro. Una plaza debe **sobrevivir con 1 parcela, ir bien con 2, ir sobrada con 3 y sobradísima con 4**. Por eso sube lo que da cada parcela: `produccionBaseMadera` de la Leñera pasa de 5 a **8**. Con la densidad mediana de una parcela (0,63, igual que antes), una Leñera con toda su mano de obra da unos 5 de madera por minuto, el doble del mantenimiento de madera de una plaza con 40 edificios (~2,5); dos dan unos 10, lo que daba la madera potencial mediana de una plaza nueva antes del cambio (9,9). El umbral de plaza condenada (`MADERA_MINIMA_POTENCIAL`, 3 por minuto) no cambia; como se mide con la producción de la Leñera (`produccionBaseMadera × Σ densidades`), basta con una parcela de densidad 0,375. Medido con la semilla 42 (mundo `e5c637d4…`) en los sitios verdes a 50-160 u de cada campamento: la mediana de madera potencial pasa de unos 6.400 milésimas (con 5) a unos 10.200 (con 8).

> **Todas las minas a 10 por minuto (decisión del autor del 2026-11-09; la de oro baja a 3 el 2026-12-16, abajo).** La Mina (oro), la de cobre, la de estaño y la de hierro producen de base **10** por minuto, lo mismo que la Cantera (antes 4, 5, 3 y 5). La escasez del estaño ya la dan sus pocos yacimientos (máximo 2 vetas por región, `Generacion_Del_Mundo.md`), así que su mina no tiene por qué rendir además menos que las demás. Solo cambia la producción: el coste en madera, el tiempo de obra y los trabajadores de cada extractor siguen igual, y la Leñera (8 por la densidad de su parcela) y el Corral no se tocan. **2026-11-10:** sus nodos eran además los más pequeños (50 a 150) y, con 10 minutos de regeneración por cada vez que se vacían, el estaño sacaba de media la mitad que los demás; desde entonces nacen con 300 a 600 ([`Generacion_Del_Mundo.md`](Generacion_Del_Mundo.md), nodos de estaño grandes), y la Cantera y las minas suben hasta el nivel 3 (10 / 20 / 30 por minuto, §14).

**Materias raras y mina de oro (2026-12-16, decisión del autor).** Cada extractor de mapa da, además de su recurso, una **materia rara** por cada `PUEBLOS_EXTRACTORES.comunPorRaro` unidades del recurso común que saca: la Cantera da alumbre, la mina de cobre cobre arsenical, la de estaño casiterita pura y la de hierro hierro meteórico (`PUEBLOS_EXTRACTORES.extractor.raros`; la mina de oro no da ninguna). La piel de toro la da la cría: `ESPECIES.vacuno.productos.pielDeToro`, por cabeza (§14.0). Los raros son recursos como los demás (se comercian a un precio base propio, [`Comercio_Caravanas.md`](Comercio_Caravanas.md) §3.1) y los piden las recetas de calidad (§5.3). La **mina de oro** produce `produccionBaseOro` por minuto, por el factor de su nivel (§14).

**Lo que se enseña (2026-12-07, decisión del autor).** Lo que darían sus Granjas y Leñeras activas con toda la mano de obra, por recurso y minuto (la fórmula de arriba con `ratioManoObra = 1`, sin el tope del almacén), viaja en `Asentamiento.extraccion_con_todos` (contrato 0.48.0; `Nucleo::extraccion_de_plaza`, con la fertilidad de la zona y la densidad de cada parcela del paso de minuto; las dos usan `asentamiento::produccion::deseado`). Por `mano_de_obra.ratio_pesants` es lo que entra: la Extracción del cliente lo enseñaba con la base del catálogo, sin densidad ni fertilidad. Prueba: `la_plaza_enseña_lo_que_rinde_su_extraccion_con_todos` (`nucleo`, `tests/consumo.rs`).

- **`fertilidadZona`** (`mejorFertilidadEnZona`): la mayor `mapa.fertilidadEn` de una lista de candidatos = la posición del asentamiento + `SITIO.muestrasFertilidad` (40) puntos `i = 0..39` en
  `(pos.x + cos(2π·i/40)·r, pos.y + sin(2π·i/40)·r)` con `r = ((i mod 5)/5) · radioPotencial`, quedándose con los que caen en la tierra de la plaza (aquí `r` es hasta donde llega esa tierra en línea recta, `radio_que_cubre`, no la cantidad `radioPotencial`). Todas las Granjas
  del asentamiento comparten este único valor.
  **Implementado en Rust (paridad P8, 2026-10-27):** `Nucleo::fertilidad_de_zona` (`nucleo/zonas.rs`), que el `Exterior` de cada paso lleva en ppm. La zona es la tierra real de la plaza (§3.1), el radio es `radio_que_cubre` en
  ese momento y los 40 senos y cosenos van en una tabla de enteros en ppm (el paso es determinista en cualquier máquina; una muestra puede caer a una milésima de donde la pone la coma flotante). El raster del artefacto es u8 (255 = 1,0); una muestra fuera del mapa no cuenta y,
  si no queda ninguna, la fertilidad es 0. `SITIO.muestrasFertilidad` es una constante del núcleo (`MUESTRAS_FERTILIDAD`), no un parámetro cargado. Prueba: `las_granjas_rinden_con_la_mejor_fertilidad_de_la_zona` (`tests/territorio.rs`).

<!-- parametros:SITIO -->
```json
{
  "muestrasFertilidad": 40
}
```
<!-- /parametros -->

- **`factorTecnologia`** = producto de `bonusProduccion.factor` de las tecnologías adoptadas cuyo `bonusProduccion.recurso` coincide con el recurso del extractor (p. ej. `canteria` ×1,5 la piedra).
  **Implementado en Rust (2026-10-25, 6C):** es el `factor_tecnologia` del `Exterior` de cada plaza (`tecnologia::adopcion::factor_produccion` sobre las adoptadas de su Facción), en ppm, que multiplica el ritmo de sus extractores y de los de sus pueblos antes del resto oculto (lo mismo mira el ingreso bruto del ascenso); sin ninguna adoptada con bonus vale 1 sin mirar más.
- **Extracción**: el extractor pide `min(produccionBase × …, espacio libre del almacén para ese recurso)` y `mapa.extraer` devuelve `min(pedido, stock)`: **solo se gasta del yacimiento lo que cabe**. El stock es `cantidadInicial − extraído`. Si tras extraer el stock llega a 0, se emite
  `construccion.yacimiento_agotado`.
- **Regeneración** (`mapa.avanzarRegeneracion`, global del tick): un nodo con stock 0 que aún no tiene calendario agenda `instante + cooldown` (`REGENERACION_NODOS`: 10 min); cuando
  `instante ≥ calendario` se borra lo extraído y el nodo vuelve a su cantidad inicial. Evento `mapa.yacimiento_regenerado`.
  **Implementado en Rust (paridad P8, 2026-10-27):** el stock vivo es `economia::StockNodo` y la regeneración se aplica **al volver a extraer** pasado el cooldown (contado desde el instante en que se agotó), no con un barrido: como los extractores piden cada minuto,
  el nodo vuelve en el primer paso de la plaza tras el cooldown. El paso anota `construccion.yacimiento_agotado { nodo, recurso, pueblo, tipo }` (recurso y tipo por su índice; el `pueblo` solo si lo explota uno; desde el 2026-12-02 ningún edificio explota nodos, así que ya no lleva `edificio`) cuando una extracción deja el nodo a 0
  y `mapa.yacimiento_regenerado { nodo, recurso }` cuando un nodo vacío vuelve a dar; los oye la Facción de la plaza que extrae. Un nodo agotado que nadie vuelve a explotar no emite el regenerado hasta que alguien lo explote. Prueba: `la_extraccion_anota_el_nodo_que_se_agota_y_el_que_se_regenera` (`economia.rs`).
- **Bosques** (en la reconstrucción: parcelas, ver nota en `Generacion_Del_Mundo.md` §10.3): en el TypeScript un bosque admitía 1, 2 o 3 Leñeras según su radio (`LENERA_POR_BOSQUE`); en Rust cada Leñera explota
  una parcela y su producción depende de la densidad de esa parcela (el bloque `LENERA_POR_BOSQUE` se quitó el 2026-11-11: el motor no lo leía).
- **Nodos reclamados**: un yacimiento lo explota un solo pueblo extractor de **todo el mundo** (`Estado::nodos_reclamados`: el nodo de cada pueblo de todas las plazas; desde el 2026-12-02 ningún edificio de ciudad reclama nodos; las Leñeras se cuentan aparte por parcela).

### 5.3 Recetas (`avanzarRecetas`)

Para cada edificio `activo` con `niveles` (fundicion, curtiduria, armeria, carpinteria, granFundicion y, en Rust, molino, horno, quesera, bodega y prensa), en el orden del array; para cada receta del **nivel interno actual** en el orden del catálogo
(una receta puede consumir lo que otra produjo este mismo tick):

```
saltar si  recetasPausadas contiene receta.produce   ó  falta la tecnología  ó  receta.requiereEdificio no está (algún edificio activo de ese tipo con nivelInterno ≥ nivel)
cantidad = produccionBase × ratioManoObraArtesanos × factorProduccionTalleres × (buey ? factorBuey : 1)       ; el buey solo existe en el molino (tanda 69)
para cada insumo:  disponible = max(0, almacen[insumo].cantidad − reserva[insumo]);  cantidad = min(cantidad, disponible / porUnidad)
espacio = capacidad − cantidad de receta.produce;  si cantidad > espacio: cantidad = espacio y el edificio queda marcado pausadoPorAlmacenLleno
si cantidad ≤ 0: nada
descontar  porUnidad × cantidad  de cada insumo;  añadir cantidad de receta.produce
```

- Con el producto sin sitio la receta **para**: solo se fabrica (y solo se consumen los insumos de) lo que cabe.
- `reserva` es la misma de la auto-construcción (§6.3): un taller nunca baja un recurso por debajo de lo que el mantenimiento y la comida van a cobrar, más la reserva manual del Tesorero.
- **No hay penalización por distancia** entre el taller y sus fuentes (se descartó el 2026-10-11): la posición de un edificio dentro de la ciudad no cambia lo que produce.
- `factorProduccionTalleres` es el producto de las decisiones de la ciudad (§12: Gremial ×1,15; Plazas mayores ×0,9).
- Las recetas devuelven además la cantidad fabricada por recurso, que alimenta los logros de Tecnología.

> **Implementado en Rust (2026-11-08, tanda 69): los cinco edificios de la comida.** Cinco tipos nuevos del catálogo (§14.1) que se encargan **solo a mano** (la auto-construcción no propone ninguno, §6.2) y **sin tecnología** (autor, 2026-11-08: piden solo el nivel de la plaza; el árbol de tecnologías no cambia). Son talleres como los demás (`Tipo::es_taller`: `factorProduccionTalleres`, recetas pausables con `alternarReceta`) y tienen un solo nivel interno. **El molino y el horno los trabajan los pesants** (autor, 2026-11-08: de pesants para pesants; `Tipo::taller_de_pesants`): sus trabajadores cuentan con los de la Granja y la Leñera (`ratioManoObra` de los pesants) y no traen artesanos. La quesera, la bodega y la prensa los trabajan artesanos (`ratioManoObraArtesanos`). Código: `crates/asentamiento/src/{catalogo,produccion}.rs`.
>
> | Edificio | Nivel de plaza | Receta (por minuto, con la mano de obra entera) | Trabajadores |
> |---|---|---|---|
> | **Molino** | 1 | 4 de **harina** de 2 de trigo (medio por unidad: 1 trigo da 2 harinas, desde el 2026-12-02; antes 1 por unidad) | 2 pesants |
> | **Horno** | 1 | 4 de **pan** de 4 de harina (1 por unidad) | 2 pesants |
> | **Quesera** | 2 | 4 de **queso** de 8 de leche (2 por unidad) | 2 artesanos |
> | **Bodega** | 3 | 1 de **vino** de 2 de uva, o 1 de **cerveza** de 2 de cebada (2 por unidad; una de las dos, abajo) | 3 artesanos |
> | **Prensa** | 4 | 1 de **aceite** (de oliva) de 2 de aceituna, o 1 de **aceite de sésamo** de 2 de sésamo (2 por unidad; una de las dos, abajo; hasta el 2026-11-12 las dos daban `aceite`) | 3 artesanos |
>
> **Las cifras de las recetas son provisionales, a calibrar con el batch.** Son las del catálogo (`EDIFICIO_CATALOGO`, §14.1). El 2026-12-02 (entrada 83) subieron a 10 de harina y de pan, 5 de queso y 8 de vino, cerveza y cada aceite por minuto (antes eran 4 de harina y de pan, 2 de queso y 1 de vino, cerveza y cada aceite, pensadas para la ración fija de unas 100 cabezas), porque con la saciedad (§9.2) una plaza llena pide mucho más; el 2026-12-05 (Comida y logística, constantes ÷10) volvieron a las de la tabla. Los insumos por unidad, el buey del molino, los topes por plaza y las recetas únicas de la bodega y la prensa no cambian. Con 3 prensas (el tope por plaza) salen 3 de aceite por minuto. Como cualquier receta, produce solo lo que cabe en el almacén y lo que alcanzan los insumos (`disponible − reserva`).
>
> **Implementado en Rust (2026-12-02, entrada 83).** `produccionBase` de las recetas del molino, el horno, la quesera, la bodega y la prensa en `EDIFICIO_CATALOGO` (§14.1).
>
> **El molino, 1 trigo → 2 harinas (2026-12-02, decisión del autor).** Con 1 por unidad, 1 pan costaba 1 trigo y moler no rendía nada frente a comer el trigo. Ahora `consumePorUnidad.trigo` del molino es **0,5**: con la misma producción (10 de harina por minuto, 20 con buey) gasta la mitad de trigo, y 1 trigo acaba en 2 panes. El horno sigue a 1 harina por pan. Prueba: `cada_receta_de_la_comida_convierte_su_materia_en_su_bien_con_la_mano_de_obra_entera` y `con_buey_el_molino_produce_el_doble_gastando_lo_mismo_por_unidad` (`produccion.rs`). **Pide partida nueva** (el catálogo entra en la huella de las reglas).
>
> **El buey del molino.** Un molino admite **un buey**, que se compra con la orden `asignarBuey` (§13) al precio del buey de una caravana (`ANIMAL_CATALOGO.buey.costo`, 12 de oro; autor, 2026-11-08) y se queda allí: con él la receta produce `factorBuey` (2) veces más gastando lo mismo por unidad, y sigue limitada por el trigo que haya. `Edificio.buey` va en la foto (desde `BAN59`) y en la proyección (`Edificio.buey`). Se puede comprar con el molino **aún en obra** (no se mira el estado) y **se pierde con el molino**: al cancelar su obra (§6.4), en las ruinas de la plaza y, sin devolver nada, cuando una conquista lo deja **dañado** (`aplicar_conquista`, Combate §8; el molino reconstruido nace sin buey).

>
> **Una receta a la vez en la bodega y la prensa (autor, 2026-11-09).** La bodega tiene dos recetas (vino de uva, **cerveza de cebada**) y la prensa dos (aceite de oliva de aceituna, **aceite de sésamo** de sésamo), pero cada edificio trabaja **una sola**: la de su **insumo activo** (`Edificio.receta`, en la foto desde `BAN60` y en la proyección), que elige el Gobernador o el Maestro de Obras con `elegirReceta` (§6.4, §13). `TALLERES_DE_UNA_RECETA` da el tope de edificios de cada tipo por plaza y cuántas recetas distintas puede trabajar la plaza según su nivel operativo (un nivel que no está usa el más alto por debajo; por debajo del primero, el primero). Código: `crates/asentamiento/src/recetas_unicas.rs`.
>
> - **Hasta 3 bodegas y 3 prensas por plaza** (`maximoPorPlaza`), de cualquier estado: la cuarta se rechaza al encargarla (`obra.tope_por_plaza`, §6.4).
> - **Recetas distintas por plaza**: la bodega, **una** en los niveles 3 y 4 (vino **o** cerveza) y **las dos** en el 5; la prensa, **siempre una** (aceite de oliva **o** de sésamo). Se mira **al elegir**: una elección que pasaría del tope se rechaza (`receta.tope_por_plaza`); cuentan los edificios de cualquier estado.
> - **Receta de partida.** Un edificio nuevo nace con la receta que ya trabaja la plaza en ese tipo (la del de menor id que no esté parado) o, si no hay ninguno, con la primera del catálogo (vino; aceite de oliva). Uno sin receta guardada trabaja también la primera. Vale lo mismo si lo encarga el jugador (`anadir_manual`) que si lo levanta la auto-construcción (2026-12-21: antes la automática lo dejaba sin receta guardada, DT-29); prueba `la_armeria_levantada_por_la_auto_construccion_nace_con_la_receta_que_la_plaza_ya_trabaja`.
> - **Recetas paradas.** Si la plaza baja de nivel y trabaja más recetas distintas de las que caben (vino y cerveza al bajar del 5), siguen las primeras por el menor id de edificio que las usa y **paran** las demás: sus edificios no producen (siguen contando como puestos de trabajo) hasta que la plaza recupere el nivel o se les elija otra receta. No se guarda: se deriva cada minuto (`recetas_paradas`) y la proyección lo dice en `Edificio.receta_parada`.
> - `alternarReceta` (§5.4) sigue valiendo encima: para por el recurso producido en todos los talleres.

> **Talleres de una receta y raros (2026-12-16, decisión del autor).** La regla de la bodega y la prensa se extiende a **todos los talleres con varias recetas por nivel**: la bodega, la prensa, la **armería**, la **fundición**, la **curtiduría** y la **gran fundición** (`Tipo::de_una_receta`) trabajan **una sola receta a la vez**, la elegida con `elegirReceta` (§6.4). Lo que cambia es el nombre de la elección: el campo sigue llamándose `insumo` en el contrato, pero ahora es el **recurso que se produce** (vino, cerveza, aceite, aceite de sésamo, arma de cobre, lingote de cobre…), no lo que se consume. El tope de edificios por plaza de `TALLERES_DE_UNA_RECETA` solo sigue limitando la bodega y la prensa; la armería, la fundición y la curtiduría se limitan por `NECESIDADES.maximoTransformacionPorNivel` (§6.5) y la gran fundición es una por Facción. Un edificio nuevo nace con la receta que la plaza ya trabaja en ese tipo o, si no hay ninguna, con la primera de su primer nivel (la armería, el arma de madera).
>
> - **Ritmos por nivel.** En la **armería** cada receta rinde ×1, ×1,5 y ×2 en los niveles 1, 2 y 3 (la fundición y la curtiduría no siguen esa escala: sus cifras por nivel son las del catálogo); la armadura básica sale de la armería de nivel 2 en adelante. Las cifras de cada receta, en `EDIFICIO_CATALOGO` (§14.1).
> - **Raros en las recetas.** Las recetas de calidad piden materias raras (el curtido pide alumbre y el cuero de calidad piel de toro; el resto, en el catálogo) y la armadura de bronce pide además cuero de calidad. Los raros salen de los extractores y de la cría (§5.2) o se compran en el mercado (el campamento de mercenarios los vende a 50 con cupo, [`Comercio_Caravanas.md`](Comercio_Caravanas.md) §9).
> - **Las tropas.** Las recetas de arma y armadura de la armería y la fundición dan lo que piden las recetas de la tropa de reposición ([`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md) §12.1).

<!-- parametros:TALLERES_DE_UNA_RECETA -->
```json
{
  "bodega": { "maximoPorPlaza": 3, "recetasDistintasPorNivel": { "3": 1, "4": 1, "5": 2 } },
  "prensa": { "maximoPorPlaza": 3, "recetasDistintasPorNivel": { "4": 1, "5": 1 } }
}
```
<!-- /parametros -->


### 5.4 Recetas pausadas

`alternarReceta` añade o quita un recurso de `recetasPausadas`; la pausa vale para **todos** los talleres de la plaza que fabriquen ese recurso (incluida la Gran Fundición).

### 5.5 Almacén lleno

`pausadoPorAlmacenLleno` se pone a `true` en un edificio cuando su producción de este tick quedó limitada por el espacio del almacén y a `false` cuando no. Un **extractor** o una **receta** pausados no gastan
yacimiento ni insumos por lo que no cabe (§5.2–5.3); la **Granja** y la **Leñera** (que no gastan nada) simplemente no suman lo que no cabe.

## 6. Construcción

### 6.1 Ciclo de una obra y orden dentro de `avanzarConstruccion`

Estados: `en_cola` (pagado, esperando cuadrilla) → `en_construccion` (con `completaEn`) → `activo`. **El pago ocurre al encolar**, no al empezar. **Desde el 2026-12-11 una mejora de nivel interno también pasa por la cola** (§7): el edificio sigue `activo` con la marca `mejora_en_cola` (pagada, esperando cuadrilla) hasta que arranca y pasa a `mejora` en curso.

```
Paso 1 — para cada edificio, en orden:
    en_construccion:  si completaEn existe e instante < completaEn → sigue.
                      si no (incl. completaEn ausente) → completa: evento construccion.edificio_completado; edificiosCompletados += 1;
                      capacidad de Almacén/Granero (+, nivel 1 si es nuevo; el que conserve si es reconstrucción);
                      si es 'mercado' y no era una reparación: nacen los puestos del nivel 1 (§6.6; los de un Mercado reparado siguen en la ciudad, 2026-11-29);   resultado: activo, completaEn y danado borrados.
    en_cola:          se trata en el Paso 2.
    activo:           produce (§5.2).
Paso 2 — arranque de obra:
    cupo = max(0, maximoEnConstruccionSimultanea − cuadrillasOcupadas(edificios AL EMPEZAR EL TICK))
    para cada en_cola ordenado por prioridad desc (estable):
        si cupo ≤ 0 y no es 'danado' → sigue en cola
        si es 'danado': cobra ceil(costo × fraccionCosteReconstruccion) por recurso; si no hay → espera; factorDanado = fraccionCosteReconstruccion
        evento construccion.iniciada;   estado = en_construccion;   completaEn = instante + max(1, round(tiempoConstruccionMinutos × factorTiempoConstruccion × factorDanado)) min
        si no es 'danado': cupo −= 1
Paso 3 — reserva = reservaDinamicaConstruccion(edificios ya actualizados, almacén actual, lo que comen población y guarnición) + reservaManual   (§6.3). Se calcula UNA vez y no se rehace.
Paso 4 — recetas (§5.3), con esa reserva.
Paso 5 — mejoras de nivel interno (§7), con esa reserva.
Paso 6 — radioPotencial = min( radioMaximoPorNivel[nivel alcanzado], radioPotencial + crecimientoPorEdificioCompletado × obras terminadas en el Paso 1 )
Paso 7 — si no autoConstruccionPausada: evaluarNecesidades (§6.2) → nuevos proyectos pagados y encolados; evento construccion.necesidad_detectada por cada uno.
Paso 8 — avanzarObraDeRecintos (Murallas.md §5), con la misma reserva.
Resultado: edificios = [edificiosBase, ...nuevosProyectos]   (el orden del array es el historial de crecimiento: NO se reordena, ver Trazado_Urbano.md)
```

> **En Rust (2026-10-22) los pasos 1 y 2 ya no son un bloque del paso de minuto**, y el bloque de arriba es el del TypeScript. Completar las obras (Paso 1) y terminar mejoras (Paso 5, primera mitad) y ascenso ocurren en su instante exacto con su cita (§1); el Paso 2 se ejecuta al fin de una obra o mejora (con la cuadrilla que libera), al encargar una obra a mano y en el paso de minuto (las comprometidas por la auto-construcción y las reconstrucciones), y **mide las cuadrillas en ese instante**, no «al empezar el tick» (`cupo = max(0, maximoEnConstruccionSimultanea − cuadrillasOcupadas ahora)`). Los pasos 3 a 8 siguen en el paso de minuto en ese orden.

Consecuencias de orden que conviene saber (TypeScript):

- Un proyecto comprometido en el tick *t* arranca como pronto en *t+1*; una obra de *m* minutos que arranca en *t+1* se completa en el primer tick con `instante ≥ completaEn` (= *t+1+m*).
- El Paso 2 mide las cuadrillas con el estado **de principio de tick**: una obra que se completa en el Paso 1 no libera hueco hasta el tick siguiente. En cambio las mejoras (Paso 5) ven el estado ya actualizado. *(En Rust no: el hueco se libera en el instante del fin, §1.)*
- `cuadrillasOcupadas` = edificios `en_construccion` **no `danado`** + edificios con `mejora` en curso. Un edificio con `mejora_en_cola` no ocupa cuadrilla, pero **sí cuenta en la cola** (`en_cola` = edificios `en_cola` + mejoras en cola, y es lo que topa `maximoEnCola`); arranca, con los edificios nuevos, por el mismo orden de `prioridad` (Rust, `Edificio::en_cola`, `arrancar_obras`).
- El radio crece también por **reconstrucciones** terminadas, y estas también dan experiencia de Facción: `edificiosCompletados` no distingue.
- Las **mejoras** que terminan no suman al radio ni a la experiencia.

### 6.2 Auto-construcción (`evaluarNecesidades`)

Cada candidato recibe `score = base de su banda + urgencia(0–100, recortada) + bonus` y se compromete en orden de score descendente mientras haya cupo y fondos. El cupo cuenta **todos** los edificios `en_cola`, también los dañados que esperan su reparación, igual que la orden manual (§6.4; decisión del autor del 2026-11-29: hasta entonces la auto-construcción no contaba los dañados). Las bandas no se solapan
(`SCORE_BANDAS`): supervivencia 10000 > extractorBase 5000 > crecimiento 1000 > manual 900 > transformación 500. **En Rust, desde el 2026-11-01, sin la banda `extractorBase`**: la auto-construcción ya no propone ningún extractor (la Cantera, la última que proponía, solo se explota con un pueblo extractor, §14), y con ella se fue el bloque `EXTRACTOR_DESEMPATE` (el bonus por minutos sin cupo).

**Reglas generales de elegibilidad de cualquier candidato:**
- `puedePagar(tipo)`: la Facción tiene la tecnología que pide el tipo (`requiereTecnologia`) **y** `puedeIniciarConstruccion` sobre el almacén **entero** del tick (se pregunta *antes* de buscar sitio porque la colocación es lo más caro del tick; es conservador: solo descarta lo que el commit iba a rechazar igualmente).
- `proyectoEnCurso(tipo)`: ya hay un edificio de ese tipo que no es `activo`, o ya se propuso uno en esta pasada (evita que dos ramas elijan el mismo bosque o nodo).
- `puedeIniciarConstruccion(almacén, coste, tipo, reserva)`: `tieneRecursos` y, para cada recurso del coste con `reserva > 0`: `disponible − coste ≥ reserva`. **Exentos**: la Granja ignora la reserva de trigo y la Leñera la de madera
  (`RECURSO_PROPIO`), porque son la única forma de recuperarlos.
- Los ids nuevos son `edificio-<id asentamiento>-<contador>`, con el contador empezando en `edificios.length` y saltando los ya usados; **cada candidato propuesto consume un número**, se comprometa o no.

**Candidatos, en el orden en que se proponen** (el orden de propuesta desempata scores iguales: el sort es estable):

| # | Candidato | Condición | Score |
|---|---|---|---|
| 1 | **Granja**. **En Rust, ninguna desde el 2026-11-02** (decisión del autor, para darle sentido a la aldea agrícola): la ciudad tiene solo la Granja de la fundación, que **no se mejora desde el 2026-11-11** (un solo nivel en `EDIFICIO_CATALOGO`; antes se mejoraba como cualquier edificio, §7), y el trigo de más sale de las aldeas (§14.0). En el TypeScript: | `(granjas activas = 0 ∨ enDeficitProyectado)` ∧ `granjasPendientes < límite` ∧ `puedePagar` ∧ hay sitio | supervivencia + (`granjas activas = 0` ? 100 : `deficitRatio × 100`) |
| 2 | **Leñera** | leñeras **activas** `< EXTRACCION_MAXIMOS.porTipo` ∧ ¬`proyectoEnCurso` ∧ `puedePagar` ∧ hay bosque con hueco en la zona (`bosqueParaLenera`) ∧ hay sitio local | supervivencia + (0 activas → 100; `madera < reserva.madera` → 90; si no 30) |
| 3 | **Extractores**: cantera, corral, minaCobre, mina, minaEstano, minaHierro (en este orden). **En Rust, ninguno desde el 2026-11-01**: los minerales y la Cantera, también la primera, solo se explotan con un pueblo extractor (§14; los minerales y las demás Canteras desde la fase 3C), y el Corral solo existe en la aldea agrícola desde el 2026-10-27 | `necesitaNuevoExtractor` ∧ ¬`proyectoEnCurso` ∧ `puedePagar` ∧ hay nodo libre y, si es interno (corral), sitio local | extractorBase + (alguna fuente viva ? 40 : 100) + `min(ticksSinCupo × bonusPorMinutoStarved, bonusMaximo)` |
| 4 | **Vivienda** | (`capacidad de pesants = 0` ∨ `ocupaciónMáx ≥ umbralViviendaOcupada`) ∧ ¬pendiente ∧ ¬`alcanzoTopeDeViviendas` ∧ `puedePagar` | crecimiento + `ocupaciónMáx × 100` |
| 5 | **Granero** | trigo `cantidad/capacidad ≥ umbralAlmacenAmpliacion` ∧ no hay granero activo ∧ ¬pendiente ∧ `puedePagar` | crecimiento + `ocupaciónTrigo × 100` |
| 6 | **Almacén** | mayor ocupación de cualquier recurso con capacidad > 0 `≥ umbralAlmacenAmpliacion` ∧ ¬pendiente ∧ ¬`alcanzoTopeDeAlmacenes` ∧ `puedePagar` | crecimiento + `ocupaciónMáx × 100` |
| 7 | **Curtiduría / Armería / Fundición** (a lo sumo **una** en vuelo de las tres, y solo **una** propuesta por pasada: el primero de la lista que valga) | `nivelActual ≥ requisitoNivelBase('fundicion')` (= 1 desde el 2026-12-16; antes 2) ∧ ninguna de las tres pendiente; para cada tipo en ese orden: ¬`alcanzoTopeDeTransformacion` ∧ `tieneInsumoDeArranque` ∧ `puedePagar` ∧ hay sitio | transformación (sin urgencia) |
| 8 | **Carpintería** | `nivelActual ≥ requisitoNivelAsentamientoConstruccion` (2) ∧ ¬tope ∧ ¬pendiente ∧ `puedePagar` ∧ hay sitio | transformación |

> **Talleres desde la plaza 1 (2026-12-16).** El candidato 7 mira el nivel de construcción de la Fundición, que desde ese día es 1: la auto-construcción levanta armería y fundición ya en la plaza 1. La Curtiduría sigue en la 2: cada tipo pide además su propio nivel de construcción, y en la plaza 1 la Curtiduría no se propone (antes se proponía, la obra se rechazaba y la pasada se perdía para los otros dos). Sus artesanos cuentan para los 400 habitantes que pide el nivel 2 (§11.1), así que no frenan el ascenso.

> **Implementado en Rust (2026-11-08, tanda 69):** la auto-construcción **no propone ninguno de los cinco edificios de la comida ni la estatua** (molino, horno, quesera, bodega, prensa y estatua solo se hacen a mano, §6.4); no están entre los candidatos de arriba. Prueba: `la_auto_construccion_nunca_levanta_ninguno_de_los_cinco_edificios_de_la_comida` (`crates/nucleo/tests/molino.rs`).

Definiciones auxiliares:

- **Déficit de trigo** (solo el TypeScript: en Rust no hay candidato Granja desde el 2026-11-02 y con él se fue `maximoGranjasPendientesEnDeficit`): `produccionActual = Σ por granja activa de produccionTrigoDeGranja(nivel) × fertilidadZona × ratioManoObra × factorProduccionTrigo`;
  `consumoActual = consumoComidaPoblacion + ración de la guarnición`; `enDeficitTrigo = produccionActual < consumoActual`.
  El **objetivo proyectado** usa una población `max(real, capacidad de Vivienda)` por clase: `enDeficitProyectado = produccionActual < consumoObjetivo`; `deficitRatio = (consumoObjetivo − produccionActual)/consumoObjetivo`.
- **`granjasPendientes`** = granjas con estado ≠ activo; **`límite`** = `maximoGranjasPendientesEnDeficit` (3) si `enDeficitTrigo`, si no 1.
- **`necesitaNuevoExtractor`**: de los edificios de ese tipo (en cualquier estado) cuenta los que tienen fuente viva (`stock > 0`): si ninguno → sí; si no → `vivos < EXTRACCION_MAXIMOS.porTipo`.
- **Sitio del extractor mineral/cantera/corral**: el nodo de ese tipo **más cercano a la posición del asentamiento** (empates por orden de generación del mundo) con stock, en la tierra de la plaza (§3.1), no reclamado y cuyo terreno no sea `cima`. Cantera y minas se plantan en la posición del nodo (ámbito `mapa`); el Corral conserva el `fuenteId` pero se coloca en la ciudad.
- **`ocupaciónMáx` de Vivienda**: `max(pesants/capacidadPesants, artesanos/capacidadArtesanos)`; una capacidad ≤ 0 cuenta como ocupación 1.
- **`tieneInsumoDeArranque(tipo)`**: alguna receta del **nivel 1** del tipo consume un insumo con `cantidad > 0` en el almacén (sin recetas → verdadero). La Armería casi siempre pasa (Arma de Madera pide solo madera).
- **Topes de transformación** (`MAXIMO_TRANSFORMACION_POR_NIVEL[nivelActual]`: 2→3, 3→5, 4→5, 5→5; nivel 1 sin tope): cuentan los edificios de ese tipo en cualquier estado.
- **Anclas**: si el edificio necesita un barrio nuevo, al comprometerse nace con él un **ancla** (un edificio gratis y `activo`: plaza, pozo, parque, plaza de armas, patio de gremios; [`Trazado_Urbano.md`](Trazado_Urbano.md) §7). Preguntar por sitio no crea nada (desde el 2026-12-24).

**Commit único:**

```
cupo = max(0, maximoEnCola − nº de edificios en_cola)
para cada candidato por score desc (estable):
    si cupo ≤ 0 → fin
    si es de transformación y alcanzoTopeDeTransformacion(contando los ya comprometidos aquí) → saltar
    si !puedeIniciarConstruccion(almacén actual, coste, tipo, reserva) → saltar
    si pisaCalleComprometida (revalidar el sitio contra la ciudad tal como queda realmente ordenada) → saltar
    pagar (descontar el coste COMPLETO del catálogo);  nuevo edificio en_cola con prioridad = score;  registrarReclamo(fuente);  cupo −= 1
extractoresTicksSinCupo[tipo] = (comprometido ? 0 : +1)   solo para los extractores PROPUESTOS este tick   (en Rust ya no existe desde el 2026-11-01: no se propone ningún extractor)
```

Un candidato que no se compromete **no deja rastro** (no hay placeholders atascados): se reevalúa el tick siguiente. La fuente de un extractor solo queda tomada cuando se paga.

### 6.3 Reserva

`reservaDinamicaConstruccion(asentamiento, capital, ración de guarnición)`:

```
para cada recurso r del coste de mantenimiento actual:   reserva[r] = costeMantenimiento[r] × RESERVA_CONSTRUCCION.horizonteMinutosMantenimiento
reserva.trigo = (consumoComidaPoblacion + ración de guarnición [+ extra de reclutamiento]) × RESERVA_CONSTRUCCION.horizonteMinutosComida     ; el TypeScript: solo el trigo
(+ reservaManual[r] del Tesorero, SOLO en el camino automático: recetas, mejoras automáticas, evaluarNecesidades, obra de recintos)
```

> **Implementado en Rust (2026-12-02, entrada 83): la reserva protege cada bien según lo que se come.** Con la comida repartida entre varios bienes (§9.2) reservar solo trigo dejaba a la plaza gastarse el pan o la carne de los que vive. `produccion::reserva_dinamica` recibe ahora la **comida de un minuto por recurso**: la previsión de la población (`Asentamiento::comida_de_poblacion`, lo que comería el minuto siguiente de cada bien no pausado con el almacén de ahora) más la de la guarnición (`Exterior.comida_guarnicion`, vacía sin soldados; Heroe_Y_Tropa §7), y reserva de cada bien esa cantidad × `horizonteMinutosComida`:
>
> ```
> reserva[r] = costeMantenimiento[r] × horizonteMinutosMantenimiento + (lo que comen población y guarnición de r en un minuto) × horizonteMinutosComida
> ```
>
> Un bien pausado no se come y no se reserva; **con el trigo pausado y sin guarnición no se reserva trigo** (los víveres de las columnas se rigen por la reserva de reclutamiento, abajo). Una plaza que no tiene un bien en el almacén no reserva nada de él. Sustituye a la ración de la guarnición en `Exterior` (`racion_guarnicion`, que desaparece). Pruebas: `la_reserva_cubre_ocho_minutos_de_mantenimiento_y_de_comida` y `la_reserva_protege_cada_bien_que_se_come_y_nada_de_lo_pausado` (`produccion.rs`).
>
> **Con lo que se comió de verdad (2026-12-02, decisión del autor).** La población y la guarnición comen **después** de producir y de los talleres (§9.2), así que con el almacén vacío al empezar el paso la previsión era 0 y la reserva no protegía nada: el molino se llevaba el trigo que llegaba antes de que comiera nadie. Ahora la comida de un minuto de cada uno, por recurso, es **lo más entre su previsión y lo que comió de verdad en el último paso** (`asentamiento::con_lo_comido`, con `Tendencia.comida_poblacion` y `comida_guarnicion`; la de la guarnición llega así en `Exterior.comida_guarnicion` desde `Nucleo::comida_de_plaza`). Prueba: `con_el_almacen_vacio_la_reserva_protege_lo_que_se_comio_el_ultimo_minuto` (`produccion.rs`).
>
> **La reserva de trigo del reclutamiento, las salidas y el repostaje** (`militar::reclutamiento::reserva_de_trigo`, Heroe_Y_Tropa §11) es **el trigo que come la plaza** (`Nucleo::trigo_que_come`: el trigo de la población, 0 con el trigo pausado, más el de la guarnición, cada uno lo más entre su previsión y lo que comió el último paso, desde el 2026-12-02) por `horizonteMinutosComida`. **Reclutar ya no la pide desde el 2026-12-02** (decisión del autor: la tropa nueva va a la base del héroe, que no come de la plaza), y en una salida ya no se escala nada: la tropa que sale de la base no era guarnición.

La construcción **manual** y la mejora manual usan la reserva dinámica **sin** la manual: son decisiones informadas y están exentas.

### 6.4 Construcción manual (`anadirEdificioManualmente`)

La pide un residente presente con el cargo `gobernador` o `maestroObras` (el motor solo exige que **alguien** tenga ese cargo; es el comando el que comprueba que el actor es ese titular). Si no cabe porque a la plaza le falta nivel para abrir el barrio de ese edificio, el rechazo `obra.sin_sitio` dice que hay que subir de nivel. **Rechazada no deja rastro** (decisión del autor del 2026-11-29): buscar sitio puede marcar anclas llenas o crear un ancla antes de saber si cabe, y si la orden acaba rechazada (`obra.sin_sitio` u otra) la plaza vuelve a como estaba; el ancla que se conserva aunque el candidato no llegue a comprometerse es solo de la auto-construcción (§6.2). Cualquier tipo del catálogo menos el Centro Urbano y los puestos
de Mercado. Validaciones, en orden:

1. Hay alguien en ese cargo. 2. La Facción tiene la tecnología del tipo. 3. **La Maravilla pide el umbral de prestigio de la Facción** (`PRESTIGIO.maravilla`, Diplomacia_Facciones §3.5b), **en lugar de la Era** (`ordenEraMinimo` desaparece del catálogo y con él `obra.era_insuficiente`; antes pedía la Era V, que entonces no existía; desde el 2026-11-12 la Era V existe y la Maravilla sigue sin pedirla): `obra.prestigio_insuficiente`. 3a. **La estatua** solo se levanta en la **capital** de la Facción (`obra.solo_en_capital`) y tantas como umbrales de `PRESTIGIO.estatuas` alcanza su prestigio, contando las hechas y las que están en obra (`obra.prestigio_insuficiente`); es decorativa, de un solo nivel, y no está en `EDIFICIOS_UNICOS`. 3b. No es `centroUrbano` ni `puestoMercado`. 3c (Rust). No es un extractor de pueblo (Cantera ni minas: `obra.solo_por_pueblo`, la Cantera también la primera desde el 2026-11-01) ni el Corral (`obra.solo_en_aldea`).
4. Tipos **únicos** (`EDIFICIOS_UNICOS`, §14.2): ya hay uno (de cualquier estado). **La Granja es única desde el 2026-11-02** (decisión del autor): la de la fundación es la única de la ciudad y otra se rechaza con `obra.unico`; desde el 2026-11-11 no se mejora (un solo nivel: `obra.no_es_mejorable`).
5. Tope de Almacenes; tope de Viviendas. 6. `nivelActual ≥ requisitoNivelAsentamientoConstruccion` del tipo. 6b (2026-11-03). Si el nivel 1 del tipo trae `requiereEdificio` (hoy solo el Albergue de caravanas: un Mercado), hay un edificio activo de ese tipo con `nivelInterno ≥ requiereEdificioNivel`; si no, `obra.falta_edificio`. 7. Tope de transformación. 7b (2026-11-09). Tope de bodegas y de prensas de la plaza (`TALLERES_DE_UNA_RECETA.maximoPorPlaza`, 3, de cualquier estado): `obra.tope_por_plaza`. Una bodega o una prensa nueva nace con su receta de partida (§5.3).
8. **Gran Fundición**: nivel de Facción ≥ `nivelFaccionMinimo` (6), el asentamiento es la **capital**, y la Facción no tiene ya otra (ninguno de sus asentamientos).
9. `en_cola < maximoEnCola`. 10. Búsqueda de sitio (para el **puente**, que haya cruce posible y la ciudad llegue a él, [`Trazado_Urbano.md`](Trazado_Urbano.md) §15; si no hay: «No hay sitio disponible dentro de la zona de influencia»).
11. `puedeIniciarConstruccion` con la reserva dinámica (sin la manual).

Paga el coste completo, crea el edificio `en_cola` con id `edificio-<id>-manual-<n>` (n = id de contexto del comando) y `prioridad = SCORE_BANDAS.manual` (900). No comprueba `tieneInsumoDeArranque`, ni `necesitaNuevoExtractor`, ni
`autoConstruccionPausada`, ni `hayProyectoPendiente` de los tipos no únicos (se pueden encolar varias Viviendas hasta el tope de cola).

`quitarDeCola(cargo, edificioId)`: solo un edificio `en_cola` **o una mejora en cola** (2026-12-11: devuelve el `costoMejora` del nivel siguiente y el edificio sigue activo en su nivel; no hay más que devolver). Para un edificio `en_cola`, **devuelve el coste completo del catálogo** más el `costoMejora` de cada nivel interno 2..`nivelInterno`; **si el edificio está `danado` devuelve solo `OCUPACION.fraccionCosteReconstruccion` (la mitad) de cada recurso, redondeando hacia abajo**. Se añade con `agregarRecurso` (el tope de capacidad
puede perder parte del reembolso). `moverEnCola(arriba|abajo)` (la lista incluye las mejoras en cola, desde el 2026-12-11): intercambia la `prioridad` con la del vecino de la lista ordenada por prioridad desc; si las dos tienen la misma (las manuales llevan todas `bandas.manual`), se cambian de sitio en la lista, que es lo que desempata; en el extremo no hace nada.

`asignarBuey(cargo, edificioId)` (tanda 69, §5.3): el Gobernador o el Maestro de Obras compran el buey de un **molino** (`molino.no_es_molino` si el edificio es de otro tipo, `molino.ya_tiene_buey` si ya lo tiene, `obra.recursos_insuficientes` si el almacén de la plaza no tiene su precio, 12 de oro; `edificio.desconocido` si la plaza no tiene tal edificio). Cobra del almacén y no mira el estado del molino (vale con la obra en curso). Evento `construccion.buey_asignado { edificio }`.

`elegirReceta(cargo, edificioId, insumo)` (2026-11-09, §5.3): el Gobernador o el Maestro de Obras eligen la receta de una **bodega** o una **prensa** por el insumo que consume (`uva` o `cebada`; `aceituna` o `sesamo`); desde el 2026-12-16 se elige por el recurso que se produce y vale para más talleres (abajo). Rechazos: `edificio.desconocido` si la plaza no tiene tal edificio, `receta.no_se_elige` si no es un taller de una receta, `receta.desconocida` si ninguna receta de su nivel interno produce ese recurso y `receta.tope_por_plaza` si, con el cambio, la plaza trabajaría en ese tipo más recetas distintas de las que caben en su nivel operativo; la misma que ya tiene, sin cambios. No mira el estado del edificio (vale con la obra en curso). Evento `construccion.receta_elegida { edificio, insumo }` (el insumo, por su índice de recurso, como `construccion.receta_alternada`).

**`elegirReceta` ampliada (2026-12-16).** Vale para **todo taller de una receta** (bodega, prensa, armería, fundición, curtiduría, gran fundición; §5.3), no solo la bodega y la prensa, y su tercer parámetro, que sigue llamándose `insumo`, es ahora el **recurso producido** que se elige (`vino`, `cerveza`, `aceite`, `aceiteSesamo`, `armaCobre`, `lingoteCobre`…). `receta.desconocida` si ninguna receta del nivel interno produce ese recurso, y `receta.no_se_elige` si el edificio no es un taller con varias recetas (una granja, un almacén; ya no solo «ni bodega ni prensa»). `edificio.desconocido` y la misma receta que ya tiene, como arriba; `receta.tope_por_plaza` solo sale con la bodega y la prensa, las únicas con tope de recetas distintas. En el contrato el campo sigue siendo `insumo` ([`Comandos_Parametros.md`](Comandos_Parametros.md)).

**Construir a mano en la plaza 1 (2026-12-16).** La armería, la fundición, el barracón y la galería de tiro se piden desde el nivel 1 de plaza (§6.7). La auto-construcción ya propone la armería y la fundición en la plaza 1 (§6.2, fila 7; la curtiduría sigue pidiendo la plaza 2, y el barracón y la galería son siempre a mano); unas y otras con el tope de cada tipo de `NECESIDADES.maximoTransformacionPorNivel."1"` (§6.5). Prueba: `la_auto_construccion_levanta_talleres_ya_en_la_plaza_1` (`crates/asentamiento/tests/ordenes.rs`).

`cancelarConstruccion(cargo, edificioId)` (desde el 2026-11-06, pedido del autor): para la obra que **ya empezó** y **no devuelve nada**. Un edificio `en_construccion` (también la reconstrucción de uno `danado`) desaparece con su pieza del trazado y, si es una Leñera, su parcela; una mejora en curso se abandona y el edificio sigue activo en su nivel. La cuadrilla queda libre y la cola arranca **en ese mismo instante** lo que esperaba. Un edificio en la cola se quita con `quitarDeCola` (`obra.no_esta_en_curso`). Con la auto-construcción encendida, la necesidad que lo pidió puede volver a encolarlo en el paso de minuto siguiente.

### 6.5 Topes por nivel

- **Almacenes**: `NECESIDADES.maximoAlmacenesPorNivel[nivelActual]`.
- **Viviendas** (`maximoViviendasPorNivel(n)`): si existe el requisito del nivel `n+1`: `max( ceil(max(pesants_{n+1}, poblacion_{n+1})/capacidadPesants), ceil(artesanos_{n+1}/capacidadArtesanos) ) + MARGEN_VIVIENDAS (2)`; en el nivel máximo, `ceil(techoPoblacion[n]/capacidadPesants)`. **El margen de 2 se decidió el 2026-10-18**: con el cupo justo (40 Viviendas × 10 = 400 artesanos para un requisito de 400) la población logística se acerca al cupo sin tocarlo y el requisito no se cumpliría nunca; con el margen el cupo es 420.
  Cuenta Viviendas de cualquier estado.

  > **Implementado en Rust (2026-11-08, tanda 69):** como los requisitos de población y los techos van al doble (§11.1), los topes salen solos: con `capacidadPesants` 15 y `capacidadArtesanos` 10, **29 / 82 / 162 / 322 / 2.667** Viviendas en los niveles 1 a 5 (antes 16 / 42 / 82 / 162 / 1.334). El doble de Viviendas ocupa el doble de ciudad (cabida del trazado en la zona y separación de 20 u entre plazas) y sube el mantenimiento por edificio: se mide con el batch.

- **Talleres de transformación** (`maximoTransformacionPorNivel[nivelActual]`): desde el 2026-12-16 también la **plaza 1** tiene cupo (2 **de cada tipo**: dos armerías y dos fundiciones), para que se pueda construir una armería y una fundición desde el principio (§6.7). Cuenta los talleres de ese tipo en cualquier estado, como hasta ahora.

### 6.6 Puestos del Mercado

El Mercado es una **zona**: al completarse crea sus puestos del nivel 1 y al mejorar a cada nivel los de ese nivel, **gratis, ya `activo`**, sin pasar por la cola. Para cada forma de `MERCADO_PUESTOS_POR_NIVEL[nivel]` (en ese orden) busca sitio con
`sitioEnTrazado(..., 'puestoMercado', forma)`; si no hay, **se salta en silencio**. El puesto lleva en `nivelInterno` su forma (no es progresión) y `PUESTO_MERCADO_FORMA[forma]` es su huella. Los puestos son edificios `activo`
a todos los efectos (cuentan en el mantenimiento, §10.1).

### 6.7 Tiempos de obra por nivel de plaza (2026-12-16, decisión del autor)

Los tiempos de obra siguen una escalera pensada para la subida: **lo que se hace con la plaza 1 tarda minutos** (la granja, la leñera, la vivienda, el almacén, las canteras y las minas), **lo que da la plaza 2** (la taberna, las caballerizas, el tesoro) **tarda de media hora a una hora**, **lo de la plaza 3** (el palacio, la sala del consejo) **horas** y **la gran fundición y la maravilla, días**. Los niveles 2 y siguientes de cada edificio llevan su `obraMinutos` explícito en el catálogo (§14.1) en lugar de derivarlo del tiempo base por `MEJORA_EDIFICIO.multiplicadorPorNivel` (§7). Lo que cambia respecto de antes:

- **Barracón, galería de tiro, armería y fundición** se piden desde la **plaza 1**; la tropa de reposición necesita un barracón desde el principio ([`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md) §12.1).
- El **Palacio** se pide desde la **plaza 3** (antes, la 2); su mejora al nivel 3 pide la tecnología `camino_real` ([`Tecnologia_Aedas.md`](Tecnologia_Aedas.md)). La **sala del consejo** pide la plaza 3.
- El **Tesoro** (§9.4) y los **pueblos extractores**, con sus tres niveles de obra, y las aldeas (§14, §14.0).
- Se acabaron los **talleres de prueba de 5 minutos** y la **subida de nivel de 10 minutos** (§7, §11.2): las obras de talleres y el ascenso vuelven a tiempos reales.

Los tiempos concretos, los costes y los requisitos de cada edificio están en el bloque `EDIFICIO_CATALOGO` (§14.1) y los del ascenso en `ASCENSO_ASENTAMIENTO` (§14.5).

## 7. Mejoras de nivel interno

Tipos que mejoran: `EDIFICIOS_CON_NIVELES` (§14.2).

**Elegibilidad** (`elegibleParaMejora`): el edificio está `activo`, es de esos tipos, no tiene ya una `mejora`, existe el nivel siguiente y se cumple: `nivelActual del asentamiento ≥ siguiente.requisitoNivelAsentamiento`;
la Facción tiene `siguiente.requiereTecnologia`; si hay `requiereEdificio`, **algún** edificio activo de ese tipo tiene `nivelInterno ≥ requiereEdificioNivel` (por defecto 1).

**Duración** (`minutosDeMejora`): `max(1, round( (niveles[siguiente].obraMinutos ?? tiempoConstruccionMinutos × MEJORA_EDIFICIO.multiplicadorPorNivel^(siguiente − 1)) × factorTiempoConstruccion ))`.
O sea, la obra base ×2 para el nivel 2, ×4 para el 3, ×8 para el 4, salvo los `obraMinutos` propios (Taberna y Palacio; la Granja los tuvo del 2026-10-28 al 2026-11-11, 240, 480 y 960 minutos, hasta que dejó de tener mejoras). **Desde el 2026-12-16 todo nivel 2 o superior del catálogo lleva su `obraMinutos`** (§6.7), así que el multiplicador ya no decide ninguna mejora del catálogo vigente; queda como respaldo.

**Los talleres ya no son de prueba (2026-12-16, decisión del autor).** Del 2026-11-04 al 2026-12-16 la Fundición, la Curtiduría, la Armería, la Carpintería y la Gran Fundición levantaban su nivel 1 en 5 minutos y sus mejoras en 10 y 20. Desde el equilibrio del arranque cada tipo lleva sus tiempos propios en el catálogo (§6.7, §14.1). Los cuarteles (Barracón, Galería de tiro, Caballerizas) tampoco son los de antes.

> **La Armería también es la tienda y la forja del héroe (2026-11-12, D1).** Una Armería **activa** (cualquier nivel interno) deja al héroe que está dentro de la plaza comprar y vender objetos con sus monedas (`comprar_objeto`, `vender_objeto`) y forjarlos (`forjar_objeto`): desde el 2026-11-12 en cualquier plaza con la Armería activa cuya forja esté abierta a su grupo, con un impuesto en monedas que va al fondo de la plaza (`Asentamiento::forja`, que fijan el Tesorero o el Gobernador con `configurar_forja`). El metal lo abre la tecnología de la Facción de la plaza. No cambia nada de sus recetas, sus artesanos ni su producción. Reglas y rechazos en [`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md) §4.6.

**Cada tick** (`avanzarMejoras`), dos pasos *(en Rust, el primero ocurre en el instante de fin de la mejora y el segundo en el paso de minuto)*:

1. **Terminar**: para cada edificio con `mejora` y `instante ≥ completaEn` → `aplicarMejoraTerminada`: si la huella cambia de tamaño (lo hacía la Granja, 2×2, 2×3, 4×3, 6×6, hasta que el 2026-11-11 dejó de tener niveles; hoy ningún edificio del catálogo cambia de huella, pero la regla sigue y se prueba con una Granja de cuatro niveles) se muda a un hueco con `reubicarPorTamano`;
   **si no hay hueco, la mejora espera** (conserva `mejora` y su cuadrilla) y se reintenta el tick siguiente *(en Rust: el paso de minuto siguiente)*. Al terminar sube `nivelInterno`, borra `mejora`, y: Mercado → crea los puestos del nivel nuevo; Granero → `ampliarCapacidad(trigo, capacidadTrigo[nuevo] − capacidadTrigo[viejo])`; Tesoro → lo mismo con `capacidadOro` y el oro.
   Evento `construccion.mejora_completada`.
2. **Encolar las automáticas** (2026-12-11, diseño del autor; antes arrancaban al momento y dejaban una cuadrilla libre): `cupo = maximoEnCola − enCola − 1`, es decir, **dejan siempre un hueco de la cola libre** para las necesidades nuevas (en lugar de una cuadrilla libre: la cola ya reparte las cuadrillas por prioridad). Recorre los edificios en orden del array mientras `cupo > 0`:
   si es elegible (**y no tiene ya una mejora en cola**), `puedeIniciarConstruccion(costoMejora)` (con la reserva) y, **si la huella cambia, ya hay hueco para reubicar** (como la manual; decisión del autor, 2026-10-23: el TypeScript arrancaba sin mirarlo y una Granja sin hueco retenía su cuadrilla), **paga** al encolar, marca `mejora_en_cola` con `prioridad = SCORE_BANDAS.transformacion` (500, la banda más baja: los edificios nuevos y las manuales pasan antes) y `cupo −= 1`. Cuando le toca por prioridad y hay cuadrilla, **arranca**: `mejora = {nivelObjetivo, completaEn: instante + minutos}` (la duración se calcula entonces, con el factor de tiempo de ese momento) y evento `construccion.mejora_iniciada`. Se mejora todo lo que se pueda pagar, de cualquier tipo.

**Mejora manual** (`mejorarEdificioManualmente`, Gobernador o Maestro de Obras): el edificio está activo; tecnología; `estadoMejoraEdificio` (elegible + pagable con la reserva dinámica); **debe haber sitio en la cola** (`enCola < maximoEnCola`, `obra.cola_llena`; ya no existe `obra.sin_cuadrilla`, 2026-12-11: sin cuadrilla la mejora se encola y espera);
si la huella cambia, ya debe haber hueco para reubicar. **Paga y la encola** (`construccion.encolada`) con `prioridad = SCORE_BANDAS.manual` (900), y arranca **en ese mismo instante** si hay cuadrilla y le toca por prioridad; el nivel sube al terminar. Se puede mover y quitar de la cola como un edificio (§6.4).

Mientras espera en la cola y mientras se mejora, el edificio sigue activo y produciendo con su nivel actual; la mejora ocupa cuadrilla solo desde que arranca. Una conquista que daña el edificio abandona también la mejora en cola. Pruebas: `crates/asentamiento/tests/ordenes.rs` (`una_mejora_manual_sin_cuadrilla_se_encola_pagada_y_quitarla_devuelve_el_coste`, `la_mejora_en_cola_arranca_por_prioridad_cuando_queda_una_cuadrilla_y_se_mueve_como_un_edificio`, `la_mejora_automatica_se_encola_pagada_en_la_banda_baja_y_deja_un_hueco_de_cola`).

## 8. Reconstrucción tras un saqueo

La conquista (Combate.md) baja un porcentaje de edificios a `estado: 'en_cola'` con `danado: true` (conservando `nivelInterno`) y les quita su capacidad de almacén. En el Paso 2 (§6.1) un `danado`: **no ocupa cuadrilla ni espera turno**, cobra
`ceil(coste de catálogo × fraccionCosteReconstruccion)` **al arrancar** (si no hay con qué, espera), y tarda `tiempoConstruccionMinutos × factorTiempoConstruccion × fraccionCosteReconstruccion`. Al terminar vuelve a `activo`, recupera su capacidad (con el nivel que conservó) y `danado` se borra.
Quitar de la cola un `danado` devuelve la mitad del coste y de las mejoras (§6.4).

**Lo arrasado (Implementado en Rust (2026-12-24, rediseño del 23-12)).** El daño por arrasar es un estado aparte del de conquista (`Edificio.arrasado`): cobra al arrancar la mitad (`OCUPACION.fraccionReconstruccionArrasado`, 0,5) de **todo lo invertido, mejoras incluidas**, tarda la mitad de la obra más las mejoras, y vuelve con su nivel interno; al terminar no da otra vez experiencia ni prestigio. No se repara mientras la plaza no tenga el nivel operativo que pide el edificio o su nivel interno. Quitarlo de la cola no devuelve nada y no ocupa sitio en ella. Pruebas: `reparar_un_palacio_de_nivel_3_arrasado_cobra_la_mitad_de_los_tres_niveles_y_uno_conquistado_la_del_basico`, `lo_arrasado_que_pide_un_nivel_perdido_no_se_repara_ni_si_lo_pide_su_nivel_interno` y `quitar_de_la_cola_lo_arrasado_no_devuelve_nada_y_no_ocupa_hueco_en_ella` (`obras.rs`). Si los rebeldes toman la plaza, un `danado` que espera no se toca y uno que ya había empezado vuelve a esperar con lo pagado devuelto ([`Orden_Publico.md`](Orden_Publico.md) §10.1).

## 9. Población

### 9.1 Crecimiento (`crecerPoblacion`)

Las tres clases usan la misma forma: `esperado = actual × tasa`, con `tasa = tasaBase × comidaFactor × espacioFactor × estabilidad(1) × felicidad` (en Rust, además, `× factorDemográfico` del estado de orden público de la plaza, de 0,5 a 1,15 ([`Orden_Publico.md`](Orden_Publico.md) §3), y `× modificadorDeBienes` de su clase, §9.2, desde la tanda 69, que desde el 2026-12-05 ya lleva multiplicados el multiplicador del estado alimentario y el bonus de Bonanza, §9.2), y **población siempre entera** (decisión del 2026-10-22, que sustituye a la «población continua» del 2026-10-13): cada clase guarda **habitantes enteros y un resto oculto** en milésimas de habitante; **no hay tirada**. En cada paso de un minuto el incremento `actual × tasa` (con `actual` = habitantes **más su resto**, que es la población continua de siempre, así que el ritmo de crecimiento es el mismo) se suma al resto, y **entra una persona entera cada vez que el resto llega a 1**. Requisitos de nivel, mano de obra, recaudación y consumo leen los habitantes enteros (el resto no lo lee nadie).

```
comidaFactor = factorCrecimientoMinimo + (1 − factorCrecimientoMinimo) × nutricion/100
felicidad    = factorCrecimientoPoblacion(decisiones, §12) × (ocupado ? OCUPACION.factorCrecimiento : 1) × (1 + AEDAS.residentes.bonoFelicidad × aedasResidentes)

Pesants:   espacio = capacidadPesants ≤ 0 ? 0 : clamp(1 − pesants/capacidadPesants, 0, 1)      (capacidad = nº de Viviendas activas × 15)
           tasa = pesants.tasaCrecimientoBase × comida × espacio × felicidad × modificadorDeBienes(pesants)      (en el empuje de la fundación, §3, `empujeFundacion.tasaCrecimientoPesants` en lugar de la base)
Artesanos: solo si hay ALGÚN taller activo (fundicion, curtiduria, armeria, carpinteria; en Rust, cualquier taller de artesanos, `Tipo::pide_artesanos`: también granFundicion y, desde la tanda 69, quesera, bodega y prensa; el molino y el horno no, que los trabajan los pesants) y espacio > 0 (capacidad = Viviendas activas × 10):
           si artesanos = 0 → +1 sin tirar el dado (evento poblacion.primeros_artesanos);  si no, tasa = artesanos.tasaCrecimientoBase × comida × espacio × felicidad × modificadorDeBienes(artesanos)
Nobleza:   solo si residentes ≥ nobleza.minCiudadanos ∧ hay Palacio activo ∧ espacio > 0 (capacidad = capacidadNobles del nivel del Palacio, 80/240/400);
           si nobleza = 0 → +1 sin dado (evento poblacion.primeros_nobles);  si no, tasa = nobleza.tasaCrecimientoBase × comida × espacio × felicidad × modificadorDeBienes(nobleza) × (1 + AEDAS.residentes.bonoNobleza × aedasResidentes)
Techo:     techo = techoPoblacion[nivel ALCANZADO];  espacioBajoTecho = max(0, techo − población total)
           crecimientoBruto = suma de las tres;  factorTecho = (bruto > espacioBajoTecho ∧ bruto > 0) ? espacioBajoTecho/bruto : 1
           resto de cada clase += incremento × factorTecho;  habitantes += resto entero;  resto = lo que sobra (0 ≤ resto < 1)       (nunca purga población ya asentada)
```
Crecen las tres clases **solo** si la plaza puede crecer (§9.2: nutrición mayor que 0 y fuera de la recuperación del hambre, que acaba al llegar a la nutrición 40). Los «+1 sin dado» de artesanos y nobleza son una persona entera y, desde el 2026-12-05, tampoco entran mientras el multiplicador del estado alimentario sea 0 (escasez moderada o peor). El factor demográfico del orden no hace crecer a quien ya tiene la tasa en 0 ni toca la mortalidad; una plaza tomada no crece.

> **Implementado en Rust (2026-12-02, entrada 83): los modificadores de crecimiento, escalados por la cobertura del bien.** La tabla de clases es la de siempre (`BIENES_DE_CONSUMO.bienes.<bien>.clases`: pan ×2 solo para los pesants, carne ×1,2 para las tres clases, queso ×1,5 para los artesanos, vino ×1,5, cerveza ×1,25, aceite ×1,5 y aceite de sésamo ×1,25 para la nobleza; el trigo no da ninguno), aunque ahora todas las clases comen todos los bienes. Lo que cambia es el **peso**: el modificador de cada bien entra como `1 + (M − 1) × cobertura`, con la cobertura del bien en ese minuto (lo comido ÷ su parte, entre 0 y 1: media parte, medio salto; §9.2), y no según la ración de la clase. `modificadorDeBienes(clase)` es el producto de los de los bienes que esa clase recibe.

> **Implementado en Rust (2026-10-24, 5B), los residentes de la nobleza (Q8).** `Exterior.ciudadanos` ya no es un 1 fijo: son todos los residentes de la plaza, fundadores y quienes se mudaron (`Nucleo::ciudadanos_de`, una consulta al índice de residentes; `politica::residencia::ciudadanos_para_nobleza`). Desde 5B los fundadores pasan a residir en la plaza que fundan (Fundacion_Y_Refundacion §5).

> **Implementado en Rust (2026-10-25, 6E), los Aedas residentes.** `Exterior.felicidad_extra` es el **producto** de la ocupación (`OCUPACION.factorCrecimiento` mientras la plaza está ocupada, si no 1) y `1 + bonoFelicidad × aedasResidentes` (D11 del plan del sistema 6: antes iba uno **o** el otro), y `Exterior.nobleza_extra` es `1 + bonoNobleza × aedasResidentes`, en ppm (`nucleo/construccion.rs::factores_extra`). El número de residentes de la plaza sale de un índice derivado (`Espacio::residentes_por_plaza`): el paso de minuto no recorre los residentes. `factorCrecimientoPoblacion(decisiones, §12)` lo pone la plaza, como antes.

**El crecimiento no consume el generador aleatorio.** Los eventos «primeros artesanos» y «primeros nobles» (+1 sin dado) se disparan al cumplirse la condición.

### 9.2 Comida y hambruna (`avanzarNutricionPoblacion`)

> **Implementado en Rust (2026-12-02, entrada 83): consumo con saciedad.** Sustituye al consumo por raciones por clase de la tanda 69 (2026-11-08; ver la nota de abajo): cada clase comía solo sus bienes, a una ración fija que nunca llegaba a la necesidad, y el trigo siempre rellenaba el resto. Ahora **todas las clases comen todos los bienes**, la comida se reparte entre los bienes **básicos a partes iguales** (el trigo es uno más), y la variedad **premia comiendo menos**: la **saciedad** dice cuánto rinde la comida. `Poblacion::nutrir`, `Poblacion::comida_prevista` y `Poblacion::saciedad` (`crates/asentamiento/src/poblacion.rs`), con el bloque `BIENES_DE_CONSUMO` (§14.4). **Cada minuto y en cada plaza**:
>
> ```
> N0         = total × consumoComidaPorHabitante (0,01)                                       ; la necesidad base, la clase no importa; la política no la toca
> acompaña   = total × acompanamientoPorCabeza (0,0004) × ración de la política               ; la parte de cada intermedio y de cada lujo
> candidatos = bienes de BIENES_DE_CONSUMO.bienes no pausados con algo (> 0) en el almacén CUANDO COME (tras producir y tras los talleres del paso)
> con una saciedad S:
>     necesidad = N0 ÷ S                                    ; N: lo que necesita la plaza en total (la política no la cambia)
>     objetivo  = necesidad × ración de la política         ; T, redondeado hacia arriba a la milésima: lo que se reparte
>     parte     = acompaña ÷ S                              ; de cada intermedio y de cada lujo
>     intermedios y lujo:  come = min(parte, almacén);   cobertura = come ÷ parte
>     grueso    = max(0, objetivo − Σ lo comido de intermedios y lujo)
>     básicos (trigo incluido): el grueso a partes iguales entre los candidatos; lo que un básico no tiene lo ponen los demás
>                          (relleno por agua: del que menos tiene al que más, cada uno toma min(lo que tiene, lo que queda ÷ los que quedan))
>                          cobertura = come ÷ (grueso ÷ nº de básicos candidatos)
> saciedad   = 1 + Σ aporte(bien) × cobertura(bien)                      ; sobre los bienes comidos; el trigo aporta 0
> ```
>
> La necesidad depende de la saciedad y la saciedad de lo comido, así que se resuelve por **punto fijo**: se empieza con `S = 1`, se calcula lo que se come, se recalcula `S` y se repite hasta que no cambie o hasta `ITERACIONES_DE_SACIEDAD` (8) vueltas (la sucesión crece y está acotada: en la práctica converge en menos de cinco). Lo que se come se toma del almacén **cuando come la plaza, dentro del paso de minuto**: después de la producción de la ciudad y de los pueblos, de los talleres, de las obras y la auto-construcción (todo esto con la reserva de §6.3), y antes del crecimiento, la recaudación y el mantenimiento; la guarnición come justo después (corregido el 2026-12-02: aquí decía «al empezar el minuto», y el código siempre ha comido en ese orden). Cuenta en el consumido y en la tendencia «+N/min» de cada recurso. Una cobertura a medias da medio aporte y medio salto de crecimiento. **Pide partida nueva** (el bloque `BIENES_DE_CONSUMO`, `ESPECIES`, el catálogo y la lista de recursos entran en la huella de las reglas y en la foto).
>
> | Categoría | Bienes | Aporte a la saciedad con su parte entera |
> |---|---|---|
> | Básicos | trigo, pan, carne, queso | +0,15 cada uno; **el trigo, 0** |
> | Intermedios | vino, cerveza | +0,30 cada uno |
> | Lujo | aceite de oliva (`aceite`), aceite de sésamo (`aceiteSesamo`) | +0,50 cada uno |
>
> Los intermedios y el lujo son **acompañamiento**: cada uno tiene una parte pequeña (0,0004 por cabeza y minuto desde el 2026-12-16, el doble que antes; por la ración de la política y dividida por la saciedad), y lo que comen cuenta en la necesidad como cualquier comida; el grueso lo ponen los básicos.
>
> | Come (cada bien a su parte entera) | Saciedad | Come de su necesidad base |
> |---|---|---|
> | Solo trigo | ×1 | 100 % |
> | Trigo y carne | ×1,15 | 87 % |
> | Trigo, carne, pan y queso | ×1,45 | 69 % |
> | Lo anterior, más vino y cerveza | ×2,05 | 49 % |
> | Todo | ×3,05 | 33 % |
>
> **Nutrición y hambre.** Desde el 2026-12-05 las rigen la política alimentaria y el estado alimentario de abajo; la necesidad que cuenta es `N` (con la saciedad), no el objetivo `T`.
>
> **El trigo se puede pausar y no hay red.** `pausar_consumo` (§13) acepta el trigo como cualquier bien de `BIENES_DE_CONSUMO`: con el trigo pausado nadie lo come y queda para los víveres de las columnas y las recetas (el molino). **Ya no hay trigo que rellene lo que falta**: si lo que come la plaza de los demás básicos no cubre la necesidad, el suministro baja, la nutrición cae y llega el hambre como siempre; el riesgo es del jugador. Una plaza sin nada que comer no come nada. Los **víveres de movimiento** (columnas, ejércitos y héroes) siguen siendo **solo trigo**.
>
> **Crecimiento.** Los modificadores por bien (§9.1) siguen con la tabla de clases de siempre (el pan solo lo reciben los pesants, el queso los artesanos, el vino, la cerveza y los dos aceites la nobleza y la carne las tres clases; el trigo, ninguna: ×1): que ahora todas las clases coman todo no cambia quién los recibe. Lo que cambia es la **escala**: de cada bien, `1 + (modificador − 1) × cobertura`, con la cobertura de arriba, para las clases que lo reciben. Los modificadores de una clase **se multiplican** entre sí (pan ×2 por carne ×1,2 son ×2,4) y multiplican la tasa de crecimiento de su clase junto con los factores de siempre (§9.1: `tasa = tasaBase × comida × espacio × felicidad × modificador`); los «+1 sin dado» de los primeros artesanos y nobles no los usan. La **leche** no se consume: solo es materia prima de la quesera (§5.3).
>
> **La guarnición** (desde el 2026-12-02 solo la real: la de la plaza, de sus residentes o de visita, y la de sus pueblos, aldeas y avanzadas; la tropa en la base del héroe no come, Heroe_Y_Tropa §7) come también del almacén, **después** de la población y con la **saciedad de su plaza**: su ración (`racionPorSoldadoPorMinuto`, 0,015 desde el 2026-12-05, en trigo) dividida por la saciedad con la que comió la población en ese mismo paso, de los básicos no pausados a partes iguales, y **sin acompañamiento** (Heroe_Y_Tropa §7). Ya no hay lista `guarnicion` en `BIENES_DE_CONSUMO`.
>
> Pruebas: `crates/asentamiento/src/poblacion.rs` (`la_saciedad_de_los_ejemplos_del_diseno_…`, `el_acompanamiento_come_su_parte_y_el_grueso_se_reparte_…`, `un_basico_que_no_llega_a_su_parte_lo_ponen_los_demas`, `una_cobertura_a_medias_da_medio_aporte_…`, `los_modificadores_con_cada_bien_a_su_parte_entera_…`, `con_el_trigo_pausado_y_nada_mas_la_plaza_pasa_hambre_…`) y `crates/nucleo/tests/consumo.rs`.

> **Lo que come la plaza, a la vista (2026-11-19, pedido del autor; reglas nuevas y cifras reales 2026-12-02).** El contrato lleva en el interior, en la plaza propia (también en `FACCION`) y en `ADMIN` **lo que comieron de verdad en el último paso de minuto** la población (`Asentamiento.comida_poblacion`, 59) y la guarnición (`comida_guarnicion`, 60), en milésimas por recurso (solo los bienes de los que comieron algo), y desde el 2026-12-02 también **lo que necesitaban**, ya dividido por la saciedad (`necesidad_poblacion`, 61, y `necesidad_guarnicion`, 62: si lo comido suma menos, pasaron hambre por la diferencia) y **la saciedad** de la población (`saciedad`, 63, ppm). Hasta el 2026-12-02 eran una previsión del próximo minuto con el almacén de ahora, y como se come después de producir, una plaza que se lo comía todo enseñaba 0 aunque comiera. Lo guarda la `Tendencia` del paso (`comida_poblacion`, `comida_guarnicion`, `necesidad_poblacion`, `necesidad_guarnicion` y `saciedad`; `Poblacion::nutrir` devuelve `Nutrido` con la necesidad y lo comido, y `Nucleo::alimentar_guarnicion` pone lo de la guarnición), que va en la foto (**`BAN72`**) porque la reserva (§6.3) la usa. Antes del primer paso de la plaza (saciedad 0) los campos 59 y 60 llevan la previsión de siempre (`Poblacion::comida_prevista`, `Asentamiento::comida_de_poblacion`, `Nucleo::comida_de_guarnicion`) y los 61 a 63 van a 0. `contrato` 0.36.0. Prueba: `la_guarnicion_come_su_racion_dividida_por_la_saciedad_de_la_plaza_de_los_basicos` (`crates/nucleo/tests/consumo.rs`). **Pide partida nueva.**

> **Consumo pausado (2026-11-10, decisión del autor; el trigo, desde el 2026-12-02).** El Gobernador o el Tesorero de la plaza (residente y dentro) puede **pausar el consumo** de un bien de `BIENES_DE_CONSUMO` (trigo, carne, pan, queso, vino, cerveza, aceite de oliva o aceite de sésamo) con `pausar_consumo` (§13), para acumularlo y venderlo (o, con el trigo, para dejarlo a los víveres y las recetas). `Asentamiento.consumo_pausado` guarda la lista en el orden del catálogo (foto, hash y campo 54 del contrato: interior, plaza propia y `ADMIN`). Un bien pausado **no entra en el reparto de arriba**: nadie lo come, la clase **no recibe su modificador** y no aporta a la saciedad; **nada lo sustituye**: lo que su parte habría puesto lo reparten los demás básicos y, si no llegan, es hambre. La guarnición tampoco come un bien pausado. La pausa se mantiene hasta que la quiten y se borra con la conquista de la plaza. Evento `consumo.pausado { recurso, pausado }`; sin cambio, `sin_cambios`. Lo que no es un bien de `BIENES_DE_CONSUMO` (la madera, p. ej.) se rechaza con `consumo.no_se_pausa`.

> **Consumo por raciones de la tanda 69 (2026-11-08; sustituido el 2026-12-02 por lo de arriba).** La población comía pan, queso, vino, aceite y carne (y cerveza desde el 2026-11-09 y aceite de sésamo desde el 2026-11-12) por clase, a una ración fija por cabeza y minuto (carne 0,02 para las tres clases, pan 0,04 de los pesants, queso 0,02 de los artesanos, 0,01 de vino, cerveza y los dos aceites de la nobleza), y el trigo ponía lo que faltaba hasta la necesidad: las raciones sumaban menos que la necesidad y **el trigo siempre hacía falta**. La guarnición comía solo carne (`BIENES_DE_CONSUMO.guarnicion`) a la vez que el trigo (desde el 2026-11-11). De aquello **siguen** los modificadores de crecimiento y su tabla de clases, la leche como materia prima y los víveres solo en trigo; **ya no valen** las raciones por clase, la lista `guarnicion`, «el trigo pone lo que falta» ni «el trigo nunca se pausa».

**Política alimentaria, estado y nutrición (2026-12-05, Comida y logística v2.1).** **Implementado en Rust.** `Poblacion::nutrir`, `Poblacion::estado` y compañía (`crates/asentamiento/src/poblacion.rs`), con los bloques `POLITICAS_ALIMENTARIAS` y `ESTADO_ALIMENTARIO` (§14.4) y `hambre` de `POBLACION`. **Pide partida nueva** (la política, su plazo y el historial van en la foto, `BAN75`).

- **La política** es un selector por plaza, **una activa** y sin caducidad: `bonanza` (ración 1,10), `normal` (1, la de toda plaza nueva), `austeridad` (0,85, con la recaudación ×0,9) o `racionamiento` (0,65). Sustituye al Racionamiento del Sacerdote y a su factor `factorConsumoComida`; el cargo de Sacerdote, y con él el Culto a la Fertilidad (`factorCrecimientoNobleza`), ya no existen. La ración escala lo que se reparte (`T = N × ración`, arriba) y no la necesidad `N` con la que se mide la cobertura. Austeridad y Racionamiento no puntúan en el orden público: su efecto llega por el estado alimentario que fuerzan, que sí lo mueve (factor `hambre` y tope `maximoAlimentario`, [`Orden_Publico.md`](Orden_Publico.md) §1, §2); Bonanza cumplida suma `bonanzaCumplida`. Quedar tomada la plaza la devuelve a Normal.
- **Elegirla.** `elegir_politica_alimentaria` (orden 233, comando 255; §13): el Gobernador o el Tesorero de la plaza, residente y dentro. Tras cada cambio la plaza no puede volver a cambiarla durante `enfriamientoMinutos` (**1440**, 24 h de mundo): antes de eso se rechaza con `economia.politica_alimentaria_en_enfriamiento` y el detalle `{ disponible_en }` (el instante, en ms de mundo, desde el que se podrá). Elegir la que ya tiene es `sin_cambios` y **no gasta el plazo**. Una plaza recién fundada nace en Normal **sin plazo** (su primer cambio es libre); **la conquista la devuelve a Normal y borra el plazo**. Evento `consumo.politica_alimentaria { politica }`.
- **La cobertura** de cada minuto es lo comido **exacto** (con el resto oculto, no las unidades enteras que cambian de mano) entre `N`. La plaza guarda los últimos `ventanaCoberturaMinutos` (**15**) pares `(comido, N)`: la **cobertura media** es la suma de lo comido entre la suma de `N` de la ventana, y la **instantánea**, la del último minuto, acotada a `coberturaInstantaneaMaxima` (1,10). Una plaza sin historial (recién fundada o repoblada) cuenta como cobertura 100 % hasta que come. **Sin población no come ni toca la nutrición** y el historial se borra. Todas las comparaciones de cobertura con un umbral usan la misma tolerancia, `toleranciaCobertura` (0,001: 99,98 % cuenta como 100 %).
- **El estado alimentario** sale de la cobertura media: `bien` (≥ 100 %), `leve` (≥ 85 %), `moderada` (≥ 65 %), `grave` (≥ 35 %) y `hambruna` (menos). Cada uno mueve la **nutrición** por minuto (+0,25, 0, −0,02, −0,06 y −0,14; siempre entre 0 y 100) y multiplica el **crecimiento** de las tres clases (×1, ×0,5, ×0, ×0 y ×0). Hambruna sostenida desde 100 gasta la nutrición en unos 715 minutos.
- **Bonanza** añade ×1,25 al crecimiento solo si es la política activa y las coberturas **instantánea y media** llegan a 1,10 (`bonanza.coberturaMinima`); sin ese excedente completo no hay bonus. Al cambiar de política desaparece en el acto.
- **Los tramos de nutrición** (`bandasNutricion`: desde 80, 60, 40, 20 y 0) dan un factor a la **producción de los talleres que no son de comida** (×1, 0,95, 0,90, 0,85 y 0,75, sobre la receta y sus insumos por igual; la granja, las aldeas, los pueblos, la ganadería y los talleres de comida no lo notan) y otro a la **recaudación** (×1, 0,95, 0,90, 0,80 y 0,65; §9.3).
- **Mortalidad** solo con la nutrición en 0, el estado en `hambruna` **y** la cobertura instantánea por debajo de `hambre.umbralCoberturaMortalidad` (0,35). Cada minuto muere la fracción `fraccionMuertePorMinutoHambre` (**0,0005**) de los pesants y de los artesanos enteros y `fraccionMuertePorMinutoHambreNobleza` (**0,0001**) de la nobleza, **sin redondear hacia arriba**: la fracción se suma al resto de la clase con el signo cambiado y **muere una persona entera cuando el resto llega a −1**. Un resto del signo contrario se descarta. En cuanto la cobertura instantánea vuelve a llegar al 0,35 la mortalidad se detiene, aunque la media siga en hambruna. Un día entero de mortalidad deja el 48,67 % de pesants y artesanos. El suceso `poblacion.hambruna` lleva las **personas** muertas ese minuto por clase (`pesants`, `artesanos`, `nobleza`) y solo se emite si murió alguien. En una plaza **tomada** por los rebeldes la mortalidad tiene un suelo: no muere nadie por debajo de `tomada.sueloHabitantes` o de `tomada.sueloFraccion` de la población que tenía al quedar tomada, lo que sea menos ([`Orden_Publico.md`](Orden_Publico.md) §10.2).
- **Hambre: recuperación.** Con nutrición 0 **no crece ninguna clase** (ni aparecen los primeros artesanos o nobles). Al tocar 0 la plaza entra en **recuperación** y **no vuelve a crecer hasta recuperar la nutrición `hambre.umbralRecuperacion` (40**; hasta el 2026-12-05, 100); mientras tanto la población queda quieta. Si vuelve a tocar 0, la recuperación sigue pendiente; bajar de 40 sin haber tocado 0 no la reactiva. Una plaza que **no ha pasado hambre** crece con la nutrición intermedia como siempre (`comidaFactor` entre 0,2, `factorCrecimientoMinimo`, y 1). La marca (`recuperando`) se guarda en el estado (foto y hash); no se deduce de la nutrición. Con la comida completa, de 0 a 40 son 160 minutos.

La nutrición **no** degrada el medidor de mantenimiento: son dos medidores independientes.

### 9.2b La cesta de la plaza (2026-12-16, decisión del autor)

La **cesta** mide **cuánto de lo que come la plaza vale**: el consumo de §9.2 da a cada bien con aporte (pan, carne, queso, vino, cerveza y los dos aceites; el trigo no) una cobertura de 0 a 1, y la cesta es

```
cesta = Σ aporte(bien) × cobertura(bien) × rinde(bien) ÷ Σ aporte(bien)          ; 0 a 1; el divisor es la saciedad máxima, 2,05
rinde = rindePropio + (1 − rindePropio) × importada                                ; IMPUESTOS.rindePropio (0,5)
importada = min(1, lo importado de ese bien en las últimas cestaImportadaMinutos ÷ (lo que come por minuto × cestaImportadaMinutos))
```

Lo producido en la propia Facción rinde `rindePropio`; lo **importado de otra Facción** rinde entero. Lo importado lo anota el comercio ([`Comercio_Caravanas.md`](Comercio_Caravanas.md) §3.5): la caravana que compra en una plaza ajena lo apunta a su plaza de origen al comprar. La cesta hace tres cosas:

1. **Impuestos** (§9.3): el factor de la recaudación va de `IMPUESTOS.factorMinimo` (0,2, con la cesta vacía) a 1.
2. **Orden público** ([`Orden_Publico.md`](Orden_Publico.md) §2.1): cada bien de la cesta del nivel que falta el minuto anterior resta.
3. **El ascenso** (§11.2): subir al nivel N pide que la plaza **coma entera** (cobertura 1) la cesta de ese nivel; si no, `ascenso.sin_cesta`.

La cobertura de cada bien del último minuto viaja al cliente en `Poblacion.cesta` (contrato 0.75.0, 2026-12-16; interior y plaza propia): así ve qué le falta para subir antes de pedirlo.

> **Atajo (`shortcut`):** la compra se anota a la plaza de origen de la caravana que la hace, no a la que luego se lo come; y la parte importada se mide contra lo comido en el minuto, no contra lo que entró.

### 9.3 Recaudación de oro

`recaudacionOro = (pesants × tasaPesants + artesanos × tasaArtesanos + nobleza × tasaNobleza) × factorRecaudacion(políticas) × (ocupado ? OCUPACION.factorRecaudacion : 1)`; en Rust, desde el 2026-12-05, además `× factor del tramo de nutrición × factor de la política alimentaria` (§9.2: Austeridad ×0,9; los dos entran una sola vez) y, desde el 2026-12-16, `× factor de la cesta` (`IMPUESTOS.factorMinimo + (1 − factorMinimo) × cesta`, §9.2b), que vale 1 durante el empuje de la fundación (§3). No depende de la distancia a la capital ni del nivel, y el orden público no la cambia ([`Orden_Publico.md`](Orden_Publico.md) §3); una plaza tomada no recauda. Se suma al almacén con tope de capacidad
(§1, paso 7).

### 9.4 El oro de la plaza: Tesoro, minas y gastos (2026-12-16, decisión del autor)

El **Tesoro** es un edificio **único** que se pide desde la plaza 2 (obra de una hora) y tiene tres niveles (las mejoras, de 6 y 24 h). Los tres suben dos cosas: la **capacidad de oro** del almacén (`capacidadOro`, que **se suma** a la capacidad base del almacén, como el Granero con el trigo: con el Tesoro 1 caben 20.800 de oro, no 20.000) y el **oro protegido** (`oroProtegido`, una cantidad fija por nivel): lo protegido no se puede saquear ([`Combate.md`](Combate.md) §8.1); solo el resto (`oro_robable`) sí. Un Tesoro en obra, en cola o dañado **ni guarda, ni protege, ni paga mantenimiento**. La proyección lo enseña en `Asentamiento.oro_protegido` (campo 90). Construirlo es barato (madera y piedra); sus **mejoras** piden además lingotes de bronce y oro, y la del nivel 3 también lingotes de hierro (decisión del autor del 2026-12-16, tras la implantación: las primeras cifras eran demasiado baratas). Las cifras, en el catálogo (§14.1).

El oro entra por los **impuestos** (§9.3), el comercio ([`Comercio_Caravanas.md`](Comercio_Caravanas.md) §3.5) y, desde el 2026-12-16, la **mina de oro** (§5.2); y sale por el **mantenimiento en oro de los edificios** (§10.1), el **sueldo de la guarnición** ([`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md) §7), el reclutamiento por bandas, el coste de las **murallas** ([`Murallas.md`](Murallas.md), que cobra oro por celda) y la compra de cabezas para una aldea ganadera (§14.0). Tras un saqueo que se llevó oro, el Tesoro no se vuelve a saquear durante `OCUPACION.tesoroSinSaqueoMinutos` (`Asentamiento.tesoro_sin_saqueo_hasta_ms`, campo 91).

## 10. Mantenimiento y nivel operativo

### 10.1 Coste (`calcularCostoMantenimiento`)

```
nivel     = nivelActual
edificios = Σ sobre los edificios con estado 'activo' de  pesoVivienda (0,5) si es vivienda · pesoPiezaGratuita (0,5) si es de `piezasGratuitas` (puestoMercado, plaza, plazaDeArmas, patioDeGremios, pozo, parque) · 1 el resto, incluido el centroUrbano
escala    = (1 + edificios/edificiosReferencia) × (1 + distancia a la capital/escalaDistancia)           (distancia 0 si no hay capital)
coste.madera = costoBase.madera × escala
si nivel ≥ nivelParaPiedra: coste.piedra = piedraBase × escala
si nivel ≥ nivelParaOro:    coste.oro    = oroBase × escala
+ upkeepDeRecintos(recintos)   (Murallas.md §9.4: las celdas en pie de cada anillo a su nivel, sumado sin escala)
coste.oro += Σ oroFijoPorNivel[tipo][nivelInterno] de los edificios activos     (palacio, salaConsejo, tesoro; sin escala, sin mirar nivelParaOro)
```

El **trigo no forma parte** del coste (se descuenta una sola vez, donde se consume). La **capital** (`encontrarCapital`) es la designada (`capitalDeFaccionId == faccionId` y con un Palacio activo, `capitalDesignada`) y, si no hay,
el asentamiento vivo más antiguo (`fundadoEn` menor) de la Facción.

> **Implementado en Rust (2026-10-24, 5C):** el paso de minuto de cada plaza busca la capital de su Facción (`Nucleo::exterior_de_capital`, entre las plazas de la Facción) y pasa al `Exterior` `es_capital`, `distancia_capital` (la distancia entre las dos plazas en milésimas, 0 en la capital) y, en la capital, si la Facción tiene ya Gran Fundición en alguna plaza y en cualquier estado. Con `escalaDistancia` = 80 u, una plaza a 80 u pagaba el doble y una a 1.000 u, ×13,5. Empate de antigüedad: el id menor.

> **Calibración del batch político (decisión del autor del 2026-10-25, P1):** `escalaDistancia` pasa de 80 u a **300 u** (la fórmula lineal no cambia: `1 + d/300`). Un reino sostiene **media región** (~300 u) alrededor de su capital —×2 a 300 u— y sigue limitado más allá: ×3 a 600 u, ×4,3 a 1.000 u. Prueba: `asentamiento::mantenimiento::pruebas::la_escala_de_distancia_vigente_es_300_media_region` (y `politica.rs::la_distancia_a_la_capital_sube_el_mantenimiento_de_la_plaza_lejana`, con la plaza lejana a más de 1.000 u). Desde el 2026-10-26 la cifra está en el bloque `MANTENIMIENTO` (§14.5) y el código la lee de él. Cifras medidas: P1 de `crates/batch/decisiones/politica.json` y `Sistema5_Contraste_y_Plan.md` (retirado el 2026-11-23; sigue en git) («Calibración del batch político»).

**Oro fijo de los edificios (2026-12-16, decisión del autor).** El **Palacio**, la **Sala del Consejo** y el **Tesoro** cuestan además una cantidad fija de oro por minuto según su nivel interno (`MANTENIMIENTO.oroFijoPorNivel`). Es **fijo**: no lo escala el número de edificios ni la distancia a la capital, y se cobra **desde la plaza 1**, sin esperar a `nivelParaOro`, como el upkeep de los recintos. Solo cuentan los edificios `activo` (un Tesoro en obra, en cola o dañado no paga). Se suma a `coste.oro` y viaja en `Asentamiento.mantenimiento`.

**Lo que se enseña (2026-12-07, decisión del autor).** El coste de ahora, por recurso y minuto, viaja en `Asentamiento.mantenimiento` (contrato 0.47.0; `Nucleo::mantenimiento_de_plaza`, con la misma distancia a la capital que el paso de minuto), para la ventana del Estado del cliente. Prueba: `la_plaza_enseña_su_mantenimiento_y_su_mano_de_obra` (`nucleo`, `tests/consumo.rs`).

### 10.2 Pago y medidor (`avanzarMantenimiento`)

```
si transcurrido(fundadoEn) < graciaMinutos  ó  estaOcupado → nada (ni cobra ni regenera)
costo = calcularCostoMantenimiento;  cubierta = media aritmética sobre los recursos del coste de min(1, almacén/coste)     (coste vacío → 1)
si cubierta ≥ 1: descontar el coste entero         si no: de cada recurso se descuenta min(disponible, coste)  (se paga todo lo que hay)

cubierta ≥ 1 (sano):
    racha += 1;  medidor = min(100, medidor + regeneracionSiPagoCompleto)
    si racha ≥ minutosSanosParaRecuperarNivel ∧ nivelActual < nivel ∧ cupo libre de la Facción en nivelActual + 1:  nivelActual += 1, racha = 0, evento mantenimiento.recuperado
cubierta < 1 (déficit):
    racha = 0;  medidor = max(0, medidor − degradacionPorDeficitTotal × (1 − cubierta))
    medidor ≤ 0:
        nivelActual > 1 → nivelActual −= 1, medidor = medidorInicial, evento mantenimiento.colapsado
        nivelActual = 1 → RUINAS: evento asentamiento.ruinas { motivo: 'mantenimiento', nombre, faccion, faltantes[] }, destruido = true (con una batalla abierta sobre la plaza, la ruina espera a que acabe)
    si no: evento mantenimiento.deficit (si el medidor bajó)
```

**Recuperar mira el cupo de la Facción** (2026-11-04, decisión del autor): una plaza degradada recupera el nivel siguiente solo si su Facción tiene cupo libre en él (`CUPO_NIVEL_ASENTAMIENTO`, §11.2: ocupan las demás plazas con ese nivel operativo o con la obra de subida hacia él; una plaza tomada por los rebeldes, el nivel que tenía al quedar tomada, §10.5). Sin cupo se queda en su nivel y la `racha` sigue contando: recupera en el primer minuto sano con el puesto libre. Lo calcula el núcleo (`Nucleo::cupo_para_recuperar`) y lo pasa en `Exterior.cupo_para_recuperar`; sin degradar no se mira. Así degradar una plaza para que otra suba ya no deja pasar del cupo al recuperarse.

`racha` sigue creciendo sin tope mientras `nivelActual == nivel`. Al recuperar un nivel el medidor también regenera ese tick (la regeneración se aplica antes de subir el nivel) y la racha vuelve a 0.

### 10.3 Reserva y lo que evita

La reserva de §6.3 existe para que la obra, los talleres y las mejoras nunca dejen sin pagar el mantenimiento ni la comida de los próximos `horizonteMinutos*` ticks.

### 10.4 Ruinas

> **Implementado en Rust (2026-12-24, rediseño del 23-12)**: `Nucleo::arruinar` (`nucleo/construccion.rs`), con un motivo (`MotivoRuina`).

Una plaza puede caer en ruinas por cuatro motivos: **`mantenimiento`** (`avanzar_minuto` la da por perdida en nivel 1), **`arrasada`** (un cerco arrasa una ciudad de nivel 1, [`Cerco.md`](Cerco.md)), **`abandonada`** (§11.5) y **`tomada`** (7 días en manos de los rebeldes, `ORDEN_PUBLICO.tomada.ruinaMinutos`). Las tres que no son arrasar **esperan a que acabe una batalla abierta** sobre la plaza, y la conquistada en esa batalla no cae. El hecho `asentamiento.ruinas` (`PlazaEnRuinas`: `asentamiento_id`, `motivo`, `nombre`, `faccion_id`, `recursos_faltantes` si es por mantenimiento y `ganador_faccion_id` si alguien la derribó) va también a la crónica.

Cuando cae, el asentamiento desaparece del estado y en el mismo cambio se resuelve todo lo que colgaba de él: suelta toda su provincia (los vecinos crecen sobre ella), sus residentes pasan a la plaza más cercana de su Facción (o al campamento de mercenarios más cercano), su campamento de bandidos se dispersa, sus órdenes de mercado se cancelan y las caravanas que iban o venían vuelven o se pierden (ver [`Comercio_Caravanas.md`](Comercio_Caravanas.md) §10); los cercos sobre ella se levantan sin castigo. Si era la última plaza de la Facción, queda derrotada: por quien la arrasó, si fue arrasada, y sin ganador en los otros casos. Pruebas: `la_ruina_dice_su_motivo_y_quien_la_derribo_en_el_hecho_y_en_la_cronica`, `la_ruina_por_mantenimiento_espera_a_que_acabe_la_batalla_y_la_conquistada_no_cae` (`nucleo/tomada.rs`), `una_ciudad_tomada_cae_en_ruinas_a_los_siete_dias_y_retomada_antes_no` (`nucleo/ausencia.rs`).

### 10.5 Orden público y plaza tomada

- Mientras el nivel operativo esté por debajo del nivel de la plaza, el factor `mantenimiento` resta `mantenimientoDegradado` (−25) al objetivo de su orden público; las 24 h que siguen a una conquista, `ocupacionTrasConquista` (−30) ([`Orden_Publico.md`](Orden_Publico.md) §2, §4).
- Una plaza **tomada** por los rebeldes ([`Orden_Publico.md`](Orden_Publico.md) §10) no paga mantenimiento ni mueve el medidor, así que no cae por mantenimiento, pero **a los 7 días sin retomarla ni conquistarla cae en ruinas** (§10.4). Pierde **un nivel operativo cada 24 h** (`tomada.deterioroMinutos`) desde que quedó tomada, hasta el 1, y retomarla no se lo devuelve: se recupera como siempre (§10.2). Su Facción conserva reservado el cupo del nivel que tenía (§11.2) y, mientras lo está, no hace de capital: la capital (§10.1) pasa a la siguiente plaza y con ella la tesorería de la Facción, y vuelve al retomarla.
- Lo demás se congela: no produce, no crece, no recauda, no gasta y **nada termina** (obras, mejoras, ascenso, obras de pueblos y avanzadas, celdas de muralla: lo que vence espera a la retoma). La población solo come, y nunca por debajo de su suelo (§9.2). Al quedar tomada se cancelan y se devuelven la cola de obras, las obras y mejoras en marcha y el ascenso (lo que no cabe en el almacén se pierde). Las decisiones de la ciudad se conservan sin efecto hasta la retoma (§12).

## 11. Nivel de asentamiento

### 11.1 Gates (`evaluarGatesDeNivel(a, nivelObjetivo)`)

```
poblacion = pesants + artesanos + nobleza ≥ req.poblacion (por defecto 0) ∧ pesants ≥ req.pesants ∧ artesanos ≥ req.artesanos           (la nobleza solo cuenta en req.poblacion; la población es entera desde el 2026-10-22, así que ya no hay que redondear: antes se leía redondeada al entero más cercano)
construidos = nº de tipos de req.edificios con algún edificio ACTIVO cuyo nivelInterno ≥ req.nivelInternoMinimo[tipo] (por defecto 1)
cumpleRecinto = req.recintoCompletoNivelMinimo indefinido ∨ algún recinto con nivel ≥ ese mínimo e integridad ≥ 1      ; una mejora o una ampliación en obra no lo quita: cuenta el anillo en pie con su nivel de antes (Murallas.md §9.3)
conNivel = para cada (tipo, n) de req.edificiosConNivel (por defecto vacío): algún edificio ACTIVO de ese tipo con nivelInterno ≥ n
edificios = construidos ≥ (req.edificiosMinimo ?? req.edificios.length) ∧ cumpleRecinto ∧ conNivel
pueblo = pueblos ACTIVOS de la plaza (aldeas agrícolas y extractores) ≥ req.pueblosActivos (por defecto 0)
```

**Implementado en Rust (2026-10-27, mecánica 50):** el nivel 2 pide **400 pesants (200 hasta la tanda 69, ver abajo) + 2 de {Cantera, Leñera, Granja} + una aldea agrícola activa** (`aldeasAgricolas: 1` en `NIVEL_ASENTAMIENTO`); las minas y el Corral salen de su lista. Es el primer gate que mira un pueblo: `ReglasNivel::gates` recibe las aldeas activas (`Asentamiento::aldeas_activas`) y devuelve `Falta::Aldea`; `bloqueos_de_ascenso` da `Bloqueo::FaltaPueblo` y `SolicitarAscenso` rechaza con `ascenso.falta_aldea`. Una aldea pendiente, en obra o destruida no cuenta; la que sube de nivel sí (sigue activa).

**Cambio del 2026-10-31 (decisión del autor):** el gate ya no pide una aldea agrícola sino **un pueblo activo, aldea agrícola o pueblo extractor** (`pueblosActivos: 1`; `Asentamiento::pueblos_activos`, `Falta::Pueblo`, `Bloqueo::FaltaPueblo`; el rechazo sigue siendo `ascenso.falta_aldea`, con el mensaje «falta un pueblo activo»). Así sube también una plaza sin tierra fértil pero con minas. Los pueblos extractores se fundan desde el **nivel 1** de la madre (`nivelMadreMinimo.extractor: 1`, antes 2); como el cupo del nivel 1 era uno, en el nivel 1 la plaza levantaba o una aldea o un extractor.

**Cambio del 2026-11-01 (decisiones del autor):** la Cantera ya no es un edificio de la ciudad, así que el nivel 2 pide **400 pesants (200 hasta la tanda 69), una Leñera y una Granja a nivel 2 (las dos) y un pueblo activo** (`edificios: ["lenera", "granja"]` sin `edificiosMinimo`); la piedra del mantenimiento del nivel 2 (`nivelParaPiedra: 2`) sale de un **pueblo de cantera**, y por eso el cupo de pueblos del nivel 1 sube a **dos** (`cupoPorNivel` 2 / 3 / 4 / 5 / 6): la plaza levanta en el nivel 1 su cantera y su aldea agrícola. Prueba: `el_nivel_2_pide_400_pesants_una_lenera_una_granja_a_nivel_2_y_un_pueblo_activo` (`asentamiento`, `nivel.rs`) y `una_plaza_vive_sola_construye_crece_y_sube_al_nivel_2` (`tests/asentamientos.rs`).

**Implementado en Rust (2026-10-28, mecánica 56):** el nivel 2 pide **además una Granja a nivel 2** (`edificiosConNivel: {"granja": 2}` en `NIVEL_ASENTAMIENTO`, `Requisito::con_nivel`), aparte de los dos tipos de {Cantera, Leñera, Granja}: con Cantera y Leñera y las Granjas a nivel 1 no se sube. Si falta, es `Falta::Edificios` (`ascenso.faltan_edificios`), como cualquier otro edificio. Leñera y Cantera no tienen niveles. Va con el **arranque rápido** del mismo día: el nivel 1 de Vivienda, Granja y Leñera tarda 10, 5 y 2 minutos (`EDIFICIO_CATALOGO`; antes 240, 120 y 60) y las mejoras de la Granja fijan sus 240 / 480 / 960 minutos de antes (`obraMinutos`). Batch de población de entonces (300 plazas, 30 días, semilla 42, mundo `43ccdaa2`; con el requisito de 200 pesants de esa fecha), antes → después: 200 pesants a los 2,2 → 0,36 días de mediana; se pide la subida al nivel 2 a los 2,2 → 0,6 días y se alcanza a los 5,2 → 3,6 (la obra del ascenso sigue en 3 días); 314 → 629 pesants y 46 → 72 edificios a los 7 días. Sin recalibrar: pendiente de la decisión del autor.

**Cambio del 2026-11-11 (decisión del autor): el nivel 2 pide 400 pesants, una Leñera y dos pueblos activos.** La Granja sale del gate (ni en `edificios` ni en `edificiosConNivel`: la de la fundación ya no sube de nivel, §5.2) y `pueblosActivos` pasa de 1 a **2**, aldeas (de cualquier cultivo, la ganadera incluida) o pueblos extractores. Con el cupo de 2 del nivel 1 (que no cambia), la plaza llega al nivel 2 con dos pueblos y el jugador elige cuáles: la cantera de la piedra del mantenimiento, una aldea de trigo, una ganadera o una mina. Pruebas: `el_nivel_2_pide_400_pesants_una_lenera_y_dos_pueblos_activos` (`asentamiento`, `nivel.rs`), `una_plaza_que_no_cubre_el_mantenimiento_del_nivel_siguiente_sube_igual` (`asentamiento/tests/ordenes.rs`) y `la_granja_de_la_fundacion_no_sube_de_nivel` (ídem).

**Implementado en Rust (2026-11-08, tanda 69): requisitos de población y techos al doble.** En lugar de bajar el crecimiento (descartado por el autor) se dobla **solo la población** de los requisitos de `NIVEL_ASENTAMIENTO` (los edificios, la Granja a nivel 2, el pueblo activo, el recinto y el coste y la obra del ascenso no cambian) y se doblan **todos los techos de población**. Cifras en el bloque `NIVEL_ASENTAMIENTO` (§14.5); el cambio, por nivel:

| Nivel | Pesants | Artesanos | Techo de población |
|---|---|---|---|
| 1 | — | — | 300 → 600 |
| 2 | 200 → 400 | 0 | 1.500 → 3.000 |
| 3 | 500 → 1.000 | 400 → 800 | 6.000 → 12.000 |
| 4 | 1.000 → 2.000 | 800 → 1.600 | 12.000 → 24.000 |
| 5 | 2.000 → 4.000 | 1.600 → 3.200 | 20.000 → 40.000 |

**Cambio del 2026-12-16 (decisión del autor): el nivel 2 pide 400 habitantes, no 400 pesants** (`poblacion: 400` en `NIVEL_ASENTAMIENTO`, `Requisito::poblacion`; cuentan pesants, artesanos y nobleza). Desde ese día la plaza 1 ya tiene talleres (§6.5) y sus artesanos comparten el techo de 600 con los pesants: con 400 pesants exigidos, unos 220 artesanos de dos armerías dejaban la plaza clavada en unos 380 pesants. Los niveles 3 a 5 siguen pidiendo pesants y artesanos por separado. El tope de Viviendas del nivel 1 sale igual (cuenta los 400 como pesants: 29). Pruebas: `el_nivel_2_pide_400_pesants_una_lenera_y_dos_pueblos_activos` (`nivel.rs`, con 180 pesants y 220 artesanos también sube) y `la_auto_construccion_levanta_talleres_ya_en_la_plaza_1` (`asentamiento/tests/ordenes.rs`).

Código: `crates/asentamiento/src/nivel.rs` (lee el bloque); los topes de Viviendas que salen de ellos, en §6.5. La mortalidad, el crecimiento y el espacio de Viviendas no cambian de fórmula: con el mismo ritmo, llegar a cada requisito tarda más (el batch `poblacion` lo mide).

Devuelve `null` si el nivel no tiene requisito. `calcularNivelAsentamiento` encadena los gates desde `nivel` y dice hasta dónde se cumplirían (la usan los bots para decidir si piden la subida; **no sube nada**).

**Perder un nivel (arrasar o abandono).** La obra en curso que pide un nivel que la ciudad ya no tiene se para y vuelve a la cola, y lo gastado se pierde (como el ascenso en curso): al recuperar el nivel se vuelve a pagar antes de arrancar, y quitarla de la cola no devuelve nada. La mejora en curso cuyo nivel interno ya no se admite se pierde y el edificio queda como estaba. Lo que está en la cola y pide un nivel perdido (obras, mejoras y reparaciones) espera sin arrancar; no se cancela ni se borra. La cola y las reparaciones de una conquista miran el nivel **alcanzado**: el operativo bajado por mantenimiento no las para. Lo arrasado sigue mirando el operativo.

### 11.2 Pedir la subida (`evaluarAscenso` / `iniciarAscenso`)

*(Atajo de administración, `FijarNivelAsentamiento`: fija el nivel alcanzado y el operativo; una obra de ascenso en curso hacia un nivel que el atajo ya concede **se descarta**, porque al acabar bajaría el nivel. Decisión del autor, 2026-10-23.)*

Solo el **Gobernador** (residente y presente). Bloqueos posibles, **todos a la vez**: `nivel_maximo` (la plaza ya está en `NIVEL_ASENTAMIENTO.nivelMaximo`, el 5; hasta el 2026-11-12 también si `nivelObjetivo > ASCENSO_ASENTAMIENTO.nivelTechoProvisional`, el 4, que ya no existe), `ascenso_en_curso`, `falta_poblacion`, `faltan_edificios`, `sin_cupo_de_faccion`,
`recursos_insuficientes` (el coste de `porNivelObjetivo[objetivo]` no está entero en el almacén) y, desde el 2026-12-16, `sin_cesta` (la plaza no come entera la cesta del nivel al que sube, §9.2b: cobertura 1 en cada bien de la cesta de ese nivel, [`Orden_Publico.md`](Orden_Publico.md) §2.1). Hasta el 2026-11-10 también `insolvente`: desde entonces la solvencia es una **advertencia** que no bloquea (abajo).

- **Cupo de la Facción** (`cupoLibreParaNivel`): existe para los niveles objetivo 2 a 5 (el 4 y el 5 desde el 2026-11-04, decisión del autor: como mucho tres plazas en el 4 y una en el 5). Ocupan plaza los asentamientos de la Facción con `nivelActual == objetivo` **o** con una obra de ascenso hacia ese nivel; hay cupo si
  `ocupadas < calcularCupoNivel(nivel de Facción, objetivo)` (curvas `CUPO_NIVEL_ASENTAMIENTO.maxNivel2/3/4/5` en `Diplomacia_Facciones.md` §3.5, índice = `clamp(nivel de Facción, 1, 10) − 1`). Antes del 2026-11-04 los niveles 4 y 5 no tenían cupo.
- **Solvencia (advertencia, no bloqueo)**: desde el 2026-11-10 (decisión del autor) no impide pedir la subida, porque una plaza que vive del comercio compra lo que no produce y el bloqueo le impedía crecer; el paso de minuto la calcula y la deja en `Asentamiento.insolvencia_ascenso` (campo 52: por recurso, lo que llega y lo que pide por minuto, en milésimas; vacía si cubre todo o la plaza está en el nivel máximo), para el jugador y los bots (interior, plaza propia y `ADMIN`; `asentamiento::ascenso::insolvencia_de_ascenso`). La cuenta: para cada recurso del coste de mantenimiento **en el nivel objetivo** (`calcularCostoMantenimiento` con `nivel = nivelActual = objetivo`), el ingreso bruto por minuto —`Σ produccionPorMinuto` de sus edificios (con topes por stock del nodo y tecnologías)
  más, para el oro, `recaudacionOro`— debe ser ≥ ese coste. Es bruto a propósito: no descuenta lo que gasten recetas o tropas. Lo que llega por **acarreo** (§14, pueblos extractores) cuenta como la **media por minuto de lo que ingresó de verdad
  en la plaza en las últimas 24 h** (decidido por el autor el 2026-10-19; antes, la producción nominal de los pueblos con carro). **Desde el 2026-11-01 cuenta todo lo que llega, quepa o no** en el almacén (decisión del autor): antes contaba solo lo que entraba, y una plaza con el almacén de piedra lleno se quedaba insolvente para el nivel 2 aunque su cantera trajese de sobra. **Desde el 2026-11-03 es la media desde que llega** (decisión del autor): lo llegado en la ventana se divide entre los minutos que van desde el principio de la hora de su primera llegada en la ventana más una hora (lo que tarda el primer carro en llenarse y viajar), con 24 h como mucho; antes, siempre entre 1.440 minutos, y una cantera nueva no contaba entera hasta llevar un día entregando. Hasta el 2026-11-10 era el rechazo `ascenso.insolvente`, que decía por cada recurso que falta cuánto llega y cuánto pide por minuto («no cubriría el mantenimiento del nivel nuevo: piedra (llegan 2,1 por minuto y pide 4,3)»); ahora esas mismas cifras viajan en la advertencia.
- **La subida al nivel 5 (autor, 2026-11-11, entrada 74; implementada el 2026-11-12):** sin tecnología ni edificio nuevo, la obra cuesta, además de 5.000 de madera, 5.000 de piedra y 2.500 de oro, **1.000 de vino, 1.000 de cerveza, 1.000 de aceite de oliva y 1.000 de aceite de sésamo** (`ASCENSO_ASENTAMIENTO.porNivelObjetivo.5`). Los requisitos siguen como estaban (4.000 pesants, 3.200 artesanos y el Palacio 3) y no depende de ninguna Era. Como una plaza de los niveles 3 y 4 hace una sola bebida y la Prensa un solo aceite (§5.3), la que sube trae de otra plaza o del mercado la otra bebida y el otro aceite. Pruebas: `del_nivel_4_se_sube_al_5_pagando_…` y `sin_alguno_de_los_cuatro_bienes_no_se_sube_al_nivel_5` (`asentamiento/tests/ordenes.rs`).
- Si todo va bien: cobra el coste entero del almacén y fija `ascenso = { nivelObjetivo, iniciadoEn, completaEn: instante + max(1, round(obraMinutos × factorTiempoConstruccion)) }` (evento `asentamiento.ascenso_iniciado`). El factor de la Vía Rápida cuenta desde el 2026-11-15 (pedido del autor: toda obra lo usa), al arrancar: una subida ya empezada no cambia. Prueba: `la_via_rapida_acorta_la_subida_de_nivel_de_la_plaza_al_arrancar` (`asentamiento`, `tests/ordenes.rs`).
- **Duración (2026-12-16, decisión del autor):** `ASCENSO_ASENTAMIENTO.porNivelObjetivo[nivel].obraMinutos` es de **30 minutos, 6 h, 24 h y 72 h** para los niveles 2, 3, 4 y 5; terminó la duración de prueba de 10 minutos (2026-11-02). **Ningún ascenso pide una Era**: lo condicionan la población, los edificios, la cesta, el cupo de la Facción y el coste.

### 11.3 Durante la obra

El asentamiento funciona con normalidad. Si lo conquistan, la obra se pierde sin devolución (Combate.md). Si lo toman los rebeldes, se cancela y se devuelve lo pagado (§10.5); si lo retoman, hay que pedirla de nuevo.

### 11.4 Terminar (`avanzarAscenso`)

Si `instante ≥ completaEn`: `nivel = nivelObjetivo` y, **solo si `nivelActual == nivel` antes de subir**, también `nivelActual = nivelObjetivo` (un asentamiento degradado no se «cura» de golpe); borra `ascenso`; evento `asentamiento.nivel_subio`. No vuelve a mirar gates, cupo ni solvencia.

### 11.5 Bajar de nivel: arrasar y abandonar

> **Implementado en Rust (2026-12-24, rediseño del 23-12)**: `Asentamiento::bajar_nivel` (`asentamiento/src/ascenso.rs`) y `Nucleo::bajar_nivel_de_plaza` (`nucleo/construccion.rs`), una sola operación para los dos casos. El abandono está en `nucleo/ausencia.rs`.

Bajar de nivel baja el alcanzado y el operativo (el operativo ya más bajo se queda), pierde la obra de ascenso sin devolución, borra las decisiones de los niveles perdidos (§12) y echa a la población que no cabe en el techo del nivel nuevo, en proporción. **La tierra no se encoge** (`radioPotencial`), los pueblos y avanzadas siguen y los cupos de la Facción y los contadores se ponen al día. Subir otra vez a un nivel ya tenido no da de nuevo su prestigio ni su experiencia. Pruebas: `bajar_de_nivel_baja_los_dos_niveles_cancela_la_obra_y_echa_a_quien_no_cabe` (`ascenso.rs`), `bajar_de_nivel_en_el_nucleo_deja_al_dia_los_contadores_y_la_zona_no_se_encoge` (`nucleo/tomada.rs`).

**Arrasar** es el final del cerco que baja la ciudad y la daña ([`Cerco.md`](Cerco.md)): la de nivel 5 queda en 3, las de 4 y 3 en 2, la de 2 en 1 y la de 1 cae en ruinas (`CERCO.nivelTrasArrasar`). Lo que sobrevive tiene los edificios dañados (§8), salvo los de `CERCO.edificiosQueSeSalvan`, y la muralla sin levantar.

**Abandono.** Si ningún ciudadano sin marca de la Facción está conectado en 10 días (`CIUDADANIA.abandonoHoras`, [`Diplomacia_Facciones.md`](Diplomacia_Facciones.md)), cada ciudad suya pierde un nivel, y otro cada día (`abandonoPasoHoras`); la de nivel 1 cae en ruinas. No daña edificios ni muralla. Dos días antes avisa a la Facción (`faccion.abandono_aviso`). Mientras está abandonada no funciona para la tierra ni los ojos (§3.1). En cuanto se conecta alguien, la cuenta vuelve a cero; los niveles perdidos no vuelven solos. Pruebas: `sin_nadie_conectado_diez_dias_cada_ciudad_pierde_un_nivel_al_dia_hasta_las_ruinas` y `una_conexion_para_la_cuenta_del_abandono_y_la_ciudad_se_queda_como_este` (`nucleo/ausencia.rs`).

## 12. Decisiones de la ciudad

> **Implementado en Rust (2026-12-24, rediseño del 23-12)**: sustituyen a las políticas. `crates/asentamiento/src/decisiones.rs` y el bloque `DECISIONES_DE_CIUDAD` (§14.6).

Al alcanzar cada nivel (la de nivel 1, desde la fundación) la ciudad toma **una decisión para siempre** entre las opciones de ese nivel: 13 opciones en total. La elige **solo el Gobernador** con `ElegirDecision { asentamiento, decision }` (195; rechazos `decision.desconocida`, `decision.nivel_no_alcanzado`, `decision.ya_tomada`; hecho `decision.elegida { decision, nivel }`). Sin Gobernador la ciudad espera. Ninguna caduca; el nivel que cuenta es el alcanzado, así que bajar el operativo por mantenimiento no quita ninguna.

- **Nivel 1** es el trazado: cada opción fija el perfil ([`Trazado_Urbano.md`](Trazado_Urbano.md)); hasta elegirlo vale el de la tradición de la ciudad.
- Perder niveles (§11.5) borra las decisiones de esos niveles. Una ciudad conquistada las conserva. Tomada por los rebeldes, las conserva sin efecto hasta la retoma.
- Los factores de las decisiones **se multiplican** entre sí: `factorProduccionTrigo`, `factorRecaudacion`, `factorCrecimientoPoblacion`, `factorProduccionTalleres`, `factorCosteMuralla` y `factorTiempoMuralla` ([`Murallas.md`](Murallas.md)), y los de comercio, caravanas, reclutamiento y guarnición, que pertenecen a sus sistemas. Plazas mayores (+10) y Recaudación (−10) entran además en el orden público de la plaza ([`Orden_Publico.md`](Orden_Publico.md) §2).
- **Vía Rápida** no es una decisión: es una herramienta de administración (`FijarViaRapida`, 196) que pone o quita en una ciudad el factor `viaRapida.factorTiempoConstruccion` (0,01, **de prueba**), sin caducidad. Acorta toda obra al arrancar: obras y mejoras, el ascenso, las obras de pueblos, aldeas y avanzadas, y cada celda de muralla (donde se multiplica por `factorTiempoMuralla`).

La **política de comida** (`elegirPoliticaAlimentaria`) sigue aparte (§9.2). Pruebas: `una_ciudad_de_nivel_3_tiene_tres_decisiones_y_ninguna_caduca`, `las_trece_opciones_dan_y_cobran_lo_de_la_tabla_del_diseno`, `perder_un_nivel_borra_las_decisiones_de_ese_nivel_para_arriba` y `el_trazado_es_el_de_la_decision_de_nivel_1` (`decisiones.rs`).

## 13. Comandos

| Comando | Quién (residente y presente) | Qué |
|---|---|---|
| `anadirEdificioManualmente { asentamientoId, cargo, tipo }` | `gobernador` o `maestroObras` | §6.4. Evento `construccion.encolada` |
| `quitarDeCola { asentamientoId, cargo, edificioId }` | ídem | §6.4. `construccion.desencolada` |
| `cancelarConstruccion { asentamientoId, cargo, edificioId }` | ídem | §6.4, sin reembolso. `construccion.obra_cancelada { edificio, mejora }` |
| `moverEnCola { …, direccion }` | ídem | §6.4. `construccion.cola_reordenada` |
| `mejorarEdificioAhora { …, edificioId }` | ídem | §7. `construccion.mejora_forzada` |
| `alternarAutoConstruccion { asentamientoId, pausada }` | gobernador o maestroObras | Idempotente. `construccion.auto_alternada` |
| `alternarReceta { asentamientoId, recurso, pausada }` | gobernador o maestroObras | Idempotente. `construccion.receta_alternada` |
| `pausarConsumo { asentamientoId, recurso, pausado }` | `gobernador` o `tesorero` | §9.2 (2026-11-10, orden `pausar_consumo`). Un bien de `BIENES_DE_CONSUMO` (el aceite de sésamo también, 2026-11-12, y **el trigo, desde el 2026-12-02**); cualquier otro recurso se rechaza con `consumo.no_se_pausa`. Idempotente (`sin_cambios`). `consumo.pausado { recurso, pausado }` |
| `elegirPoliticaAlimentaria { asentamientoId, politica }` | `gobernador` o `tesorero` | §9.2 (2026-12-05, orden `elegir_politica_alimentaria`, 233; comando 255). `politica`: `bonanza`, `normal`, `austeridad` o `racionamiento`. Enfriamiento de 24 h (`economia.politica_alimentaria_en_enfriamiento`, detalle `{ disponible_en }`); la misma política, `sin_cambios`. `consumo.politica_alimentaria { politica }` |
| `calibrarReservaManual { asentamientoId, recurso, valor }` | `tesorero` (y debe haber uno) | `reservaManual[recurso] = clamp(round(valor), 0, NECESIDADES.reservaManualMaxima)`. Sin evento |
| `renombrarAsentamiento { asentamientoId, nombre }` | `gobernador` (residente; desde el 2026-12-07, antes cualquier residente) | Nombre recortado; vacío = volver a mostrar el id. Como mucho `NOMBRE_ASENTAMIENTO.largoMaximo` caracteres (`asentamiento.nombre_largo`) y **único** entre las plazas y los pueblos vivos del mundo, sin mirar tildes ni mayúsculas (`asentamiento.nombre_duplicado`) (5C-6, decisión del autor del 2026-10-24; los pueblos, 2026-12-07). `asentamiento.renombrado` (en Rust desde 5C: `RenombrarAsentamiento`, 143) |
| `renombrarPueblo { puebloId, nombre }` | `gobernador` de la plaza madre (residente) | §14 (2026-12-07, orden `renombrar_pueblo`, 236; comando 249). Un pueblo extractor o una aldea lleva `nombre`; las avanzadas no. Mismas reglas de texto y de unicidad que la plaza, sin límite de veces; lo mismo, `sin_cambios`; vacío lo deja sin nombre. `pueblo.renombrado { pueblo, asentamiento, heroe, nombre }` |
| `asignarBuey { asentamientoId, cargo, edificioId }` | `gobernador` o `maestroObras` | §6.4 (tanda 69, orden `asignar_buey`). Compra el buey de un molino. `construccion.buey_asignado { edificio }` |
| `elegirReceta { asentamientoId, cargo, edificioId, insumo }` | `gobernador` o `maestroObras` | §6.4 (2026-11-09, orden `elegir_receta`). La receta de una bodega o una prensa. `construccion.receta_elegida { edificio, insumo }` |
| `solicitarAscenso { asentamientoId }` | `gobernador` | §11.2. Error `ascenso.invalido` con todos los bloqueos |
| `elegirDecision { asentamientoId, decision }` | `gobernador` | §12. `decision.elegida { decision, nivel }` |

> **Implementado en Rust (2026-10-23, 4H T5).** `AlternarAutoConstruccion` emite `construccion.auto_alternada { pausada }`, `AlternarReceta` `construccion.receta_alternada { recurso, pausada }` (el recurso por su índice) y `MejorarEdificio` (`mejorarEdificioAhora`) `construccion.mejora_forzada { edificio }` antes de su `construccion.mejora_iniciada`; los oyen la Facción de la plaza y quien está dentro. `construccion.yacimiento_agotado` se emite desde la paridad P8 (2026-10-27, §5) y `asentamiento.renombrado` desde 5C.

La pausa de la auto-construcción detiene la **detección de necesidades nuevas** (§6.2) y las **mejoras automáticas** (desde el 2026-11-04, decisión del autor: antes seguían lanzándose con la pausa puesta); lo ya pagado (obras comprometidas y mejoras en curso), las recetas y la obra de recintos siguen. La mejora a mano (`mejorarEdificioAhora`) sigue disponible.

> **Implementado en Rust (playtest del 2026-12-07, §6).** Solo el Gobernador cambia nombres: `RenombrarAsentamiento` (antes cualquier residente) y `RenombrarPueblo` (249). Un solo espacio de nombres: ninguna plaza ni ningún pueblo vivos repiten nombre (`politica::nombres::normalizar`), también al fundar una plaza o marcar un pueblo, que toman uno libre de la lista de las ciudades (`politica::nombres::ciudad_libre` sobre plazas y pueblos). `Pueblo.nombre` viaja en la foto y en el `Pueblo` de la proyección (`nombre`, 25), y la conquista de la madre lo conserva.
>
> **Implementado en Rust (2026-10-24, correcciones de 5C):** `RenombrarAsentamiento` rechaza un nombre de más de `largoMaximo` caracteres (contados como caracteres, no bytes, tras recortar) con `asentamiento.nombre_largo` y uno que ya lleve otra plaza viva (comparado con `politica::nombres::normalizar`, sin tildes ni mayúsculas, como los nombres de la lista) con `asentamiento.nombre_duplicado`. La plaza que se llama así ya no cuenta contra sí misma. Desde el 2026-11-29 tampoco admite caracteres de control (un salto de línea, una campana…), como el nombre de una Facción o de un loadout (`asentamiento.nombre_control`): llegaban al mapa, a la crónica y a los hechos públicos de todos.

<!-- parametros:NOMBRE_ASENTAMIENTO -->
```json
{
  "largoMaximo": 32
}
```
<!-- /parametros -->

## 14. Parámetros

Un parámetro que el motor guarda como entero y trae un decimal **no se trunca en silencio: el motor se niega a cargar el documento** (hallazgo 56). Lo mismo un dato que está arriba y en el nivel 1 de un edificio (la Granja: producción y trabajadores arriba, mejoras en el nivel) con dos valores distintos: los dos sitios han de decir lo mismo, o cambiar uno no haría nada. Los bloques de parámetros entran en la huella de las reglas **con los finales de línea normalizados a `\n`**: un checkout con CRLF y otro con LF dan la misma huella (decisión técnica, 2026-10-24).

### 14.1 Catálogo de edificios

Cada entrada: `costo` (recursos que se pagan al encolar), `tiempoConstruccionMinutos`, `requisitoNivelAsentamientoConstruccion` (nivel **operativo** mínimo para construirlo, ausente = 0), `requiereTecnologia`, las cifras propias del tipo
(`capacidadPesants/Artesanos`, `produccionBase*`, `trabajadoresRequeridos`, `capacidadPorRecursoAdicional`, `nivelFaccionMinimo`) y, si mejora, `niveles` con `costoMejora`, `requisitoNivelAsentamiento`, `requiereEdificio(+Nivel)`, `requiereTecnologia`,
`obraMinutos`, `recetas`, `capacidadNobles`, `cupoCaravanas`, `cupoCarros`, `cupoMiradas`, `capacidadTrigo`, `produccionBaseTrigo`, `tamano`. Los edificios sin coste (`centroUrbano`, `puestoMercado`, `plaza`, `plazaDeArmas`, `patioDeGremios`, `pozo`, `parque`) nunca pasan por la cola: nacen gratis
(fundación, mejora del Mercado, ancla).

> **Implementado en Rust (2026-12-16, equilibrio del arranque).** Catálogo de edificios con tiempos de obra escalonados (§6.7); tipos nuevos de recurso (los cinco raros, §5.2), `Tesoro` (§9.4, único, desde la plaza 2) y `oroFijoPorNivel` (§10.1); el Palacio pasa a plaza 3 y su mejora al nivel 3 pide `camino_real`; la Sala del Consejo, plaza 3; barracón, galería, armería y fundición, plaza 1; las recetas de la armería, la fundición y la curtiduría llevan raros y se eligen de una en una (§5.3).

> **Implementado en Rust (2026-12-02, entrada 83).** La **Curtiduría** hace el cuero con **piel** en la misma proporción de antes con el ganado (nivel 1: 0,5 de piel por cuero; nivel 2: 1/3; nivel 3: 1/4; el cuero sale igual y las recetas de cuero curtido y de calidad no cambian), la **Maravilla** pide **200 de piel** en lugar de 200 de ganado (el resto de su coste y de sus requisitos no cambia) y el **Corral** pierde su producción base de ganado: ya no extrae de ningún nodo, solo cría en la aldea ganadera (§14.0). Las recetas de la comida suben su producción (§5.3). Prueba: `cifras_del_canon_en_el_catalogo` (`catalogo.rs`).

> **Implementado en Rust (2026-11-08, tanda 69):** seis tipos nuevos al final del catálogo (38 en total, `Tipo` en `crates/asentamiento/src/catalogo.rs`). El **molino** (nivel de plaza 1; `factorBuey` 2), el **horno** (1), la **quesera** (2), la **bodega** (3) y la **prensa** (4) son los talleres de la comida de §5.3: `costo` en madera y piedra, 5 minutos de obra, un solo nivel con sus `trabajadoresRequeridos` y su receta, sin tecnología; la quesera, la bodega y la prensa piden desde el nivel de plaza de su cultivo (Pueblos §14.0). La **estatua** (100 de piedra, 60 minutos, sin nivel ni tecnología) es decorativa: la desbloquea el prestigio y solo se levanta en la capital (§6.4). La **Maravilla** pierde el `ordenEraMinimo` y pide en su lugar el umbral de prestigio (§6.4); sigue pidiendo el nivel de plaza 5. Las cifras de las recetas son provisionales, a calibrar con el batch.

<!-- parametros:EDIFICIO_CATALOGO -->
```json
{
  "centroUrbano": {
    "costo": {},
    "tiempoConstruccionMinutos": 0
  },
  "vivienda": {
    "costo": {
      "madera": 10
    },
    "tiempoConstruccionMinutos": 10,
    "capacidadPesants": 15,
    "capacidadArtesanos": 10
  },
  "granja": {
    "costo": {
      "madera": 30
    },
    "tiempoConstruccionMinutos": 5,
    "produccionBaseTrigo": 5.333,
    "trabajadoresRequeridos": 4,
    "niveles": {
      "1": {
        "trabajadoresRequeridos": 4,
        "recetas": [],
        "produccionBaseTrigo": 5.333,
        "tamano": {
          "ancho": 2,
          "alto": 2
        }
      }
    }
  },
  "cantera": {
    "costo": {
      "madera": 20
    },
    "tiempoConstruccionMinutos": 20,
    "produccionBasePiedra": 10,
    "trabajadoresRequeridos": 4
  },
  "lenera": {
    "costo": {
      "madera": 10
    },
    "tiempoConstruccionMinutos": 2,
    "produccionBaseMadera": 8,
    "trabajadoresRequeridos": 4
  },
  "almacen": {
    "costo": {
      "madera": 50
    },
    "tiempoConstruccionMinutos": 15,
    "capacidadPorRecursoAdicional": 600
  },
  "granero": {
    "costo": {
      "madera": 50
    },
    "tiempoConstruccionMinutos": 20,
    "niveles": {
      "1": {
        "trabajadoresRequeridos": 0,
        "recetas": [],
        "capacidadTrigo": 4000
      },
      "2": {
        "trabajadoresRequeridos": 0,
        "recetas": [],
        "capacidadTrigo": 6000,
        "requisitoNivelAsentamiento": 2,
        "obraMinutos": 40,
        "costoMejora": {
          "madera": 100,
          "piedra": 30
        }
      },
      "3": {
        "trabajadoresRequeridos": 0,
        "recetas": [],
        "capacidadTrigo": 8000,
        "requisitoNivelAsentamiento": 2,
        "obraMinutos": 80,
        "costoMejora": {
          "madera": 200,
          "piedra": 60
        }
      },
      "4": {
        "trabajadoresRequeridos": 0,
        "recetas": [],
        "capacidadTrigo": 12000,
        "requisitoNivelAsentamiento": 3,
        "obraMinutos": 160,
        "costoMejora": {
          "madera": 400,
          "piedra": 120
        }
      }
    }
  },
  "mina": {
    "costo": {
      "madera": 40
    },
    "tiempoConstruccionMinutos": 20,
    "produccionBaseOro": 3,
    "trabajadoresRequeridos": 6
  },
  "minaCobre": {
    "costo": {
      "madera": 30
    },
    "tiempoConstruccionMinutos": 20,
    "produccionBaseCobre": 10,
    "trabajadoresRequeridos": 8
  },
  "minaEstano": {
    "costo": {
      "madera": 50
    },
    "tiempoConstruccionMinutos": 20,
    "produccionBaseEstano": 10,
    "trabajadoresRequeridos": 8
  },
  "minaHierro": {
    "costo": {
      "madera": 30
    },
    "tiempoConstruccionMinutos": 20,
    "produccionBaseHierro": 10,
    "trabajadoresRequeridos": 8,
    "requiereTecnologia": "forja_hierro_temprana"
  },
  "corral": {
    "costo": {
      "madera": 30
    },
    "tiempoConstruccionMinutos": 240,
    "trabajadoresRequeridos": 4
  },
  "granFundicion": {
    "costo": {
      "madera": 150,
      "piedra": 100,
      "oro": 50
    },
    "tiempoConstruccionMinutos": 1440,
    "nivelFaccionMinimo": 6,
    "requisitoNivelAsentamientoConstruccion": 4,
    "niveles": {
      "1": {
        "trabajadoresRequeridos": 12,
        "recetas": [
          {
            "produce": "lingoteCobre",
            "produccionBase": 4,
            "consumePorUnidad": {
              "chatarraCobre": 1
            }
          },
          {
            "produce": "lingoteBronce",
            "produccionBase": 4,
            "consumePorUnidad": {
              "chatarraBronce": 1
            }
          },
          {
            "produce": "lingoteHierro",
            "produccionBase": 4,
            "consumePorUnidad": {
              "chatarraHierro": 1
            }
          }
        ]
      }
    }
  },
  "fundicion": {
    "costo": {
      "madera": 80,
      "piedra": 40
    },
    "tiempoConstruccionMinutos": 20,
    "requisitoNivelAsentamientoConstruccion": 1,
    "niveles": {
      "1": {
        "trabajadoresRequeridos": 4,
        "recetas": [
          {
            "produce": "lingoteCobre",
            "produccionBase": 5,
            "consumePorUnidad": {
              "cobre": 2
            }
          }
        ]
      },
      "2": {
        "requisitoNivelAsentamiento": 2,
        "obraMinutos": 60,
        "costoMejora": {
          "madera": 150,
          "piedra": 100
        },
        "trabajadoresRequeridos": 8,
        "recetas": [
          {
            "produce": "lingoteCobre",
            "produccionBase": 5,
            "consumePorUnidad": {
              "cobre": 2
            }
          },
          {
            "produce": "lingoteEstano",
            "produccionBase": 3,
            "consumePorUnidad": {
              "estano": 5
            },
            "requiereTecnologia": "aleacion_bronce"
          },
          {
            "produce": "lingoteBronce",
            "produccionBase": 1,
            "consumePorUnidad": {
              "lingoteCobre": 1.6,
              "lingoteEstano": 0.4
            },
            "requiereTecnologia": "aleacion_bronce"
          },
          {
            "produce": "lingoteHierro",
            "produccionBase": 5,
            "consumePorUnidad": {
              "hierro": 2,
              "madera": 1
            },
            "requiereTecnologia": "forja_hierro_temprana"
          }
        ]
      },
      "3": {
        "requisitoNivelAsentamiento": 4,
        "obraMinutos": 1440,
        "requiereTecnologia": "forja_hierro_estandarizada",
        "costoMejora": {
          "madera": 300,
          "piedra": 200
        },
        "trabajadoresRequeridos": 12,
        "recetas": [
          {
            "produce": "lingoteCobre",
            "produccionBase": 7.5,
            "consumePorUnidad": {
              "cobre": 2
            }
          },
          {
            "produce": "lingoteEstano",
            "produccionBase": 4.5,
            "consumePorUnidad": {
              "estano": 5
            },
            "requiereTecnologia": "aleacion_bronce"
          },
          {
            "produce": "lingoteBronce",
            "produccionBase": 1.5,
            "consumePorUnidad": {
              "lingoteCobre": 1.6,
              "lingoteEstano": 0.4
            },
            "requiereTecnologia": "aleacion_bronce"
          },
          {
            "produce": "lingoteHierro",
            "produccionBase": 7.5,
            "consumePorUnidad": {
              "hierro": 2,
              "madera": 1
            },
            "requiereTecnologia": "forja_hierro_temprana"
          }
        ]
      }
    }
  },
  "curtiduria": {
    "costo": {
      "madera": 80,
      "piedra": 30
    },
    "tiempoConstruccionMinutos": 20,
    "requisitoNivelAsentamientoConstruccion": 2,
    "niveles": {
      "1": {
        "trabajadoresRequeridos": 4,
        "recetas": [
          {
            "produce": "cuero",
            "produccionBase": 8,
            "consumePorUnidad": {
              "piel": 0.5
            }
          }
        ]
      },
      "2": {
        "requisitoNivelAsentamiento": 2,
        "obraMinutos": 60,
        "costoMejora": {
          "madera": 150,
          "piedra": 100
        },
        "trabajadoresRequeridos": 6,
        "recetas": [
          {
            "produce": "cuero",
            "produccionBase": 12,
            "consumePorUnidad": {
              "piel": 0.3333333333333333
            }
          },
          {
            "produce": "cueroCurtido",
            "produccionBase": 2,
            "consumePorUnidad": {
              "cuero": 3,
              "alumbre": 0.2
            }
          }
        ]
      },
      "3": {
        "requisitoNivelAsentamiento": 3,
        "obraMinutos": 360,
        "costoMejora": {
          "madera": 450,
          "piedra": 200
        },
        "trabajadoresRequeridos": 8,
        "recetas": [
          {
            "produce": "cuero",
            "produccionBase": 6,
            "consumePorUnidad": {
              "piel": 0.25
            }
          },
          {
            "produce": "cueroCurtido",
            "produccionBase": 3,
            "consumePorUnidad": {
              "cuero": 3,
              "alumbre": 0.2
            }
          },
          {
            "produce": "cueroCalidad",
            "produccionBase": 1,
            "consumePorUnidad": {
              "cueroCurtido": 2,
              "cuero": 1,
              "pielDeToro": 0.4
            }
          }
        ]
      }
    }
  },
  "armeria": {
    "costo": {
      "madera": 80,
      "piedra": 30
    },
    "tiempoConstruccionMinutos": 20,
    "requisitoNivelAsentamientoConstruccion": 1,
    "niveles": {
      "1": {
        "trabajadoresRequeridos": 4,
        "recetas": [
          {
            "produce": "armaMadera",
            "produccionBase": 1,
            "consumePorUnidad": {
              "madera": 2
            }
          },
          {
            "produce": "armaCobre",
            "produccionBase": 1,
            "consumePorUnidad": {
              "lingoteCobre": 1,
              "madera": 1
            },
            "requiereTecnologia": "metalurgia_cobre"
          }
        ]
      },
      "2": {
        "requisitoNivelAsentamiento": 2,
        "obraMinutos": 60,
        "requiereEdificio": "fundicion",
        "requiereEdificioNivel": 2,
        "costoMejora": {
          "madera": 150,
          "piedra": 100
        },
        "trabajadoresRequeridos": 8,
        "recetas": [
          {
            "produce": "armaCobre",
            "produccionBase": 1.5,
            "consumePorUnidad": {
              "lingoteCobre": 1,
              "madera": 1
            },
            "requiereTecnologia": "metalurgia_cobre"
          },
          {
            "produce": "armaduraBasica",
            "produccionBase": 1.5,
            "consumePorUnidad": {
              "cuero": 5
            }
          },
          {
            "produce": "armaBronce",
            "produccionBase": 1.5,
            "consumePorUnidad": {
              "lingoteBronce": 1,
              "madera": 2
            },
            "requiereTecnologia": "aleacion_bronce"
          },
          {
            "produce": "armaHierro",
            "produccionBase": 1.5,
            "consumePorUnidad": {
              "lingoteHierro": 1,
              "madera": 2
            },
            "requiereTecnologia": "forja_hierro_temprana"
          },
          {
            "produce": "armaduraIntermedia",
            "produccionBase": 0.75,
            "consumePorUnidad": {
              "lingoteCobre": 1,
              "cueroCurtido": 5
            }
          },
          {
            "produce": "armaMadera",
            "produccionBase": 1.5,
            "consumePorUnidad": {
              "madera": 2
            }
          }
        ]
      },
      "3": {
        "requisitoNivelAsentamiento": 3,
        "obraMinutos": 360,
        "requiereEdificio": "fundicion",
        "requiereEdificioNivel": 2,
        "costoMejora": {
          "madera": 450,
          "piedra": 200
        },
        "trabajadoresRequeridos": 20,
        "recetas": [
          {
            "produce": "armaCobre",
            "produccionBase": 2,
            "consumePorUnidad": {
              "lingoteCobre": 1,
              "madera": 1
            },
            "requiereTecnologia": "metalurgia_cobre"
          },
          {
            "produce": "armaduraBasica",
            "produccionBase": 2,
            "consumePorUnidad": {
              "cuero": 5
            }
          },
          {
            "produce": "armaBronce",
            "produccionBase": 2,
            "consumePorUnidad": {
              "lingoteBronce": 1,
              "madera": 2
            },
            "requiereTecnologia": "aleacion_bronce"
          },
          {
            "produce": "armaHierro",
            "produccionBase": 2,
            "consumePorUnidad": {
              "lingoteHierro": 1,
              "madera": 2
            },
            "requiereTecnologia": "forja_hierro_temprana"
          },
          {
            "produce": "armaduraIntermedia",
            "produccionBase": 1,
            "consumePorUnidad": {
              "lingoteCobre": 1,
              "cueroCurtido": 5
            }
          },
          {
            "produce": "armaBronceCalidad",
            "produccionBase": 0.4,
            "consumePorUnidad": {
              "lingoteBronce": 5,
              "madera": 5,
              "cobreArsenical": 2,
              "casiteritaPura": 2
            },
            "requiereTecnologia": "bronce_calidad_militar"
          },
          {
            "produce": "armaduraBronce",
            "produccionBase": 0.5,
            "consumePorUnidad": {
              "lingoteBronce": 1,
              "cueroCalidad": 2.5
            },
            "requiereTecnologia": "bronce_calidad_militar"
          },
          {
            "produce": "armaHierroCalidad",
            "produccionBase": 0.4,
            "consumePorUnidad": {
              "lingoteHierro": 2,
              "madera": 3,
              "hierroMeteorico": 4
            },
            "requiereTecnologia": "forja_hierro_estandarizada",
            "requiereEdificio": {
              "tipo": "fundicion",
              "nivel": 3
            }
          },
          {
            "produce": "armaduraBronceCalidad",
            "produccionBase": 0.4,
            "consumePorUnidad": {
              "lingoteBronce": 2,
              "cueroCalidad": 5,
              "cobreArsenical": 2,
              "casiteritaPura": 2
            },
            "requiereTecnologia": "bronce_laminado"
          },
          {
            "produce": "armaMadera",
            "produccionBase": 2,
            "consumePorUnidad": {
              "madera": 2
            }
          }
        ]
      }
    }
  },
  "carpinteria": {
    "costo": {
      "madera": 60,
      "piedra": 20
    },
    "tiempoConstruccionMinutos": 20,
    "requisitoNivelAsentamientoConstruccion": 2,
    "niveles": {
      "1": {
        "trabajadoresRequeridos": 0,
        "recetas": []
      },
      "2": {
        "requisitoNivelAsentamiento": 3,
        "obraMinutos": 360,
        "costoMejora": {
          "madera": 120,
          "piedra": 60
        },
        "trabajadoresRequeridos": 4,
        "recetas": [
          {
            "produce": "carroGuerra",
            "produccionBase": 1,
            "consumePorUnidad": {
              "madera": 20,
              "cueroCurtido": 2,
              "lingoteBronce": 1
            },
            "requiereTecnologia": "carros_guerra"
          }
        ]
      }
    }
  },
  "barracon": {
    "costo": {
      "madera": 30
    },
    "tiempoConstruccionMinutos": 20,
    "requisitoNivelAsentamientoConstruccion": 1,
    "niveles": {
      "1": {
        "trabajadoresRequeridos": 0,
        "recetas": []
      },
      "2": {
        "requisitoNivelAsentamiento": 2,
        "obraMinutos": 120,
        "requiereEdificio": "carpinteria",
        "costoMejora": {
          "madera": 100,
          "piedra": 60
        },
        "trabajadoresRequeridos": 0,
        "recetas": []
      },
      "3": {
        "requisitoNivelAsentamiento": 3,
        "obraMinutos": 360,
        "requiereEdificio": "carpinteria",
        "requiereEdificioNivel": 2,
        "costoMejora": {
          "madera": 300,
          "piedra": 200
        },
        "trabajadoresRequeridos": 0,
        "recetas": []
      }
    }
  },
  "galeriaDeTiro": {
    "costo": {
      "madera": 50
    },
    "tiempoConstruccionMinutos": 20,
    "requisitoNivelAsentamientoConstruccion": 1,
    "niveles": {
      "1": {
        "trabajadoresRequeridos": 0,
        "recetas": []
      },
      "2": {
        "requisitoNivelAsentamiento": 2,
        "obraMinutos": 120,
        "requiereEdificio": "carpinteria",
        "costoMejora": {
          "madera": 140,
          "piedra": 20
        },
        "trabajadoresRequeridos": 0,
        "recetas": []
      },
      "3": {
        "requisitoNivelAsentamiento": 3,
        "obraMinutos": 360,
        "requiereEdificio": "carpinteria",
        "requiereEdificioNivel": 2,
        "costoMejora": {
          "madera": 400,
          "piedra": 100
        },
        "trabajadoresRequeridos": 0,
        "recetas": []
      }
    }
  },
  "caballerizas": {
    "costo": {
      "madera": 30
    },
    "tiempoConstruccionMinutos": 30,
    "requiereTecnologia": "cria_caballar",
    "requisitoNivelAsentamientoConstruccion": 2,
    "niveles": {
      "1": {
        "trabajadoresRequeridos": 0,
        "recetas": []
      },
      "2": {
        "requisitoNivelAsentamiento": 2,
        "obraMinutos": 120,
        "requiereEdificio": "carpinteria",
        "costoMejora": {
          "madera": 100,
          "piedra": 60
        },
        "trabajadoresRequeridos": 0,
        "recetas": []
      },
      "3": {
        "requisitoNivelAsentamiento": 3,
        "obraMinutos": 360,
        "requiereEdificio": "carpinteria",
        "requiereEdificioNivel": 2,
        "costoMejora": {
          "madera": 300,
          "piedra": 200
        },
        "trabajadoresRequeridos": 0,
        "recetas": []
      }
    }
  },
  "salaConsejo": {
    "costo": {
      "madera": 800,
      "piedra": 1200,
      "oro": 300
    },
    "requiereTecnologia": "instituciones_civicas",
    "tiempoConstruccionMinutos": 480,
    "requisitoNivelAsentamientoConstruccion": 3
  },
  "taberna": {
    "costo": {
      "madera": 150,
      "piedra": 60
    },
    "tiempoConstruccionMinutos": 30,
    "requisitoNivelAsentamientoConstruccion": 2,
    "niveles": {
      "1": {
        "trabajadoresRequeridos": 0,
        "recetas": [],
        "cupoMiradas": 1
      },
      "2": {
        "requisitoNivelAsentamiento": 2,
        "costoMejora": {
          "madera": 250,
          "piedra": 120
        },
        "obraMinutos": 60,
        "trabajadoresRequeridos": 0,
        "recetas": [],
        "cupoMiradas": 2
      },
      "3": {
        "requisitoNivelAsentamiento": 3,
        "costoMejora": {
          "madera": 500,
          "piedra": 250
        },
        "obraMinutos": 360,
        "trabajadoresRequeridos": 0,
        "recetas": [],
        "cupoMiradas": 3
      }
    }
  },
  "palacio": {
    "costo": {
      "madera": 600,
      "piedra": 400,
      "oro": 100
    },
    "tiempoConstruccionMinutos": 480,
    "requisitoNivelAsentamientoConstruccion": 3,
    "niveles": {
      "1": {
        "trabajadoresRequeridos": 0,
        "recetas": [],
        "capacidadNobles": 80
      },
      "2": {
        "requisitoNivelAsentamiento": 3,
        "costoMejora": {
          "madera": 1200,
          "piedra": 1000,
          "oro": 300
        },
        "obraMinutos": 8640,
        "trabajadoresRequeridos": 0,
        "recetas": [],
        "capacidadNobles": 240
      },
      "3": {
        "requisitoNivelAsentamiento": 4,
        "requiereTecnologia": "camino_real",
        "costoMejora": {
          "madera": 2500,
          "piedra": 2500,
          "oro": 800
        },
        "obraMinutos": 17280,
        "trabajadoresRequeridos": 0,
        "recetas": [],
        "capacidadNobles": 400
      }
    }
  },
  "mercado": {
    "costo": {
      "madera": 100
    },
    "tiempoConstruccionMinutos": 30,
    "niveles": {
      "1": {
        "trabajadoresRequeridos": 0,
        "recetas": [],
        "cupoCaravanas": 2,
        "cupoCarros": 3,
        "espacioComercio": 1000
      },
      "2": {
        "requisitoNivelAsentamiento": 2,
        "obraMinutos": 60,
        "costoMejora": {
          "madera": 150,
          "piedra": 100
        },
        "trabajadoresRequeridos": 0,
        "recetas": [],
        "cupoCaravanas": 4,
        "cupoCarros": 9,
        "espacioComercio": 3000
      },
      "3": {
        "requisitoNivelAsentamiento": 3,
        "obraMinutos": 360,
        "costoMejora": {
          "madera": 450,
          "piedra": 200
        },
        "trabajadoresRequeridos": 0,
        "recetas": [],
        "cupoCaravanas": 6,
        "cupoCarros": 18,
        "espacioComercio": 5000
      }
    }
  },
  "tesoro": {
    "costo": {
      "madera": 150,
      "piedra": 50
    },
    "tiempoConstruccionMinutos": 60,
    "requisitoNivelAsentamientoConstruccion": 2,
    "niveles": {
      "1": {
        "trabajadoresRequeridos": 0,
        "recetas": [],
        "capacidadOro": 20000,
        "oroProtegido": 2000
      },
      "2": {
        "requisitoNivelAsentamiento": 3,
        "costoMejora": {
          "madera": 800,
          "piedra": 1200,
          "lingoteBronce": 80,
          "oro": 300
        },
        "obraMinutos": 360,
        "trabajadoresRequeridos": 0,
        "recetas": [],
        "capacidadOro": 60000,
        "oroProtegido": 12000
      },
      "3": {
        "requisitoNivelAsentamiento": 4,
        "costoMejora": {
          "madera": 2500,
          "piedra": 5000,
          "lingoteBronce": 300,
          "lingoteHierro": 120,
          "oro": 2000
        },
        "obraMinutos": 1440,
        "trabajadoresRequeridos": 0,
        "recetas": [],
        "capacidadOro": 150000,
        "oroProtegido": 45000
      }
    }
  },
  "albergueCaravanas": {
    "costo": {
      "madera": 80
    },
    "tiempoConstruccionMinutos": 30,
    "niveles": {
      "1": {
        "trabajadoresRequeridos": 0,
        "recetas": [],
        "requiereEdificio": "mercado",
        "cupoCaravanas": 3,
        "cupoCarros": 5
      },
      "2": {
        "requisitoNivelAsentamiento": 2,
        "obraMinutos": 60,
        "costoMejora": {
          "madera": 120,
          "piedra": 80
        },
        "requiereEdificio": "mercado",
        "requiereEdificioNivel": 2,
        "trabajadoresRequeridos": 0,
        "recetas": [],
        "cupoCaravanas": 6,
        "cupoCarros": 10
      },
      "3": {
        "requisitoNivelAsentamiento": 3,
        "obraMinutos": 360,
        "costoMejora": {
          "madera": 300,
          "piedra": 150
        },
        "requiereEdificio": "mercado",
        "requiereEdificioNivel": 3,
        "trabajadoresRequeridos": 0,
        "recetas": [],
        "cupoCaravanas": 12,
        "cupoCarros": 22
      }
    }
  },
  "puestoMercado": {
    "costo": {},
    "tiempoConstruccionMinutos": 0
  },
  "plaza": {
    "costo": {},
    "tiempoConstruccionMinutos": 0
  },
  "plazaDeArmas": {
    "costo": {},
    "tiempoConstruccionMinutos": 0
  },
  "patioDeGremios": {
    "costo": {},
    "tiempoConstruccionMinutos": 0
  },
  "pozo": {
    "costo": {},
    "tiempoConstruccionMinutos": 0
  },
  "parque": {
    "costo": {},
    "tiempoConstruccionMinutos": 0
  },
  "maravilla": {
    "costo": {
      "madera": 5000,
      "piedra": 5000,
      "oro": 500,
      "cobre": 300,
      "estano": 200,
      "piel": 200
    },
    "tiempoConstruccionMinutos": 40320,
    "requisitoNivelAsentamientoConstruccion": 5
  },
  "puente": {
    "costo": {
      "madera": 1200,
      "piedra": 800
    },
    "tiempoConstruccionMinutos": 360,
    "requisitoNivelAsentamientoConstruccion": 3
  },
  "molino": {
    "costo": {
      "madera": 60,
      "piedra": 20
    },
    "tiempoConstruccionMinutos": 5,
    "requisitoNivelAsentamientoConstruccion": 1,
    "factorBuey": 2,
    "niveles": {
      "1": {
        "trabajadoresRequeridos": 2,
        "recetas": [
          {
            "produce": "harina",
            "produccionBase": 4,
            "consumePorUnidad": {
              "trigo": 0.5
            }
          }
        ]
      }
    }
  },
  "horno": {
    "costo": {
      "madera": 30,
      "piedra": 30
    },
    "tiempoConstruccionMinutos": 5,
    "requisitoNivelAsentamientoConstruccion": 1,
    "niveles": {
      "1": {
        "trabajadoresRequeridos": 2,
        "recetas": [
          {
            "produce": "pan",
            "produccionBase": 4,
            "consumePorUnidad": {
              "harina": 1
            }
          }
        ]
      }
    }
  },
  "quesera": {
    "costo": {
      "madera": 40,
      "piedra": 20
    },
    "tiempoConstruccionMinutos": 5,
    "requisitoNivelAsentamientoConstruccion": 2,
    "niveles": {
      "1": {
        "trabajadoresRequeridos": 2,
        "recetas": [
          {
            "produce": "queso",
            "produccionBase": 4,
            "consumePorUnidad": {
              "leche": 2
            }
          }
        ]
      }
    }
  },
  "bodega": {
    "costo": {
      "madera": 60,
      "piedra": 30
    },
    "tiempoConstruccionMinutos": 5,
    "requisitoNivelAsentamientoConstruccion": 3,
    "niveles": {
      "1": {
        "trabajadoresRequeridos": 3,
        "recetas": [
          {
            "produce": "vino",
            "produccionBase": 1,
            "consumePorUnidad": {
              "uva": 2
            }
          },
          {
            "produce": "cerveza",
            "produccionBase": 1,
            "consumePorUnidad": {
              "cebada": 2
            }
          }
        ]
      }
    }
  },
  "prensa": {
    "costo": {
      "madera": 50,
      "piedra": 30
    },
    "tiempoConstruccionMinutos": 5,
    "requisitoNivelAsentamientoConstruccion": 4,
    "niveles": {
      "1": {
        "trabajadoresRequeridos": 3,
        "recetas": [
          {
            "produce": "aceite",
            "produccionBase": 1,
            "consumePorUnidad": {
              "aceituna": 2
            }
          },
          {
            "produce": "aceiteSesamo",
            "produccionBase": 1,
            "consumePorUnidad": {
              "sesamo": 2
            }
          }
        ]
      }
    }
  },
  "estatua": {
    "costo": {
      "piedra": 100
    },
    "tiempoConstruccionMinutos": 15
  }
}
```
<!-- /parametros -->

### 14.2 Construcción y producción

<!-- parametros:NECESIDADES -->
```json
{
  "umbralViviendaOcupada": 0.85,
  "umbralAlmacenAmpliacion": 0.9,
  "maximoAlmacenesPorNivel": {
    "1": 4,
    "2": 8,
    "3": 16,
    "4": 24,
    "5": 32
  },
  "maximoEnCola": 4,
  "maximoEnConstruccionSimultanea": 2,
  "maximoTransformacionPorNivel": {
    "1": 2,
    "2": 3,
    "3": 5,
    "4": 5,
    "5": 5
  },
  "nivelGateAnclas": 2,
  "nivelGateAnclasIndustria": 1,
  "nivelGateAnclasMilitar": 1,
  "reservaManualMaxima": 999
}
```
<!-- /parametros -->

<!-- parametros:SCORE_BANDAS -->
```json
{
  "supervivencia": 10000,
  "crecimiento": 1000,
  "manual": 900,
  "transformacion": 500
}
```
<!-- /parametros -->

<!-- parametros:EXTRACCION_MAXIMOS -->
```json
{
  "porTipo": 10
}
```
<!-- /parametros -->

<!-- parametros:MEJORA_EDIFICIO -->
```json
{
  "multiplicadorPorNivel": 2
}
```
<!-- /parametros -->

<!-- parametros:ALMACEN -->
```json
{
  "capacidadInicialPorRecurso": 800
}
```
<!-- /parametros -->

<!-- parametros:MERCADO_PUESTOS_POR_NIVEL -->
```json
{
  "1": [
    1,
    1,
    2,
    2,
    3
  ],
  "2": [
    1,
    1,
    2,
    2,
    3,
    3,
    3
  ],
  "3": [
    1,
    2,
    2,
    3
  ]
}
```
<!-- /parametros -->

<!-- parametros:PUESTO_MERCADO_FORMA -->
```json
{
  "1": {
    "ancho": 1,
    "alto": 2
  },
  "2": {
    "ancho": 1,
    "alto": 3
  },
  "3": {
    "ancho": 1,
    "alto": 1
  }
}
```
<!-- /parametros -->

<!-- parametros:REGENERACION_NODOS -->
```json
{
  "metales": {
    "cooldownMinutos": 10
  }
}
```
<!-- /parametros -->

Listas del catálogo (también en `constants.ts`): `EDIFICIOS_UNICOS`, `EDIFICIOS_CON_NIVELES` y `RECURSO_PROPIO_DE_EDIFICIO` (el recurso que cada edificio de supervivencia no protege con la reserva).

<!-- parametros:EDIFICIOS_UNICOS -->
```json
[
  "granja",
  "granero",
  "barracon",
  "galeriaDeTiro",
  "caballerizas",
  "palacio",
  "salaConsejo",
  "taberna",
  "mercado",
  "tesoro",
  "albergueCaravanas",
  "granFundicion",
  "maravilla",
  "puente"
]
```
<!-- /parametros -->

<!-- parametros:EDIFICIOS_CON_NIVELES -->
```json
[
  "fundicion",
  "curtiduria",
  "armeria",
  "carpinteria",
  "barracon",
  "galeriaDeTiro",
  "caballerizas",
  "palacio",
  "mercado",
  "albergueCaravanas",
  "granja",
  "granero",
  "taberna",
  "tesoro"
]
```
<!-- /parametros -->

<!-- parametros:RECURSO_PROPIO_DE_EDIFICIO -->
```json
{
  "granja": "trigo",
  "lenera": "madera"
}
```
<!-- /parametros -->

`NECESIDADES.maximoTransformacionPorNivel` es el tope de cada tipo de transformación por nivel operativo (§6.2), `nivelGateAnclas` el nivel mínimo para crear un ancla nueva, `nivelGateAnclasIndustria` el del barrio de la industria (el patio de gremios nace ya en el nivel 1 para que el molino y el horno vayan con los talleres; autor, 2026-11-10), `nivelGateAnclasMilitar` el del barrio militar (la plaza de armas nace ya en el nivel 1 desde el 2026-12-16, porque el barracón y la galería de tiro son de la plaza 1) y `reservaManualMaxima` el recorte de la reserva manual (§13).

### 14.3 Fundación y zona

<!-- parametros:FUNDACION -->
```json
{
  "maxJugadoresFundacionGrupal": 5,
  "minFundadoresParaFaccionNueva": 1,
  "exigeCiudadaniaPrevia": false,
  "materialesIniciales": {
    "madera": 150,
    "piedra": 60,
    "trigo": 10,
    "oro": 100
  },
  "viviendasIniciales": 6,
  "costoMaderaExtraCaravana": 50,
  "caducidadCaravanaHoras": 48,
  "densidadBosqueMaximaParaFundar": 0.7,
  "pendienteMaximaParaFundar": 0.3,
  "separacionPlazas": 60,
  "distanciaMinimaANodo": 10
}
```
<!-- /parametros -->

<!-- parametros:ZONA_INFLUENCIA -->
```json
{
  "radioInicial": 24,
  "crecimientoPorEdificioCompletado": 2,
  "radioMaximoPorNivel": {
    "1": 30,
    "2": 50,
    "3": 70,
    "4": 80,
    "5": 90
  },
  "terreno": { "exponenteCoste": 3, "bosque": 1.2, "rio": 30 },
  "nucleoCiudad": 15,
  "sitio": 4,
  "empuje": { "pueblo": 8, "aldea": 10, "atalaya": 12, "fuerte": 18, "ciudadela": 24 },
  "bolsaMaxima": 160,
  "separacionAjena": 8
}
```
<!-- /parametros -->

**Nada encima del río (decisión del autor del 2026-11-18).** Ninguna maqueta del mapa puede quedar dentro del cauce que se ve. El río corta el paso solo en las celdas de 4 u que pisa su trazo ([`Generacion_Del_Mundo.md`](Generacion_Del_Mundo.md); hasta el 2026-11-18 tampoco en el hueco de cada vado), así que «transitable» no bastaba: un pueblo, una aldea o una plaza podían caer a décimas del trazo, encima del agua dibujada (en la partida de Render, una aldea de trigo de un bot). Desde entonces, al **fundar**, **marcar un pueblo extractor**, **marcar una aldea**, **colocar una avanzada** y cuando el sistema **levanta un campamento de bandidos**, el motor mide la distancia del punto al trazo de cada río y la rechaza si es menor que la media anchura del cauce dibujado (`mediaAnchura`, 0,75 u; `mediaAnchuraNavegable`, 1,5 u en los ríos navegables) más el radio de lo que se levanta. **Desde el 2026-11-23** el pueblo, la aldea y la avanzada usan su radio real de `TAMANOS_MAPA` (el pueblo, 1,27 u; la aldea, la de nivel 3 con sus campos, 3,58 u; la avanzada, la ciudadela, 2,28 u; desde el 2026-11-25), y en `ORILLA_RIO.radio` solo quedan la **plaza**, con **1,35 u** (101 m) desde el 2026-12-24, y el campamento de bandidos (0,8 u). La plaza es la excepción a «nada encima del río»: su ciudad crece junto al agua sin pisarla y puede cruzarla con un puente ([`Trazado_Urbano.md`](Trazado_Urbano.md) §15; hasta entonces guardaba 8 u para no tocarla nunca). Su distancia se mide también al mar y a los lagos. Hasta entonces las cuatro cifras venían de las maquetas del cliente 3D (plaza 4,8, pueblo 0,75, aldea 1,8 y avanzada 0,65). Rechazos: `fundacion.junto_al_rio` (también en el aviso de viabilidad), `pueblo.junto_al_rio` (pueblo y aldea; el nodo junto al río ya no sale entre los candidatos del panel, y el muestreo de sitios de aldea lo salta) y `avanzada.junto_al_rio`. **Desde el 2026-11-29 ningún nodo queda en la orilla** (decisión del autor): el generador aparta a la celda transitable más cercana todo nodo a menos de 3 u del trazo de un río (lo que pide el pueblo con el río navegable, 1,5 + 1,27 u, con holgura) y el validador del artefacto rechaza un mundo con alguno a menos de 2,8 u (`NodoEnLaOrilla`). Con la semilla 42 se movieron 43 (Generacion_Del_Mundo, decisiones del 2026-11-29). Hasta entonces los nodos no se movían y los de la orilla simplemente no se podían explotar (14 de 4.986 en el mundo del 2026-11-18, `a98e65c7…`), pero el aviso de viabilidad de una fundación los contaba como piedra: el sitio salía verde y no tenía cantera. El rechazo `pueblo.junto_al_rio` queda como red para un mundo de antes y para la aldea, que se marca en un punto libre. Lo ya levantado antes de la regla no se toca. *Desde el 2026-11-29 la rejilla de cauces guarda los tramos hasta 10 u de cada cubo (8 hasta entonces): con el margen de la plaza, 8 u más 1,5 u de media anchura navegable, un río navegable del cubo vecino a 9 u no se veía y se fundaba.*

<!-- parametros:ORILLA_RIO -->
```json
{
  "mediaAnchura": 0.75,
  "mediaAnchuraNavegable": 1.5,
  "radio": {
    "plaza": 1.35,
    "bandidos": 0.8
  }
}
```
<!-- /parametros -->

### 14.4 Población

<!-- parametros:POBLACION -->
```json
{
  "pesants": {
    "inicial": 60,
    "tasaCrecimientoBase": 0.024
  },
  "empujeFundacion": {
    "tasaCrecimientoPesants": 0.06,
    "duracionHoras": 24
  },
  "artesanos": {
    "tasaCrecimientoBase": 0.03
  },
  "nobleza": {
    "minCiudadanos": 3,
    "tasaCrecimientoBase": 0.002
  },
  "consumoComidaPorHabitante": 0.01,
  "hambre": {
    "nutricionInicial": 100,
    "umbralRecuperacion": 40,
    "factorCrecimientoMinimo": 0.2,
    "umbralMuertePorHambre": 0,
    "umbralCoberturaMortalidad": 0.35,
    "fraccionMuertePorMinutoHambre": 0.0005,
    "fraccionMuertePorMinutoHambreNobleza": 0.0001
  }
}
```
<!-- /parametros -->

<!-- parametros:ESTADO_ALIMENTARIO -->
```json
{
  "ventanaCoberturaMinutos": 15,
  "toleranciaCobertura": 0.001,
  "coberturaInstantaneaMaxima": 1.1,
  "estados": [
    { "id": "bien", "coberturaDesde": 1, "nutricionPorMinuto": 0.25, "factorCrecimiento": 1 },
    { "id": "leve", "coberturaDesde": 0.85, "nutricionPorMinuto": 0, "factorCrecimiento": 0.5 },
    { "id": "moderada", "coberturaDesde": 0.65, "nutricionPorMinuto": -0.02, "factorCrecimiento": 0 },
    { "id": "grave", "coberturaDesde": 0.35, "nutricionPorMinuto": -0.06, "factorCrecimiento": 0 },
    { "id": "hambruna", "coberturaDesde": 0, "nutricionPorMinuto": -0.14, "factorCrecimiento": 0 }
  ],
  "bandasNutricion": [
    { "nutricionDesde": 80, "factorProduccion": 1, "factorRecaudacion": 1 },
    { "nutricionDesde": 60, "factorProduccion": 0.95, "factorRecaudacion": 0.95 },
    { "nutricionDesde": 40, "factorProduccion": 0.9, "factorRecaudacion": 0.9 },
    { "nutricionDesde": 20, "factorProduccion": 0.85, "factorRecaudacion": 0.8 },
    { "nutricionDesde": 0, "factorProduccion": 0.75, "factorRecaudacion": 0.65 }
  ]
}
```
<!-- /parametros -->

<!-- parametros:POLITICAS_ALIMENTARIAS -->
```json
{
  "enfriamientoMinutos": 1440,
  "politicas": {
    "bonanza": { "racion": 1.1, "factorRecaudacion": 1 },
    "normal": { "racion": 1, "factorRecaudacion": 1 },
    "austeridad": { "racion": 0.85, "factorRecaudacion": 0.9 },
    "racionamiento": { "racion": 0.65, "factorRecaudacion": 1 }
  },
  "bonanza": { "coberturaMinima": 1.1, "factorCrecimiento": 1.25 }
}
```
<!-- /parametros -->

`BIENES_DE_CONSUMO` (§9.2): `bienes` da, por bien de comida (el trigo incluido), su `categoria` (`basico`, `intermedio` o `lujo`), su `aporte` a la saciedad con su parte entera, el `modificador` de crecimiento con su parte entera y las `clases` que reciben ese modificador (todas las clases comen todos los bienes; las `clases` solo dicen quién recibe el modificador, §9.1). `acompanamientoPorCabeza` es la parte de cada intermedio y de cada lujo por habitante y minuto (antes de la ración de la política y de dividir por la saciedad). `ESTADO_ALIMENTARIO` y `POLITICAS_ALIMENTARIAS` (§9.2): la ventana de 15 minutos, la tolerancia y la cobertura instantánea máxima; los cinco estados con su cobertura mínima, su nutrición por minuto y su factor de crecimiento; los tramos de nutrición con sus factores de talleres no alimentarios y de recaudación; el enfriamiento, la ración y el factor de recaudación de cada política y el bonus de Bonanza. Entran en la huella de las reglas. Ya no hay `racion` por bien ni lista `guarnicion` (la guarnición come de los básicos, Heroe_Y_Tropa §7). Cifras aprobadas por el autor como punto de partida, a calibrar con el batch.

> **Implementado en Rust (2026-12-02, entrada 83).** `ReglasPoblacion.bienes` (`BienDeConsumo { recurso, categoria, aporte, clases, modificador }`, `Categoria`) y `acompanamiento_por_cabeza` en `crates/asentamiento/src/datos.rs`; el bloque **entra en la huella de las reglas: hace falta partida nueva**. El orden del bloque es el del reparto de los básicos en caso de empate.

<!-- parametros:BIENES_DE_CONSUMO -->
```json
{
  "bienes": {
    "trigo": { "categoria": "basico", "aporte": 0, "modificador": 1, "clases": [] },
    "pan": { "categoria": "basico", "aporte": 0.15, "modificador": 2, "clases": ["pesants"] },
    "carne": { "categoria": "basico", "aporte": 0.15, "modificador": 1.2, "clases": ["pesants", "artesanos", "nobleza"] },
    "queso": { "categoria": "basico", "aporte": 0.15, "modificador": 1.5, "clases": ["artesanos"] },
    "vino": { "categoria": "intermedio", "aporte": 0.3, "modificador": 1.5, "clases": ["nobleza"] },
    "cerveza": { "categoria": "intermedio", "aporte": 0.3, "modificador": 1.25, "clases": ["nobleza"] },
    "aceite": { "categoria": "lujo", "aporte": 0.5, "modificador": 1.5, "clases": ["nobleza"] },
    "aceiteSesamo": { "categoria": "lujo", "aporte": 0.5, "modificador": 1.25, "clases": ["nobleza"] }
  },
  "acompanamientoPorCabeza": 0.0004
}
```
<!-- /parametros -->

<!-- parametros:IMPUESTOS -->
```json
{
  "tasaPesants": 0.004,
  "tasaArtesanos": 0.015,
  "tasaNobleza": 0.06,
  "factorMinimo": 0.2,
  "rindePropio": 0.5,
  "cestaImportadaMinutos": 1440
}
```
<!-- /parametros -->

### 14.5 Mantenimiento y nivel

<!-- parametros:MANTENIMIENTO -->
```json
{
  "medidorInicial": 100,
  "costoBase": {
    "madera": 1.5
  },
  "nivelParaPiedra": 2,
  "piedraBase": 3,
  "nivelParaOro": 3,
  "oroBase": 2,
  "oroFijoPorNivel": {
    "palacio": [5, 10, 20],
    "salaConsejo": [10],
    "tesoro": [2, 5, 10]
  },
  "edificiosReferencia": 50,
  "pesoVivienda": 0.5,
  "pesoPiezaGratuita": 0.5,
  "piezasGratuitas": [
    "puestoMercado",
    "plaza",
    "plazaDeArmas",
    "patioDeGremios",
    "pozo",
    "parque"
  ],
  "escalaDistancia": 300,
  "degradacionPorDeficitTotal": 10,
  "regeneracionSiPagoCompleto": 5,
  "graciaMinutos": 1440,
  "minutosSanosParaRecuperarNivel": 30
}
```
<!-- /parametros -->

<!-- parametros:RESERVA_CONSTRUCCION -->
```json
{
  "horizonteMinutosMantenimiento": 8,
  "horizonteMinutosComida": 8
}
```
<!-- /parametros -->

<!-- parametros:NIVEL_ASENTAMIENTO -->
```json
{
  "nivelMaximo": 5,
  "requisitos": {
    "2": {
      "poblacion": 400,
      "edificios": [
        "lenera"
      ],
      "pueblosActivos": 2
    },
    "3": {
      "pesants": 1000,
      "artesanos": 800,
      "edificios": [
        "armeria",
        "curtiduria",
        "fundicion",
        "barracon",
        "galeriaDeTiro"
      ]
    },
    "4": {
      "pesants": 2000,
      "artesanos": 1600,
      "edificios": [
        "salaConsejo"
      ],
      "recintoCompletoNivelMinimo": 2
    },
    "5": {
      "pesants": 4000,
      "artesanos": 3200,
      "edificios": [
        "palacio"
      ],
      "nivelInternoMinimo": {
        "palacio": 3
      }
    }
  },
  "techoPoblacion": {
    "1": 600,
    "2": 3000,
    "3": 12000,
    "4": 24000,
    "5": 40000
  }
}
```
<!-- /parametros -->

<!-- parametros:ASCENSO_ASENTAMIENTO -->
```json
{
  "porNivelObjetivo": {
    "2": {
      "costo": {
        "madera": 600,
        "piedra": 400,
        "oro": 150
      },
      "obraMinutos": 30
    },
    "3": {
      "costo": {
        "madera": 1200,
        "piedra": 1000,
        "oro": 400,
        "lingoteBronce": 100
      },
      "obraMinutos": 360
    },
    "4": {
      "costo": {
        "madera": 2500,
        "piedra": 2500,
        "oro": 1000,
        "lingoteBronce": 150
      },
      "obraMinutos": 1440
    },
    "5": {
      "costo": {
        "madera": 5000,
        "piedra": 5000,
        "oro": 2500,
        "vino": 1000,
        "cerveza": 1000,
        "aceite": 1000,
        "aceiteSesamo": 1000
      },
      "obraMinutos": 4320
    }
  }
}
```
<!-- /parametros -->

El bloque `CUPO_NIVEL_ASENTAMIENTO` vive en [`Diplomacia_Facciones.md`](Diplomacia_Facciones.md) §3.5 (desde 5C, 2026-10-24, un solo bloque: el cupo lo calcula `politica::nivel::cupo_nivel` con el nivel de Facción y la economía recibe si queda sitio).

### 14.6 Decisiones de la ciudad

<!-- parametros:DECISIONES_DE_CIUDAD -->
```json
{
  "viaRapida": { "factorTiempoConstruccion": 0.01 },
  "catalogo": [
    { "id": "compacta", "nivel": 1, "nombre": "Compacta", "perfilTrazado": "compacta", "factorCosteMuralla": 0.7, "factorTiempoMuralla": 0.7, "factorCrecimientoPoblacion": 0.85 },
    { "id": "plazas_mayores", "nivel": 1, "nombre": "Plazas mayores", "perfilTrazado": "nucleos", "factorCrecimientoPoblacion": 1.25, "factorProduccionTalleres": 0.9 },
    { "id": "gremial", "nivel": 1, "nombre": "Gremial", "perfilTrazado": "gremial", "factorProduccionTalleres": 1.15, "factorEspacioComercio": 0.85 },
    { "id": "caminera", "nivel": 1, "nombre": "Caminera", "perfilTrazado": "caminera", "factorEspacioComercio": 1.25, "factorCosteMuralla": 1.3, "factorTiempoMuralla": 1.3 },
    { "id": "cosecha", "nivel": 2, "nombre": "Cosecha", "factorProduccionTrigo": 1.4, "factorRecaudacion": 0.7 },
    { "id": "recaudacion", "nivel": 2, "nombre": "Recaudación", "factorRecaudacion": 1.6, "factorProduccionTrigo": 0.85 },
    { "id": "leva", "nivel": 3, "nombre": "Leva", "factorCostoReclutamiento": 0.75, "factorCupoGuarnicion": 0.8 },
    { "id": "guarnicion", "nivel": 3, "nombre": "Guarnición", "factorCupoGuarnicion": 1.3, "factorCostoReclutamiento": 1.15 },
    { "id": "flota", "nivel": 4, "nombre": "Flota", "factorFlota": 1.5 },
    { "id": "carga", "nivel": 4, "nombre": "Carga", "factorCapacidadCaravana": 1.75, "factorVelocidadCaravana": 0.85 },
    { "id": "rutas", "nivel": 4, "nombre": "Rutas", "factorVelocidadCaravana": 1.6, "factorCapacidadCaravana": 0.85 },
    { "id": "puerto_franco", "nivel": 5, "nombre": "Puerto franco", "factorEspacioComercio": 2, "factorComisionExterna": 0.6 },
    { "id": "aranceles", "nivel": 5, "nombre": "Aranceles", "factorComisionExterna": 1.5, "factorEspacioComercio": 0.75 }
  ]
}
```
<!-- /parametros -->

Todas las cifras de este documento son **placeholder sin calibrar** salvo que el código diga lo contrario; el efecto conjunto se mide con batch (`Docs/Mecanicas a balancear.md`).

## 15. Invariantes

| Invariante | Dónde se vigila |
|---|---|
| El almacén nunca es negativo, ni NaN, ni supera su capacidad | `invariantes_simulacion_larga.test.ts` |
| Todo lo almacenado va en unidades enteras y el resto oculto de cada recurso está en `(−1000, 1000)` (C3b, 2026-10-24) | Rust: `Nucleo::fracciones_almacenadas` en la auditoría de cambios y en el batch (`inv_fracciones`); `asentamiento::almacen` (pruebas) |
| La población nunca es negativa ni NaN | ídem |
| `medidorMantenimiento` siempre en [0, 100] | ídem |
| `nivelActual ≤ nivel`; `nivel` solo baja al arrasar o abandonar (§11.5) | ídem y `ascenso.rs` |
| Un recurso nunca baja de la reserva por una obra o taller automáticos | `recetasTalleres.test.ts`, `regresiones_historicas.test.ts` |
| El coste de mantenimiento escala con edificios activos (la Vivienda y las piezas gratuitas cuentan la mitad), con el nivel efectivo y con la distancia sin tope | `costoMantenimiento.test.ts` |
| El colapso del medidor baja `nivelActual` un escalón; en nivel 1 es ruina | `eventosDominioMantenimiento.test.ts` |
| La nutrición baja con el estado alimentario (hambruna: −0,14 por minuto) y cuesta población solo desde 0, con hambruna media y cobertura instantánea por debajo de 0,35 | `crates/asentamiento/src/poblacion.rs` (`sin_comida_la_hambruna_gasta_la_nutricion_…`, `veinticuatro_horas_de_mortalidad_…`) |
| El cupo de Facción por nivel no se puede superar ni reservando | `cupo_nivel_invariante.test.ts`, `ascenso.test.ts` |
| La capacidad de Almacén/Granero sigue a los edificios que funcionan (no se infla tras reconstruir) | `capacidadAlmacenaje.test.ts` |
| Ningún edificio queda bajo una calle comprometida | `edificiosSobreCalle.test.ts` (Trazado_Urbano.md) |
| La mejora manual exige sitio en la cola (ya no cuadrilla libre, 2026-12-11) y respeta gates | `mejoraManual.test.ts` (TypeScript, la regla vieja); en Rust, `asentamiento/tests/ordenes.rs` |

## 16. Casos límite y decisiones que parecen raras

- **El pago es al encolar y se devuelve entero al quitar** de la cola; una vez `en_construccion` no hay vuelta atrás ni reembolso.
- **El orden del array `edificios` no se toca** al ordenar la cola: lo que se reordena es `prioridad`. Permutar el array movería las calles (Trazado_Urbano.md).
- **Un almacén lleno pausa**: ni el taller consume insumos ni el extractor gasta el yacimiento por lo que no cabe (§5.5).
- **Los nodos se regeneran rápido** (3 / 10 min), así que «agotar» un yacimiento es un bache corto; mientras tanto el extractor sigue pidiendo trabajadores y cuenta en el mantenimiento.
- **Todo edificio `activo` paga mantenimiento**: los normales y el Centro Urbano, 1; las Viviendas y las piezas gratuitas (puestos del Mercado, anclas), 0,5.
- **`requiereEdificio`**, tanto de una mejora como de una receta, se cumple con **cualquier** edificio activo de ese tipo que tenga el nivel.
- **La zona crece solo construyendo**: sin obras terminadas el radio no crece, aunque suba el nivel (solo sube su techo).
- **`nivel` vs `nivelActual`**: el techo de población y el radio máximo usan el nivel **alcanzado**; construir, mejorar, el cupo de Almacenes/Viviendas/transformación y los materiales del mantenimiento usan el **operativo**.
- **Gracia de mantenimiento** de un día desde `fundadoEn`; durante ella el medidor ni baja ni sube. La ocupación tras una conquista suspende el mantenimiento por completo (no cobra, no regenera).
- **Las anclas pueden crearse sin llegar a construir nada** (§6.2): son suelo que ocupa un edificio gratuito.
- **Cada candidato propuesto gasta un número de id** aunque no se comprometa.

## 17. Divergencias

Ninguna abierta (las encontradas al documentar se resolvieron el 2026-10-11; ver [`Divergencias.md`](Divergencias.md) para las demás áreas).

## 14. Pueblos extractores y obras de mapa (guerra logística, Doc 4.2.2)

> **Implementado en Rust (2026-10-19, fase 3C).** Reglas puras en `crates/asentamiento/src/pueblos.rs` (el pueblo y su obra, el cupo, los costes y la extracción contra el almacén local) y el bloque `PUEBLOS_EXTRACTORES` de más abajo (**entra en la huella de las reglas de las fotos**); integración en `crates/nucleo/src/nucleo/pueblos.rs` (órdenes, carro de acarreo, candidatos), `economia.rs` (el mapa indexa ahora también los nodos de mineral) y `urbanismo.rs` (la planta). Formato de foto **`BAN7`** con los pueblos y **`BAN8`** (2026-10-19, ventana del acarreo; `BAN7` se rechaza): cada plaza guarda sus pueblos y la ventana en `codec_economia`. Pruebas: `crates/nucleo/tests/pueblos.rs` y los módulos `pueblos` y `acarreo`.
> - **Un pueblo no es un edificio de la ciudad.** Vive en `Asentamiento.pueblos` de su madre (por id ascendente; su id es de mundo, del mismo contador que ejércitos y plazas), no en `edificios`: no pasa por la cola, no ocupa cuadrilla, no tiene pieza en la ciudad y no agranda ni la ciudad ni la zona. Activo, cuenta como **un edificio activo más** en el mantenimiento de la madre y sus trabajadores (los del extractor del catálogo) entran en la demanda de pesants de `ratioManoObra`; mientras está pendiente o en obra no cuenta para nada. No cuenta en los gates de nivel (ninguno pide un mineral a partir del nivel 3).
> - **Restricción de extracción.** `AnadirEdificio` rechaza con `obra.solo_por_pueblo` los minerales y **toda Cantera, también la primera desde el 2026-11-01** (hasta entonces la primera, en cualquier estado, era directa). La auto-construcción ya solo proponía la primera Cantera y el Corral (desde el 2026-10-27, solo la primera Cantera: el Corral es de la aldea agrícola y `AnadirEdificio` lo rechaza con `obra.solo_en_aldea`; desde el 2026-11-01, ninguna), y `Mapa::proponer` devuelve «sin sitio» a las minas y a la Cantera. Los pueblos no entran en `EXTRACCION_MAXIMOS` ni en el reemplazo automático. **Foto `BAN53`** (2026-11-01): sin los minutos sin cupo de los extractores de cada plaza, que ya no existen; `BAN52` se lee descartándolos.
> - **Hitos y épicas (2026-11-01).** Un pueblo extractor activo cuenta como su edificio (Cantera o mina) para los hitos `edificio` de las tecnologías (`VistaFaccion::edificio_activo`), y completarlo anota la obra de su tipo en las épicas (la aldea, la de Corral): así la cantería aparece con la primera cantera de la Facción, que ya solo puede ser un pueblo, y su ×1,5 llega a la piedra que sacan sus pueblos (`factorTecnologia`).
> - **Obra de mapa** (órdenes 45-48, con la autorización provisional de las demás órdenes de plaza: administración o propietario de una columna de la Facción de la madre). `MarcarPueblo { asentamiento, nodo }` exige un nodo de piedra o mineral **libre, en la tierra** de la madre **y con ruta por tierra hasta ella** (el A\* del mapa sin la red de caminos; `pueblo.sin_ruta` si no la hay), madre de nivel operativo ≥ 1 (≥ 2 hasta el 2026-10-31), cupo (**2 / 3 / 4 / 5 / 6** por nivel desde el 2026-11-01, antes 1 / 3 / 4 / 5 / 6, contando pendientes y en obra y las aldeas agrícolas) y la tecnología del extractor; deja la obra «pendiente de materiales» (`pueblo.marcado`), reclama el nodo y **no cobra nada al almacén**. `EntregarMateriales { ejercito, pueblo }` lleva a la obra, con la columna **a la puerta** de la obra (a `radioPuerta`, 1 u, de su borde desde el 2026-11-23; antes 2 u de su nodo) y de la misma Facción, y la da cualquier héroe de la columna que sea **ciudadano** de esa Facción, sea o no su Líder (Doc 4.2.2; paridad, 2026-10-27), lo que falta de lo que cargan su carro (`suministro`) y sus caravanas adjuntas (primero el carro, luego las caravanas por id), recurso a recurso; con todo entregado arranca la obra (`pueblo.obra_iniciada`, la duración del extractor del catálogo: Cantera 4 h, cobre y hierro 6 h, oro y estaño 8 h, por el `factorTiempoConstruccion` de la madre desde el 2026-11-06: la Vía Rápida la acorta, como la de una aldea, la subida de nivel de una aldea y las obras de una avanzada) y el primer paso de minuto de la plaza con `t >= completaEn` la termina (precisión de un minuto, sin evento propio). `DestruirPueblo { pueblo }` cancela la obra o destruye el pueblo: libera cupo y nodo y **no devuelve nada** (ni lo entregado ni lo almacenado); el carro se pierde con su carga. `ReponerCarro { pueblo }` compra en la madre un carro nuevo (carro + buey) solo si el pueblo activo no tiene ninguno; sin la orden, la madre lo repone sola en su paso de minuto en cuanto puede pagarlo (2026-10-27; `Comercio_Caravanas.md`, el carro de acarreo). `Nucleo::candidatos_de_pueblo(plaza)` es el panel: los nodos de la zona sin pueblo cuyo extractor puede levantar la Facción.
> - **Coste.** `PUEBLOS_EXTRACTORES.costeAdicional` (50 madera) + el coste del extractor del catálogo + el carro con su buey de la flota (`comercio::acarreo::coste_reposicion`: 20 madera y 12 oro): una mina de cobre son **100 madera y 12 oro**, como dice el ejemplo de arriba.
> - **Extracción.** Un minuto de extracción del pueblo activo es `produccionBase × ratioManoObra × factorTecnología` contra el almacén local (1.000 por recurso desde el 2026-11-05, antes 500: `capacidadAlmacenLocal`, que debe ser al menos la capacidad del carro). Con el almacén lleno para y avisa una sola vez (`pueblo.almacen_lleno`); con el nodo agotado espera a la regeneración (10 min) sin mudarse. Va dentro del paso de minuto de la plaza: no hay evento por pueblo, tampoco por el ocioso.
> - **Lo que rinde por minuto, a la vista (2026-12-02, pedido del autor).** El pueblo de la proyección (`Pueblo.almacen_local` y `almacen_por_recurso`) lleva en `Existencia.produccion_por_minuto` lo que rinde **ahora** por minuto con la mano de obra de la madre y la tecnología de su Facción (`Pueblo::produccion`, `Asentamiento::produccion_de_pueblo`), **aunque el almacén local esté lleno** (lo que dan los edificios; decisión del autor). El extractor, su recurso; la aldea, su cosecha; la ganadera, la leche de verdad y la **piel y la carne como la media** del crecimiento del rebaño (las cabezas se sacrifican de una en una). 0 mientras es una obra. Sin campo nuevo en el contrato. Pruebas: `lo_que_rinde_un_pueblo_por_minuto_no_para_con_el_almacen_lleno_y_la_ganadera_da_la_media_de_su_rebano` (`pueblos.rs`) y `los_pueblos_y_las_avanzadas_de_la_faccion_viajan_en_resumen_con_su_obra_y_se_quitan_al_destruirlos` (`crates/nucleo/tests/propios.rs`).
> - **La obra en curso sigue enseñando sus materiales (2026-12-02).** En cuanto arranca, el pueblo ya no guarda lo pedido ni lo entregado (`EnObra` solo tiene `completa_en`); la obra de mapa de la proyección (`ObraDeMapa.requerido` y `entregado`, junto a `termina_en_ms`) los saca de las reglas (`Asentamiento::costo_de_obra`: la obra del pueblo, de la aldea o la subida de nivel, con el carro de reposición de la flota) y da lo entregado por completo. Hasta entonces salían vacíos.
> - **Solvencia del ascenso (2026-10-19, decidido por el autor).** Lo que llega por acarreo cuenta como la **media por minuto de lo que ingresó en el almacén de la madre en las últimas 24 h**, no como la producción nominal. `Asentamiento.ingresos_acarreo` guarda la ventana como cubos de una hora por recurso (`IngresoAcarreo { recurso, hora, cantidad }`, a lo sumo 24 por recurso): el carro, al llegar (`acarreo_llega`), anota en su hora **todo lo que trae, quepa o no** (desde el 2026-11-01, decisión del autor; antes solo lo que cupo, y lo perdido por almacén lleno no contaba) y descarta los cubos que salieron de la ventana. Es una acumulación en la llegada: ningún evento por pueblo ocioso y el paso de minuto no cambia. La solvencia suma los cubos con `hora ∈ (ahora − 24, ahora]` (la hora en curso y las 23 anteriores: entre 23 y 24 horas de historia) y divide, en enteros con división truncada, entre los minutos desde el principio de la hora del primer cubo de la ventana más 60, con 1.440 como mucho (desde el 2026-11-03, decisión del autor; hasta entonces, siempre entre 1.440, y un pueblo recién levantado no pesaba del todo hasta llevar un día entregando). Sin formato de foto nuevo: sale de los mismos cubos. `bloqueos_de_ascenso` recibe ahora el instante de la pregunta. Sin bloque de parámetros nuevo: **la huella de las reglas no cambia**; sí cambia el formato de foto (`BAN8`).
> - **Ruina y conquista de la madre.** Los pueblos son de la plaza: en la ruina desaparecen con ella (sus nodos quedan libres y sus carros, que la tienen por origen, se pierden en la cascada de comercio); en la conquista pasan con la plaza (y su carro, en la flota traspasada) a quien la tenga.
> - **Planta del pueblo.** `Nucleo::planta_de_pueblo(id)` / `urbanismo::planta_de_pueblo`: función pura del id (`hash(semilla, "pueblo", [id])`), no se guarda; el trazado de asentamientos una sola vez con el extractor como ancla en el origen, **6 casas** (`casasDeLaPlanta`), el almacén y el corral del buey. La planta interna toma **el radio que necesiten sus piezas** (decisión del autor, 2026-10-23: el tope de 8 u. que salía del «0,2 de mapa» no lo decidió nadie; ver Trazado_Urbano, nota de los pueblos); en el mapa del mundo el pueblo sigue ocupando 0,2.
> - **Hechos nuevos** (datos entre paréntesis): `pueblo.marcado` (pueblo, tipo, nodo), `pueblo.materiales_entregados` (pueblo, cantidad), `pueblo.obra_iniciada` (pueblo, completaEn), `pueblo.completado`, `pueblo.almacen_lleno`, `pueblo.destruido` (pueblo), `acarreo.sale` (pueblo, caravana, carga), `acarreo.llega` (caravana, carga, perdido), `acarreo.vuelve` (pueblo, caravana) y `acarreo.carro_repuesto` (pueblo, caravana). Rechazos nuevos: `obra.solo_por_pueblo` y `pueblo.*` (sin_carro, sin_carpinteria, carro_ya_reforzado, carro_de_viaje (mejorar el carro, 2026-12-07; `Comercio_Caravanas.md` §12), desconocido, nodo_desconocido, nodo_no_extraible, nodo_ocupado, fuera_de_la_zona, sin_ruta (2026-10-23), tecnologia_faltante, nivel_insuficiente, sin_cupo, no_esta_pendiente, nada_que_entregar, faccion_ajena, fuera_de_la_puerta, no_esta_activo, ya_tiene_carro).
> - **Desde 5E (2026-10-25):** marcar, destruir y reponer el carro de un pueblo son del panel de la plaza madre: su Gobernador o su Maestro de Obras, residente y dentro (Proyecciones §5.1); las órdenes de la economía de la plaza, del cargo de §5.2.5 (las obras, el Gobernador o el Maestro de Obras; la reserva, el Tesorero; el ascenso y las decisiones de la ciudad, el Gobernador).
> - **Límites.** Entrega materiales la cuenta de un héroe ciudadano de la Facción de la obra (2026-10-27). Desde la fase 4B-1 las tecnologías de la Facción (requisitos de edificios, recetas y pueblos) las da la administración (`FijarTecnologias`) y la ración de la guarnición de los residentes entra en el `Exterior` de la plaza. La guarnición de 30 mineros (el dato está en el bloque) y el saqueo son del sistema militar. Las avanzadas (§5.17) son la fase 4F (§14.1). Un pueblo completado no agranda la zona de la madre. La planta es un espacio interno: lo que ocupa en el mundo es su radio de `TAMANOS_MAPA` (`pueblo`, 1,27 u; 0,2 hasta el 2026-11-23 y 2,04 hasta el 25), no su radio interno.

**La extracción mineral sale de la ciudad.** Los minerales (cobre, estaño, hierro, oro) y **toda Cantera, también la primera** (desde el 2026-11-01; antes la primera era directa) solo se explotan con un **pueblo extractor**; Granja y Leñera siguen dentro, y el Corral solo existe en la **aldea agrícola** (§14.0). La piedra del mantenimiento del nivel 2 sale de un pueblo de cantera, que la plaza puede levantar ya en el nivel 1. En nivel 1 ya no hay minas; el oro de esa etapa sale de la recaudación por población.

- **Qué es**: el extractor de mapa (`ambito: 'mapa'`) sobre su nodo, **más un almacén local (500, placeholder), un carro con buey (Comercio §12) y una guarnición de serie de 30 mineros** (IA, sin dueño, fuera de cupo; se repone gratis **de uno en uno, un minero cada `mineros.minutosPorMinero` (12) minutos desde la primera baja**: 30 en 6 h; decisión del autor, 2026-10-23). No es un asentamiento: sin provincia propia (empuja la frontera de su madre, §3.1), nivel, cargos ni medidor; cuenta como **edificio activo de su plaza madre**, que paga su mantenimiento.
- **Requisitos**: madre de **nivel 1 o más** (2 o más hasta el 2026-10-31), el nodo dentro de su zona y **con ruta por tierra hasta la madre** (decisión del autor, 2026-10-23: un pueblo sin ella no podría acarrear nunca, así que no se funda; rechazo `pueblo.sin_ruta`). **Cupo** por nivel de la madre: 2 / 3 / 4 / 5 / 6 pueblos (niveles 1 a 5; en el nivel 1 caben dos desde el 2026-11-01, la cantera y la aldea agrícola; del 2026-10-27 al 2026-11-01 cabía uno).
- **Trabajadores**: pesants de la madre; el pueblo no tiene población propia ni crece.
- **Extracción**: **ritmo** `produccionBase × ratioManoObra × factorTecnología` contra el almacén local; con el almacén lleno, la extracción para (evento «almacén lleno»). Con el nodo agotado espera a la regeneración (`REGENERACION_NODOS`) sin mudarse; los pueblos **no** entran en el reemplazo automático ni en `EXTRACCION_MAXIMOS`.
- **Niveles (decisión del autor del 2026-11-10).** La Cantera y las cuatro minas tienen niveles **1 a 3** (`PUEBLOS_EXTRACTORES.extractor.niveles`): el `factor` del nivel (1 / 2 / 3) multiplica la `produccionBase` del extractor (la Cantera y las minas de cobre, estaño y hierro, **10 / 20 / 30** por minuto, y la mina de oro, **3 / 6 / 9** desde el 2026-12-16, `produccionBaseOro`; todo antes de `ratioManoObra` y `factorTecnología`) y los trabajadores que pide (`trabajadores_de_pueblos`: una mina de 8 pide 16 y 24). Cada nivel pide la plaza madre en el nivel operativo `nivelMadre` (el 2, nivel 2; el 3, nivel 3). Se sube con la orden de la aldea, `MejorarAldea { pueblo }` (184, la misma autorización: Gobernador o Maestro de Obras de la madre, en la plaza o dentro del pueblo; `Asentamiento::mejorar_pueblo`): deja una mejora «pendiente de materiales» con el `coste` del nivel siguiente (2: 180 madera y 60 piedra; 3: 360 y 120, las cifras de la aldea), que se entrega con `EntregarMateriales`; entregada, obra de `obraMinutos` (desde el 2026-12-16, **60** el nivel 2 y **180** el 3; el nivel 1 es la obra del propio extractor, 20; la aldea, 30, 60 y 180) por el `factorTiempoConstruccion` de la madre, y el pueblo **sigue extrayendo con su nivel de antes** mientras tanto. Rechazos: `pueblo.no_esta_activo`, `pueblo.mejora_en_curso`, `pueblo.nivel_maximo` y, con la madre por debajo, `pueblo.nivel_insuficiente`; `pueblo.no_es_aldea` ya no sale. Hechos nuevos: `pueblo.mejora_marcada` y `pueblo.subio` (pueblo, nivel; los de la aldea siguen siendo `aldea.mejora_marcada` y `aldea.subio`). El nivel ya iba en la foto (sin formato nuevo); el bloque nuevo cambia la huella de las reglas (**partida nueva**). En el contrato, el `Pueblo` lleva ahora su nivel en `nivel_aldea` (13) también en un extractor (antes ausente), y la mejora en marcha llega como `ObraDeMapa` de tipo `OBRA_MEJORA_ALDEA`, como la de la aldea. Si la madre baja de nivel, el pueblo conserva el suyo. Placeholders: costes, obras y factores. Prueba: `el_extractor_sube_hasta_el_nivel_3_atado_al_de_la_madre_y_saca_10_20_y_30` (`asentamiento`, `pueblos.rs`).
- **Destruirlo a mano** libera el cupo y no recupera nada. Tamaño: su radio de `TAMANOS_MAPA` (§14.1; 0,2 hasta el 2026-11-23).
- **Conquista de la madre**: los pueblos pasan al conquistador; **ruina** de la madre: desaparecen.
- **Orden público**: un pueblo extractor o una aldea pueden sufrir **resistencia civil** (el extractor rinde la mitad de lo que ya da con el orden, la aldea igual) u **ocupación rebelde** (no produce ni acarrea, y no se entra, guarnece, carga ni deja nada en él); cada incidente resta puntos al orden de la madre ([`Orden_Publico.md`](Orden_Publico.md) §8). Con la madre tomada no hay acarreo ni reposición de carros y sus incidentes se conservan congelados (§10.5).
- **Solvencia** del nivel siguiente (§11.2; desde el 2026-11-10 es una advertencia, no bloquea la subida): lo que llega por acarreo cuenta como la media de lo que **llega a la madre** en una ventana de 24 h, quepa o no en su almacén, desde que llega (decidido el 2026-10-19, el 2026-11-01 y el 2026-11-03; ya no la producción nominal del pueblo).

**Obras de mapa** (pueblos y avanzadas): no pasan por la cola de construcción. (1) Panel en la plaza madre (Gobernador o Maestro de Obras presentes): candidatos = nodos en la tierra de la plaza sin pueblo; una avanzada no tiene candidatos (la coloca el héroe en el sitio, §14.1). (2) La obra aparece en el mapa **«pendiente de materiales»** y ocupa cupo. (3) Los materiales se **llevan físicamente** en los carros de las columnas o en caravanas adjuntas a un ejército, y se entregan con la columna a `radioPuerta`. (4) Con todo entregado arranca la obra (corta; evento de fin). (5) Cancelar o destruir no recupera lo entregado. Pendiente, se ve pero no se puede atacar. Costes (placeholder): pueblo = su extractor + 50 madera + carro (20 madera) + buey (12 oro), obra de 4-8 h.

**Mineros**: tropa nueva del Centro Urbano (leva, escalón 1, 30 unidades, velocidad 30, 1 de piedra por soldado, sin oro). Desde el 2026-12-16 no hay tropa prestada del campamento: son las levas con las que nace el héroe, junto a los leñadores y los granjeros ([`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md) §3).

### 14.0 La aldea agrícola y la cría (mecánicas 50 y 51)

> **Implementado en Rust (2026-10-27).** Reglas puras en `crates/asentamiento/src/pueblos.rs` (`Sitio`, `ReglasAldea`, `Especie`, `Rebano`, `iniciar_aldea`, `mejorar_aldea`, la cría `criar` y `saquear_rebano`), `nivel.rs` (el gate) y los bloques `PUEBLOS_EXTRACTORES.aldea` y `ESPECIES` (**entran en la huella de las reglas: hace falta partida nueva**); integración en `crates/nucleo/src/nucleo/pueblos.rs` (órdenes, panel `Nucleo::sitio_de_aldea`, carro de todos los recursos de la aldea, saqueo del rebaño). Foto `BAN47` (los pueblos guardan sitio, nivel, mejora y rebaño; hoy `BAN69`, y solo se lee el formato vigente). Pruebas: los módulos `pueblos` y `nivel` de `asentamiento`, `crates/nucleo/tests/pueblos.rs` (la aldea de punta a punta, con foto) y `asentamientos.rs` (la plaza sube al nivel 2 con su aldea).

- **Qué es.** Un pueblo más de la plaza madre (cuenta en el cupo, en su mantenimiento y en la mano de obra, se destruye y se conquista igual), con tipo de catálogo `Granja` y nombre `aldeaAgricola`. Lleva granjas por niveles fijos (`aldea.niveles`: 1 → 2 granjas; 2 → 4; 3 → 6) y acarrea lo que produce a la madre con el carro de siempre.

> **Cambio del 2026-11-11 (decisión del autor): la aldea de trigo y la ganadera se separan.** La de trigo ya **no lleva corrales** (`cultivos.trigo.corrales: false`): solo cultiva. Los corrales y el rebaño pasan a la **aldea ganadera**, un «cultivo» más de `MarcarAldea` (`ganado`, `Cultivo::Ganado`, al final de la lista por la foto) con `"granjas": false` (campo nuevo de `cultivos.<cultivo>`, por defecto `true`): **ninguna granja**, los corrales de su nivel (`aldea.niveles`: 1 / 2 / 3) y la cría de siempre (pie de cría, leche, sacrificio en piel y carne, saqueo de la mitad). Se marca desde el **nivel 1** de la madre (`nivelMadre: 1`), con el mismo coste, obra, niveles, anillos, separación y guarnición que cualquier aldea, y pide el mismo mínimo de fertilidad **en la capa del trigo** (`Geografia::fertilidad_en` con `Ganado` lee la de trigo: pasta donde se daría el trigo; la fertilidad no cambia la cría). Su recurso principal es la piel (`Pueblo::recurso`; hasta el 2026-12-02, el ganado) y su carro lleva piel, carne y leche (`Pueblo::recursos`); pide 4 pesants por corral y ninguno por granja (`ReglasAldea::granjas`). Su planta tiene un **Corral por ancla** (`Nucleo::planta_de_pueblo`). El hito «Corral activo» y la «obra de corral» de la épica miran **solo las aldeas con corrales** (`Pueblo::tiene_corrales`); las demás aldeas cuentan como obra de su Granja. En el contrato, `Pueblo.cultivo` es `ganado` y `OrdenMarcarAldea.cultivo` lo acepta (sin cambio de `.proto`). Cambia la huella de las reglas: **partida nueva**. Pruebas: `la_aldea_de_trigo_cultiva_con_la_fertilidad_de_su_punto_sin_corrales_y_llena_su_almacen`, `la_aldea_ganadera_cria_sin_granjas_y_da_piel_carne_y_leche_contra_un_almacen_compartido`, `el_carro_de_cada_aldea_lleva_solo_lo_suyo` y `la_aldea_ganadera_nace_con_su_pie_de_cria_y_el_saqueo_se_lleva_la_mitad_de_las_cabezas` (`asentamiento`, `pueblos.rs`); la planta, en `la_planta_de_una_aldea_lleva_sus_granjas_y_sus_corrales_y_crece_con_el_nivel` (`nucleo`, `urbanismo.rs`).

> **Implementado en Rust (2026-11-08, tanda 69):** **cada aldea es de un solo cultivo**, que se elige al marcarla (`MarcarAldea { asentamiento, punto, cultivo }`: `trigo`, `vid`, `oliva` y, desde el 2026-11-09, `cebada` o `sesamo`; sin cultivo es trigo; otro nombre, `orden.forma_invalida`) y no cambia (`Sitio::Punto { pos, fertilidad, cultivo }`, `Cultivo` y `ReglaCultivo` en `crates/asentamiento/src/pueblos.rs`; el bloque `PUEBLOS_EXTRACTORES.aldea.cultivos`). Sus granjas dan el producto del cultivo: trigo, **uva** (vid), **aceituna** (oliva), **cebada** o **sésamo**. La vid y la cebada piden el nivel 3 y la oliva y el sésamo el 4 (`nivelMadre`; el trigo, el 1), y **desde el 2026-11-09 lo mira la Facción, no la madre** (decisión del autor): basta que **alguna plaza de la Facción** que exista ahora haya **alcanzado** ese nivel (`Asentamiento.nivel`, no el operativo; `Nucleo::nivel_maximo_de_plazas(faccion)`, que `iniciar_aldea` recibe como `nivel_en_faccion`), y la madre puede ser de cualquier nivel (su cupo de pueblos sigue siendo el suyo). Si esa plaza se pierde (una plaza en ruinas sale del estado), las aldeas que ya hay siguen; solo se cierran las nuevas de ese cultivo. Con menos, `MarcarAldea` rechaza con **`pueblo.cultivo_bloqueado`** (`ErrorPueblo::CultivoBloqueado`). **Solo la aldea de trigo lleva corrales** (`cultivos.<cultivo>.corrales`): las de los demás cultivos no tienen rebaño. *(Desde el 2026-11-11, solo la ganadera: ver la nota de arriba.)* La fertilidad del punto sale de **la capa del mundo de su cultivo** (`fertilidad`, `fertilidad_vid`, `fertilidad_oliva`, `fertilidad_cebada` o `fertilidad_sesamo`, Generación del mundo; `Geografia::fertilidad_en(punto, cultivo)` en `zonas.rs`), con el mismo mínimo de 0,3; el panel `Nucleo::sitio_de_aldea(plaza, cultivo)` busca el punto más fértil para el cultivo pedido. El nivel de plaza de la quesera, la bodega y la prensa es el de su cultivo (§5.3); la cerveza de la bodega y el aceite de sésamo de la prensa salen de las aldeas de cebada y de sésamo.
- **Dónde.** En un **punto** de la tierra de la madre, sin nodo (`Pueblo.sitio` es `Nodo(n)` o `Punto { pos, fertilidad }`): tierra firme, fertilidad del artefacto en el punto ≥ `fertilidadMinima` (0,3), a `separacionAPlaza` (15 u) de toda plaza y a `separacionAPueblo` (7,5 u) de todo pueblo y toda aldea, de cualquier Facción, y con ruta por tierra hasta la madre (desde el 2026-11-23, decisión del autor: antes una sola `separacionMinima` de 3 u para las dos cosas). Desde el **nivel 1** de la madre (`nivelMadreMinimo` es por tipo: `{extractor: 1, aldea: 1}` desde el 2026-10-31; el extractor pedía 2). Una plaza puede tener varias aldeas si el cupo se lo permite.
- **Por niveles, medidos por el terreno** (implementado en Rust, 2026-12-24, rediseño del 23-12). La aldea número k de la plaza (cuentan las que tiene en cualquier estado, no los pueblos extractores, que van donde está su nodo) va en la tierra que la ciudad **gana con el primer nivel cuyo cupo llega a k**: con el cupo 2 / 3 / 4 / 5 / 6, la 1.ª y la 2.ª en la del nivel 1, la 3.ª en la que gana en el nivel 2, y así. «La que gana en un nivel» se calcula con la base de la ciudad sola, sin rivales, a los techos de `ZONA_INFLUENCIA.radioMaximoPorNivel`: lo que cuesta alcanzar por encima del techo del nivel anterior y hasta el suyo. Además ha de ser tierra de la plaza en ese momento. Fuera, `MarcarAldea` rechaza con **`pueblo.fuera_de_su_anillo`** y un mensaje que dice el nivel («La 3.ª aldea va en la tierra que la ciudad gana en el nivel 2»), después de la zona y antes de la separación. `sitio_de_aldea` busca en toda la provincia. Pruebas: `las_aldeas_van_en_la_tierra_que_gana_la_ciudad_las_del_cupo_del_nivel_1_y_la_siguiente_en_la_del_nivel_2` (`tests/pueblos.rs`) y `la_tercera_aldea_va_a_mas_de_50_u_si_se_gana_en_el_nivel_2_y_no_a_menos_de_50_si_se_gana_en_el_3` (`nucleo/pueblos/pruebas.rs`).
- **Coste y obra.** Como cualquier obra de mapa: su nivel 1 (`coste`, 30 madera) + `costeAdicional` (50 madera) + el carro con su buey (20 madera, 12 oro) = **100 madera y 12 oro** (`Asentamiento::costo_de_aldea`), llevados en una columna y entregados con `EntregarMateriales`; obra de 4 h.
- **Subir de nivel** (`MejorarAldea { pueblo }`, aldea activa sin mejora en curso y con nivel siguiente): deja una mejora «pendiente de materiales» con el coste del nivel siguiente (2: 180 madera y 60 piedra; 3: 360 y 120; triplicados por decisión del autor del 2026-10-31, antes 60/20 y 120/40), que se entrega igual que una obra; entregada, obra de 2 h. **La aldea sigue produciendo mientras tanto** con su nivel de antes; al acabar sube (`aldea.subio`) y crecen granjas, corrales y el tope del rebaño.
- **Producción.** Por minuto, el trigo es `granjas × producción del cultivo × fertilidad del punto × ratioManoObra × factorProduccionTrigo` (la fertilidad del punto, no la de la zona de la madre; la producción por granja es `cultivos.<cultivo>.produccion`: trigo **8**, cebada y vid **2**, sésamo y olivo **1** desde el 2026-12-05; el trigo, 80 desde el 2026-11-11 y antes 120). Trabajan 4 pesants por granja y 4 por corral de la madre. **El almacén local es uno para todo lo que produce la aldea** (`capacidadAlmacenLocal`, 1.000 entre el producto del cultivo y, en la ganadera —en la de trigo hasta el 2026-11-11—, piel, carne y leche): el cultivo entra primero y el rebaño con el hueco que queda. Las granjas de vid, de oliva, de cebada y de sésamo cosechan con la misma fórmula (su `produccion` × granjas × fertilidad del punto de su capa × `ratioManoObra` × `factorProduccionTrigo`), pero dan uva, aceituna, cebada o sésamo.
- **Cría (mecánica 51).** Al completarse la aldea nace su **rebaño** con el pie de cría de sus corrales (`ESPECIES.<especie>.pieDeCriaPorCorral × corrales`; `especieInicial` vacuno: 20 cabezas). Cada minuto crece `cabezas × crecimientoPorHora / 60 × ratioManoObra × factorTecnologia(ganado)` hasta el tope (`topePorCorral × corrales`), en milésimas de cabeza (crece continuo, sin azar). **Leche (2026-11-08, tanda 69):** cada minuto el rebaño vivo da además `cabezas × lechePorCabezaYHora / 60 × ratioManoObra × factorTecnologia(ganado)` de leche (`leche` es un recurso; vacuno: **6** por cabeza y hora desde el 2026-12-05, antes 12 y antes 6; **provisional, a calibrar con el batch**) sin sacrificar nada; la leche entra primero en el almacén local y las cabezas con el hueco que queda. Las **cabezas enteras por encima del pie de cría** se sacrifican mientras quepan en el almacén local y dan los `productos` de su especie (vacuno, desde el 2026-12-05: **60 de piel y 60 de `carne`** por cabeza; antes 60 de piel y 240 de carne, y antes 60 de piel y 120 de carne, y antes 60 de ganado y 60 de carne; **provisional, a calibrar con el batch**). Solo hay vacuno; la especie va en el rebaño para cuando haya caballos y bueyes. **Subida de nivel (2026-12-17):** los corrales que trae el nivel nuevo llegan con su pie de cría (`pieDeCriaPorCorral` por corral nuevo se suma a las cabezas); antes el pie subía sin cabezas y la aldea pasaba horas dando solo leche. Mientras el rebaño esté por debajo de su pie de cría (tras un saqueo), lo que rinde (`Pueblo::produccion`) da solo leche: lo que crece se queda en el rebaño. Prueba: `la_ganadera_que_sube_de_nivel_trae_el_pie_de_sus_corrales_nuevos_y_sin_pie_no_promete_piel` (`asentamiento`, `pueblos.rs`).
- **El carro** sale cuando el almacén local suma su capacidad entre todos los recursos de la aldea, o cuando, con algo que llevar, han pasado `ACARREO.esperaMinutos` (30) desde su última salida o desde que quedó disponible (Comercio_Caravanas §12), y se lleva todo lo que produce (hasta la capacidad; **con un cerco puesto en la plaza madre no sale ningún carro**, 2026-12-22, [`Cerco.md`](Cerco.md)), por el orden de `Pueblo::recursos` (el cultivo y, en la ganadera, piel, carne y leche, por ese orden; `Pueblo::carga_del_carro`); al llegar, cada recurso entra en el almacén de la madre y en la ventana de la solvencia por su cuenta.
- **Guarnición**: 30 **granjeros** de serie (`aldea.granjeros.escuadra`) en vez de mineros, con la misma reposición. **Saqueo**: quien gana en la aldea se lleva además la parte `saqueoRebano` (0,5) de sus cabezas enteras, hasta lo que quepa en sus carros, convertida en lo que da sacrificada (carne y piel: 120 y 60 por cabeza desde el 2026-12-02). La leche y la cosecha del almacén local no se saquean por esta vía.
- **Saqueada no sujeta ni ve (Implementado en Rust (2026-12-24, rediseño del 23-12)).** Quien gana el saqueo de un pueblo o una aldea lo deja 12 horas (`saqueoSinSujetarMinutos`, [`Combate.md`](Combate.md)) sin funcionar: conserva sus 4 u pero no empuja, no sujeta ni ve (`Pueblo.sin_sujetar_hasta_ms`); un segundo saqueo alarga el plazo. Sigue produciendo. Pruebas: `una_aldea_saqueada_no_ve_durante_12_horas_y_despues_si` (`nucleo/exploracion.rs`).
- **Comprar cabezas** (`ComprarCabezas { asentamiento, pueblo, cantidad }`): el Gobernador o el Tesorero de la madre, en la plaza, compran con el oro del almacén cabezas para una aldea ganadera activa y sin ocupar, a `ESPECIES.<especie>.oroPorCabeza` (vacuno, 12) cada una y solo hasta su pie de cría (20 por corral): se sirven las pedidas o las cabezas enteras que falten, lo que sea menos (`cantidad` en milésimas, solo cabezas enteras). Rechazos: `pueblo.desconocido`, `pueblo.no_esta_activo`, `orden.estructura_ocupada`, `cantidad.no_positiva`, `pueblo.sin_corrales`, `pueblo.pie_de_cria_completo` y `obra.recursos_insuficientes`.
- **Rebaño, carne, piel y leche (2026-12-02, entrada 83).** **Implementado en Rust (2026-12-02, entrada 83).** El ganado deja de ser un recurso: son solo las cabezas del rebaño. Cada cabeza sacrificada (las que pasan del pie de cría) da **120 de carne** (antes 60) y **60 de piel** (la piel sustituye a los 60 de ganado), y cada cabeza viva da **6 de leche por hora** (antes 3), todo en `ESPECIES.vacuno` (`productos`, `lechePorCabezaYHora`). La producción de la aldea crece por niveles con sus corrales (1, 2 y 3 corrales: ×1, ×2 y ×3; **4 en el nivel 3** desde el 2026-12-02, abajo). El `factorTecnologia` de la piel (el del ganado de antes) sigue multiplicando la cría y la leche; el hito «Corral activo» no cambia. Con las cifras de partida, un corral produce unas 3 cabezas por hora (el 15 % de un pie de 20), unos 6 de carne por minuto, y una aldea ganadera de nivel 3 unos 18; una plaza de nivel 2 llena pide unos 38 de carne por minuto (§9.2), así que necesita dos aldeas ganaderas o comprar carne. **Pide partida nueva.**
>
> **Otra vez al doble (2026-12-02, decisión del autor: «la producción actual no es suficiente»).** Leche y carne **×2 por corral** y la piel igual: `lechePorCabezaYHora` 6 → **12** y `productos.carne` 120 → **240** (la piel sigue en 60), y la aldea de **nivel 3 tiene 4 corrales** (antes 3; el tope del rebaño, el pie de cría y los trabajadores de sus corrales suben con ellos). Con esto un corral da unos 12 de carne y 4 de leche por minuto, y una aldea ganadera de nivel 3 unos 48 de carne. Pruebas: el módulo `pueblos` de `asentamiento`. **Pide partida nueva.**

> **Comida ÷10 (2026-12-05, Comida y logística v2.1).** El consumo de comida baja a la décima parte; la carne por cabeza baja a la cuarta parte y la leche a la mitad de lo de arriba: `lechePorCabezaYHora` 12 → **6** y `productos.carne` 240 → **60** (la piel sigue en 60). Con eso un corral da unos 3 de carne y 2 de leche por minuto, y una aldea ganadera de nivel 3 (4 corrales) unos 12 de carne, 8 de leche y 12 de piel; las cifras de carne por minuto de arriba son las anteriores. Los cultivos de la aldea llevan su producción por granja en `PUEBLOS_EXTRACTORES.aldea.cultivos.<cultivo>.produccion` (antes usaban la de la Granja): trigo **8**, cebada y vid **2**, sésamo y olivo **1**. **Pide partida nueva.**
- **Piel de toro (2026-12-16, decisión del autor).** Cada cabeza sacrificada da además **2 de piel de toro** (`ESPECIES.vacuno.productos.pielDeToro`: 1 por cada 30 de piel, el mismo ritmo que la materia rara de un extractor, §5.2). Va al almacén local de la aldea ganadera con la piel, la carne y la leche, el carro la lleva la última (`Pueblo::recursos`) y el saqueo del rebaño se la lleva con la piel y la carne. Pruebas: los módulos de `pueblos.rs` (`crates/asentamiento`).
- **Ganado del mundo.** Los nodos de ganado desaparecen del mundo (el artefacto regenerado el 2026-10-27 no los trae): el ganado sale solo de los rebaños. Desde el 2026-12-02 el motor ya no los reconoce: un mundo viejo con nodos de ganado los ignora.
- **Tecnología.** El hito «Corral activo» de `cria_caballar` y el capítulo «obra de corral» de su épica miran ahora la aldea: cuenta como Corral activo de la plaza mientras tenga una aldea activa **con corrales** (desde el 2026-11-11, la ganadera), y completarla anota el hecho de la obra de corral (las demás aldeas, el de la obra de su Granja).
- **Panel.** `Nucleo::sitio_de_aldea(plaza, cultivo)` propone el punto más fértil de la zona para el cultivo (anillos de 0,5 u y 24 rumbos desde la separación mínima, con la tabla entera de seno y coseno desde el 2026-11-29: el mismo punto en cualquier máquina) donde `MarcarAldea` se aceptaría ahora, y por eso dentro del anillo de la siguiente aldea; lo usa el batch.
- **Órdenes** (de plaza: Gobernador o Maestro de Obras de la madre, como `MarcarPueblo`): `MarcarAldea { asentamiento, punto, cultivo }` (crea el pueblo; `cultivo` es trigo, vid, oliva, cebada, sésamo o, desde el 2026-11-11, `ganado`) y `MejorarAldea { pueblo }`. **Hechos**: `aldea.marcada` (pueblo, x, y), `aldea.mejora_marcada` (pueblo, nivel) y `aldea.subio` (pueblo, nivel); la obra y la entrega usan los de siempre (`pueblo.materiales_entregados`, `pueblo.obra_iniciada`, `pueblo.completado`). **Rechazos nuevos**: `pueblo.cultivo_bloqueado`, `pueblo.fertilidad_insuficiente`, `pueblo.demasiado_cerca`, `pueblo.no_es_aldea`, `pueblo.nivel_maximo`, `pueblo.mejora_en_curso`, `ascenso.falta_aldea` y `obra.solo_en_aldea`.
- **Placeholders** (los decidió el estudio al implementar; los cambia el autor): fertilidad mínima 0,3, separación 3 u, costes y obras de los niveles, el rebaño (tope 40 y pie 20 por corral, 15 % por hora, 60 de piel y 60 de carne por cabeza, 6 de leche por cabeza y hora) y el saqueo de la mitad.
- **Batch.** El jugador de `batch poblacion` levanta la aldea en cuanto el almacén paga su obra (materiales al instante, fertilidad 1 al este de la plaza) y, desde el 2026-11-01, su pueblo de cantera en el nodo de piedra libre más cercano de su zona (materiales al instante; lo extraído pasa cada minuto al almacén de la plaza y a la ventana de la solvencia, sin carro); el de `batch comercio` marca la aldea en el sitio del panel y luego canteras desde el nivel 1, y lleva los materiales con su columna.

### 14.0.1 Dentro del pueblo o de la aldea (2026-10-29)

> **Implementado en Rust (2026-10-29, decisiones del autor del mismo día).** Integración en `crates/nucleo/src/nucleo/pueblos_dentro.rs` (las cuatro órdenes y la guarnición que vuelve), `heroes.rs` (la escolta del carro de acarreo desde dentro), `cargos.rs` y `pueblos.rs` (`MejorarAldea` desde la aldea), `combates.rs` y `batallas.rs` (la guarnición defiende); el contenedor `Contenedor::Pueblo(id)` de `militar` (etiqueta 5 del códec; **sin formato de foto nuevo** en su día) y el sub-bloque `PUEBLOS_EXTRACTORES.guarnicionJugadores` (**entra en la huella de las reglas**). Pruebas: `crates/nucleo/tests/pueblos.rs` (sección 9) y `combate.rs` (la guarnición de un jugador defiende el pueblo).

Todo se hace con el héroe **dentro** del pueblo o la aldea (`entrarEnPueblo`) y **ciudadano de la Facción de la plaza madre**. Nadie reside en un pueblo: lo que se mueve es la **columna con la que entró**, que lo espera dentro (sus escuadras, su carro). La administración no necesita estar dentro ni ser de la Facción. El corral y el rebaño siguen automáticos.

**La guarnición, también desde la puerta** (2026-11-10, pedido del autor: las acciones a la puerta de cada sitio). `GuarnecerPueblo` y `RetirarDePueblo` valen además con el héroe **a bordo de su columna a la puerta** del pueblo (a `radio_puerta` o menos de su posición), sin entrar: mismas reglas, con esa columna (la ciudadanía de la madre, el cupo por héroe y el Liderazgo al recoger). Lejos de la puerta, `heroe.no_esta_en_el_pueblo`. **Desde el 2026-11-19 también `CargarDePueblo` y `DejarEnPueblo`** (pedido del autor: «como en las plazas», y luego el almacén a la puerta en los dos sentidos), y entonces solo el **Líder** de la columna (`columna.solo_el_lider`) y si el pueblo le abre su puerta (la de la madre). Las otras órdenes de esta sección siguen pidiendo estar dentro.

- **Guarnición de jugadores** (`GuarnecerPueblo { heroe, pueblo, escuadras }` y `RetirarDePueblo`). Además de la de serie (mineros o granjeros), cada héroe deja escuadras **de su columna** en el pueblo, con un cupo **por héroe** en Liderazgo: `guarnicionJugadores.cupo` (30) en el nivel 1 y `porNivel` (15) más por cada nivel del pueblo, aldea o (desde el 2026-11-10) extractor. Las recoge a la misma columna, sin pasar de su Liderazgo. Comen del almacén de la plaza madre (desde el 2026-12-02, decisión del autor: la guarnición la paga la plaza guarnecida; antes, como su campamento, de la plaza donde reside su héroe) y **defienden el pueblo** en el saqueo y en la batalla, con o sin su héroe (después de la de serie). Vuelven **intactas al campamento de su héroe** si el pueblo desaparece (destruido a mano o en la ruina de la madre), si el héroe deja la Facción de la madre o si la madre cambia de dueño y él no es de la Facción nueva. Cambiar de residencia no las mueve. Hechos: `pueblo.guarnecido` (pueblo, heroe, escuadras, liderazgo) y `pueblo.guarnicion_retirada` (pueblo, heroe, escuadras).
- **Escolta del carro de acarreo desde dentro.** `AsignarEscolta` sobre el carro del pueblo, dado dentro, cede escuadras de la columna (no del campamento) con el mismo cupo de escolta de siempre (el del Mercado de la madre), sin tener que residir en ella; `QuitarEscolta` dado dentro las devuelve a la columna, sin pasar de su Liderazgo. El carro ya se repone solo (§14), así que no hay orden para cambiarlo.
- **Carro de la columna y almacén local** (`CargarDePueblo { heroe, pueblo, recurso, cantidad }` y `DejarEnPueblo`). Se carga lo que haya en el almacén, hasta donde quepa en el carro de la columna. Solo se deja **lo que el pueblo produce** (su recurso; en la aldea, su cultivo y, en la ganadera, piel, carne y leche), hasta la capacidad del almacén (`capacidadAlmacenLocal`, compartida en la aldea). Si al dejar tiene para llenar el carro de acarreo (500) y el carro está en casa, **sale** (hasta el 2026-11-05, con el almacén de 500, era lo mismo que llenarse). Hechos: `pueblo.cargado` y `pueblo.dejado` (pueblo, heroe, recurso, cantidad: lo que se movió de verdad). **Solo unidades enteras, en los dos sentidos** (desde el 2026-11-29; hasta entonces el carro ganaba o perdía la cantidad pedida aunque el almacén solo moviese las unidades enteras, y `CargarDePueblo` de 999 milésimas creaba mercancía): el carro gana o pierde exactamente lo que salió o entró en el almacén, y una cantidad que no llega a una unidad entera se rechaza con `cantidad_no_positiva` sin tocar nada.
- **Mejorar el pueblo desde dentro.** `MejorarAldea` (que desde el 2026-11-10 sube también un extractor) la da también, dentro del pueblo, el Gobernador o el Maestro de Obras de la madre (residente en ella), además de desde la plaza.
- **Cancelar la obra del pueblo o su mejora** (2026-11-19, pedido del autor). `CancelarObraDePueblo { pueblo }` (orden `cancelar_obra` sobre la obra del pueblo, comando 237) la da el Gobernador o el Maestro de Obras de la madre (residente en ella) **dentro de la plaza, dentro del pueblo o con su columna a la puerta del pueblo** (junto a «Entregar materiales»). Si el pueblo aún no está levantado (pendiente de materiales o levantándose), lo quita como `DestruirPueblo` (`pueblo.destruido`); si está activo con una **subida de nivel** marcada, pendiente o ya en obra, la abandona: el pueblo sigue en su nivel y produciendo, y **lo entregado se pierde** (hecho `pueblo.mejora_cancelada { pueblo, nivel }`, el nivel al que iba). Activo y sin mejora, `pueblo.sin_obra`.
- **Rechazos nuevos**: `pueblo.escuadra_fuera_de_tu_columna`, `pueblo.escuadra_no_esta`, `pueblo.recurso_ajeno`, `pueblo.almacen_sin_sitio`, `pueblo.nada_que_cargar` y `pueblo.nada_que_dejar`; se reutilizan `pueblo.faccion_ajena`, `heroe.no_esta_en_el_pueblo`, `guarnicion.supera_el_cupo`, `liderazgo.superado`, `carro.no_cabe` y los de las escuadras.
- **Contrato.** Órdenes `guarnecer_pueblo` (161), `retirar_de_pueblo` (162), `cargar_de_pueblo` (163) y `dejar_en_pueblo` (164); el `Pueblo` lleva `guarnicion_jugadores_ids` (18) y `cupo_guarnicion_por_heroe` (19), y un `Escuadron` de la guarnición, `contenedor.pueblo_id` (6).
- **Placeholders**: el cupo (30 y 15 por nivel) lo fijó el autor; lo demás sale de reglas que ya existían.

<!-- parametros:PUEBLOS_EXTRACTORES -->
```json
{
  "nivelMadreMinimo": {
    "extractor": 1,
    "aldea": 1
  },
  "cupoPorNivel": {
    "1": 2,
    "2": 3,
    "3": 4,
    "4": 5,
    "5": 6
  },
  "capacidadAlmacenLocal": 1000,
  "costeAdicional": {
    "madera": 50
  },
  "casasDeLaPlanta": 6,
  "mineros": {
    "escuadra": 30,
    "minutosPorMinero": 12
  },
  "guarnicionJugadores": {
    "cupo": 30,
    "porNivel": 15
  },
  "comunPorRaro": 30,
  "extractor": {
    "raros": {
      "cantera": "alumbre",
      "minaCobre": "cobreArsenical",
      "minaEstano": "casiteritaPura",
      "minaHierro": "hierroMeteorico"
    },
    "niveles": {
      "1": {
        "factor": 1
      },
      "2": {
        "factor": 2,
        "nivelMadre": 2,
        "coste": {
          "madera": 180,
          "piedra": 60
        },
        "obraMinutos": 60
      },
      "3": {
        "factor": 3,
        "nivelMadre": 3,
        "coste": {
          "madera": 360,
          "piedra": 120
        },
        "obraMinutos": 180
      }
    }
  },
  "aldea": {
    "fertilidadMinima": 0.3,
    "separacionAPlaza": 15,
    "separacionAPueblo": 7.5,
    "granjeros": {
      "escuadra": 30
    },
    "niveles": {
      "1": {
        "granjas": 2,
        "corrales": 1,
        "coste": {
          "madera": 30
        },
        "obraMinutos": 30
      },
      "2": {
        "granjas": 4,
        "corrales": 2,
        "coste": {
          "madera": 180,
          "piedra": 60
        },
        "obraMinutos": 60
      },
      "3": {
        "granjas": 6,
        "corrales": 4,
        "coste": {
          "madera": 360,
          "piedra": 120
        },
        "obraMinutos": 180
      }
    },
    "especieInicial": "vacuno",
    "saqueoRebano": 0.5,
    "cultivos": {
      "trigo": { "produce": "trigo", "nivelMadre": 1, "corrales": false, "produccion": 8 },
      "vid": { "produce": "uva", "nivelMadre": 3, "corrales": false, "produccion": 2 },
      "oliva": { "produce": "aceituna", "nivelMadre": 4, "corrales": false, "produccion": 1 },
      "cebada": { "produce": "cebada", "nivelMadre": 3, "corrales": false, "produccion": 2 },
      "sesamo": { "produce": "sesamo", "nivelMadre": 4, "corrales": false, "produccion": 1 },
      "ganado": { "produce": "piel", "nivelMadre": 1, "corrales": true, "granjas": false }
    }
  }
}
```
<!-- /parametros -->

<!-- parametros:ESPECIES -->
```json
{
  "vacuno": {
    "topePorCorral": 40,
    "pieDeCriaPorCorral": 20,
    "oroPorCabeza": 12,
    "crecimientoPorHora": 0.15,
    "lechePorCabezaYHora": 6,
    "productos": {
      "piel": 60,
      "carne": 60,
      "pielDeToro": 2
    }
  }
}
```
<!-- /parametros -->

### 14.1 Avanzadas (Doc 5.17, fase 4F)

Una avanzada es la otra obra de mapa (§14, «Obras de mapa»). Reglas puras en `crates/asentamiento/src/avanzadas.rs` (la avanzada vive en `Asentamiento.avanzadas` de su plaza madre, como los pueblos); el ataque, las ruinas y la guarnición son de [`Combate.md`](Combate.md) §7.4 (bloque `AVANZADA`) y el núcleo las une en `crates/nucleo/src/nucleo/avanzadas.rs`.

<!-- parametros:AVANZADAS -->
```json
{
  "nivelMadre": {
    "atalaya": 2,
    "fuerte": 2,
    "ciudadela": 3
  },
  "cupoPorNivelDeLaMadre": 1,
  "capacidadAlmacen": {
    "atalaya": 0,
    "fuerte": 4000,
    "ciudadela": 20000
  },
  "distanciaALaMadre": 15,
  "fraccionReparacion": 0.5,
  "obras": {
    "atalaya": {
      "costo": {
        "madera": 200,
        "piedra": 100
      },
      "minutos": 120
    },
    "fuerte": {
      "costo": {
        "madera": 600,
        "piedra": 400,
        "oro": 50
      },
      "minutos": 720
    },
    "ciudadela": {
      "costo": {
        "madera": 1500,
        "piedra": 2000,
        "oro": 300
      },
      "minutos": 2880
    }
  }
}
```
<!-- /parametros -->

Las etapas son las tres de Doc 5.17 (atalaya → fuerte → ciudadela) y `obras` es el coste de **cada paso** (construir la atalaya, mejorarla a fuerte, mejorar el fuerte a ciudadela), con su duración en minutos de mundo: los «viajes de carro de 500» del documento son unidades de mapa, a **placeholder**. `nivelMadre` es el nivel operativo mínimo de la plaza madre para tener esa etapa y `cupoPorNivelDeLaMadre`, cuántas avanzadas admite por nivel (2 en el nivel 2 … 5 en el 5, contando las pendientes y las que están en ruinas). `capacidadAlmacen` es la cabida **por recurso** de cada etapa (la atalaya no tiene almacén). Lo que mide la avanzada en el mapa es su radio de `TAMANOS_MAPA` (abajo). `distanciaALaMadre` (15 u) es lo más cerca que se coloca una avanzada del centro de su plaza madre (desde el 2026-11-23, decisión del autor; hasta entonces `fraccionCiudadDeLaZona`, la ciudad como una vigésima del radio de la zona más la mitad del tamaño de la avanzada). `fraccionReparacion` es el 50 % del coste de la etapa que cuesta reparar unas ruinas.

**Tamaños de los elementos del mapa** (decisión del autor del 2026-10-27; tamaños reales desde el 2026-11-23). `TAMANOS_MAPA.radio` dice cuánto mide cada elemento en el mapa del mundo: el **radio**, en unidades de mapa, del disco que ocupa su maqueta, medido en la escena «Distancias de plaza» de Conquest. **Desde el 2026-11-25** son los de las maquetas rehechas a la medida de la choza (la mayor de las dos variantes de cada modelo; la avanzada, con el radio de obra o ruina, el más grande, para que la puerta caiga siempre fuera; bandidos 1,61 y alijo 0,52 en vez del relleno de 0,1, así que se atacan y se abren desde su borde; **desde el 2026-12-11 el campamento de bandidos mide 1,29 u** (×0,8, decisión del autor), con el alijo en 0,52). La plaza lo tiene **por nivel, con y sin muralla** (`plaza.sinMuralla` y `plaza.conMuralla`, 1,38 u en el nivel 1 y 6,27 u en el 5 con muralla); la aldea y su caserío, por nivel; la avanzada, por etapa (`atalaya`, `fuerte`, `ciudadela`); el pueblo y el campamento de mercenarios, una cifra. El tamaño **ya no depende de la zona**: la ciudad mide lo que dice su nivel. Sirven para **pintar, para colocar y para la puerta** (desde el 2026-11-23 la puerta es todo el contorno, a `radioPuerta` del borde, y la marcha a un lugar acaba en él: [`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md) §11.1), nunca para la ruta: el A\* solo mira el terreno y ningún elemento le estorba (`Movimiento_Ejercitos.md` §4). Al colocar, cada elemento reserva **su etapa o su nivel mayor** (la avanzada, la ciudadela; la aldea, la de nivel 3), para que al crecer no pise nada; dos elementos se pisan si sus centros distan menos de la suma de sus radios. Lo que vale 0,1 (el campamento de bandidos, los elementos que se mueven, el nodo y el alijo) es un **placeholder** que solo usan los clientes al pintar. Viaja en `/v1/datos` con los demás bloques. Hasta el 2026-11-23 eran diámetros, todos de 0,2 u (el «como mucho 0,2 de mapa» del canon, Doc 4.2.2 y 5.17).

<!-- parametros:TAMANOS_MAPA -->
```json
{
  "radio": {
    "plaza": {
      "sinMuralla": { "1": 1.38, "2": 1.76, "3": 4.21, "4": 5.13, "5": 5.68 },
      "conMuralla": { "1": 1.38, "2": 1.98, "3": 4.65, "4": 5.71, "5": 6.27 }
    },
    "pueblo": 1.27,
    "aldea": { "1": 2.3, "2": 3.0, "3": 3.58 },
    "caserioDeAldea": { "1": 0.86, "2": 1.0, "3": 1.27 },
    "caserioDeAldeaGanadera": 0.93,
    "avanzada": { "atalaya": 0.9, "fuerte": 1.69, "ciudadela": 2.28 },
    "campamentoMercenarios": 2.2,
    "campamentoBandidos": 1.29,
    "nodo": 0.1,
    "alijo": 0.52,
    "heroe": 0.1,
    "columna": 0.1,
    "ejercito": 0.1,
    "caravana": 0.1
  }
}
```
<!-- /parametros -->

> **Implementado en Rust (2026-10-22, fase 4F).** Foto `BAN15` (hoy `BAN69`).
> - **Colocar** (`ColocarAvanzada { asentamiento, heroe, posicion }`, 106): el Gobernador o el Maestro de Obras de la madre, que reside en ella y está **dentro** (como al marcar la aldea, desde el 2026-11-04; antes con su columna en el sitio; o la administración), la marca en tierra firme (`avanzada.fuera_del_sitio`), en la tierra de la madre en ese momento (`avanzada.fuera_de_la_zona`), donde llegaría la base **actual** de su ciudad sin rivales, al techo de su nivel (`avanzada.fuera_de_la_base`: así no se avanza encadenando avanzadas), a `ZONA_INFLUENCIA.separacionAjena` (8 u) o más de todo lo construido por otra Facción, terminado o no, y de unas ruinas sin dueño (`avanzada.cerca_de_lo_ajeno`), con ruta por tierra hasta ella (`avanzada.sin_ruta`), lejos de su ciudad (`avanzada.dentro_del_asentamiento`: a menos de `AVANZADAS.distanciaALaMadre`, 15 u, de su centro, desde el 2026-11-23) ni sobre otro elemento del mapa (`avanzada.pisa_otro_elemento`: otra avanzada en cualquier estado, un pueblo, una aldea o un campamento de mercenarios o de bandidos a menos de la suma de los dos radios de `TAMANOS_MAPA`, con la ciudadela para toda avanzada y la aldea de nivel 3 para toda aldea). La madre ha de tener nivel operativo ≥ 2 y cupo. La obra queda **«pendiente de materiales»** (no se ve como puesto, no se ataca, no ve, ocupa cupo; guarda ya sus 4 u), no cobra nada al almacén y no pasa por la cola de construcción. Al marcarla, cada Facción que perdería tierra con ella terminada como atalaya y **vea la obra** recibe `zona.avanzada_rival` (datos: `avanzada`, `etapa`, `tierraPerdida` en u²; punto: la obra). Pruebas: `la_avanzada_no_pasa_de_donde_llegaria_la_base_de_su_ciudad_sin_rivales`, `la_avanzada_queda_a_8_u_de_todo_lo_de_otra_faccion_terminado_o_no` y `el_aviso_de_avanzada_llega_a_quien_ve_la_obra_y_no_a_quien_no_la_ve` (`nucleo/avanzadas/pruebas.rs`).
> - **Entregar** (`EntregarMaterialesAAvanzada { ejercito, avanzada }`, 107): con la columna a la puerta de la obra y de la misma Facción, y dada por un héroe de la columna ciudadano de esa Facción (como en un pueblo), lo que lleva su carro y sus caravanas adjuntas, recurso a recurso, como en un pueblo. Con todo entregado arranca la obra y su **fin tiene cita propia** (`SucesoCombate::FinObraAvanzada`, ligada a la avanzada —`entidad_obra_de_avanzada`—, prioridad 1, en su instante exacto: no espera al paso de minuto).
> - **Mejorar** (108) y **reparar** (109) son la misma obra con otro coste: pasar a la etapa siguiente (a nivel de la madre suficiente) o reparar unas ruinas de fuerte o ciudadela (la mitad del coste de la etapa, la duración entera). Mientras se mejora la avanzada sigue funcionando; mientras se repara sigue en ruinas. Un ataque que la derriba pierde la obra. **Cancelar** (`CancelarObraDeAvanzada { heroe, avanzada }`, 116): la mejora o la reparación, pendiente de materiales o ya en marcha, se abandona **sin reembolso** (lo entregado se pierde) y la avanzada sigue como estaba (operativa en su etapa, o en ruinas). Rechazos: `avanzada.nada_que_cancelar` (sin obra, o la primera, que se cancela destruyendo la avanzada), `avanzada.desconocida`, `no_autorizado`. Su cita de fin deja de ser vigente (sube la generación de la entidad de su obra: lo mismo que pasa al destruir la avanzada, derribarla un ataque o caer su madre) y el hecho es `avanzada.obra_cancelada` (avanzada, tipo).
> - **Destruir a mano** (110): atalaya y fuerte, también si solo es una obra pendiente; la ciudadela no. No recupera nada.
> - **Mantenimiento**: una avanzada operativa cuenta como un edificio activo de la madre (como un pueblo activo). Pendiente, en obra o en ruinas, no cuenta.
> - **Almacén y guarnición**: el almacén es **por recurso** (decisión del autor, 2026-10-22: 2.000 por cada recurso en un fuerte, 10.000 en una ciudadela). `DepositarEnAvanzada` (115) y `RepostarEnAvanzada` (114) llenan y vacían el almacén ([`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md) §8); `GuarnecerAvanzada` (112), `RetirarDeAvanzada` (113) y `ElegirTropaDeAvanzada` (111) manejan la guarnición ([`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md), [`Combate.md`](Combate.md) §7.4).
> - **Desde dentro (2026-11-07, decisión del autor: como en los pueblos).** Las cinco órdenes de la avanzada que pedían la columna a la puerta valen también con el héroe **dentro** de esa avanzada (`EntrarEnAvanzada`), con la columna con la que entró, que lo espera dentro fuera del mapa: `GuarnecerAvanzada` y `RetirarDeAvanzada` (sus escuadras van y vienen de esa columna), `DepositarEnAvanzada` (la columna de la orden, si algún participante de la cuenta está dentro con ella) y `RepostarEnAvanzada` (su Líder). `ElegirTropaDeAvanzada` la da el Gobernador de la madre dentro de la plaza, como siempre, o dentro de la avanzada (residente de la madre y Gobernador). Son las mismas órdenes, con las mismas reglas de residencia y Facción, sin cambio de contrato. Desde dentro de otra avanzada no valen (`heroe.sin_columna`: el héroe no va en columna en el mapa). `Nucleo::columna_en_avanzada` (privada); prueba `desde_dentro_de_la_avanzada_…` (`tests/avanzadas.rs`).
> - **Ocupación rebelde**: una atalaya puede ser ocupada por los rebeldes ([`Orden_Publico.md`](Orden_Publico.md) §8): sigue siendo suya y pagando mantenimiento, pero no ve, no se entra, no se guarnece ni retira, no se reposta ni deposita, no se mejora y su guarnición de serie no se repone. Fuertes y ciudadelas no sufren incidentes. Con la madre tomada las obras de sus avanzadas no terminan hasta la retoma (§10.5).
> - **Ruinas y la madre**: una avanzada en ruinas no funciona (guarda sus 4 u; ni empuje, ni visión, ni guarnición, ni almacén, ni mantenimiento) y sigue ocupando cupo. Si la madre es **conquistada**, las avanzadas pasan con ella (su guarnición de jugadores se va con el desalojo y se reinician la de serie y las elecciones del Gobernador). Si la madre **cae en ruinas**, la atalaya y el fuerte desaparecen (la guarnición de jugadores vuelve intacta a su campamento) y la ciudadela queda como **ruina sin dueño** (`EstadoCombate::huerfanas`, con su almacén), que repara (`RepararAvanzada`) un héroe ciudadano de la Facción en cuya tierra están: la ruina pasa a esa plaza si tiene el nivel (3) y el cupo.
> - **Hechos nuevos** (datos entre paréntesis): `avanzada.obra_marcada` (avanzada, tipo 0 construir / 1 mejorar / 2 reparar, x, y), `avanzada.materiales_entregados` (avanzada, cantidad), `avanzada.obra_iniciada` (avanzada, tipo, completaEn), `avanzada.obra_cancelada` (avanzada, tipo), `avanzada.completada` (avanzada, tipo, etapa), `avanzada.destruida` (avanzada, motivo: 0 a mano, 1 un ataque, 2 la ruina de la madre), `avanzada.sin_dueno`, `avanzada.adoptada`, `avanzada.tropa_elegida`, `avanzada.guarnecida` / `avanzada.guarnicion_retirada`, `avanzada.deposito`, `avanzada.reabastecimiento`, `avanzada.traspasada` (avanzada, faccion), `avanzada.encuentro` (una columna ajena junto a una avanzada que se puede atacar). Rechazos nuevos: `avanzada.*` (desconocida, nivel_insuficiente, sin_cupo, fuera_de_la_zona, dentro_del_asentamiento, fuera_del_sitio, faccion_ajena, fuera_de_la_puerta, no_esta_pendiente, nada_que_entregar, no_mejorable, no_reparable, ya_hay_obra, ciudadela_no_se_destruye, no_operativa, sin_almacen, almacen_lleno, nada_que_depositar, no_resides, escuadra_fuera_de_tu_columna, escuadra_no_esta, tropa_no_elegible, tropa_sin_tecnologia, tropa_sin_edificio, pisa_otro_elemento, nada_que_cancelar) y `combate.avanzada_*`.
> - **Provisional** (filas de paridad): sin panel (desde 5E las obras de mapa las dan el Gobernador o el Maestro de Obras de la madre; colocar, desde dentro de la madre como la aldea desde el 2026-11-04: antes con su columna en el sitio, 5E-1); no hay planta de avanzada (el tamaño de 0,2 solo sirve para no pisar otros elementos del mapa).

> **Implementado en Rust (2026-10-22, decisiones de 4F).** Foto `BAN16` (la cita de fin de la obra de una avanzada es `SucesoCombate::FinObraAvanzada`, de la entidad `entidad_obra_de_avanzada`, y las cifras de `AVANZADAS` cambian: `tamano` y `fraccionCiudadDeLaZona` sustituyen a `distanciaMinimaAlAsentamiento`). (1) **Colocación según el canon**: ni sobre la ciudad de la madre ni sobre otro elemento del mapa (`asentamiento::avanzadas::ReglasAvanzadas::comprobar_sitio`; el núcleo junta los centros con `elementos_de_mapa`). El «2 u» de la versión anterior era el radio de la puerta y no una regla de colocación. (2) **Cancelar una mejora o una reparación** (116), con la cita de fin descartada por generación. (3) **Elegir tropa** (`ElegirTropaDeAvanzada`, 111) solo entre lo que la madre puede reclutar: escalón elegible, tecnología de la Facción y edificio activo al nivel que pide la tropa (`avanzada.tropa_sin_edificio`); por defecto la milicia de lanceros del canon en los tres escalones. (4) **Sin duda**: almacén por recurso, botín de todo lo que quepa, reposición de 6 h y repostar con columna personal o ejército. (5) **Defender exige estar dentro** ([`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md) §11.1).

Los bloques de parámetros de este documento venían del motor TypeScript. Valores vigentes para la reconstrucción (Calibracion_Distancias_Definicion §4.2). **Desde el 2026-10-28** los bloques `ZONA_INFLUENCIA` y `MERCENARIOS` ya llevan la columna «Vigente» (los publica `GET /v1/datos`; el código del motor ya usaba estas cifras):

| Parámetro | Bloque (TypeScript) | Vigente |
|---|---|---|
| `ZONA_INFLUENCIA.radioInicial` | 30 | **24** (12 hasta el 2026-11-23; 6 hasta el 2026-11-05) |
| `ZONA_INFLUENCIA.radioMaximoPorNivel` | 60 / 90 / 120 / 150 / 180 | **30 / 50 / 70 / 80 / 90** (20 / 30 / 40 / 50 / 60 hasta el 2026-11-23; 10 / 15 / 20 / 25 / 30 hasta el 2026-11-05) |
| `ZONA_INFLUENCIA.crecimientoPorEdificioCompletado` | 5 | **2** (1 hasta el 2026-11-05) |
| `FUNDACION.separacionPlazas` | — | **60** (desde el 2026-11-23; Doc 1.0a; 20 desde el 2026-11-05, 30 hasta el 2026-11-04, 10 ese día; en el bloque desde entonces) |
| `FUNDACION.distanciaMinimaANodo` | — | **10** (nuevo el 2026-11-23 con 12; 10 desde el 2026-11-25) |
| `ZONA_INFLUENCIA.cuotaParcelasPorAsentamiento` | — | **se borra** (2026-11-06, decisión del autor: la frontera entre zonas ya reparte el bosque; antes 50 %, en el bloque desde el 2026-11-04) |
| `MERCENARIOS.radioExclusionFundar` | 100 | **60** (20 hasta el 2026-11-23) |
| `ESCALA` / `radioUrbanoDe` | existían | **se borran**: el espacio local y el del mapa son independientes (Doc 1.0a). La ciudad usa su propio `radioCiudad` (30, +5 por edificio, máximos 60-180; `Trazado_Urbano.md`) |
| `MANTENIMIENTO.escalaDistancia` | 400 | **300**, ya en el bloque desde el 2026-10-26 (80 hasta el 2026-10-25; P1 del batch político) |
| `LINEAS_PRODUCCION` | 25 / 150 / 90 | **se elimina** (decisión previa del autor) |
| `RECURSO_RAREZA.espacioMinimo` | 20 / 40 / 120 | **4 / 7 / 20** |
| Ritmo de niveles 2-3 | — | aprobado (Doc 4.5); niveles 4-5 con las Eras IV-V, pospuestos |

> **Implementado en Rust (2026-10-23, fase 4H T3c), el interior de la plaza por la sesión.** El almacén y la población se proyectan **en escalones** (sin interpolar): `Existencia.cantidad` con `en_escalones = true`, su tendencia «+N/min» en `por_minuto` y la población entera por clase (`Poblacion`, con la marca de recuperación del hambre). La tendencia es el **neto real del último paso de minuto** de la plaza —producción, recaudación, consumo, mantenimiento y lo que come la guarnición, no el gasto de las órdenes— y se guarda por plaza (`asentamiento::asentamiento::Tendencia` (campo `tendencia` de la economía de la plaza), foto `BAN22`; entonces 29 recursos, hoy 38, y 3 clases). Lo escribe `minuto_de_plaza` al cerrar el paso (la diferencia entre el estado antes y después de todo el paso) y ese paso **no marca nada ni sube la versión del mundo**, con sesiones o sin ellas (decisión del autor, 2026-10-23): lo que cambia dentro de la plaza (almacén, población, medidor, nutrición, edificios parados, tendencia y almacén local de sus pueblos) lleva su propia secuencia por plaza, `Nucleo::version_interior` = `(ultimo_minuto − fundado_en) / 60 s`, que viaja en `Asentamiento.version_interior` y sirve a la reanudación de `ASENTAMIENTO`; el contador `version` y el hash del mundo son los mismos con y sin sesiones. Los gastos de órdenes, el fin de obra y el fin de mejora, ascenso o política (en su instante) marcan la plaza como siempre y llegan en su milisegundo.
>
> **Producción y consumo por minuto (2026-10-28, mecánica 60).** Además del neto, cada `Existencia` del interior lleva `producido_por_minuto` (lo que entró por los flujos del paso: producción de edificios y pueblos, recaudación) y `consumido_por_minuto` (lo que salió: comida de la población, insumos de los talleres, mantenimiento y lo que come la guarnición de la plaza). Se cumple siempre `producido_por_minuto − consumido_por_minuto = por_minuto`. El almacén los suma mientras dura el paso (`Almacen::registrar_flujos` / `tomar_flujos`, solo lo que de verdad entró o salió, con el tope y la falta aplicados); las entradas y salidas sueltas (órdenes, comercio, botín, caravanas) no cuentan. Se guardan en la `Tendencia` de la plaza, en la foto **`BAN48`** (desde el 2026-11-09 solo se carga `BAN60`), para que tras una recuperación el panel muestre lo mismo. Pueblos y avanzadas los mandan a 0. Pruebas: `almacen.rs` (unitaria), `crates/nucleo/tests/asentamientos.rs` (`el_paso_de_minuto_guarda_su_tendencia…`, la igualdad en todos los recursos y la proyección) y `heroes.rs` (lo que come la guarnición suma al consumo del trigo).
>
> **Producción quepa o no (2026-11-03, pedido del autor).** Con el almacén lleno, `producido_por_minuto` bajaba a lo que dejaba sitio el consumo y el panel parecía decir que la plaza no producía o que perdía. Ahora cada `Existencia` lleva también `produccion_por_minuto` (campo 5, contrato 0.11.0): lo que **rindieron** los flujos de entrada del paso, quepa o no (`Flujos::produccion`: `Almacen::producir` apunta lo pedido y no solo lo que entró; el extractor que con el almacén lleno no saca del yacimiento lo que no cabe lo suma con `Almacen::apuntar_produccion`). Lo que no cabe se pierde, como antes; el yacimiento no se gasta por ello. Las recetas de los talleres cuentan lo que fabrican (con el almacén lleno paran y no gastan insumos). Sin almacén lleno vale lo mismo que `producido_por_minuto`. El neto real (`por_minuto`) y la igualdad de arriba no cambian. Va en la `Tendencia` de la plaza pero **no en la foto**: tras recuperar llega a 0 y la proyección envía `producido_por_minuto` hasta el siguiente paso de minuto. Prueba: `produccion.rs` (`con_el_almacen_lleno_se_pausa…`: entran 5, la Cantera rinde 10; lleno del todo, 0 y 10).

## Catálogo de eventos

Los códigos de los hechos de dominio de este documento (4H T5, 2026-10-23; contrato 05 §8). La prueba `crates/nucleo/tests/catalogo.rs` lee el bloque de cada documento de `Docs/Mechanics` y exige que todo código que emite el núcleo esté en alguno, y que los que el núcleo aún no emite figuren como paridad pendiente en `Docs/Mecanicas a desarrollar.md`. Todos se emiten: `asentamiento.renombrado` desde 5C (2026-10-24) y `construccion.yacimiento_agotado` desde la paridad P8 (2026-10-27).

<!-- eventos -->
```json
[
  "acarreo.carro_repuesto", "aldea.marcada", "aldea.mejora_marcada", "aldea.subio", "pueblo.mejora_marcada", "pueblo.mejora_cancelada", "pueblo.subio", "acarreo.llega", "acarreo.sale", "acarreo.vuelve", "asentamiento.ascenso_iniciado", "asentamiento.nivel", "asentamiento.nivel_subio",
  "asentamiento.renombrado", "asentamiento.ruinas", "avanzada.adoptada", "avanzada.completada", "avanzada.deposito", "avanzada.guarnecida", "avanzada.guarnicion_retirada",
  "avanzada.materiales_entregados", "avanzada.obra_cancelada", "avanzada.obra_iniciada", "avanzada.obra_marcada", "avanzada.reabastecimiento", "avanzada.sin_dueno",
  "avanzada.traspasada", "avanzada.tropa_elegida", "construccion.auto_alternada", "construccion.buey_asignado", "construccion.cola_reordenada", "construccion.desencolada", "construccion.obra_cancelada",
  "construccion.edificio_completado", "construccion.edificio_gratuito", "construccion.encolada", "construccion.mejora_completada", "construccion.mejora_forzada",
  "construccion.mejora_iniciada", "construccion.necesidad_detectada", "construccion.obra_iniciada", "construccion.receta_alternada", "construccion.receta_elegida", "construccion.yacimiento_agotado", "consumo.pausado", "consumo.politica_alimentaria",
  "faccion.experiencia", "faccion.nivel", "mantenimiento.colapsado", "mantenimiento.deficit", "mantenimiento.recuperado", "parcela.liberada", "parcela.reclamada",
  "poblacion.hambruna", "poblacion.primeros_artesanos", "poblacion.primeros_nobles", "decision.elegida", "pueblo.almacen_lleno", "pueblo.cargado", "pueblo.completado",
  "pueblo.dejado", "pueblo.destruido", "pueblo.guarnecido", "pueblo.guarnicion_retirada", "pueblo.marcado", "pueblo.materiales_entregados", "pueblo.obra_iniciada", "pueblo.renombrado", "zona.avanzada_rival", "zona.frontera"
]
```
<!-- /eventos -->

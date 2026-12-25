# Orden Público

El orden público de una plaza: un medidor de −100 a +100 que dice cuánto se deja gobernar. Este documento recoge **solo lo implementado** (fases 1 a 4, todo el sistema: el medidor y sus efectos, los campamentos interiores, el saqueo de caravanas, la resistencia civil y la ocupación rebelde, el levantamiento popular y la plaza tomada con su retoma).

## Parámetros

Puntos de orden en la escala −100 a +100 (el motor los guarda en milésimas). Factores en tanto por uno.

<!-- parametros:ORDEN_PUBLICO -->
```json
{
  "inicial": 30,
  "base": 30,
  "deterioroPorMinuto": 0.2,
  "recuperacionPorMinuto": 0.1,
  "estados": [
    { "id": "prosperidad", "desde": 80, "factorProduccion": 1.1, "factorDemografico": 1.15 },
    { "id": "estabilidad", "desde": 50, "factorProduccion": 1.05, "factorDemografico": 1.05 },
    { "id": "normalidad", "desde": 20, "factorProduccion": 1, "factorDemografico": 1 },
    { "id": "tension", "desde": -10, "factorProduccion": 1, "factorDemografico": 1 },
    { "id": "descontento", "desde": -40, "factorProduccion": 0.95, "factorDemografico": 0.9 },
    { "id": "insurgencia", "desde": -70, "factorProduccion": 0.9, "factorDemografico": 0.75 },
    { "id": "rebelion", "desde": -99.999, "factorProduccion": 0.8, "factorDemografico": 0.5 },
    { "id": "colapso", "desde": -100, "factorProduccion": 0.8, "factorDemografico": 0.5 }
  ],
  "hambre": { "bien": 0, "leve": -20, "moderada": -40, "grave": -65, "hambruna": -100 },
  "maximoAlimentario": { "bien": 100, "leve": 40, "moderada": 0, "grave": -50, "hambruna": -100 },
  "decisiones": { "recaudacion": -10, "plazas_mayores": 10 },
  "mantenimientoDegradado": -25,
  "ocupacionTrasConquista": -30,
  "bonanzaCumplida": 10,
  "aedaResidente": 5,
  "aedasMaximo": 15,
  "abundanciaSostenida": 10,
  "abundanciaMinutos": 1440,
  "guarnicionMaximo": 30,
  "guarnicionRequerida": [0, 45, 90, 180, 270],
  "cesta": [
    { "nivel": 2, "bienes": ["carne"], "puntos": -10 },
    { "nivel": 3, "bienes": ["pan", "queso"], "puntos": -7.5 },
    { "nivel": 4, "bienes": ["vino", "cerveza"], "puntos": -10 },
    { "nivel": 5, "bienes": ["aceite", "aceiteSesamo"], "puntos": -15 }
  ],
  "conquista": { "minimo": -40, "maximo": 30 },
  "fundacionales": { "cantidad": 3, "nivel": 1, "radio": 0.6 },
  "descontento": {
    "tramos": [
      { "desde": -10, "intervaloMinutos": 0, "tope": 0 },
      { "desde": -25, "intervaloMinutos": 240, "tope": 1 },
      { "desde": -40, "intervaloMinutos": 120, "tope": 2 },
      { "desde": -70, "intervaloMinutos": 60, "tope": 4 },
      { "desde": -100, "intervaloMinutos": 30, "tope": 6 }
    ],
    "nivelesPorNivelDePlaza": [[1, 1], [1, 2], [2, 2], [3, 4], [4, 5]],
    "dispersionMinutos": 120,
    "reintentoMinutos": 30,
    "puntosPorCampamento": -5,
    "puntosMaximo": -30,
    "ubicacion": { "distanciaPlaza": 12, "caminoMin": 3, "caminoMax": 6, "intentos": 20, "corona": 12 }
  },
  "saqueo": {
    "fundacionalInactivoHoras": 24,
    "proteccionMinutos": 60,
    "exteriores": [
      { "porcentaje": 0.15, "intervaloMinutos": 60 },
      { "porcentaje": 0.2, "intervaloMinutos": 45 },
      { "porcentaje": 0.3, "intervaloMinutos": 30 },
      { "porcentaje": 0.35, "intervaloMinutos": 30 },
      { "porcentaje": 0.4, "intervaloMinutos": 30 }
    ],
    "interiores": [
      { "bajoDe": -10, "porcentaje": 0.15, "intervaloMinutos": 60 },
      { "bajoDe": -25, "porcentaje": 0.2, "intervaloMinutos": 45 },
      { "bajoDe": -40, "porcentaje": 0.25, "intervaloMinutos": 30 },
      { "bajoDe": -70, "porcentaje": 0.3, "intervaloMinutos": 30 }
    ]
  },
  "incidentes": { "resistenciaFactorExtractor": 0.5, "resistenciaPuntos": -5, "ocupacionPuntos": -10 },
  "rebeldes": {
    "poder": { "puebloOAldea": [200, 250, 300, 400], "atalaya": [300, 375, 450, 600] },
    "poderDePlazaPorNivel": 400
  },
  "levantamiento": { "avisoMinutos": 720, "calmaMinutos": 1440 },
  "agravios": { "minutos": 720, "saqueo": -10, "saqueosMaximo": -30, "caravanaDestruida": -10, "caravanaSaqueada": -5, "caravanasMaximo": -15 },
  "sinGobernador": -15,
  "tesoroVacio": -15,
  "tesoroLleno": 10,
  "tesoroLlenoDesde": 0.8,
  "sinGuarnicion": [0, -10, -10, -10, -10],
  "vasallaje": -10,
  "murallaCompleta": 10,
  "sinMuralla": [0, 0, -5, -10, -15],
  "imperioPorEscala": -2,
  "imperioMaximo": -15,
  "capital": 10,
  "tomada": { "deterioroMinutos": 1440, "ruinaMinutos": 10080, "sueloHabitantes": 100, "sueloFraccion": 0.1, "ordenAlRetomar": -40, "retomaPuntos": 20, "retomaMinutos": 2880 },
  "fiestas": {
    "duracionMinutos": 1440,
    "descansoMinutos": 2880,
    "tipos": [
      { "id": "banquete", "plaza": 1, "puntos": 10, "costePorHabitante": { "oro": 0.25, "carne": 0.05, "pan": 0.05 } },
      { "id": "festival", "plaza": 3, "puntos": 20, "costePorHabitante": { "oro": 0.5, "carne": 0.05, "pan": 0.05, "vino": 0.02, "cerveza": 0.02 } },
      { "id": "juegos", "plaza": 4, "puntos": 30, "costePorHabitante": { "oro": 1, "carne": 0.05, "pan": 0.05, "vino": 0.02, "cerveza": 0.02, "aceite": 0.01, "aceiteSesamo": 0.01 } }
    ]
  },
  "cadencias": {
    "resistencias": { "tramos": [ { "desde": -40, "tope": 0 }, { "desde": -70, "tope": 1 }, { "desde": -100, "tope": 2 } ], "intervaloMinutos": 120, "retiradaMinutos": 120 },
    "ocupaciones": { "bajoDe": -70, "esperaMinutos": 240, "intervaloMinutos": 240, "tope": 2, "liberacionMinutos": 240, "gravedad": [-70, -80, -90, -100] }
  }
}
```
<!-- /parametros -->

`guarnicionRequerida`, `sinGuarnicion` y `sinMuralla` van por nivel de plaza (1 a 5); en `guarnicionRequerida`, 0 = sin bonus. Los estados van de mejor a peor y cada uno empieza en su `desde`: Rebelión es todo lo que queda por encima de −100 y Colapso es −100 exacto.

`fundacionales` y `descontento` son los campamentos interiores (§6), `saqueo` el robo de caravanas (§7), `levantamiento` el levantamiento popular (§9) y `tomada` la plaza tomada (§10). Cada clave:

- `fundacionales`: `cantidad` de campamentos del `nivel` dado por plaza, a `radio` (fracción) del radio de la zona.
- `descontento.tramos`: va de mejor a peor y cada tramo empieza en su `desde` (el efectivo en él o por encima). `intervaloMinutos` entre apariciones y `tope` de vivos de la plaza (0 = no hay).
- `descontento.nivelesPorNivelDePlaza`: el mínimo y el máximo del nivel del campamento por nivel de plaza (tirada igual entre los dos).
- `descontento.dispersionMinutos` y `reintentoMinutos`: lo que espera la dispersión de uno y lo que se espera para reintentar una aparición sin sitio.
- `descontento.puntosPorCampamento` y `puntosMaximo`: el factor `campamentos` del medidor (§2).
- `descontento.ubicacion`: a `distanciaPlaza` o más de la plaza, a entre `caminoMin` y `caminoMax` de un camino o ruta de acarreo (hasta `intentos` tiradas) o, sin caminos, en una corona de `corona` de ancho al borde de la zona.
- `saqueo.exteriores`: por nivel de campamento (1 a 5), `porcentaje` de la carga que se llevan e `intervaloMinutos` que espera el campamento tras cada saqueo.
- `saqueo.interiores`: por tramo de orden de la plaza de origen. Cada fila vale mientras el efectivo esté por debajo de su `bajoDe` y vale la más dura que cumpla; con el efectivo en −10 o más no roban.
- `saqueo.fundacionalInactivoHoras`: lo que un fundacional espera, desde que se funda su plaza, para empezar a saquear. Usa la primera fila de `interiores`.
- `saqueo.proteccionMinutos`: lo que una caravana saqueada queda a salvo de todos los campamentos.
- `incidentes`: lo que hace un incidente a su estructura (§8). `resistenciaFactorExtractor`: lo que rinde un extractor en resistencia, sobre lo ya modificado por el orden (la aldea rinde igual). `resistenciaPuntos` y `ocupacionPuntos`: lo que resta cada resistencia y cada ocupación al objetivo (factores `resistencias` y `ocupaciones`).
- `rebeldes.poder`: el poder fijo de los rebeldes en un intento de ocupación, por gravedad (1 a 4) y tipo de estructura; lleva la misma tirada de ±15 % que los bandidos.
- `rebeldes.poderDePlazaPorNivel`: el poder fijo de los rebeldes frente a una plaza, por cada nivel suyo: en el levantamiento con números (§9.3; con la tirada de ±15 % de los rebeldes) y en la retoma con números (§10.5; la tirada la llevan los atacantes, como en §8.4).
- `cadencias.resistencias`: `tramos` (de mejor a peor, cada uno desde su `desde`) con el `tope` de resistencias de la plaza; una nueva cada `intervaloMinutos` hasta el tope y, si sobran, una se retira cada `retiradaMinutos`, la más antigua primero.
- `cadencias.ocupaciones`: por debajo de `bajoDe` y tras `esperaMinutos` seguidos hay un intento de ocupación, y otro cada `intervaloMinutos` mientras haya menos de `tope`; con `bajoDe` o más se libera una cada `liberacionMinutos`, la más antigua primero. `gravedad` son los límites de baja, media, alta y colapso (§8.2).
- `levantamiento`: `avisoMinutos`, lo que va de la convocatoria a la batalla; `calmaMinutos`, lo que la plaza queda sin convocatorias nuevas tras sofocar un levantamiento o retomarla (§9).
- `tomada`: `deterioroMinutos`, cada cuánto pierde un nivel operativo; `ruinaMinutos`, a cuánto de quedar tomada cae en ruinas; `sueloHabitantes` y `sueloFraccion`, el suelo de su mortalidad (los habitantes dados o esa fracción de los que tenía al quedar tomada, lo que sea menos); `ordenAlRetomar`, el efectivo en que queda al retomarla; `retomaPuntos` y `retomaMinutos`, lo que suma al objetivo (factor `retoma`) y cuánto dura (§10).

## 1. El medidor

- Cada plaza guarda su **orden efectivo**. Una plaza recién fundada empieza en `inicial`.
- Cada minuto, antes del resto del paso de la plaza, se calcula **hacia dónde va**: `clamp(base + Σ factores, −100, +100)` y, después, como mucho el `maximoAlimentario` del estado alimentario del minuto anterior. El efectivo se acerca a ese valor sin pasarlo: baja como mucho `deterioroPorMinuto` y sube como mucho `recuperacionPorMinuto`.
- El **estado** (tramo) es el primero de `estados` cuyo `desde` no pasa del efectivo.
- Una plaza **tomada** no hace este cálculo: su efectivo queda fijo en −100 hasta que la retomen o la conquisten (§10.1).

## 2. Factores

| Factor (id) | Puntos | Cuándo |
|---|---|---|
| `hambre` | `hambre.<estado>` | según el estado alimentario |
| `decision:<id>` | `decisiones.<id>` | la ciudad tiene tomada esa decisión (`recaudacion`, `plazas_mayores`; [`Economia_Construccion.md`](Economia_Construccion.md)) |
| `mantenimiento` | `mantenimientoDegradado` | el nivel operativo está por debajo del nivel de la plaza |
| `conquista` | `ocupacionTrasConquista` | las 24 h que siguen a una conquista (`conquistada_hasta`; fundar no lo pone, y no se quita si la protección acaba antes) |
| `retoma` | `tomada.retomaPuntos` | las `tomada.retomaMinutos` que siguen a retomar una plaza tomada (`retomada_hasta`); entra en «hacia dónde va», con el máximo alimentario por encima (§10.6) |
| `bonanza` | `bonanzaCumplida` | política alimentaria Bonanza cumplida |
| `fiesta` | `fiestas.tipos[].puntos` de la fiesta en curso | una fiesta celebrada hace menos de `fiestas.duracionMinutos` (§11) |
| `aedas` | `aedaResidente` por Aeda residente, hasta `aedasMaximo` | |
| `guarnicion` | `guarnicionMaximo × min(G, requerida) ÷ requerida` | G = Σ Liderazgo de la escuadra × vivos ÷ tamaño completo sobre la guarnición **de la plaza** (no pueblos, aldeas ni avanzadas); `requerida` según el nivel de la plaza (nivel 1: sin bonus) |
| `cesta` | Σ `cesta[].puntos` × la parte sin cubrir de cada bien (negativo) | los bienes de la cesta que faltan, por el nivel **alcanzado** de la plaza (§2.1) |
| `abundancia` | `abundanciaSostenida` | `abundanciaMinutos` seguidos en estado alimentario `bien` (se pierde al salir de `bien`) |
| `campamentos` | `descontento.puntosPorCampamento` por campamento, hasta `descontento.puntosMaximo` | campamentos de bandidos de **descontento** vivos de la plaza (los fundacionales y los exteriores no cuentan) |
| `resistencias` | `incidentes.resistenciaPuntos` por pueblo | pueblos de la plaza en resistencia civil (§8) |
| `ocupaciones` | `incidentes.ocupacionPuntos` por estructura | pueblos y atalayas de la plaza ocupados por los rebeldes (§8) |
| `saqueos` | `agravios.saqueo` cada uno, hasta `agravios.saqueosMaximo` | pueblo o aldea de la plaza saqueados, o avanzada suya caída ante un ataque, en los últimos `agravios.minutos` |
| `caravanas` | `agravios.caravanaDestruida` y `agravios.caravanaSaqueada` cada una, las dos juntas hasta `agravios.caravanasMaximo` | en los últimos `agravios.minutos`, caravana o carro de acarreo de la plaza destruido en una batalla (entero, o un carro en una batalla de saqueo; también la de Fundación que salió de ella), o robado por los bandidos |
| `sin_gobernador` | `sinGobernador` | el cargo de Gobernador está vacío |
| `tesoro_vacio` | `tesoroVacio` | el minuto anterior el oro no llegó para el mantenimiento (fuera de la gracia y de la ocupación) o para el sueldo entero de la guarnición |
| `tesoro_lleno` | `tesoroLleno` | un Tesoro activo y el oro en `tesoroLlenoDesde` de su capacidad o más |
| `sin_guarnicion` | `sinGuarnicion` según el nivel de la plaza | la guarnición de la plaza no suma Liderazgo |
| `vasallaje` | `vasallaje` | la Facción dueña es vasalla |
| `muralla` | `murallaCompleta` con muralla completa; si no, `sinMuralla` según el nivel de la plaza | muralla completa: un recinto con integridad 1 o más (Murallas §6) |
| `imperio` | `imperioPorEscala` × distancia a la capital ÷ `MANTENIMIENTO.escalaDistancia`, hasta `imperioMaximo` | |
| `capital` | `capital` | la plaza es la capital de su Facción |

El nivel de los factores es el **alcanzado** (`nivel`). El registro de saqueos y caravanas (`agravios`) es de la plaza y se borra al conquistarla.

`campamentos`, `resistencias` y `ocupaciones` son los **incidentes**: entran en «hacia dónde va» y quedan fuera de `sin_incidentes`.

Austeridad y Racionamiento no puntúan: su efecto entra por el estado alimentario que fuerzan.

Las políticas desaparecieron con el rediseño del 23-12: en su lugar, cada nivel de la ciudad tiene una decisión que no caduca. **Implementado en Rust (2026-12-24)**: factor `decision:<id>`.

### 2.1 La cesta (2026-12-16, decisión del autor)

Cada bien de la cesta que falta resta orden público, y los castigos se suman por nivel de plaza (`ORDEN_PUBLICO.cesta`, bloque de arriba):

| Nivel de plaza | Bienes que cuenta | Castigo por bien | Máximo sin cesta |
|---|---|---|---|
| 2 | Carne | −10 | −10 |
| 3 | Además pan y queso | −7,5 cada uno | −25 |
| 4 | Además vino y cerveza | −10 cada uno | −45 |
| 5 | Además aceite de oliva y de sésamo | −15 cada uno | −75 |

- Con cobertura parcial resta la **parte que falta** (60 % de la carne = −4): lo comido el **minuto anterior**, como el hambre (`Poblacion.cesta`, la cobertura de cada bien que aporta saciedad; `ReglasOrden::castigo_de_cesta`). Un bien **pausado** (`pausarConsumo`, Economia_Construccion §9.2) cuenta como no comido.
- Cuentan por el nivel **alcanzado** (`nivel`), aunque se haya perdido el operativo.
- Los efectos de no tener la cesta los llevan **solo el orden público y los impuestos** (Economia_Construccion §9.3): el techo de población no se toca.
- **Subir pide la cesta**: la subida al nivel 2 a 5 pide haber comido **entera** (cobertura ≥ 1) la cesta del nivel objetivo el minuto anterior; si no, `ascenso.sin_cesta` (Economia_Construccion §11.2). La cesta del ascenso sale del mismo bloque.

## 3. Efectos del estado

- `factorProduccion` multiplica la producción de lo que **no es comida**: Leñera, extractores (pueblos de nodo) y talleres que no son de comida. Granjas, aldeas (también la ganadera), Molino, Horno, Quesera, Bodega y Prensa quedan exentos. La recaudación no cambia.
- `factorDemografico` multiplica la tasa de crecimiento de las tres clases, además de los demás factores de la tasa (comida, espacio, felicidad y bienes): no toca la mortalidad ni hace crecer a quien ya tiene tasa 0. `factorProduccion` se acumula con el factor de nutrición.
- Una plaza tomada no produce ni crece, sea cual sea su estado (§10.2).

## 4. Conquista

Al conquistar una plaza su efectivo queda entre `conquista.minimo` y `conquista.maximo`, y lleva el factor `conquista` durante 24 h. Una plaza tomada que conquistan queda en `conquista.minimo` (estaba en −100) y deja de estar tomada (§10.7).

## 5. Quién lo ve y avisos

- `Asentamiento.orden_publico` (campo 85, contrato 0.65.0) es dato **interior**: efectivo, hacia dónde va, la suma sin el tope de comida, lo que valdría «hacia» sin los campamentos de descontento (`sin_incidentes`, con el mismo tope de comida), el estado, los factores que no valen 0, G y la requerida, y los dos factores del estado. Desde fuera no viaja nada del orden; solo que la plaza esté tomada o tenga un levantamiento convocado (§10.8).
- Al cambiar de estado en el paso de la plaza se emite `orden.tramo_cambio` con `plaza`, `antes` y `ahora` (índice en `estados`, 0 = prosperidad … 7 = colapso), por la plaza y a sus cargos aunque estén fuera.
- La foto guarda el efectivo, los minutos de abundancia, el último cálculo y `conquistada_hasta` y, de los campamentos de bandidos, su origen y su último saqueo y, por plaza, los plazos de aparición y de dispersión de descontento.

## 6. Campamentos interiores

Los campamentos de bandidos de una plaza que están **dentro de su zona**. Hay dos orígenes, `Fundacional(plaza)` y `Descontento(plaza)`; los exteriores (los de la plaza, el anillo y las vetas, fuera de toda zona) no cambian y no se mezclan con ellos: los diez de la plaza siguen siendo `Plaza(plaza)`. Un interior lleva su plaza en `asentamiento_id` y su origen en `CampamentoBandidos.origen` (`ORIGEN_FUNDACIONAL`, `ORIGEN_DESCONTENTO`).

### 6.1 Fundacionales

- Al **fundar de verdad** (no al avisar de la mudanza) la plaza recibe `fundacionales.cantidad` (3) campamentos de nivel `fundacionales.nivel` (1) dentro de su zona. Nivel fijo: no gastan tirada.
- Uno por sector: la zona se parte en `360 ÷ cantidad` grados, el primero desde el norte. En cada sector, a `fundacionales.radio` (0,6) del radio de la zona, el primer ángulo (de 10 en 10°) que vale. No dependen de caminos.
- Un sitio vale si es tierra firme, está fuera del cauce de los ríos (como los del anillo), dentro de la zona real de la plaza, fuera de la protección de un campamento de mercenarios y del radio de una avanzada que funciona (`AVANZADA.radioProteccionBandidos`, [`Combate.md`](Combate.md) §12) y a `CAMPAMENTOS_BANDIDOS.separacion` (5 u) o más de cualquier otro campamento de bandidos. Un sector sin sitio válido se queda sin campamento y no se reintenta.
- Combatibles desde el inicio. No cuentan para el tope de descontento ni para el factor `campamentos`, no se dispersan al mejorar el orden y **no reaparecen** al destruirlos. Su edad es la de su plaza: no saquean hasta `fundacionalInactivoHoras` (24 h) después de fundarse.

### 6.2 Aparición por descontento

El tramo de `descontento.tramos` sale del orden efectivo de la plaza: da cada cuánto aparece uno y cuántos puede haber vivos (`tope`). Con el efectivo en −10 o más el tope es 0.

| Efectivo | Cada | Tope |
|---|---:|---:|
| −10 o más | — | 0 |
| bajo −10 | 4 h | 1 |
| bajo −25 | 2 h | 2 |
| bajo −40 | 1 h | 4 |
| bajo −70 | 30 min | 6 |

- **Una cita por plaza**, con entidad propia (no muere con la oleada de los exteriores). Vence en `ancla + intervalo del tramo`. El **ancla** es la entrada en un tramo con tope, la última aparición o la última destrucción con el tope lleno. Nunca aparece uno al entrar en el tramo sin haber cumplido su intervalo. Al cambiar de tramo se recalcula con la misma ancla; con el tope lleno no hay cita.
- Sin sitio válido no gasta la tirada de nivel y se reintenta a los `reintentoMinutos` (30).
- **Nivel**: tirada igual entre el mínimo y el máximo de `nivelesPorNivelDePlaza` para el nivel de la plaza (1: 1; 2: 1 o 2; 3: 2; 4: 3 o 4; 5: 4 o 5). Si la Era no permite el nivel que sale (el 4 desde la II, el 5 desde la III, `CAMPAMENTOS_BANDIDOS.niveles.N.desdeEra`), sale el más alto permitido.
- **Ubicación**: hasta `intentos` (20) puntos a entre 3 y 6 u de un camino de la red o de una ruta de acarreo de la plaza, a 12 u o más de ella, con las mismas comprobaciones de sitio que los fundacionales. Sin caminos cerca, en una corona de 12 u de ancho al borde de la zona.
- shortcut: no mira la distancia a pueblos, aldeas ni nodos; pendiente de que el autor dé la cifra de «lejos».
- Nace con `bandidos.campamento_aparece` (`campamento`, `nivel`; lo oye la plaza). El hecho de un campamento de descontento solo lleva el punto si la Facción dueña lo ve: la ciudad avisa de que lo hay sin decir dónde.

### 6.3 Dispersión

- Si el tope baja por debajo de los vivos, se dispersa uno cada `dispersionMinutos` (2 h) hasta alcanzarlo: el **más antiguo que no esté en batalla**. Con tope 0 se dispersan todos los que no estén en batalla a la vez. La cita se anula si el orden vuelve a empeorar.
- Sin tirada y **sin botín**, con `bandidos.campamento_disperso` (`campamento`; lo oye la plaza). No toca a fundacionales ni exteriores.
- Al **conquistar** la plaza se dispersan todos sus campamentos de descontento que no estén en batalla, sin botín y con el mismo hecho, y sus plazos de aparición y dispersión empiezan de nuevo (el intervalo corre desde la conquista, con el orden que deja). Los fundacionales se quedan.
- Si la plaza cae en ruinas desaparecen con ella todos sus campamentos, exteriores e interiores, con el mismo hecho (más `asentamientoArruinado`).
- Una plaza **tomada** congela el descontento: no aparece ni se dispersa ninguno y se borran sus plazos; los que hay siguen vivos (§10.2). Al retomarla, los plazos empiezan de nuevo.
- Un campamento de descontento que cae a manos de un héroe da el botín de siempre (monedas del nivel y, en las 8 primeras de la ventana de 24 h, los recursos y la tabla de objetos). Con el tope lleno, ese instante es el ancla de la próxima aparición.

### 6.4 Factor `campamentos` y `sin_incidentes`

- Cada campamento de descontento vivo resta `puntosPorCampamento` (−5) al objetivo, hasta `puntosMaximo` (−30, o sea 6). Los fundacionales y los exteriores no cuentan. Es el factor `campamentos` (§2).
- **Es persistente**: el campamento vivo sigue restando hasta que se destruye o se dispersa, aunque el resto del orden mejore.
- `sin_incidentes` es lo que valdría el objetivo sin los campamentos, con el mismo tope de comida. Es el «sin incidentes sería X» que ve el dueño. `estructural` y `objetivo` valen lo mismo mientras no haya otros incidentes.

## 7. Saqueo de caravanas

El saqueo **sustituye al acoso en todos los campamentos**, exteriores incluidos. Con números el campamento no pierde la caravana entera: le roba un porcentaje de la carga y ella sigue su viaje. En Unity es una batalla de caravana y se juegan los carros (§7.6). `CausaPerdidaCaravana.PERDIDA_POR_BANDIDOS` está retirada del contrato (la caravana comercial ya no se pierde por bandidos). El motor ya no compone milicia para los bandidos: el combate con números usa el poder de su nivel.

### 7.1 Cuándo se dispara

La caravana pasa a ≤ `radioAtaqueCaravana` (7 u) de un campamento: el cruce es un evento exacto, como los encuentros, que se programa cuando la caravana estrena plan o aparece el campamento y se mira con el estado del instante en que vence. No hay saqueo si:

- La caravana está parada en una plaza (`disponible`, `en_taller`, `preparando`, `aparcada`, `esperando`), en la protección de un campamento de mercenarios o `en_batalla`.
- La carga está vacía.
- Está dentro del radio de protección de una avanzada que funciona (operativa y no ocupada; `AVANZADA.radioProteccionBandidos`, [`Combate.md`](Combate.md) §12).
- Está en su **protección** de `proteccionMinutos` (60) desde su último saqueo, frente a cualquier campamento (§7.4).
- **Zona**: un exterior no actúa dentro de ninguna zona; un interior, solo dentro de **la zona de su plaza** (fuera de ella la caravana no es presa suya).
- Es una columna con la que ese campamento ya jugó una batalla de saqueo que aún se conserva, o una sin ningún héroe a bordo.
- El campamento está en una batalla, espera su intervalo (§7.3) o no puede actuar: un fundacional en sus primeras 24 h, o uno de descontento cuya plaza ya no está por debajo de −10 (se está dispersando).

### 7.2 Cuánto roban

| Campamento | Porcentaje de la carga | Intervalo |
|---|---:|---:|
| Exterior, nivel 1 | 15 % | 60 min |
| Exterior, nivel 2 | 20 % | 45 min |
| Exterior, nivel 3 | 30 % | 30 min |
| Exterior, nivel 4 | 35 % | 30 min |
| Exterior, nivel 5 | 40 % | 30 min |
| Fundacional (pasadas 24 h) | 15 % | 60 min |
| Descontento, plaza bajo −10 | 15 % | 60 min |
| Descontento, bajo −25 | 20 % | 45 min |
| Descontento, bajo −40 | 25 % | 30 min |
| Descontento, bajo −70 | 30 % | 30 min |

Un interior de descontento roba con la fila de **la plaza de su origen de ahora**, no con la de cuando apareció. Roba **recurso a recurso**, en unidades enteras hacia abajo (`perder_fraccion_de_carga`). Valen todas las caravanas, también los carros de acarreo de los pueblos.

### 7.3 Resolución con números

Una sola ruta para todas:

1. **Quiénes son presa**: la caravana suelta, o todas las adjuntas de una columna que cumplan §7.1 (una caravana de la columna en protección no entra).
2. **Quién gana**, con **una** tirada: el poder del nivel del campamento (20 / 60 / 120 / 240 / 450, por la tirada de combate) contra:
   - la **escolta** de la caravana suelta (la tropa cedida y los mercenarios con la orden de guardarla; no la guarnición de la plaza), o
   - la **columna con sus héroes**, si va adjunta (como una emboscada).
   Una caravana suelta **sin escolta con soldados** no tiene con qué medirse: robo **directo**, sin tirada ni combate.
3. **Gana el bandido** (o robo directo): roba el porcentaje de §7.2 de cada caravana presa, lo robado desaparece y cada una queda protegida (§7.4). La defensa sufre el 25 % de bajas. El campamento anota el instante: de ahí cuenta su intervalo.
4. **Gana la defensa**: la caravana no pierde nada, la defensa sufre el 5 % de bajas y **cae el campamento** con el premio de haberlo destruido (el botín de los héroes que defendieron, la experiencia de bandidos de su Facción, el contador de campamentos destruidos y las misiones de bandidos). Si defiende una escolta, los recursos del botín viajan en la caravana, lo que quepa; en una columna, en su carro.

La **Caravana de Fundación** no se saquea por porcentaje: con números sigue como antes, con la tirada de los carreteros (suelta) o la de la columna (adjunta) y, si gana el bandido, se pierde entera (`bandidos.caravana_interceptada`, o `bandidos.caravana_escapa`). Es la única que conserva esos hechos. La adjunta entra en la batalla de Unity con su carro (§7.6).

### 7.4 Protección

La caravana saqueada queda **60 minutos** a salvo de **todos** los campamentos (`protegida_hasta`, en la caravana). Viaja en el contrato como `Caravana.protegida_hasta_ms` (solo la propia y el carro de acarreo; ausente si no está protegida) y se guarda en la foto.

### 7.5 Hechos y contrato

- `bandidos.caravana_saqueada`, uno por caravana robada: `campamento`, `caravana`, `origen` (la plaza de la caravana), `nivel`, `porcentaje` (en ppm), `robado` (total de unidades), `directo` (1 si no hubo tirada) y `bajasEscolta`. Tras una batalla de Unity, en lugar de `porcentaje`, `robado` y `directo`, lleva `carrosPerdidos`.
- `bandidos.saqueo_rechazado`, uno por caravana defendida: `campamento`, `caravana`, `origen`, `nivel`, `poderBandido`, `defensa` y `bajasEscolta`. Tras una batalla de Unity, `carrosPerdidos` en lugar de `poderBandido` y `defensa` (puede perder carros aunque gane la defensa).
- Tras una batalla de Unity, la de Fundación da `bandidos.caravana_interceptada` (si los bandidos se quedan su carro) o `bandidos.caravana_escapa`, con `campamento`, `caravana`, `carrosPerdidos` y `bajasEscolta`.
- Los oye la plaza de origen de la caravana, la columna (si va adjunta) y los dueños de la tropa cedida que defendió. Si la defensa gana se emite además `bandidos.campamento_vencido`.
- Contrato: `CampamentoBandidos.origen`, `Caravana.protegida_hasta_ms` y `OrdenPublico.sin_incidentes` (campo 10), más el factor `campamentos`.

### 7.6 Convocatoria y batalla

- Cuando un saqueo se dispara sobre una caravana suelta o adjunta a una columna, la caravana (y su columna) **se para** y empieza una convocatoria con la duración de `BATALLA.convocatoria` (30 s), la misma del asedio. Campamento y caravana quedan reservados: el campamento no saquea a otra ni se dispersa. Se emite `bandidos.saqueo_convocado` (uno por caravana: `campamento`, `caravana`, `origen`, `nivel`, `batalla`, `empiezaEn`) a la plaza de origen, a la Facción del defensor y a la columna.
- Durante la convocatoria, y después con la batalla abierta, los héroes de la Facción del defensor o de una aliada se unen con `UnirseABatalla` como defensores; nadie se une a los bandidos. Bajarse no cancela el saqueo.
- Al acabar la convocatoria: con `batallas_en_unity` y algún héroe entre los defensores (unidos, de la columna o mercenarios de la escolta; un héroe herido no cuenta) se abre la batalla con el contexto `SaqueoCaravana` (`ContextoEstrategico.saqueo_caravana`: campamento, nivel, origen, plaza, punto, modalidad y caravanas, cada una con sus carros y su clase); el motor no compone a los bandidos. Cinco por bando, 15 minutos; si se agota el tiempo gana el defensor y nadie pierde carros. Sin héroes, o sin `batallas_en_unity`, se resuelve con números (§7.3), contando las columnas unidas.
- **En Unity es una batalla de caravana** (decisión de Víctor, 2026-12-13): el resultado nombra cada carro (`car-N:i`) con el bando que se lo queda, como en una batalla de caravana, sin empate ni rendición. Los carros que se quedan los bandidos **se destruyen** con su carga (la de Fundación, su único carro con los materiales); **no se roba ningún porcentaje**. La escolta cedida paga solo las bajas del resultado. Gana la defensa: cae el campamento (botín a la caravana o a la columna, monedas a los héroes). Ganan los bandidos: cada caravana que sigue queda protegida (§7.4).
- **Con números**, gana la defensa y cae el campamento, o ganan los bandidos y roban el porcentaje a cada caravana, que queda protegida y sigue: no se pierden carros.
- La Caravana de Fundación de una columna entra en la batalla con su carro, también si la columna no lleva caravanas comerciales (decisión de Víctor, 2026-12-13); con números se pierde entera si ganan los bandidos.

## 8. Resistencia civil y ocupación rebelde

Un pueblo (extractor o aldea, también la ganadera) o una atalaya pueden tener **un incidente** a la vez (`Pueblo.incidente`, `Avanzada.incidente`): resistencia u ocupación. No cambia el dueño, el nivel ni las construcciones. Fuertes y ciudadelas nunca tienen incidente.

### 8.1 Qué hace

- **Resistencia** (solo pueblos): el extractor produce `incidentes.resistenciaFactorExtractor` (la mitad) de lo que ya da con el orden; la aldea produce igual (la comida no se toca). Resta `resistenciaPuntos` al orden. El carro sigue sacando lo almacenado. No hay combate: se va sola al mejorar el orden.
- **Ocupación**: el pueblo no produce nada (tampoco comida, leche ni crías), su carro de acarreo no sale ni se repone, y no se entra, ni se guarnece o retira guarnición, ni se carga o deja en su almacén. La atalaya sigue pagando mantenimiento y contando como suya, pero no ve, no se entra, no se guarnece ni retira, no se reposta ni deposita, no se mejora y su guarnición de serie no se repone (`Avanzada::funciona()`). Todo eso se rechaza con `orden.estructura_ocupada`. Destruir sigue. Resta `ocupacionPuntos` al orden.

### 8.2 Cuándo aparecen y se van (`cadencias`)

- **Resistencias**: el tope sale de `cadencias.resistencias.tramos` (1 bajo −40, 2 bajo −70). Bajo el tope, una nueva cada `intervaloMinutos` (2 h; la primera, 2 h después de entrar en el tramo) en un extractor o una aldea activos al azar sin incidente y sin batalla. Por encima del tope, una se retira cada `retiradaMinutos`, la más antigua primero (`orden.resistencia_fin`). Dentro de la plaza, `orden_publico.retirada_de_resistencias` dice por cada pueblo en resistencia el orden desde el que se retira la suya.
- **Ocupaciones**: tras `esperaMinutos` (4 h) seguidos por debajo de `bajoDe` (−70), un intento cada `intervaloMinutos` (4 h) mientras haya menos de `tope` (2), en un extractor, una aldea o una atalaya activos/operativos al azar sin incidente y sin batalla. Si el orden sube a −70 o más, la cuenta de las 4 h se reinicia. Un intento que no puede darse (tope lleno o sin sitio) espera al siguiente intervalo, sin acumular.
- **Nunca la última aldea**: ni resistencia ni ocupación en la única aldea activa de la plaza sin incidente.
- **Gravedad** de la ocupación, fijada al ocupar: 1 baja (−80 < orden < −70), 2 media (−90 < orden ≤ −80), 3 alta (−100 < orden ≤ −90), 4 colapso (−100).
- **Recuperación administrativa**: con el orden en −70 o más, una ocupación se libera cada `liberacionMinutos` (4 h), la más antigua primero; si vuelve a bajar de −70 se cancela, y una estructura en batalla espera al siguiente intervalo.
- **Conquista** de la plaza: se liberan todas sus resistencias y ocupaciones y se reinician estos plazos. **Ruina**: se avisa el fin de cada incidente y se borran los plazos.
- **Plaza tomada**: no aparece ni se libera ninguna; las que hay se conservan congeladas y se borran los plazos (§10.2). Al **retomarla** se liberan las ocupaciones (`orden.liberada`, causa 3), las resistencias se quedan y los plazos empiezan de nuevo (§10.6).

### 8.3 El intento de ocupación

- Defienden la guarnición de serie, la de jugadores y los héroes de dentro. Los rebeldes tienen el poder de `rebeldes.poder` (por tipo de estructura y gravedad) con la tirada de ±15 % de los bandidos.
- **Sin nadie** (ni serie viva): ocupada al momento.
- **Solo la serie**, o sin `batallas_en_unity`: con números (`resolver_ataque_fijo`), bajas del 25 % al que pierde y del 5 % al que gana. La serie nunca aguanta.
- **Con tropas de jugadores o héroes dentro** y `batallas_en_unity`: convocatoria de `BATALLA.convocatoria` (30 s) con el contexto `IntentoOcupacion` (`ContextoEstrategico.intento_ocupacion`: pueblo o avanzada, tipo, nivel, nivel de la plaza, gravedad y punto; el motor no compone a los rebeldes). Se unen como defensores, desde dentro, héroes de la Facción dueña y sus aliadas. Si al acabar la convocatoria no se unió ningún héroe, con números; si no, batalla de cinco por bando y 15 minutos, y si se agota el tiempo gana el defensor. La estructura queda reservada.
- **Ganan los rebeldes**: la estructura queda ocupada; los héroes de dentro salen a la puerta (`heroe.expulsado`, motivo 4) y todas las tropas de jugadores de su guarnición vuelven al campamento de su héroe con sus bajas. **Gana la defensa**: no cambia nada salvo las bajas. En los dos casos solo hay experiencia (sin monedas, botín, chatarra ni prestigio), que cuenta para la experiencia de Facción y las misiones de batallas. Los héroes que pierden no quedan heridos, tampoco con Unity.

### 8.4 Recuperar y atacar una ocupada

- **Recuperar** (`recuperar_estructura`, comando 206/64): un héroe ciudadano de la Facción dueña, sano, con su ejército con soldados junto a la estructura ocupada y no reservada, abre una convocatoria de 30 s con el contexto `ContraRebeldes` (`ContextoEstrategico.contra_rebeldes`, con `recuperacion`). Se unen como atacantes, desde el mapa, héroes de la dueña y sus aliadas; nadie defiende a los rebeldes. Quien la lanzó la cancela con `cancelar_batalla` mientras no empiece. Rechazos propios: `orden.no_ocupada`, `orden.no_es_tuya`; el resto, los de atacar un pueblo. La misma orden, con una plaza en vez de un pueblo o una atalaya, es «Retomar» una plaza tomada (§10.5).
- Al acabar la convocatoria: con `batallas_en_unity` y héroes atacantes, batalla (si se agota el tiempo ganan los rebeldes); si no, con números (`resolver_contra_poder_fijo`: los atacantes con la tirada contra el poder fijo de su gravedad), bajas del 25/5 %. **Nadie queda herido**: se puede repetir enseguida.
- **Un enemigo** que ataca un pueblo o una atalaya ocupados (con las comprobaciones de agresión de siempre) no saquea el pueblo ni hace caer la avanzada: lucha contra los rebeldes (`ContraRebeldes` sin `recuperacion`, sin convocatoria) y se unen su Facción y aliadas, nunca la dueña.
- Si ganan los atacantes, la estructura se **libera y vuelve siempre a su dueño**. Solo da experiencia.

### 8.5 Hechos y contrato

- Todos llevan `plaza` y `pueblo` o `avanzada`, con `tipo` 0 extractor, 1 aldea, 2 atalaya: `orden.resistencia`, `orden.resistencia_fin`, `orden.ocupacion_convocada` (`batalla`, `empiezaEn`, `gravedad`; a la Facción dueña), `orden.ocupacion` y `orden.ocupacion_rechazada` (`gravedad`), `orden.liberada` (`causa`: 0 administrativa, 1 conquista, 2 ruina, 3 batalla), `orden.recuperacion_convocada` (`batalla`, `empiezaEn`, `heroe` que la lanzó; a la dueña y a sus aliadas y vasallas) y `orden.recuperacion_fallida`.
- Contrato 0.67.0: `Incidente` (`tipo`, `gravedad`, `desde`, `nivel_plaza`) en `Pueblo` (campo 26) y `Avanzada` (17), en la vista propia y en la ajena (lo ve todo el mundo); contextos `intento_ocupacion` (8) y `contra_rebeldes` (9); orden `recuperar_estructura` (256).
- La foto (BAN86) guarda el incidente de cada pueblo y avanzada y, por plaza, los plazos de resistencias, ocupaciones y liberación.

## 9. Levantamiento popular

Una plaza en el fondo de la escala acaba en un levantamiento: una batalla de los rebeldes contra ella. Si ganan, la plaza queda tomada (§10). No hay Facción rebelde ni ejército persistente: el motor da el nivel de la plaza, la gravedad y los campamentos, y las tropas rebeldes las compone el servidor de batallas. No hay ventanas de asedio.

### 9.1 Cuándo se convoca

Lo mira el paso de minuto de la plaza, sin citas en la cola (`PlazosDeLevantamiento`: `batalla_en`, `en_calma_hasta`). Se convoca en el minuto en que el efectivo está **en −100** (estado `colapso`), sin plazo previo ni campamentos, salvo:

- En las horas que siguen a una **conquista** (`conquistada_hasta`). La protección de fundar no lo frena.
- En la calma de §9.4.
- Con un **cerco puesto** sobre la plaza, de cualquier Facción (decisión del autor, 2026-12-22; [`Cerco.md`](Cerco.md)). En su lugar, los rebeldes abren una puerta (§9.6). Al levantarse el cerco, con la plaza aún en −100, se convoca en el minuto siguiente.

Al convocar: `batalla_en` pasa a ahora + `levantamiento.avisoMinutos` y se emite `orden.levantamiento_convocado`. Con el levantamiento convocado **no se vuelve a la base** a la plaza (rechazo `orden.levantamiento_convocado`).

**Sofocar el levantamiento** (`SofocarLevantamiento`): con el levantamiento convocado y su batalla sin abrir, un héroe de la Facción dueña que esté dentro de la plaza (el Gobernador incluido) abre la batalla ya, con la convocatoria de siempre. Rechazos: `orden.no_es_tuya`, `no_autorizado` (no está dentro), `orden.sin_levantamiento`, `batalla.bloqueado` (la plaza está en otra batalla, la suya ya abrió o hay una elección de final de cerco pendiente), `cerco.asalto_inminente` (§9.3) y `orden.sin_defensores` (nadie en pie: abrirla sería perder la plaza sin luchar).

### 9.2 Cuándo se cancela

Una vez convocado, la batalla llega aunque el orden suba o se destruyan los campamentos. Solo lo cancelan, con sus plazos, la **conquista** de la plaza (`causa` 2, a la Facción que la perdía) y su **ruina** (`causa` 3).

### 9.3 La batalla

- **A su hora** (`batalla_en`) abre, salvo que la plaza esté en otra batalla (`bloqueos().asentamientos`): entonces lo vuelve a mirar al minuto siguiente, sin límite (el aplazo).
- **Uno convocado antes de plantarse un cerco sigue su curso**, pero **espera** si el asalto es inminente (`asalto_inminente`, `nucleo/cerco.rs`: desde `CERCO.bloqueoMinutos` antes de la cita hasta que se abre la batalla del asalto; desde ahí lo frenan los bloqueos de la batalla y de la elección). Sofocarlo se rechaza entonces con `cerco.asalto_inminente`.
- **Atacan los rebeldes**, sin héroes ni escuadras. **Defienden** de oficio la guarnición de la plaza y, si se unen, los héroes de dentro de la Facción dueña y sus aliadas.
- **Sin nadie en pie** (ni escuadras con soldados ni héroes): la plaza queda tomada al momento, sin tirada.
- **Sin `batallas_en_unity`**: con números, ahora. Una sola tirada del poder fijo de los rebeldes, `rebeldes.poderDePlazaPorNivel` por el nivel operativo de la plaza al abrir y con la tirada de ±15 % de los bandidos (`resolver_ataque_fijo`), contra la defensa de la plaza **sin el multiplicador de muralla** (los rebeldes salen de dentro). Bajas del 25 % al que pierde y del 5 % al que gana.
- **Con `batallas_en_unity`**: convocatoria de `BATALLA.convocatoria` (30 s) con el contexto `Levantamiento` (`ContextoEstrategico.levantamiento`: plaza, nivel operativo al abrir, gravedad, nivel de cada campamento de descontento vivo y punto; el motor no compone a los rebeldes) y el hecho `orden.levantamiento_empieza`. El ticket lleva la plaza congelada, con su muralla. Los héroes de la Facción dueña y de sus aliadas se unen con `UnirseABatalla` solo como defensores y desde dentro; nadie se une a los rebeldes. Nadie la lanza, así que nadie la cancela, y no se cancela por quedarse sin humanos. Capacidad y duración de asedio: 15 héroes por bando y 30 minutos; si se agota el tiempo gana el defensor.
- La **gravedad** es la que da `cadencias.ocupaciones.gravedad` al efectivo del momento de abrir (§8.2).
- Al acabar la convocatoria: con héroes unidos, batalla en Unity; sin ninguno, con números contra la guarnición (sin escuadras con soldados ganan los rebeldes).
- **Solo experiencia** (héroes, tropas y Facción), que cuenta para las misiones de batallas; sin monedas, botín, chatarra, prestigio ni puntos de participación. Los héroes que pierden **no quedan heridos**: solo bajas. Es un contexto propio: no cuenta como asedio resistido.

### 9.4 Resultado y calma

- **Ganan los rebeldes**: se borran los plazos y la plaza queda tomada (§10.1).
- **Gana el defensor**: la plaza se conserva, `orden.levantamiento_sofocado` y `levantamiento.calmaMinutos` (24 h) sin convocatorias nuevas (`en_calma_hasta`). El orden no mejora solo: si sigue en el fondo, pasada la calma se convoca otro al momento. Los campamentos siguen.
- La calma también la deja retomar una plaza (§10.6).

### 9.5 Hechos

- `orden.levantamiento_convocado`: `plaza`, `batallaEn` (cuándo abre la batalla). A la Facción dueña y a quien está dentro de la plaza.
- `orden.levantamiento_cancelado`: `plaza`, `causa` (2 conquista, 3 ruina). A la Facción dueña (en la conquista, a la que la perdía).
- `orden.levantamiento_empieza`: `plaza`, `batalla`, `empiezaEn`. Se abre la convocatoria de la batalla. A la Facción dueña, a sus aliadas y vasallas, y a quien está dentro.
- `orden.levantamiento_sofocado`: `plaza`. Gana el defensor. A la Facción dueña y a quien está dentro.

Los hechos de la batalla llevan `contexto` 9 y, en `campamentos`, el nivel de cada campamento (§10.8).

### 9.6 La puerta abierta (decisión del autor, 2026-12-22)

- La plaza tiene la **puerta abierta** mientras haya algún cerco puesto sobre ella **y** esté en `colapso` (−100). Se mira en el momento (`Nucleo::puerta_abierta`): no se guarda, no tiene hecho propio y se cierra en cuanto el orden sube o se levantan los cercos. La calma de §9.4 no la cierra. Una plaza tomada está fija en −100, así que cercada la tiene abierta.
- Con números resta `CERCO.brechaCeldas` celdas al multiplicador de muralla, como una brecha más ([`Murallas.md`](Murallas.md) §9.7). El ticket del asalto la lleva en `puerta_abierta`, fijada al abrirse la convocatoria.
- Pruebas: `crates/nucleo/src/nucleo/cerco/pruebas_l4.rs` (`con_cerco_no_se_convoca_un_levantamiento_y_el_convocado_antes_solo_espera_al_asalto`, `una_brecha_y_la_puerta_abierta_restan_celdas_con_numeros_y_van_al_ticket`).

## 10. Plaza tomada y retoma

Si los rebeldes ganan el levantamiento, la plaza queda **tomada**. No cambia el dueño ni la Facción, y no hay ciudad libre ni Facción nueva. Es un estado de la plaza (`Tomada`: `desde`, `suelo_poblacion` y `nivel_reservado`) que dura hasta que su Facción la retoma o un enemigo la conquista.

### 10.1 Al quedar tomada

- El orden efectivo se **fija en −100** y ahí se queda.
- Se fija el suelo de la mortalidad: `tomada.sueloHabitantes` o `tomada.sueloFraccion` de la población de ese momento, lo que sea menos; y el nivel que conserva, `nivel_reservado`: el operativo de ese momento.
- **Se cancela y se devuelve lo pagado** de la cola de obras, de las obras en marcha (el edificio desaparece y su parcela se libera), de las mejoras (en marcha o en cola) y del ascenso. Lo que no cabe en el almacén se pierde. Un edificio dañado que espera su reconstrucción no ha pagado nada y no se toca; si ya la había empezado, vuelve a esperar y se devuelve lo pagado.
- Se cancelan las **órdenes de mercado** activas (lo apartado vuelve al almacén). La flota no se toca.
- La política alimentaria vuelve a Normal y se vacía el consumo pausado. Las **decisiones** de la ciudad se conservan, sin efecto mientras está tomada.
- **A los `tomada.ruinaMinutos` (7 días) cae en ruinas** (motivo `tomada`), salvo que antes la retomen o la conquisten. Si en ese momento hay una batalla abierta, la ruina espera a que acabe. La proyección lleva `ruina_en_ms`. **Implementado en Rust (2026-12-24, rediseño del 23-12)**; prueba `una_ciudad_tomada_cae_en_ruinas_a_los_siete_dias_y_retomada_antes_no` (`ausencia.rs`).
- Se borran los plazos del levantamiento. Hecho `orden.plaza_tomada`.

### 10.2 Qué sigue vivo y qué se congela

- **Sigue**: la población come y puede morir de hambre, pero **nunca por debajo de `suelo_poblacion`**; la guarnición come y deserta con las reglas de siempre; los mercenarios del pool se quedan y defienden; los residentes y la guarnición se quedan dentro. Los **campamentos** (de descontento, fundacionales y exteriores) siguen vivos, saquean con sus reglas y caen con el botín de siempre; los incidentes que ya hay (resistencias y ocupaciones) se conservan.
- **Se congela**: el orden (fijo), el crecimiento, la producción, el gasto, la recaudación, el mantenimiento (así que no cae en ruinas por él; sí a los 7 días, §10.1) y toda obra: nada se acaba mientras está tomada, y lo que vence (obras de pueblos y de avanzadas, celdas de muralla) espera a la retoma. No hay acarreo de los pueblos, ni reposición de carros, ni repostaje de columnas de la zona, ni tributo.
- **Sin incidentes nuevos**: no aparece ni se dispersa ningún campamento de descontento, no aparece ni se libera por sí sola ninguna resistencia u ocupación (no hay recuperación administrativa), y no se convoca ningún levantamiento. Se borran los plazos (de `descontento`, `incidentes` y `levantamientos`). La Facción dueña no «recupera» sus ocupaciones una a una (`orden.plaza_tomada`, §10.4): se liberan al retomar la plaza; el ataque de un enemigo a una estructura ocupada sigue valiendo (§8.4).
- **Capital**: una plaza tomada no hace de capital de su Facción mientras lo esté: la capital pasa a la siguiente plaza (la designada vigente o la más antigua de las que no están tomadas) y con ella la tesorería de la Facción, y vuelve sola al retomarla (`Diplomacia_Facciones.md` §3.7). Con todas tomadas, la de siempre. Una tomada no se designa capital.
- **Caravanas**: un encargo que cargaba del almacén de la plaza tomada termina (o la caravana sale sin carga, si cargaba fuera de su origen).

### 10.3 Deterioro y cupo

- Pierde **un nivel operativo cada `tomada.deterioroMinutos`** (24 h) contado desde que quedó tomada, hasta el nivel 1. El deterioro no la lleva a ruinas; lo hace el plazo de §10.1. No se restaura solo.
- Su Facción **conserva reservado su cupo de nivel**: para el cupo de la Facción cuenta con `nivel_reservado`, no con el operativo, así que otra plaza no puede ocupar ese puesto.

### 10.4 Qué órdenes se rechazan

Con `orden.plaza_tomada` (no se rechaza la administración del servidor):

- **Toda la administración de la plaza**: lo que autorizan un cargo, residir y estar dentro, fijar la puerta, designar cargos o dirigir Aedas (obras, ascenso, decisiones de ciudad y política alimentaria, recintos y el cierre de sus brechas, reservas, pausas, auto-construcción, recetas, marcar pueblos y avanzadas, puerta, vetos, almacén cerrado, crear y editar caravanas, renombrar), las órdenes de mercado desde o hacia ella, y comprar a un Aeda.
- **Sacar algo de su almacén**: cargarlo en una columna o una caravana, repostar y salir al mundo con carga del almacén (salir con lo propio vale). **Dejar** solo vale para un bien de consumo de la población (la comida).
- **Reclutar** en ella y **reponer una escuadra cedida** con su gente (quien reside en ella).
- **Su Taberna**: comprar miradas, informes o rumores y contratar mercenarios desde ella, se pague con lo que se pague.
- **Sus mercenarios**: los de la plaza se quedan en ella y la defienden, sin recibir órdenes; y a ningún mercenario se le manda guardarla, ni a sus pueblos, avanzadas o caravanas.
- **Llevar materiales** a las obras de sus pueblos y avanzadas.
- **«Recuperar» una estructura suya ocupada**: sus ocupaciones quedan congeladas y se liberan todas al retomarla (§10.6), no una a una. Un enemigo sí puede atacarlas con las reglas de §8.4.
- **Operar sus caravanas aparcadas** y llamar a casa las de su origen.
- **Volver a la base** a ella y **mudarse** a ella (`cambiar_residencia`). Volver a la base a una plaza con un levantamiento convocado se rechaza con `orden.levantamiento_convocado`; el rechazo no gasta el enfriamiento.

Siguen valiendo: entrar por la puerta y salir, guarnecerla desde la puerta, dejar comida, las operaciones militares y que los residentes se muden a otra plaza de la Facción.

### 10.5 Retomar

- «Retomar» es `recuperar_estructura` con `asentamiento_id` (§8.4): un héroe sano de la Facción dueña (no de una aliada), con su **ejército con soldados** a la puerta de la plaza tomada y sin batalla sobre ella, abre la convocatoria de `BATALLA.convocatoria` (30 s) con el contexto `Retoma` (`ContextoEstrategico.retoma`: plaza, nivel fijado al quedar tomada y punto). El ticket lleva la plaza congelada (edificios y recintos), como un asedio: el servidor de batalla monta el asalto con sus murallas. Hecho `orden.retoma_convocada`.
- Se unen como atacantes, desde el mapa, héroes de la Facción dueña y de sus aliadas; nadie defiende a los rebeldes ni los ayuda. Quien la lanzó la cancela con `cancelar_batalla` mientras no empiece. Capacidad y duración de asedio: 15 héroes por bando y 30 minutos; si se agota el tiempo ganan los rebeldes.
- Rechazos propios: `orden.no_tomada` (la plaza no está tomada) y `orden.no_es_tuya`; el resto, los de atacar y los de «Recuperar» (`combate.lejos`, `combate.proteccion_de_campamento`, `columna.en_batalla`, `columna.en_formacion`, `heroe.herido`, `combate.sin_faccion`, `combate.solo_un_ejercito`, `combate.sin_atacantes`, `batalla.bloqueado`) y `cerco.asalto_inminente` (la plaza tiene un asalto de cerco inminente, §9.3).
- Al acabar la convocatoria: con `batallas_en_unity` y héroes atacantes, batalla en Unity; si no, con números (`resolver_contra_poder_fijo`: los atacantes con la tirada contra el poder fijo `rebeldes.poderDePlazaPorNivel` por **`nivel_reservado`**, el nivel que tenía al quedar tomada y no el operativo de ahora), con bajas del 25/5 %. **La muralla no cuenta** con números.
- **Nadie queda herido**: se puede repetir enseguida; el precio son las bajas. **Solo experiencia**, igual que al defender un levantamiento.
- Si vencen los atacantes, la plaza se retoma (§10.6). Si no, sigue tomada y se emite `orden.retoma_fallida`.

### 10.6 Al retomarla

- La plaza deja de estar tomada y su efectivo pasa a `tomada.ordenAlRetomar` (−40). Durante `tomada.retomaMinutos` (48 h, `retomada_hasta`) el objetivo suma `tomada.retomaPuntos` (+20, factor `retoma`), con el máximo alimentario por encima.
- Queda `levantamiento.calmaMinutos` (24 h) sin levantamientos.
- Las **ocupaciones se liberan** (`orden.liberada`, causa 3); las **resistencias y los campamentos se quedan**. Los plazos de incidentes y de descontento empiezan de nuevo, como si el orden entrara ahora en su tramo, sin acumular lo que corrió estando tomada.
- Lo que venció estando tomada (obras de avanzadas, celdas de muralla) se acaba ahora y las obras de los pueblos, en el minuto siguiente. El nivel operativo perdido **no se restaura**: se recupera con el mantenimiento.
- Hecho `orden.plaza_retomada`.

### 10.7 Conquista de una tomada

También se conquista **solo con un cerco** ([`Cerco.md`](Cerco.md); decisión del autor, 2026-12-22): defienden la guarnición y los héroes de dentro. Mientras tanto su dueño puede retomarla (§10.5) y el cerco sigue contra él. Al conquistarla se borran `tomada` y `retomada_hasta`, el efectivo queda en `conquista.minimo` (§4) con el factor `conquista` y se cancela su levantamiento (§9.2). El nivel operativo que haya perdido no se restaura.

### 10.8 Hechos y contrato

- `orden.plaza_tomada`: `plaza`. Los rebeldes ganan el levantamiento. A la Facción dueña y a quien está dentro.
- `orden.retoma_convocada`: `plaza`, `batalla`, `empiezaEn`, `heroe` (el que la lanzó, que también la oye). A la Facción dueña y a sus aliadas y vasallas.
- `orden.retoma_fallida`: `plaza`. A la Facción dueña y a quien está dentro.
- `orden.plaza_retomada`: `plaza`. A la Facción dueña y a quien está dentro.
- Los cuatro de §9.5. En el contrato `plaza`, `batalla` y `heroe` viajan como `plazaId`, `battleId` y `heroeId`.
- Los hechos de batalla de estos contextos llevan `contexto` 9 (levantamiento, más `campamentos`: el nivel de cada campamento de descontento) y 10 (retoma), con `plaza`, `nivelPlaza` y, en el levantamiento, `gravedad`.
- **Contrato 0.68.0**: mensaje `PlazaTomada` (`desde_ms`, `nivel`, `poblacion_minima`, `proximo_deterioro_ms`) y `LevantamientoConvocado` (`batalla_en_ms`); `Asentamiento.tomada` (86), `levantamiento` (87) y `retomada_hasta_ms` (88); contextos de batalla `levantamiento` (10) y `retoma` (11) en `ContextoEstrategico`; `OrdenRecuperarEstructura.asentamiento_id` (4); el factor `retoma` en `OrdenPublico.factores`.
- **Quién lo ve**: que la plaza está tomada (`desde_ms` y `nivel`) y que tiene un levantamiento convocado lo ve todo el mundo, en la ficha y en la plaza avistada. Solo dentro de una plaza de la propia Facción y en la plaza propia vista desde fuera (`FACCION`): `poblacion_minima`, `proximo_deterioro_ms` (ausente en el nivel 1), la **hora** del levantamiento (`batalla_en_ms`) y `retomada_hasta_ms`. Los tres campos están entre los de la plaza propia que el paso de minuto renueva.
- La foto (**BAN94**; las anteriores no se leen) guarda la plaza tomada (`desde`, `suelo_poblacion`, `nivel_reservado`) y `retomada_hasta` de cada plaza, los plazos del levantamiento, los agravios y la marca de tesoro vacío por plaza y los contextos 9 y 10 de las batallas.

## 11. Fiestas (2026-12-16, decisión del autor)

Orden `celebrar_fiesta` (257, `OrdenCelebrarFiesta`, `Comando::CelebrarFiesta`; extendido 206 subcódigo 65): el **Gobernador o el Tesorero** de la plaza, residente y dentro, celebra una fiesta (`banquete`, `festival` o `juegos`; otra, forma inválida). Las cifras están en `ORDEN_PUBLICO.fiestas`:

| Fiesta | Desde plaza | Orden | Coste por habitante (cobrado de una vez, de todas las clases) |
|---|---|---|---|
| Banquete | 1 | +10 | 0,25 de oro, 0,05 de carne y 0,05 de pan |
| Festival | 3 | +20 | 0,5 de oro, lo del banquete y 0,02 de vino y de cerveza |
| Juegos | 4 | +30 | 1 de oro, lo del festival y 0,01 de cada aceite |

- **Una a la vez**: dura `duracionMinutos` (24 h) y deja `descansoMinutos` (48 h) de descanso desde que acaba. Se guarda la última (`ultima_fiesta`: cuál y desde cuándo) y de ella salen la que está en curso y el fin del descanso.
- **Nivel**: el de la fila, contado por el nivel **operativo** de la plaza (`nivel_actual`).
- **Coste**: `costePorHabitante × la población total` (pesants, artesanos y nobleza), pagado del almacén de la plaza **de una vez**; si falta algo, no se cobra nada (`fiesta.sin_bienes`).
- **Efecto**: mientras dura, el factor `fiesta` (§2) suma los puntos de la fiesta al «hacia dónde va». El efectivo sube como mucho `recuperacionPorMinuto` (0,1, o sea 6 puntos por hora), así que una fiesta se nota unas horas y se va en un día. No se cancela si la plaza cae (conquista o toma).
- **Rechazos**: `fiesta.nivel_insuficiente`, `fiesta.en_curso`, `fiesta.en_descanso`, `fiesta.sin_bienes` (`Coordinacion/07_Catalogo_de_Rechazos.md`).
- **Contrato**: `Asentamiento.fiesta` (96, `FiestaEnCurso { id, hasta_ms }`; ausente si no hay) y `Asentamiento.fiesta_descanso_hasta_ms` (97, lo que queda de la en curso más su descanso; ausente si ya se puede), en el interior y la plaza propia. Permisos: `Proyecciones_Y_Autorizacion.md` §5.1.

<!-- eventos -->
```json
["orden.tramo_cambio", "bandidos.caravana_saqueada", "bandidos.saqueo_rechazado", "bandidos.saqueo_convocado", "orden.ocupacion_convocada", "orden.ocupacion", "orden.ocupacion_rechazada", "orden.resistencia", "orden.resistencia_fin", "orden.liberada", "orden.recuperacion_convocada", "orden.recuperacion_fallida", "orden.plaza_tomada", "orden.plaza_retomada", "orden.levantamiento_convocado", "orden.levantamiento_cancelado", "orden.levantamiento_empieza", "orden.levantamiento_sofocado", "orden.retoma_convocada", "orden.retoma_fallida"]
```
<!-- /eventos -->

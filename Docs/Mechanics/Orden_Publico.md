# Orden Público

El orden público de una plaza: un medidor de −100 a +100 que dice cuánto se deja gobernar. Este documento recoge **solo lo implementado** (fases 1 y 2: el medidor y sus efectos, los campamentos interiores y el saqueo de caravanas). Lo que falta (resistencia, ocupación, levantamiento y plaza tomada) sigue en `Docs/Disenos_Por_Implementar/Orden_Publico.md`.

## Parámetros

Puntos de orden en la escala −100 a +100 (el motor los guarda en milésimas). Factores en tanto por uno.

<!-- parametros:ORDEN_PUBLICO -->
```json
{
  "inicial": 30,
  "base": 30,
  "deterioroPorMinuto": 0.1,
  "recuperacionPorMinuto": 0.05,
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
  "hambre": { "bien": 0, "leve": -10, "moderada": -25, "grave": -45, "hambruna": -70 },
  "maximoAlimentario": { "bien": 100, "leve": 60, "moderada": 20, "grave": -20, "hambruna": -50 },
  "politicas": { "presion_fiscal": -20, "plazas_mayores": 10 },
  "mantenimientoDegradado": -25,
  "ocupacionTrasConquista": -30,
  "bonanzaCumplida": 10,
  "aedaResidente": 5,
  "aedasMaximo": 15,
  "abundanciaSostenida": 10,
  "abundanciaMinutos": 1440,
  "guarnicionMaximo": 30,
  "guarnicionRequerida": [0, 45, 90, 180, 270],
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
    "nivelesPorNivelDePlaza": [[1, 1], [1, 2], [2, 2], [2, 3], [3, 3]],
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
      { "porcentaje": 0.3, "intervaloMinutos": 30 }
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
    "poder": { "puebloOAldea": [200, 250, 300, 400], "atalaya": [300, 375, 450, 600] }
  },
  "cadencias": {
    "resistencias": { "tramos": [ { "desde": -40, "tope": 0 }, { "desde": -70, "tope": 1 }, { "desde": -100, "tope": 2 } ], "intervaloMinutos": 120, "retiradaMinutos": 120 },
    "ocupaciones": { "bajoDe": -70, "esperaMinutos": 240, "intervaloMinutos": 240, "tope": 2, "liberacionMinutos": 240, "gravedad": [-70, -80, -90, -100] }
  }
}
```
<!-- /parametros -->

`guarnicionRequerida` va por nivel de plaza (1 a 5); 0 = sin bonus. Los estados van de mejor a peor y cada uno empieza en su `desde`: Rebelión es todo lo que queda por encima de −100 y Colapso es −100 exacto.

`fundacionales` y `descontento` son los campamentos interiores (§6) y `saqueo` el robo de caravanas (§7). Cada clave:

- `fundacionales`: `cantidad` de campamentos del `nivel` dado por plaza, a `radio` (fracción) del radio de la zona.
- `descontento.tramos`: va de mejor a peor y cada tramo empieza en su `desde` (el efectivo en él o por encima). `intervaloMinutos` entre apariciones y `tope` de vivos de la plaza (0 = no hay).
- `descontento.nivelesPorNivelDePlaza`: el mínimo y el máximo del nivel del campamento por nivel de plaza (tirada igual entre los dos).
- `descontento.dispersionMinutos` y `reintentoMinutos`: lo que espera la dispersión de uno y lo que se espera para reintentar una aparición sin sitio.
- `descontento.puntosPorCampamento` y `puntosMaximo`: el factor `campamentos` del medidor (§2).
- `descontento.ubicacion`: a `distanciaPlaza` o más de la plaza, a entre `caminoMin` y `caminoMax` de un camino o ruta de acarreo (hasta `intentos` tiradas) o, sin caminos, en una corona de `corona` de ancho al borde de la zona.
- `saqueo.exteriores`: por nivel de campamento (1 a 3), `porcentaje` de la carga que se llevan e `intervaloMinutos` que espera el campamento tras cada saqueo.
- `saqueo.interiores`: por tramo de orden de la plaza de origen. Cada fila vale mientras el efectivo esté por debajo de su `bajoDe` y vale la más dura que cumpla; con el efectivo en −10 o más no roban.
- `saqueo.fundacionalInactivoHoras`: lo que un fundacional espera, desde que se funda su plaza, para empezar a saquear. Usa la primera fila de `interiores`.
- `saqueo.proteccionMinutos`: lo que una caravana saqueada queda a salvo de todos los campamentos.
- `incidentes`: lo que hace un incidente a su estructura (§9 y §10). `resistenciaFactorExtractor`: lo que rinde un extractor en resistencia, sobre lo ya modificado por el orden (la aldea rinde igual). `resistenciaPuntos` y `ocupacionPuntos`: lo que resta cada resistencia y cada ocupación al objetivo (factores `resistencias` y `ocupaciones`).
- `rebeldes.poder`: el poder fijo de los rebeldes en un intento de ocupación, por gravedad (1 a 4) y tipo de estructura; lleva la misma tirada de ±15 % que los bandidos.
- `cadencias.resistencias`: `tramos` (de mejor a peor, cada uno desde su `desde`) con el `tope` de resistencias de la plaza; una nueva cada `intervaloMinutos` hasta el tope y, si sobran, una se retira cada `retiradaMinutos`, la más antigua primero.
- `cadencias.ocupaciones`: por debajo de `bajoDe` y tras `esperaMinutos` seguidos hay un intento de ocupación, y otro cada `intervaloMinutos` mientras haya menos de `tope`; con `bajoDe` o más se libera una cada `liberacionMinutos`, la más antigua primero. `gravedad` son los límites de baja, media, alta y colapso (§10 del diseño).

## 1. El medidor

- Cada plaza guarda su **orden efectivo**. Una plaza recién fundada empieza en `inicial`.
- Cada minuto, antes del resto del paso de la plaza, se calcula **hacia dónde va**: `clamp(base + Σ factores, −100, +100)` y, después, como mucho el `maximoAlimentario` del estado alimentario del minuto anterior. El efectivo se acerca a ese valor sin pasarlo: baja como mucho `deterioroPorMinuto` y sube como mucho `recuperacionPorMinuto`.
- El **estado** (tramo) es el primero de `estados` cuyo `desde` no pasa del efectivo.

## 2. Factores

| Factor (id) | Puntos | Cuándo |
|---|---|---|
| `hambre` | `hambre.<estado>` | según el estado alimentario |
| `politica:<id>` | `politicas.<id>` | la política está activa en la plaza |
| `mantenimiento` | `mantenimientoDegradado` | el nivel operativo está por debajo del nivel de la plaza |
| `conquista` | `ocupacionTrasConquista` | las 24 h que siguen a una conquista (`conquistada_hasta`; fundar no lo pone, y no se quita si la protección acaba antes) |
| `bonanza` | `bonanzaCumplida` | política alimentaria Bonanza cumplida |
| `aedas` | `aedaResidente` por Aeda residente, hasta `aedasMaximo` | |
| `guarnicion` | `guarnicionMaximo × min(G, requerida) ÷ requerida` | G = Σ Liderazgo de la escuadra × vivos ÷ tamaño completo sobre la guarnición **de la plaza** (no pueblos, aldeas ni avanzadas); la tropa prestada por mercenarios no cuenta; `requerida` según el nivel de la plaza (nivel 1: sin bonus) |
| `abundancia` | `abundanciaSostenida` | `abundanciaMinutos` seguidos en estado alimentario `bien` (se pierde al salir de `bien`) |
| `campamentos` | `descontento.puntosPorCampamento` por campamento, hasta `descontento.puntosMaximo` | campamentos de bandidos de **descontento** vivos de la plaza (los fundacionales y los exteriores no cuentan) |

Una política solo puede estar activa una vez por plaza, la active el cargo que la active (Economia_Construccion §12).

## 3. Efectos del estado

- `factorProduccion` multiplica la producción de lo que **no es comida**: Leñera, extractores (pueblos de nodo) y talleres que no son de comida. Granjas, aldeas (también la ganadera), Molino, Horno, Quesera, Bodega y Prensa quedan exentos. La recaudación no cambia.
- `factorDemografico` multiplica la tasa de crecimiento de las tres clases.

## 4. Conquista

Al conquistar una plaza su efectivo queda entre `conquista.minimo` y `conquista.maximo`, y lleva el factor `conquista` durante 24 h.

## 5. Quién lo ve y avisos

- `Asentamiento.orden_publico` (campo 85, contrato 0.65.0) es dato **interior**: efectivo, hacia dónde va, la suma sin el tope de comida, lo que valdría «hacia» sin los campamentos de descontento (`sin_incidentes`, con el mismo tope de comida), el estado, los factores que no valen 0, G y la requerida, y los dos factores del estado. Desde fuera no viaja nada del orden.
- Al cambiar de estado en el paso de la plaza se emite `orden.tramo_cambio` con `plaza`, `antes` y `ahora` (índice en `estados`, 0 = prosperidad … 7 = colapso), por la plaza y a sus cargos aunque estén fuera.
- La foto guarda el efectivo, los minutos de abundancia, el último cálculo y `conquistada_hasta` y, de los campamentos de bandidos, su origen y su último saqueo y, por plaza, los plazos de aparición y de dispersión de descontento.

## 6. Campamentos interiores

Los campamentos de bandidos de una plaza que están **dentro de su zona**. Hay dos orígenes, `Fundacional(plaza)` y `Descontento(plaza)`; los exteriores (los de la plaza, el anillo y las vetas, fuera de toda zona) no cambian y no se mezclan con ellos: los diez de la plaza siguen siendo `Plaza(plaza)`. Un interior lleva su plaza en `asentamiento_id` y su origen en `CampamentoBandidos.origen` (`ORIGEN_FUNDACIONAL`, `ORIGEN_DESCONTENTO`).

### 6.1 Fundacionales

- Al **fundar de verdad** (no al avisar de la mudanza) la plaza recibe `fundacionales.cantidad` (3) campamentos de nivel `fundacionales.nivel` (1) dentro de su zona. Nivel fijo: no gastan tirada.
- Uno por sector: la zona se parte en `360 ÷ cantidad` grados, el primero desde el norte. En cada sector, a `fundacionales.radio` (0,6) del radio de la zona, el primer ángulo (de 10 en 10°) que vale. No dependen de caminos.
- Un sitio vale si es tierra firme, está fuera del cauce de los ríos (como los del anillo), dentro de la zona real de la plaza y fuera de la protección de un campamento de mercenarios. Un sector sin sitio válido se queda sin campamento y no se reintenta.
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
- **Nivel**: tirada igual entre el mínimo y el máximo de `nivelesPorNivelDePlaza` para el nivel de la plaza (1: 1; 2: 1 o 2; 3: 2; 4: 2 o 3; 5: 3).
- **Ubicación**: hasta `intentos` (20) puntos a entre 3 y 6 u de un camino de la red o de una ruta de acarreo de la plaza, a 12 u o más de ella, con las mismas comprobaciones de sitio que los fundacionales. Sin caminos cerca, en una corona de 12 u de ancho al borde de la zona.
- shortcut: no mira la distancia a pueblos, aldeas ni nodos; pendiente de que el autor dé la cifra de «lejos».
- Nace con `bandidos.campamento_aparece` (`campamento`, `nivel`; lo oye la plaza).

### 6.3 Dispersión

- Si el tope baja por debajo de los vivos, se dispersa uno cada `dispersionMinutos` (2 h) hasta alcanzarlo: el **más antiguo que no esté en batalla**. Con tope 0 se dispersan todos los que no estén en batalla a la vez. La cita se anula si el orden vuelve a empeorar.
- Sin tirada y **sin botín**, con `bandidos.campamento_disperso` (`campamento`; lo oye la plaza). No toca a fundacionales ni exteriores.
- Al **conquistar** la plaza se dispersan todos sus campamentos de descontento que no estén en batalla, sin botín y con el mismo hecho, y sus plazos de aparición y dispersión empiezan de nuevo (el intervalo corre desde la conquista, con el orden que deja). Los fundacionales se quedan.
- Si la plaza cae en ruinas desaparecen con ella todos sus campamentos, exteriores e interiores, con el mismo hecho (más `asentamientoArruinado`).
- Un campamento de descontento que cae a manos de un héroe da el botín de siempre (monedas del nivel y, en las 8 primeras de la ventana de 24 h, los recursos y la tabla de objetos). Con el tope lleno, ese instante es el ancla de la próxima aparición.

### 6.4 Factor `campamentos` y `sin_incidentes`

- Cada campamento de descontento vivo resta `puntosPorCampamento` (−5) al objetivo, hasta `puntosMaximo` (−30, o sea 6). Los fundacionales y los exteriores no cuentan. Es el factor `campamentos` (§2).
- **Es persistente**: el campamento vivo sigue restando hasta que se destruye o se dispersa, aunque el resto del orden mejore.
- `sin_incidentes` es lo que valdría el objetivo sin los campamentos, con el mismo tope de comida. Es el «sin incidentes sería X» que ve el dueño. `estructural` y `objetivo` valen lo mismo mientras no haya otros incidentes.

## 7. Saqueo de caravanas

El saqueo **sustituye al acoso en todos los campamentos**, exteriores incluidos. El campamento no pierde la caravana entera: le roba un porcentaje de la carga y ella sigue su viaje. `CausaPerdidaCaravana.PERDIDA_POR_BANDIDOS` está retirada del contrato (la caravana comercial ya no se pierde por bandidos). El motor ya no compone milicia para los bandidos: el combate con números usa el poder de su nivel.

### 7.1 Cuándo se dispara

La caravana pasa a ≤ `radioAtaqueCaravana` (7 u) de un campamento: el cruce es un evento exacto, como los encuentros, que se programa cuando la caravana estrena plan o aparece el campamento y se mira con el estado del instante en que vence. No hay saqueo si:

- La caravana está parada en una plaza (`disponible`, `en_taller`, `preparando`, `aparcada`, `esperando`), en la protección de un campamento de mercenarios o `en_batalla`.
- La carga está vacía.
- Está en su **protección** de `proteccionMinutos` (60) desde su último saqueo, frente a cualquier campamento (§7.4).
- **Zona**: un exterior no actúa dentro de ninguna zona; un interior, solo dentro de **la zona de su plaza** (fuera de ella la caravana no es presa suya).
- El campamento está en una batalla, espera su intervalo (§7.3) o no puede actuar: un fundacional en sus primeras 24 h, o uno de descontento cuya plaza ya no está por debajo de −10 (se está dispersando).

### 7.2 Cuánto roban

| Campamento | Porcentaje de la carga | Intervalo |
|---|---:|---:|
| Exterior, nivel 1 | 15 % | 60 min |
| Exterior, nivel 2 | 20 % | 45 min |
| Exterior, nivel 3 | 30 % | 30 min |
| Fundacional (pasadas 24 h) | 15 % | 60 min |
| Descontento, plaza bajo −10 | 15 % | 60 min |
| Descontento, bajo −25 | 20 % | 45 min |
| Descontento, bajo −40 | 25 % | 30 min |
| Descontento, bajo −70 | 30 % | 30 min |

Un interior de descontento roba con la fila de **la plaza de su origen de ahora**, no con la de cuando apareció. Roba **recurso a recurso**, en unidades enteras hacia abajo (`perder_fraccion_de_carga`). Valen todas las caravanas, también los carros de acarreo de los pueblos.

### 7.3 Resolución con números

Una sola ruta para todas:

1. **Quiénes son presa**: la caravana suelta, o todas las adjuntas de una columna que cumplan §7.1 (una caravana de la columna en protección no entra).
2. **Quién gana**, con **una** tirada: el poder del nivel del campamento (20 / 60 / 120, por la tirada de combate) contra:
   - la **escolta** de la caravana suelta (la tropa cedida y los mercenarios con la orden de guardarla; no la guarnición de la plaza), o
   - la **columna con sus héroes**, si va adjunta (como una emboscada).
   Una caravana suelta **sin escolta con soldados** no tiene con qué medirse: robo **directo**, sin tirada ni combate.
3. **Gana el bandido** (o robo directo): roba el porcentaje de §7.2 de cada caravana presa, lo robado desaparece y cada una queda protegida (§7.4). La defensa sufre el 25 % de bajas. El campamento anota el instante: de ahí cuenta su intervalo.
4. **Gana la defensa**: la caravana no pierde nada, la defensa sufre el 5 % de bajas y **cae el campamento** con el premio de haberlo destruido (el botín de los héroes que defendieron, la experiencia de bandidos de su Facción, el contador de campamentos destruidos y las misiones de bandidos). Si defiende una escolta, los recursos del botín viajan en la caravana, lo que quepa; en una columna, en su carro.

La **Caravana de Fundación** no se saquea: sigue como antes, con la tirada de los carreteros (suelta) o la de la columna (adjunta) y, si gana el bandido, se pierde entera (`bandidos.caravana_interceptada`, o `bandidos.caravana_escapa`). Es la única que conserva esos hechos.

### 7.4 Protección

La caravana saqueada queda **60 minutos** a salvo de **todos** los campamentos (`protegida_hasta`, en la caravana). Viaja en el contrato como `Caravana.protegida_hasta_ms` (solo la propia y el carro de acarreo; ausente si no está protegida) y se guarda en la foto.

### 7.5 Hechos y contrato

- `bandidos.caravana_saqueada`, uno por caravana robada: `campamento`, `caravana`, `origen` (la plaza de la caravana), `nivel`, `porcentaje`, `robado` (total de unidades), `directo` (1 si no hubo tirada) y `bajasEscolta`.
- `bandidos.saqueo_rechazado`, uno por caravana defendida: `campamento`, `caravana`, `origen`, `nivel`, `poderBandido`, `defensa` y `bajasEscolta`.
- Los oye la plaza de origen de la caravana, la columna (si va adjunta) y los dueños de la tropa cedida que defendió. Si la defensa gana se emite además `bandidos.campamento_vencido`.
- Contrato: `CampamentoBandidos.origen`, `Caravana.protegida_hasta_ms` y `OrdenPublico.sin_incidentes` (campo 10), más el factor `campamentos`.

### 7.6 Convocatoria y batalla

- Cuando un saqueo se dispara sobre una caravana suelta o adjunta a una columna, la caravana (y su columna) **se para** y empieza una convocatoria con la duración de `BATALLA.convocatoria` (30 s), la misma del asedio. Campamento y caravana quedan reservados: el campamento no saquea a otra ni se dispersa. Se emite `bandidos.saqueo_convocado` (uno por caravana: `campamento`, `caravana`, `origen`, `nivel`, `batalla`, `empiezaEn`) a la plaza de origen, a la Facción del defensor y a la columna.
- Durante la convocatoria, y después con la batalla abierta, los héroes de la Facción del defensor o de una aliada se unen con `UnirseABatalla` como defensores; nadie se une a los bandidos. Bajarse no cancela el saqueo.
- Al acabar la convocatoria: con `batallas_en_unity` y algún héroe entre los defensores (unidos, de la columna o mercenarios de la escolta) se abre la batalla con el contexto `SaqueoCaravana` (`ContextoEstrategico.saqueo_caravana`: campamento, nivel, origen, plaza, punto, modalidad y caravanas); el motor no compone a los bandidos. Cinco por bando, 15 minutos; si se agota el tiempo gana el defensor. Sin héroes, o sin `batallas_en_unity`, se resuelve con números (§7.3), contando las columnas unidas.
- El resultado es el mismo por los dos caminos: gana la defensa y cae el campamento (botín a la caravana, monedas a los héroes); ganan los bandidos y roban el porcentaje a cada caravana, que queda protegida y sigue. Ya no se pierden carros.
- La Caravana de Fundación de una columna sin caravanas comerciales se resuelve al instante con números y se pierde entera si ganan los bandidos.

<!-- eventos -->
```json
["orden.tramo_cambio", "bandidos.caravana_saqueada", "bandidos.saqueo_rechazado", "bandidos.saqueo_convocado", "orden.ocupacion_convocada", "orden.ocupacion", "orden.ocupacion_rechazada", "orden.resistencia", "orden.resistencia_fin", "orden.liberada", "orden.recuperacion_convocada", "orden.recuperacion_fallida"]
```
<!-- /eventos -->

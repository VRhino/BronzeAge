# Orden Público

El orden público de una plaza: un medidor de −100 a +100 que dice cuánto se deja gobernar. Este documento recoge **solo lo implementado** (fases 1 a 3: el medidor y sus efectos, los campamentos interiores, el saqueo de caravanas, la resistencia civil y la ocupación rebelde). Lo que falta (levantamiento y plaza tomada) sigue en `Docs/Disenos_Por_Implementar/Orden_Publico.md`.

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
| `resistencias` | `incidentes.resistenciaPuntos` por pueblo | pueblos de la plaza en resistencia civil (§8) |
| `ocupaciones` | `incidentes.ocupacionPuntos` por estructura | pueblos y atalayas de la plaza ocupados por los rebeldes (§8) |

`campamentos`, `resistencias` y `ocupaciones` son los **incidentes**: entran en «hacia dónde va» y quedan fuera de `sin_incidentes`.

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

El saqueo **sustituye al acoso en todos los campamentos**, exteriores incluidos. Con números el campamento no pierde la caravana entera: le roba un porcentaje de la carga y ella sigue su viaje. En Unity es una batalla de caravana y se juegan los carros (§7.6). `CausaPerdidaCaravana.PERDIDA_POR_BANDIDOS` está retirada del contrato (la caravana comercial ya no se pierde por bandidos). El motor ya no compone milicia para los bandidos: el combate con números usa el poder de su nivel.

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

La **Caravana de Fundación** no se saquea por porcentaje: con números sigue como antes, con la tirada de los carreteros (suelta) o la de la columna (adjunta) y, si gana el bandido, se pierde entera (`bandidos.caravana_interceptada`, o `bandidos.caravana_escapa`). Es la única que conserva esos hechos. La adjunta entra en la batalla de Unity con su carro (§7.6).

### 7.4 Protección

La caravana saqueada queda **60 minutos** a salvo de **todos** los campamentos (`protegida_hasta`, en la caravana). Viaja en el contrato como `Caravana.protegida_hasta_ms` (solo la propia y el carro de acarreo; ausente si no está protegida) y se guarda en la foto.

### 7.5 Hechos y contrato

- `bandidos.caravana_saqueada`, uno por caravana robada: `campamento`, `caravana`, `origen` (la plaza de la caravana), `nivel`, `porcentaje`, `robado` (total de unidades), `directo` (1 si no hubo tirada) y `bajasEscolta`. Tras una batalla de Unity, en lugar de `porcentaje`, `robado` y `directo`, lleva `carrosPerdidos`.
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

- **Resistencias**: el tope sale de `cadencias.resistencias.tramos` (1 bajo −40, 2 bajo −70). Bajo el tope, una nueva cada `intervaloMinutos` (2 h; la primera, 2 h después de entrar en el tramo) en un extractor o una aldea activos al azar sin incidente y sin batalla. Por encima del tope, una se retira cada `retiradaMinutos`, la más antigua primero (`orden.resistencia_fin`).
- **Ocupaciones**: tras `esperaMinutos` (4 h) seguidos por debajo de `bajoDe` (−70), un intento cada `intervaloMinutos` (4 h) mientras haya menos de `tope` (2), en un extractor, una aldea o una atalaya activos/operativos al azar sin incidente y sin batalla. Si el orden sube a −70 o más, la cuenta de las 4 h se reinicia. Un intento que no puede darse (tope lleno o sin sitio) espera al siguiente intervalo, sin acumular.
- **Nunca la última aldea**: ni resistencia ni ocupación en la única aldea activa de la plaza sin incidente.
- **Gravedad** de la ocupación, fijada al ocupar: 1 baja (−80 < orden < −70), 2 media (−90 < orden ≤ −80), 3 alta (−100 < orden ≤ −90), 4 colapso (−100).
- **Recuperación administrativa**: con el orden en −70 o más, una ocupación se libera cada `liberacionMinutos` (4 h), la más antigua primero; si vuelve a bajar de −70 se cancela, y una estructura en batalla espera al siguiente intervalo.
- **Conquista** de la plaza: se liberan todas sus resistencias y ocupaciones y se reinician estos plazos. **Ruina**: se avisa el fin de cada incidente y se borran los plazos.

### 8.3 El intento de ocupación

- Defienden la guarnición de serie, la de jugadores y los héroes de dentro. Los rebeldes tienen el poder de `rebeldes.poder` (por tipo de estructura y gravedad) con la tirada de ±15 % de los bandidos.
- **Sin nadie** (ni serie viva): ocupada al momento.
- **Solo la serie**, o sin `batallas_en_unity`: con números (`resolver_ataque_fijo`), bajas del 25 % al que pierde y del 5 % al que gana. La serie nunca aguanta.
- **Con tropas de jugadores o héroes dentro** y `batallas_en_unity`: convocatoria de `BATALLA.convocatoria` (30 s) con el contexto `IntentoOcupacion` (`ContextoEstrategico.intento_ocupacion`: pueblo o avanzada, tipo, nivel, nivel de la plaza, gravedad y punto; el motor no compone a los rebeldes). Se unen como defensores, desde dentro, héroes de la Facción dueña y sus aliadas. Si al acabar la convocatoria no se unió ningún héroe, con números; si no, batalla de cinco por bando y 15 minutos, y si se agota el tiempo gana el defensor. La estructura queda reservada.
- **Ganan los rebeldes**: la estructura queda ocupada; los héroes de dentro salen a la puerta (`heroe.expulsado`, motivo 4) y todas las tropas de jugadores de su guarnición vuelven al campamento de su héroe con sus bajas. **Gana la defensa**: no cambia nada salvo las bajas. En los dos casos solo hay experiencia (sin monedas, botín, chatarra ni prestigio), que cuenta para la experiencia de Facción y las misiones de batallas.

### 8.4 Recuperar y atacar una ocupada

- **Recuperar** (`recuperar_estructura`, comando 206/64): un héroe ciudadano de la Facción dueña, sano, con su ejército con soldados junto a la estructura ocupada y no reservada, abre una convocatoria de 30 s con el contexto `ContraRebeldes` (`ContextoEstrategico.contra_rebeldes`, con `recuperacion`). Se unen como atacantes, desde el mapa, héroes de la dueña y sus aliadas; nadie defiende a los rebeldes. Quien la lanzó la cancela con `cancelar_batalla` mientras no empiece. Rechazos propios: `orden.no_ocupada`, `orden.no_es_tuya`; el resto, los de atacar un pueblo.
- Al acabar la convocatoria: con `batallas_en_unity` y héroes atacantes, batalla (si se agota el tiempo ganan los rebeldes); si no, con números (`resolver_contra_poder_fijo`: los atacantes con la tirada contra el poder fijo de su gravedad), bajas del 25/5 %. **Nadie queda herido**: se puede repetir enseguida.
- **Un enemigo** que ataca un pueblo o una atalaya ocupados (con las comprobaciones de agresión de siempre) no saquea el pueblo ni hace caer la avanzada: lucha contra los rebeldes (`ContraRebeldes` sin `recuperacion`, sin convocatoria) y se unen su Facción y aliadas, nunca la dueña.
- Si ganan los atacantes, la estructura se **libera y vuelve siempre a su dueño**. Solo da experiencia.

### 8.5 Hechos y contrato

- Todos llevan `plaza` y `pueblo` o `avanzada`, con `tipo` 0 extractor, 1 aldea, 2 atalaya: `orden.resistencia`, `orden.resistencia_fin`, `orden.ocupacion_convocada` (`batalla`, `empiezaEn`, `gravedad`; a la Facción dueña), `orden.ocupacion` y `orden.ocupacion_rechazada` (`gravedad`), `orden.liberada` (`causa`: 0 administrativa, 1 conquista, 2 ruina, 3 batalla), `orden.recuperacion_convocada` (`batalla`, `empiezaEn`, `heroe` que la lanzó; a la dueña y sus aliadas) y `orden.recuperacion_fallida`.
- Contrato 0.67.0: `Incidente` (`tipo`, `gravedad`, `desde`, `nivel_plaza`) en `Pueblo` (campo 26) y `Avanzada` (17), en la vista propia y en la ajena (lo ve todo el mundo); contextos `intento_ocupacion` (8) y `contra_rebeldes` (9); orden `recuperar_estructura` (256).
- La foto (BAN86) guarda el incidente de cada pueblo y avanzada y, por plaza, los plazos de resistencias, ocupaciones y liberación.

<!-- eventos -->
```json
["orden.tramo_cambio", "bandidos.caravana_saqueada", "bandidos.saqueo_rechazado", "bandidos.saqueo_convocado", "orden.ocupacion_convocada", "orden.ocupacion", "orden.ocupacion_rechazada", "orden.resistencia", "orden.resistencia_fin", "orden.liberada", "orden.recuperacion_convocada", "orden.recuperacion_fallida"]
```
<!-- /eventos -->

# Orden Público

El orden público de una plaza: un medidor de −100 a +100 que dice cuánto se deja gobernar. Este documento recoge **solo lo implementado** (fase 1: el medidor y sus efectos). Lo que falta (campamentos de descontento, saqueo, resistencia, ocupación, levantamiento y plaza tomada) sigue en `Docs/Disenos_Por_Implementar/Orden_Publico.md`.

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
  }
}
```
<!-- /parametros -->

`guarnicionRequerida` va por nivel de plaza (1 a 5); 0 = sin bonus. Los estados van de mejor a peor y cada uno empieza en su `desde`: Rebelión es todo lo que queda por encima de −100 y Colapso es −100 exacto.

`fundacionales`: al fundar de verdad la plaza recibe `cantidad` campamentos de bandidos del `nivel` dado dentro de su zona, uno por sector, a `radio` (fracción) del radio de la zona; combatibles desde el inicio y sin reaparecer.

`descontento`: los campamentos que aparecen dentro de la zona por el orden bajo. `tramos` va de mejor a peor y cada uno empieza en su `desde` (el efectivo en él o por encima): `intervaloMinutos` entre apariciones y `tope` de vivos de la plaza (0 = no hay). `nivelesPorNivelDePlaza` da el mínimo y el máximo del nivel del campamento por nivel de plaza (tirada igual entre los dos). Al bajar el tope se dispersa uno cada `dispersionMinutos` (el más antiguo que no esté en batalla; con tope 0, todos a la vez), sin botín y con `bandidos.campamento_disperso`; sin sitio válido se reintenta a los `reintentoMinutos`. Factor `campamentos` del medidor: `puntosPorCampamento` por campamento de descontento vivo, hasta `puntosMaximo` (los fundacionales no cuentan). `ubicacion`: a `distanciaPlaza` o más de la plaza, a entre `caminoMin` y `caminoMax` de un camino o ruta de acarreo (hasta `intentos` tiradas) o, sin caminos, en una corona de `corona` de ancho al borde de la zona.

`saqueo`: el robo de caravanas (diseño §8). `exteriores` va por nivel de campamento (1 a 3); `interiores` por tramo de orden de la plaza de origen (cada fila vale mientras el efectivo esté por debajo de su `bajoDe`, y vale la más dura que cumpla; con el efectivo en −10 o más no roban); un fundacional usa la primera fila y no actúa hasta `fundacionalInactivoHoras` después de fundarse su plaza. `porcentaje` es la fracción de la carga que se llevan y `intervaloMinutos` lo que espera el campamento tras cada saqueo; la caravana saqueada queda `proteccionMinutos` a salvo de todos.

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

- `Asentamiento.orden_publico` (campo 85, contrato 0.65.0) es dato **interior**: efectivo, hacia dónde va, la suma sin el tope de comida, lo que valdría «hacia» sin los campamentos (`sin_incidentes`), el estado, los factores que no valen 0, G y la requerida, y los dos factores del estado. Desde fuera no viaja nada del orden.
- Al cambiar de estado en el paso de la plaza se emite `orden.tramo_cambio` con `plaza`, `antes` y `ahora` (índice en `estados`, 0 = prosperidad … 7 = colapso), por la plaza y a sus cargos aunque estén fuera.
- La foto (`BAN84`) guarda el efectivo, los minutos de abundancia, el último cálculo y `conquistada_hasta`.

<!-- eventos -->
```json
["orden.tramo_cambio", "bandidos.caravana_saqueada", "bandidos.saqueo_rechazado"]
```
<!-- /eventos -->

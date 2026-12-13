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
  "conquista": { "minimo": -40, "maximo": 30 }
}
```
<!-- /parametros -->

`guarnicionRequerida` va por nivel de plaza (1 a 5); 0 = sin bonus. Los estados van de mejor a peor y cada uno empieza en su `desde`: Rebelión es todo lo que queda por encima de −100 y Colapso es −100 exacto.

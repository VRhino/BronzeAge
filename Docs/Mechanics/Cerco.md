# El cerco

El cerco es la única forma de conquistar una ciudad. Las reglas están en [`../Disenos_Por_Implementar/Cerco.md`](../Disenos_Por_Implementar/Cerco.md); aquí, las cifras y los hechos que carga y emite el motor (`crates/combate/src/cerco.rs`).

## Cifras

Las aprobó el autor el 2026-12-22 y están por calibrar.

<!-- parametros:CERCO -->
```json
{
  "horaMinima": 18,
  "horaMaxima": 23,
  "horaDePartida": 21,
  "cambioDeHoraMinutos": 10080,
  "avisoMinimoMinutos": 2880,
  "costePorNivel": { "madera": 750, "oro": 300 },
  "comidaDelCampamento": 4,
  "prestigioMinimo": 50,
  "divisorDeReputacion": 200,
  "esperaPorDia": 0.25,
  "esperaMaxima": 2,
  "lazoRotoMinutos": 10080,
  "cierreDeTurnoMinutos": 1440,
  "descansoMinutos": 4320,
  "descansoHeroes": 5,
  "descansoBatallaMinutos": 10,
  "brechaCadaMinutos": 1440,
  "brechasAbiertas": 3,
  "brechaMadera": 200,
  "brechaCeldas": 4,
  "brechaObraMinutos": 1440,
  "salidaCadaMinutos": 1440,
  "fraccionSalidaViveres": 0.3,
  "noPresentarseReputacion": -25,
  "vetoMinutos": 10080,
  "fraccionReembolso": 0.5,
  "fraccionBotinDelDefensor": 0.5,
  "tributoMaximo": 0.1,
  "sinRebelionMinutos": 10080,
  "fraccionSaqueoOro": 0.3,
  "fraccionAlmacenProtegido": 0.5,
  "duracionSinMurallaMinutos": 30,
  "duracionConMurallaMinutos": 45,
  "bloqueoMinutos": 60,
  "convocatoriaMinutos": 10,
  "eleccionMinutos": 10,
  "hambreEsperandoTurnoMinutos": 1440
}
```
<!-- /parametros -->

## Hechos

<!-- eventos -->
```json
[
  "cerco.plantado", "cerco.acabado", "jugador.entra_en_cerco", "ejercito.entra_en_cerco", "jugador.sale_de_cerco"
]
```
<!-- /eventos -->

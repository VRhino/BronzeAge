# Participación

> **Implementado en Rust el 2026-10-28** (mecánica 54; diseño acordado con el autor el mismo día). Las cifras son el borrador del diseño, a calibrar con los bots. Código: `crates/nucleo/src/participacion.rs` (reglas y foto) y `crates/nucleo/src/nucleo/participacion.rs` (de dónde salen los puntos y la proyección). El origen «misión del tablón» es de la mecánica 55 ([`Misiones_Recurrentes.md`](Misiones_Recurrentes.md), implementada el mismo día); las misiones únicas de plaza (A1-A11) también la dan desde el 2026-11-01 ([`Misiones.md`](Misiones.md) §4.2).

> **Mercenarios por contrato (2026-11-01, en Rust; [`Mercenarios_Por_Contrato.md`](Mercenarios_Por_Contrato.md) §11).** Un mercenario contratado (marcado) **no gana Participación**, venga de donde venga, y no cuenta en el reparto de una misión grupal: su parte es de los demás. Sus hechos sí cuentan para las misiones.

## 1. Qué es

Cada héroe acumula **participación** en cada plaza: un número que dice cuánto ha hecho por esa plaza y por su Facción. Sirve para que los jugadores sepan quién ha contribuido más al crecimiento de la plaza y de la Facción. No se gasta ni da ventajas: es reconocimiento público dentro de la Facción.

## 2. Cómo se gana

La participación **se acumula para siempre**: no caduca ni se reinicia. Se suma **en origen**, al resolverse el combate (con números) o al aplicarse el resultado de Unity, como los avances de las misiones (`Misiones.md` §3).

| Origen | A qué plaza se apunta | Quién la gana | Puntos |
|---|---|---|---|
| Defender una plaza en un asedio con combate | esa plaza | cada héroe del bando defensor que combatió | `defensa` |
| Defender un pueblo o una aldea en un saqueo con combate | la plaza madre | cada héroe que lo defendía dentro y combatió | `defensa` |
| Defender una caravana comercial: de un ejército que la asalta (su escolta cedida, con números; el bando defensor, en Unity) o de los bandidos que la saquean (su escolta cedida o, si va adjunta, los héroes de la columna que la lleva) | la plaza de origen de la caravana | cada héroe que la defendió | `defensa` |
| Ganar una batalla de cualquier tipo: entre columnas, asedio, saqueo de pueblo, ataque a una avanzada, asalto a una caravana, campamento de bandidos destruido (con números o en Unity) | la plaza donde reside el héroe | cada héroe del bando ganador que combatió | `batallaGanada` |
| Reclamar una misión del tablón de la plaza (mecánica 55, Misiones_Recurrentes §5) | esa plaza | la individual, quien la cumplió; la grupal, a partes iguales entre quienes aportaron | la `participacion` de la misión |
| Reclamar una misión única de la plaza, A1-A11 (recompensas flexibles, 2026-11-01, Misiones §4.2) | esa plaza | quien la reclama; nadie si la reclama la administración sin héroe | la `participacion` de la misión (10 en el catálogo inicial) |

- La participación de una misión es su recompensa fija en las de plaza: en la grupal se reparte con división entera (el resto se pierde) y no cuenta a los mercenarios contratados. Reclamar da todo o nada: si la recompensa se rechaza, no se apunta nada.
- Un héroe sin residencia en una plaza (residente de un campamento) no suma por la batalla ganada: no tiene a qué plaza apuntarlo.
- **Defender y ganar suman los dos** (decisión de implementación del 2026-10-28): quien defiende su plaza y gana se lleva `defensa` en esa plaza y `batallaGanada` en la suya.
- El saqueo de los bandidos no es una batalla: da `defensa`, nunca `batallaGanada` (como en las misiones, donde no cuenta como batalla).
- Las batallas contra los rebeldes (intento de ocupación, lucha por una estructura ocupada, levantamiento y retoma; [`Orden_Publico.md`](Orden_Publico.md) §8 a §10) pagan solo experiencia: no dan `defensa` ni `batallaGanada`, con números ni en Unity.
- Un asedio, un saqueo o un ataque a una avanzada **sin combate** (cae sin defensores) no da nada a nadie.
- La caravana que defienden los carreteros sola (sin escolta ni columna) no da nada: no hay héroe.

<!-- parametros:PARTICIPACION -->
```json
{
  "defensa": 5,
  "batallaGanada": 5,
  "guarnicionAlDia": 5,
  "batallaSinHeroe": 5,
  "sinHeroeAlDia": 10,
  "destacadosPorSemana": 3
}
```
<!-- /parametros -->

<!-- parametros:ENCARGOS -->
```json
{
  "plazoMaximoDias": 7,
  "abiertosCiudad": 7,
  "abiertosCiudadConSala": 14,
  "abiertosFaccion": 14,
  "borradores": 5,
  "automaticoHoras": 24,
  "puestosAutomaticos": 3,
  "guarnicionAutomaticaMinutos": 240,
  "participacion": 10,
  "experienciaFaccion": 2,
  "encargosConParticipacionPorDia": 5,
  "encargosConExperienciaPorDia": 7,
  "medallasHeroePorDia": 5,
  "planosIIIDesdeEra": 3,
  "cupoPorNivel": [[10, 10, 2, 0], [20, 20, 4, 0], [30, 30, 6, 1], [40, 40, 8, 2], [50, 50, 10, 3]],
  "cerco": { "abastecer": 10, "materiales": 10, "escolta": 10, "convoy": 15, "salida": 10, "asalto": 20, "trigoPorEntrega": 200, "materialesPorEntrega": 100, "cargaDeEscolta": 200, "delMando": 3 }
}
```
<!-- /parametros -->

## 3. Qué se ve

- **En la plaza** (ámbito `ASENTAMIENTO`, el interior): `Asentamiento.participacion`, la participación de cada héroe en esa plaza (por id de héroe), residente o no. El cliente la cruza con `casas_compradas` (los residentes) y `cargos` para la lista de residentes con su cargo y su participación, de mayor a menor.
- **En la Facción** (ámbito `FACCION` propio): `Faccion.miembros`, uno por ciudadano, con dónde reside (`residencia_id`, la plaza o el campamento), sus cargos (`rey`, `embajador` y los locales como `gobernador@as-3`) y la **suma** de su participación en las plazas que son de la Facción hoy. La forma pública de una Facción ajena no la lleva.

La participación en una plaza se queda con la plaza aunque el héroe se mude, deje la Facción (decisión de implementación del 2026-10-28: queda en la plaza; solo deja de sumar en la lista de la Facción) o la plaza cambie de dueña. Una plaza en ruinas se lleva la suya.

## 4. Foto

Desde **BAN49**, al final del estado: `n u64 · n × (plaza u64 · m u64 · m × (héroe u64 · puntos u64))`. Las fotos BAN40 a BAN48 se leen con la participación vacía.

Hechos del tablón de encargos:

<!-- eventos -->
```json
["encargo.aceptado", "encargo.cerrado", "encargo.cobrado", "encargo.colgado", "encargo.cumplido", "encargo.dejado", "encargo.premiado", "encargo.retirado", "encargo.vencido", "participacion.semana"]
```
<!-- /eventos -->

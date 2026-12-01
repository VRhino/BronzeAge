# Consumo de las plazas: saciedad, categorías y piel

> **Diseño cerrado con el autor el 2026-12-02. Sin implementar** (vive en `Docs/Disenos_Por_Implementar/` hasta que se implemente; ver su README). Sale de la revisión del consumo de las plazas del 1 y el 2 de diciembre, sobre `main` tras el PR #56 (núcleo 0.64.0). Las cifras son de partida y se calibran con el batch; no hay bloque `parametros` hasta implementarlo. Entrada 83 de `Docs/Mecanicas a desarrollar.md`. **Pide partida nueva** (decisión del autor).

## 1. Qué cambia y por qué

Hoy ([`Economia_Construccion.md`](../Mechanics/Economia_Construccion.md) §9.2) cada clase come solo sus bienes, a una ración fija que nunca llega a la necesidad, y **el trigo siempre rellena el resto**. Los bienes solo multiplican el crecimiento de su clase, y el lujo lo come la nobleza, que nunca pasa de 400 personas.

Lo que quiere el autor:

- Que una plaza pueda cubrir su comida **sin trigo**, con pan, carne o queso.
- Que la **variedad premie comiendo menos**: la **saciedad** dice cuánto rinde la comida.
- Que los bienes tengan **categorías** (básicos, intermedios y lujo) y rinda más la más alta.
- Poder **apagar el trigo** para dejarlo solo para los víveres de las columnas.
- Que el ganado del corral dé **carne, piel y leche**, y el ganado deje de ser un recurso de almacén.

## 2. Categorías

| Categoría | Bienes | Se abre (nivel de la plaza o de la Facción) | Aporte a la saciedad |
|---|---|---|---|
| Básicos | trigo, pan, carne, queso | 1 y 2 | +0,15 cada uno; **el trigo, 0** |
| Intermedios | vino, cerveza | 3 | +0,30 cada uno |
| Lujo | aceite de oliva, aceite de sésamo | 4 | +0,50 cada uno |

**Todas las clases comen todos los bienes** (autor, opción «C»). Antes cada clase comía los suyos; con eso el lujo solo rendía a la nobleza y no se notaba en una plaza grande.

## 3. Saciedad y necesidad

```
saciedad  = 1 + Σ aporte(bien) × cobertura(bien)            ; sobre los bienes comidos este minuto; el trigo aporta 0
cobertura = lo comido del bien / su parte                    ; entre 0 y 1: media parte, medio aporte
necesidad = habitantes × consumoComidaPorHabitante (0,1) × factorConsumoComida(políticas) ÷ saciedad
```

**Cómo se reparte la necesidad:**

- **El grueso** se reparte **a partes iguales entre los básicos que hay** en el almacén y no están pausados. Si uno no llega a su parte, lo que falta lo ponen los demás básicos.
- **Intermedios y lujo** son acompañamiento: cada uno tiene una parte pequeña de **0,002 por cabeza y minuto**, también dividida por la saciedad. Lo que comen cuenta en la necesidad como cualquier comida.
- La saciedad sale de lo que la plaza come ese minuto. Al implementar se decide cómo resolver que la necesidad dependa de la saciedad y la saciedad de lo comido (por ejemplo, saciedad calculada con el almacén al empezar el minuto).

**Ejemplos** de saciedad, con cada bien a su parte entera:

| Come | Saciedad | Come de su necesidad base |
|---|---|---|
| Solo trigo | ×1 | 100 % |
| Trigo y carne | ×1,15 | 87 % |
| Trigo, carne, pan y queso | ×1,45 | 69 % |
| Lo anterior, más vino y cerveza | ×2,05 | 49 % |
| Todo | ×3,05 | 33 % |

**Plaza llena** (población que permiten los topes de viviendas, el techo y el Palacio; la del nivel 5 es una estimación), comida **por hora** con todo lo que su nivel puede producir:

| Nivel | Población | Sin saciedad | Con saciedad |
|---|---|---|---|
| 1 (trigo, pan, carne) | ~600 | 3.600 | 2.770 |
| 2 (y queso) | ~2.200 | 13.260 | 9.150 |
| 3 (y vino o cerveza) | ~4.450 | 26.700 | 15.260 |
| 4 (y un aceite) | ~8.450 | 50.700 | 22.530 |
| 5 (todo) | ~40.000 | 240.000 | 78.700 |

## 4. Trigo, nutrición y hambre

- **El trigo se puede pausar** con `pausar_consumo`, como los demás bienes (hoy lo rechaza con `consumo.no_se_pausa`). Así queda para los víveres y las recetas.
- **Sin red:** si con el trigo pausado lo demás no cubre la necesidad, la nutrición baja y llega el hambre como siempre (§9.2: D7, D8 y la mortalidad no cambian). El riesgo es del jugador.
- Los **víveres de movimiento** (columnas, ejércitos y héroes) siguen siendo **solo trigo**.
- La **nutrición** se mide con lo comido frente a la necesidad ya dividida por la saciedad.

## 5. La guarnición

Come con la **saciedad de su plaza**: su ración se divide por esa saciedad. Sigue comiendo después de la población.

## 6. Crecimiento

Los **modificadores de crecimiento por bien** de hoy (pan ×2, carne ×1,2, queso ×1,5, vino ×1,5, cerveza ×1,25, aceite ×1,5 y aceite de sésamo ×1,25) **se quedan con la tabla de clases de hoy**: el pan solo da su modificador a los pesants, el queso a los artesanos, y el vino, la cerveza y los aceites a la nobleza. La carne, a las tres. Que ahora todas las clases coman todo no cambia quién recibe el modificador. Este diseño no toca el crecimiento: se revisará aparte.

## 7. Producción de los talleres de comida

Por minuto, con la mano de obra entera; los insumos por unidad no cambian:

| Edificio | Hoy | Nuevo |
|---|---|---|
| Molino (harina de trigo) | 4 | **10** |
| Horno (pan de harina) | 4 | **10** |
| Quesera (queso de leche, 2 por unidad) | 2 | **5** |
| Bodega (vino de uva o cerveza de cebada, 2 por unidad) | 1 | **8** |
| Prensa (aceite de aceituna o de sésamo, 2 por unidad) | 1 | **8** |

Con 3 prensas (el tope por plaza) salen 24 de aceite por minuto; una plaza de nivel 5 llena pide unos 26 de cada bien de lujo. El buey del molino, los topes por plaza y las recetas únicas de la bodega y la prensa no cambian.

## 8. Ganado, carne, piel y leche

- **El ganado (`livestock`) deja de ser un recurso de almacén**: son solo las cabezas del rebaño del corral. Desaparece de almacenes, carros, mercados, campamentos, comercio y órdenes.
- **Recurso nuevo: piel.**
- Cada cabeza sacrificada (las que pasan del pie de cría) da **120 de carne** (hoy 60) y **60 de piel** (en lugar de 60 de ganado).
- Cada cabeza viva da **6 de leche por hora** (hoy 3).
- La producción de la aldea crece por niveles con sus corrales, como hoy (1, 2 y 3 corrales: ×1, ×2 y ×3).
- **El carro** de la aldea ganadera lleva carne, piel y leche.
- **El saqueo del rebaño** da carne y piel (120 y 60 por cabeza).
- **La curtiduría** hace cuero con **piel** en la misma proporción que hoy con ganado (nivel 1: 0,5 por cuero; nivel 2: 1/3; nivel 3: 1/4). El cuero sale igual que hoy.
- **La Maravilla** pide **200 de piel** en lugar de 200 de ganado. El resto de su coste y requisitos no cambia.
- El `factorTecnologia` del ganado sigue multiplicando la cría y la leche. El hito «Corral activo» no cambia.

**Cifras:** un corral produce unas 3 cabezas por hora (el 15 % de un pie de 20), que con el cambio son unos 6 de carne por minuto. Una aldea ganadera de nivel 3 da unos 18. Una plaza de nivel 2 llena pide unos 38 de carne por minuto, así que necesita dos aldeas ganaderas o comprar carne.

## 9. Partida nueva

El cambio entra en la huella de las reglas y en la foto: **hace falta partida nueva** (autor). El ganado que haya en la partida en curso desaparece sin convertirse en nada.

## 10. Lo que cambia al implementar

- `Economia_Construccion.md`: §9.2 (consumo, saciedad, pausa del trigo), §9.1 (los modificadores, solo la nota de quién los recibe), §5.3 (cifras de los talleres), §14.0 (rebaño, carro, saqueo), §14.1 (curtiduría y Maravilla), §14.4 (`BIENES_DE_CONSUMO` con categorías y aportes) y `ESPECIES`.
- `Heroe_Y_Tropa.md` §7 (la guarnición con la saciedad).
- `Proyecciones_Y_Autorizacion.md` (`pausar_consumo` acepta el trigo) y `Comandos_Parametros.md` (listas de recursos: fuera `livestock`, dentro `piel`).
- `Comercio_Caravanas.md` (la línea de `livestock` de su bloque) y los mercados de los campamentos.
- La previsión del contrato `comida_poblacion` y `comida_guarnicion` (campos 59 y 60) con las reglas nuevas; sube `contrato` si cambia su forma.
- La reserva de comida de la auto-construcción (§6.3), que hoy solo protege el trigo.
- El canon (`Docs/Game/`) donde hable del ganado como recurso o de las raciones por clase.

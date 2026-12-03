# Reposición pagada del Séquito

**Diseño cerrado con el autor el 2026-12-03. Sin implementar.** Entrada 86 de `Mecanicas a desarrollar.md`. Parte de `Mechanics/Mercenarios_Por_Contrato.md` §3.6 (hoy la tropa propia del mercenario se repone gratis y entera solo al firmar, renovar, juramentar y volver a su campamento base).

## 1. Qué es

Un punto de reposición **extra y pagado**: el comandante paga monedas para dejar completas las escuadras propias de un mercenario de su Séquito. Sirve sobre todo al juramentado, que ya no renueva, y a quien quiere reponer sin esperar a renovar.

«Herido» aquí es **lo que falta para estar completa** (`unidades − cantidad`). No hay estado nuevo de soldados heridos.

## 2. Cuándo se puede

- El mercenario es del Séquito del comandante (personal o cedido de la Facción) y su contrato está vigente, retenido o juramentado.
- Comandante y mercenario están **los dos dentro de la residencia del comandante** (su plaza o su campamento). Es la residencia del héroe, no el campamento base del mercenario.
- La escuadra es propia (no prestada por un campamento), no está en una batalla, está con el mercenario allí (no en guarnición ni de escolta) y le faltan soldados. La escuadra a 0 también se repone.
- Paga el comandante con sus monedas (`Heroe.monedas`).

## 3. Precio

Por escuadra: `soldados que faltan × reposicion.monedasPorSoldado[escalón de la tropa]`, en monedas, sin pasar por oro.

| Escalón | 1 | 2 | 3 | 4 | 5 |
|---|---|---|---|---|---|
| Monedas por soldado | 3 | 7 | 12 | 20 | 30 |

Ejemplos con la escuadra vacía: granjeros (30) 90; milicia de lanceros (25) 175; espartiatas (16) 320; hequetai (18) 540; agrianos (20) 600.

- Parámetro nuevo `reposicion.monedasPorSoldado` (cinco enteros) en el bloque de contratos. Provisional, a calibrar con el batch.
- Sin descuento de lealtad, sin tope y sin cooldown: el límite es el precio. Lo pagado desaparece, como la tarifa.
- Se eligió una tabla propia por escalón porque el precio de reclutar de `Campamentos_Mercenarios.md` §5.2 cuenta las piezas de equipo sin mirar su tipo y apenas distingue una tier 2 de una tier 5. La tarifa del contrato (§5.1) hereda esa misma rareza; queda anotada, sin tocar.

## 4. Orden y efectos

- Orden nueva `reponer_mercenario` (`OrdenReponerMercenario { mercenario_id, escuadra_id? }`). Con `escuadra_id` repone esa escuadra; sin ella, todas las reponibles, por la suma de sus precios. Instantánea, como la reposición gratis (`reponer_tropa`). El motor cobra el precio que calcula en ese momento; si no le llega, no repone nada.
- Rechazos: `mercenario.sin_contrato` (no es de su Séquito), `sequito.no_estan_juntos`, `sequito.nada_que_reponer` (completa, ausente, en batalla o prestada) y `heroe.sin_monedas`.
- Hecho `mercenarios.repuesto`, a comandante y mercenario: monedas pagadas y, por escuadra, soldados sumados.
- Comando, número de proto y campos nuevos: se reservan al implementar.

## 5. Lo que el motor expone al cliente

Todo en `Heroe.sequito`, solo para el comandante (donde ya van las escuadras del mercenario y la tarifa de renovar). Nada en `Asentamiento.contratos` ni en el `Heroe.contrato` del mercenario.

- `EscuadraDelSequito.unidades`: soldados de la escuadra completa, para mostrar «cantidad/unidades».
- `EscuadraDelSequito.precio_reponer` (opcional): monedas para completarla. Solo presente cuando se puede reponer **ahora**; ausente, el cliente no muestra el botón.
- `Contrato.precio_reponer_todo` (opcional): suma de las escuadras reponibles, con las mismas condiciones.
- El cliente ya tiene `Heroe.monedas` (para atenuar el botón) y `Contrato.ubicacion`. No necesita la tabla de precios: recibe la cifra hecha.
- **Refresco:** el motor recalcula esos precios cuando comandante o mercenario entran o salen de un sitio, o cambian sus escuadras (bajas, reposición, premio, batalla que empieza o acaba), como hoy hace con el resto del Séquito. Hace falta una prueba de que no se filtran a otro héroe (`sequito_detalle`).

## 6. Cliente

En la ficha del mercenario del Séquito: botón «Reponer» con su precio en cada escuadra mermada y «Reponer todo» con la suma; solo visibles cuando el motor manda el precio. Texto del hecho `mercenarios.repuesto` en Avisos y traducción de los cuatro rechazos.

## 7. Versiones y pruebas

Cambio de reglas y de contrato: sube `nucleo`, `mercenarios` (si lleva la tabla) y `contrato`; en el cliente, versión y `CHANGELOG.md`. Pruebas mínimas: repone una y todas con el precio exacto de la tabla; rechaza cada caso del §4; no cobra si no llega; el precio aparece y desaparece al entrar y salir uno de los dos; no se filtra a otro héroe.

## 8. Fuera de este diseño

Soldados heridos que se curan con el tiempo; reposición a distancia; descuento de lealtad; revisar la tarifa del contrato.

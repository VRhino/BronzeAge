# La caravana se desengancha al volver a su plaza

> **Diseño cerrado con el autor el 2026-12-02. Sin implementar** (vive en `Docs/Disenos_Por_Implementar/` hasta que se implemente; ver su README). Nace de un fallo que el autor encontró jugando con el cliente 0.235: salió como ejército, enganchó y cargó una caravana comercial de su plaza, volvió y entró en ella, el ejército se desarmó y la caravana siguió «Con un ejército», sin forma de soltarla desde dentro.

## 1. Por qué

Hoy (`main` del 2026-12-02, núcleo 0.66.0) un ejército que entra en una plaza **no suelta** sus caravanas adjuntas (decisión del 2026-10-22, `Movimiento_Ejercitos.md` §11 «Caravanas al entrar»): el Líder conserva una columna sin tropa que las lleva (`nucleo/uniones.rs::desarmar_columna`, `nucleo/salidas.rs::recoger_en_residencia`), y solo se sueltan con `soltarCaravana` o `aparcarCaravana` desde dentro (`nucleo/viaje.rs::aparcar_caravana`). Además, soltarla en su propio origen la deja `aparcada` (`comercio/caravana.rs::aparcar`), no `disponible`: el comercio automático no la usa (`Caravana` §4.3 solo toma `disponible`) y no vuelve a la flota de la plaza. El autor cambia la regla para la plaza de origen.

## 2. La regla

Cuando un ejército entra en una plaza y se desarma, **cada caravana comercial adjunta cuyo origen es esa plaza se desengancha y queda `disponible` en ella**, como si nunca hubiera salido: vuelve a la flota de la plaza (comercio automático, encargos, salir con el ejército).

1. **Su carga va al almacén** de la plaza, como una caravana que vuelve a casa (`Llegada::Casa`). **Lo que no cabe en el almacén se queda dentro de la caravana**, que queda `disponible` con esa carga (a diferencia de la vuelta a casa de hoy, que lo pierde).
2. **Lo que la columna ya no puede llevar** al perder los carros de la caravana (hoy, M10, se queda en la caravana aparcada) **va también al almacén**. Lectura propuesta, sin confirmar: lo que tampoco cabe en el almacén se queda en la caravana, hasta su capacidad; lo que tampoco quepa en ella se pierde, como hoy en M10.
3. **Soltarla a mano en su origen** (`soltarCaravana` o `aparcarCaravana` con el héroe dentro de esa plaza) hace lo mismo: `disponible` con las mismas reglas de carga, no `aparcada`. Soltarla en otra plaza de la Facción sigue como hoy (`aparcada` allí).
4. **Solo la plaza misma.** Entrar en un pueblo o una avanzada de esa plaza no la desengancha.

## 3. Lo que no cambia

- Las caravanas **de otra plaza** entran enganchadas con el Líder, como hoy, y se sueltan a mano (`aparcada`).
- La **Caravana de Fundación** sigue sus propias reglas (`Fundacion_Y_Refundacion.md` §6 y §7).
- Si al desengancharlas el Líder ya no lleva ninguna caravana, su columna sin tropa se deshace como al entrar sin caravanas (el carro, con el héroe), lo mismo que hoy al soltar la última (`aparcar_caravana`).
- Vale entre o no el Líder en su residencia: cuenta que sea la plaza de origen de la caravana. Vale para `guarnecer` y para la columna que funda y entra (aunque una plaza recién fundada no es origen de ninguna caravana).

## 4. Al implementar

- Núcleo: el desenganche en `desarmar_columna` o justo después, al entrar (`guarnecer`, `entrar_en_plaza`), y en `aparcar_caravana` cuando la plaza es el origen. Comercio: un paso de `Adjunta` a `Disponible` (hoy la tabla de `pasar` solo deja `Adjunta → Aparcada | Retornando | EnBatalla`). Un hecho nuevo o el de `ejercito.caravana_soltada` con lo volcado y lo que se quedó dentro. Revisar que una `disponible` con carga no rompa el reparto, los encargos ni `prepararCaravana`.
- Pruebas: entrar con una adjunta de su origen (queda `disponible`, la carga al almacén, lo que no cabe dentro, la columna del Líder se deshace), con una de otro origen (sigue adjunta), soltar a mano en el origen y en otra plaza, y entrar en un pueblo de la plaza.
- Docs: `Movimiento_Ejercitos.md` (§9, §11 «Caravanas al entrar», las notas de la 4B-2 y de `SoltarCaravana`/`AparcarCaravana`), `Comercio_Caravanas.md` (estados) y el canon donde lo cuente. Sube `nucleo` y `comercio`.
- Cliente TS: el Mercado ya pinta `disponible` «En la plaza»; con la regla, «Con un ejército» deja de quedarse colgado en la plaza de origen. Para las de otro origen sigue faltando un botón «Soltar» dentro de la plaza (hoy solo está en «Lo que llevas» del mapa).

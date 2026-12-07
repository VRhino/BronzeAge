# Peticiones del playtest del 2026-12-07

> **Diseño cerrado con el autor el 2026-12-07. Sin implementar** (vive en `Docs/Disenos_Por_Implementar/` hasta que se implemente; ver su README). Entrada 87 de `Docs/Mecanicas a desarrollar.md`. Los fallos claros del mismo playtest (tecnologías previas, Caravana de Fundación al entrar en su origen, parte del carro del mercenario, acarreo entre las comerciales del cliente, convocatoria de visita y botón de subir la mina) se arreglaron aparte (PR #71 del motor y #26 del cliente, fusionados el 2026-12-07). El umbral por plaza de las tecnologías (punto 2 del playtest) queda para el final: un umbral distinto para cada tecnología, por diseñar.

Medido contra el motor `main 53420c6` (núcleo 0.78.0, contrato 0.45.0) y el cliente `main e0a1b83` (0.249.0).

| § | Petición | Motor | Cliente | Foto |
|---|---|---|---|---|
| 1 | Carro de acarreo reforzado | orden nueva | botón | no |
| 2 | El Séquito reside con su comandante | residencia | — | no |
| 3 | Enganchar al salir de una plaza ajena | ya lo permite | salida de visita | no |
| 4 | Reponer a distancia la tropa cedida | orden nueva | Base › Tropa | no |
| 5 | Carga y escolta en Rutas y en el mapa | ya lo manda | Rutas y ficha | no |
| 6 | Nombres de pueblos y aldeas; solo el Gobernador | campo, orden | nombre y botón | **sí** |
| 7 | Mercenarios en la escolta, un solo ente | escolta, ubicación, conducta | preparación, ficha | **sí** |
| 8 | Aviso de la tropa cedida que combate | hecho nuevo | actividad | a confirmar |

Hace falta partida nueva por §6 y §7 (formato de foto) y por el PR #71 ya fusionado (requisitos de tecnología: cambia la huella de las reglas). `main` ya la pedía (foto `BAN75`, mundo acordado `c52c4bc4`).

## 1. Carro de acarreo reforzado

El carro de un pueblo extractor o de una aldea, básico con buey (500), se puede **mejorar a reforzado (800)**, la capacidad del carro reforzado del Mercado (`CARRO_CATALOGO.reforzado.capacidadBase`).

- Orden nueva `MejorarCarroDeAcarreo { pueblo }`, con el permiso de `ReponerCarro` (Gobernador o Maestro de Obras de la madre).
- **Se paga entero**: el coste del carro reforzado (`CARRO_CATALOGO.reforzado.costo`, hoy 40 de madera), del almacén de la madre.
- **Solo con Carpintería activa en la madre** (como el reforzado del Mercado); sin ella, ni se ofrece en el cliente ni la acepta el motor.
- Solo con el carro parado en su pueblo (`Disponible`), no de viaje; solo si el carro es básico.
- El acarreo deja de usar el 500 fijo: `acarreo::capacidad` y `debe_salir` leen la capacidad del carro de ese pueblo. Sale cuando el almacén local llena **su** carro o a la espera de 30 minutos. El almacén local (1.000) ya lo admite.
- «Carga Ampliada» y «Rutas Rápidas» siguen sin afectar al acarreo.
- Si el carro se pierde, se repone **básico** (`ReponerCarro` o solo), y se puede mejorar otra vez.
- Sin foto nueva: el tipo de carro ya viaja en `Caravana.carros`. Contrato: la orden nueva y su rechazo (`pueblo.sin_carpinteria`, `pueblo.carro_ya_reforzado`, `pueblo.carro_de_viaje`).
- Cliente: «Mejorar a reforzado» en Acarreo y escolta del pueblo, para quien gestiona la madre y solo si se puede; la ficha del carro dice su capacidad.

## 2. El Séquito reside con su comandante

El mercenario del Séquito **reside siempre donde reside su comandante** (plaza o campamento). Hoy reside en su campamento todo el contrato (`Mercenarios_Por_Contrato.md` §3.4) y «Contigo» solo le hace seguir al comandante por el mapa.

- Al firmar el contrato personal, el mercenario pasa a residir donde reside el comandante, sin enfriamiento.
- Cada cambio de residencia del comandante (`CambiarResidencia`, `ResidirEnCampamento`, `DejarResidencia`, la fundación y la mudanza por conquista o ruina) muda en el mismo instante a todo su Séquito. Un solo punto en el motor: tras mudar al héroe, mudar a su Séquito.
- Los **cedidos** (permanentes de una plaza) no cambian: siguen en la plaza de su contrato.
- Su tropa de campamento va con él, como la del héroe.
- Al acabar el contrato, `contratos/fin.rs` ya lo devuelve a su campamento base.
- Consecuencias: entrar con el comandante en su residencia es entrar en la del mercenario (la tropa al campamento); la reposición pagada cuenta también su tropa de campamento; la parte del carro ya va a su comandante al desarmar (PR #71).
- Residir en la plaza **no** lo hace residente a efectos de cargos, misiones, Participación, guarnición ni comida: lleva la marca `sequito`, no es miembro. Comprobar cada uso de «residentes de la plaza» al implementar.
- Sin foto nueva. Una partida en marcha se corrige en la siguiente mudanza del comandante.

## 3. Enganchar al salir de una plaza ajena

Desde «Salir» de una plaza **ajena pero de tu Facción**, el Líder de un ejército puede llevarse cualquier caravana **disponible** de esa plaza: comercial o de Fundación. Disponible es **sin ninguna tarea**, esperando en su origen: la que tiene ruta o envío no (está `Esperando`, no `Disponible`).

- El motor ya lo permite: `AdjuntarCaravana` engancha la comercial `Disponible` o `Aparcada` de una plaza de su Facción, a la puerta, a cualquier Líder de un ejército de la Facción, y la de Fundación a cualquier ejército de su Facción en su origen.
- Cliente: la salida de visita ofrece, además de las aparcadas, las comerciales disponibles de la flota de esa plaza y la de Fundación que espera allí, y las engancha al salir (`adjuntarCaravana` tras `salirDeAsentamiento`, como las aparcadas).

## 4. Reponer a distancia la tropa cedida

Una escuadra propia **cedida** (en la guarnición de una plaza, un pueblo, una aldea o una avanzada, o de escolta de una caravana) se repone **desde cualquier sitio**.

- Orden nueva `ReponerCedida { heroe, escuadra }`: escuadra propia, no prestada, cedida, no reservada para una batalla, con soldados que faltan. Repone hasta completa.
- **Paga el héroe con su almacén personal**, el de su residencia, esté donde esté. El precio, el de reclutar esos soldados en su residencia (el equipo por soldado de la tropa).
- **La población sale de la residencia del héroe** (los pesants, artesanos o nobles que pide la tropa, como al reclutar allí); si reside en un campamento, como al reclutar en él.
- Pide lo mismo que reclutar esa tropa en su residencia (edificio, tecnología, población), salvo estar dentro y la columna a la puerta.
- **Los soldados aparecen al instante** donde está la escuadra.
- Hecho `escuadra.repuesta_a_distancia` (escuadra, soldados, coste) al canal del héroe.
- Cliente: en Base › Tropa, las escuadras cedidas con dónde están, cuántos faltan, su precio y «Reponer», solo si se puede.

## 5. Carga y escolta en Rutas y en el mapa

Solo cliente: el motor ya manda la carga y la escolta (escuadra a escuadra, con tropa, soldados y héroe, `Caravana.escolta`) de toda caravana de tu Facción.

- La **pestaña Rutas** del Mercado la ven **todos los residentes de la plaza que son de la Facción**. Gobernador, Tesorero y Maestro de Caravanas cambian, detienen y cancelan los encargos; el resto solo **añade escolta o retira la suya** (con las reglas de siempre: la caravana parada en su origen, `Disponible` o `Esperando` con encargo).
- Cada tarjeta de Rutas y la **ficha de la caravana en el mapa** enseñan lo que lleva y su escolta de tropas y, con §7, de mercenarios.

## 6. Nombres de pueblos y aldeas; solo el Gobernador

- Pueblos extractores y aldeas tienen **nombre** (`Pueblo.nombre`); las avanzadas no. Al marcarlo recibe uno libre de **la misma lista que las ciudades** (`politica::nombres`).
- **Un solo espacio de nombres**: ninguna plaza ni ningún pueblo repite el nombre de otro (vivos), con la comparación de hoy (sin tildes ni mayúsculas).
- **Solo el Gobernador** cambia nombres: `RenombrarAsentamiento` pasa de cualquier residente al Gobernador de la plaza, y la orden nueva `RenombrarPueblo { heroe, pueblo, nombre }` es del Gobernador de la madre. **Sin límite de veces.** Mismas reglas de texto que la plaza (largo y sin caracteres de control).
- La conquista conserva el nombre de la plaza y de sus pueblos.
- Foto nueva (el nombre del pueblo) y contrato (el campo y la orden). Cliente: el nombre en el mapa, en la ficha y en las listas, y «Cambiar nombre» solo para el Gobernador.

## 7. Mercenarios en la escolta: un solo ente

La caravana lleva dos escoltas: la de **tropas** (escuadras que ceden los héroes, como hoy) y la de **mercenarios**, un campo aparte. **El cupo de Liderazgo del Mercado es solo para la tropa cedida**; el mercenario no entra en él: se une con su columna entera y lleva la tropa que le da su propio Liderazgo.

**Un solo ente en el mapa.** Como al entrar de visita en una plaza: el héroe del mercenario pasa a `Ubicacion::Caravana(id)` y su columna sale del mapa, con su tropa, su carro y sus víveres, sin posición ni plan propios, fuera de la rejilla de encuentros y de la vista. Su posición es la de la caravana. `Caravana.escolta_mercenarios` guarda quiénes van. La caravana va a la velocidad del más lento y su plan se reescala al entrar o salir uno, como al enganchar una caravana a un ejército. Al salir, la columna reaparece en el mapa donde esté la caravana.

**Dos caminos:**

- **Al armar la caravana** (preparación o encargo, en su origen): quien la prepara añade mercenarios **presentes en la plaza**: los del pool de la plaza (contratos de plaza que puede mandar) o los de **su Séquito**. Entran directamente, sin pisar el mapa.
- **Con la caravana en marcha:** la orden `guardar` de esa caravana hace que el mercenario salga, **la alcance** con la persecución que ya existe y, al llegar a `radioEncuentro`, entre en ella.

**Reglas del viaje:**

- **Con encargo** (ruta o envío) sigue en la caravana vuelta tras vuelta, hasta que lo quiten o acabe su contrato. **En un viaje suelto** va y vuelve con ella y, al volver al origen, sale de la caravana dentro de la plaza.
- Si su **contrato acaba en ruta**, sale de la caravana en el mapa, donde esté, como hoy al acabar un contrato.
- **Come de los víveres de su columna**, no de la caravana.
- Lo **quita** quien lo puso (su comandante o quien firmó su contrato de plaza), como cada héroe retira su escolta.
- **Combate:** si atacan la caravana, defienden juntos la escolta de tropas y los mercenarios con sus héroes, en el mismo combate con números o en la misma batalla de Unity (el ticket los lleva). La caravana con mercenarios cuenta como escoltada por héroes para el acoso de bandidos.
- El renombre de escolta (`renombre.escoltaLlegada`) y la Campaña cuentan como hoy para quien escolta con `guardar`.
- Foto nueva (`Caravana.escolta_mercenarios`, `Ubicacion::Caravana`) y contrato (los mercenarios de la caravana en la proyección, la orden de añadir y de quitar). Cliente: la fila «Mercenarios» en la preparación de la caravana y en el encargo, y los mercenarios en la ficha de la caravana.

## 8. Aviso de la tropa cedida que combate

**Solo al dueño**, en **todo** combate de una escuadra cedida, esté donde esté (guarnición de plaza, pueblo, aldea o avanzada, o escolta de caravana).

- Hecho nuevo `escuadra.combatio` al canal del héroe dueño: escuadra, tropa, dónde, combate o batalla, si ganó su bando, bajas, experiencia ganada y si quedó aniquilada.
- Sale en todos los caminos: asedio, saqueo de pueblo, ataque a avanzada, asalto y acoso de caravana con números, y al aplicar una batalla de Unity.
- El dueño recibe **el informe de la batalla entera**, como quien combatió.
- Cliente: una entrada en la actividad que abre ese informe.
- Foto: a confirmar al implementar (solo si el informe del dueño tiene que guardarse).

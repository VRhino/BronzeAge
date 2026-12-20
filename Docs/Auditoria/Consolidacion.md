# Consolidación antes de la fase 4

[Acuerdos](Decisiones.md) · [Criba](Criba_de_Casos.md) · [Plan R34](Plan_de_Pruebas.md) · [Resultado de fase 4](Resultados/fase4/)

Puntos 1, 2, 3, 5 y 7 aprobados. Punto 4 clasificado como extremo tras la prueba real. Punto 6 aplazado por decisión de diseño. Implementación de cambios pendiente. Ver [acuerdos R34](Decisiones.md).

## 1. Reasignación de caravanas · LOCAL-02, COM-01 y COM-02

En el mundo acordado, un trueque reemplazó 30 de cobre por 10 de trigo. En otro envío se aceptaron 530 unidades para una capacidad de 500. La descarga parcial en casa ya existe en [caravana.rs](../../crates/comercio/src/caravana.rs).

**Aprobado.** El reparto automático omite carros con carga residual. En manual se informa del contenido y se ofrece descargar en casa antes de preparar el nuevo envío. Si de 30 solo caben 12, los 18 restantes siguen a bordo y la caravana queda fuera de nuevos encargos hasta vaciarla. Sin tocar una carga intencional de otra misión. Se sacrifica disponibilidad de flota para preservar propiedad y cantidades.

### Desechar recursos · aprobado para el bloque de comercio de fase 5 (R36)

Hoy existe desechar_sobrante en paradas de encargos. Falta una orden general para liberar capacidad en cualquier ubicación, tanto en las caravanas como en el carro del héroe. Interfaz prevista: elegir recurso, cantidad o todo ese recurso, ver la cantidad que se destruirá y confirmar. Sin compensación ni aviso global. La operación no destruye el vehículo ni debe descontar dos veces al reintentar.

Validar en el servidor quién controla la carga. El carro personal puede estar en el héroe o en la columna. Para carga común exigir al líder autorizado. Bloquear durante batalla activa. Probar en casa, en campo, en marcha y aparcada, con y sin espacio en almacén. No alterar resultados de una batalla ya iniciada ni dar por entregados bienes desechados. La regla de [flota](../../crates/nucleo/src/nucleo/flota.rs#L321) permite que una caravana aparcada vacía vuelva al instante. Probar si al vaciarla se podría trasladar también una escolta. No se ha demostrado tal traslado. No cambiar las reglas de movimiento como efecto lateral de esta orden.

## 2. Cancelación en origen · COM-07

[La prueba con hueco parcial](../../crates/comercio/tests/flujo.rs) prepara 10 de trigo y después solo caben 3 de vuelta. Hoy se pierden 7 al cancelar. En tránsito se rechaza la cancelación.

**Aprobado.** Cancelar la preparación, devolver los 3 y dejar los 7 a bordo bajo el criterio del punto 1. Cancelar dos veces no debe duplicar el reintegro. Sigue vigente la pérdida de excedentes en la entrega final de un trueque. Aquí la mercancía sigue en el vehículo de origen.

## 3. Restos y capacidad · LOCAL-03, ASE-05 y ASE-06

La plaza tiene 9,75 y su capacidad baja de 10 a 7. El recorte actual pierde 2,75. Al recibir una unidad con 9,5 de 10 almacenadas se pierde 0,5.

**Aprobado.** Conservar toda fracción que quepa y eliminar únicamente lo que supere el máximo, sin generar avisos de pérdida. Al recuperar capacidad no reaparece el excedente. Evita un segundo inventario invisible. No afecta al saldo pendiente de descarga de un carro.

## 4. Saltos de exploración · VIS-02 y VIS-03

El salto sintético de 40 u sin tiempo transcurrido marca 9 de 9 celdas, incluido el centro. No se demostró que esa distancia se dé jugando. En un desplazamiento instantáneo no se ha recorrido una ruta observable.

**Resultado de R33.** Los [40 u](../../crates/vision/tests/auditoria.rs#L71) proceden de dos vértices artificiales en t=250 ms. En la [orden real](../../crates/nucleo/src/nucleo/salidas.rs#L705), VolverABase hace entrar al héroe en su residencia y retira la columna personal ordinaria. No añade una marcha entre los dos puntos. La [prueba del rodeo](../../crates/nucleo/tests/entrar.rs) verifica que una recta de más de 40 u descubriría terreno y que al volver en el mismo instante la máscara de facción queda idéntica. Mantener el salto sintético como extremo salvo que se encuentre una orden que produzca ese plan. Los recortes de marchas reales siguen separados.

Casos comprobados por lectura: reconectar restaura el punto de salida (columnas.rs), perder plaza reasigna residencia y deja al residente en el lugar de la ruina (heroes.rs), el mercenario libre busca camino a su campamento (contratos/aparicion.rs). La caravana vacía aparcada dispone de un retorno instantáneo específico. No se encontró otra orden voluntaria de largo alcance del héroe en los caminos revisados.

## 5. Experiencia de facción por trueque · COM-04 y COM-05

[Comercio §4.6](../Mechanics/Comercio_Caravanas.md) concede una cantidad fija a ambos lados por cumplir un trueque entre facciones. Si llegan 60 de cobre y el almacén está lleno, el acuerdo y la reputación cuentan, el excedente se pierde y ese cobre no aporta comisión ni progreso del Camino Real según COM-R2.

**Aprobado.** Mantener la experiencia fija una sola vez por acuerdo cumplido entre facciones distintas, incluso si al llegar ya no cabe el envío. El remitente no controla el almacén ajeno. Esto permite ganar experiencia aunque se desperdicie la carga. Comprobar que entregas parciales, reintentos y comercio interno no multipliquen el premio.

## 6. Deuda de diseño tras los cambios del motor · Carros capturados sin plaza · D-233, cruce con OBJ-06

[enganchar_robadas](../../crates/nucleo/src/nucleo/batallas.rs) necesita una plaza propia como origen. Si la facción vencedora carece de ella, desaparecen los carros y su carga. Es una ruta distinta de los objetos personales que no caben en un inventario. Falta reproducir el recorrido completo en partida.

**Aplazamiento aprobado.** Fuera de las correcciones actuales. Retomar tras los cambios del motor y antes de ampliar la logística de las facciones sin plazas. El diseño siguiente es una alternativa por evaluar. El [combate numérico directo](../../crates/nucleo/src/nucleo/combates.rs#L549) entrega carga hasta donde cabe y no crea una caravana capturada. La [resolución por objetivos](../../crates/nucleo/src/nucleo/batallas.rs#L1922) puede transferir carros y carga. Incluye la [simulación numérica del relé](../../crates/lanzador/src/rele.rs#L167) cuando se usa ese circuito. No equiparar toda resolución numérica con la directa.

La residencia es del héroe y una facción puede usar distintos campamentos. El [origen comercial](../../crates/comercio/src/caravana.rs#L160) exige una plaza. El [fondo de refundación](../../crates/nucleo/src/nucleo/fundacion.rs#L93) sí distingue campamento y facción. Para una primera versión propongo mantener los carros capturados adjuntos al ejército donde se ganaron y permitir depositarlos al llegar físicamente a un campamento habilitado. Separar custodia de botín y flota comercial. Decidir qué pasa si no queda ejército, quién retira los carros, cómo se conservan al reiniciar y cómo se incorporan a la flota al refundar. Antes de darlo por resuelto, probar con y sin ejército superviviente, reinicio y refundación en ambos modos de resolución. Verificar una sola transferencia de cada carro y su carga y ausencia de transporte instantáneo. La alternativa concreta sigue sin aprobar y falta reproducir la captura sin plazas de extremo a extremo.

## 7. Arranque con relieve · SVC-04, D-249

[Servicio](../../crates/servicio/src/lib.rs) trata una lectura fallida como ausencia. El relieve fino aporta alturas al cliente 3D y al recorte de batalla. El paquete puede ser opcional.

**Aprobado.** Registrar si la partida se creó con relieve y su identificador. Si lo esperaba, exigir que esté presente, legible y validado antes de abrir la partida. Si nació sin él, permitir el arranque en esas condiciones. Para partidas antiguas sin constancia, advertir y pedir al operador que confirme la configuración antes de fijarla. El bloqueo sacrifica disponibilidad para conservar el mismo terreno.

## Trabajo de verificación

- Mantener separados los controles de comportamiento y las pruebas de aceptación. En LAN y SVC hay pruebas verdes que reproducen defectos. Añadir la expectativa aprobada y comprobar el fallo anterior antes de corregir. No borrar pruebas por color.
- Conservar el caso extremo NUC-18 como evidencia, fuera de las correcciones mientras no sea alcanzable por el servidor. Los 22 casos de Núcleo en observación necesitan medición o reproducción. Las filas antiguas que mezclan inspección y pruebas verdes requieren revisión por caso.
- Las selecciones de R31 se solapan. Consultar el plan vivo para la medición global de fase 4.
- D-001 a D-221 siguen sin texto individual en el inventario histórico. No se han inferido decisiones para esos números. La tabla siguiente orienta la revisión de los 67 temas con texto. Una regla vigente o una comprobación técnica no equivale a aprobación de un cambio.

## Correspondencia con el inventario histórico

| Referencias | Tratamiento en la consolidación |
|---|---|
| D-222 a D-224 | Conservar el criterio documentado de evitar huecos de crónica y no continuar escribiendo tras perder el registro. NUC-R2 exige comunicar el fallo de guardado. Comprobar la propagación hasta el operador. |
| D-225 a D-228 | Medir coste de réplicas y contrastar huellas, versiones interiores y reconstrucción. El acuerdo de aislar al repartidor no fija frecuencias ni formato. |
| D-229 a D-231 | Versión futura conforme a contrato, referencias de duplicados aprobadas en NUC-R2 e importación al comprar documentada en Mechanics. |
| D-232 | NUC-26 en observación. Demostrar con equipo obtenido jugando antes de decidir el destino de armaduras. |
| D-233 | Deuda de diseño posterior a los cambios del motor. Punto 6. |
| D-234 a D-246 | Conservar reglas actuales mientras se verifican saqueo, hitos por empate, aparición, escolta, inspección, precios, nombres e incorporación. Medir caducidad y verificar formato de carros. No se aprueban cambios de equilibrio por inspección. |
| D-247 y D-248 | Preservar identidad al recuperar. Comprobar por separado migración de partidas antiguas que carecen de identidad verificable. |
| D-249 | Aprobado en el punto 7. |
| D-250 a D-254 | Propuestas SVC-R1. Evitar elección ambigua de mundo y coordinar respaldos. Verificar sincronización, configuración y códigos temporales. |
| D-255 a D-260 | Validar procesos, revisiones, reenvíos, acuses, recuperación y vencimientos contra LAN-R2. No depender del orden para aceptar resultados tardíos. |
| D-261 a D-264 | LAN-R2 resuelve modo numérico, caída antes o durante el combate y porcentajes. |
| D-265 a D-269 | Verificar empates con reglas válidas, participantes, rechazos, reintentos y duración. El 5/25 no autoriza victoria por datos ausentes. |
| D-270 a D-274 | Herramientas, márgenes y cobertura. Revisar evidencia de informe y determinismo antes de simplificar. |
| D-275 y D-276 | Exigir el mundo acordado para dar cobertura real y mantener el análisis de la corrida actual conforme a BCH. |
| D-277 a D-286 | Identificar las simplificaciones de los escenarios batch y separar resultados sintéticos de partidas normales. |
| D-287 y D-288 | BCH-11 resuelve el código de salida. Conservar evidencia diagnóstica útil antes de limpiar temporales. |

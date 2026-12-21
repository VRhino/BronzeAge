# Revisión de PR desde R43

Aplicar al preparar cada PR de fase 5 y 6. Copiar el bloque breve en la descripción de GitHub. Si algo no aplica, indicar el motivo. Los enlaces a la auditoría deben apuntar a la rama auditoria/pruebas. El registro histórico se mantiene fuera de main.

## Antes de cambiar código

- Revisar la integración anterior, la criba, los acuerdos y las filas del [inventario](Deuda_Tecnica_Fase_6.md) relacionadas con el comportamiento. Registrar base y casos.
- Buscar por comportamiento, además del nombre. Revisar pruebas, funciones, tipos, reglas y consumidores en otros crates. Comparar unidades, errores, permisos, dependencias, redondeo y orden.
- Reproducir el fallo y conservar un control positivo. Si solo se refactoriza, fijar los resultados válidos antes de tocar nada.
- Reutilizar la lógica existente cuando exprese la misma regla. Si hay dos propietarios posibles, justificar la elección. Restringir la simplificación al recorrido afectado. Abrir una fila de deuda para lo demás.

## Antes de abrir y después de integrar

- Revisar el diff con las [reglas de la casa](Criba_de_Casos.md). Buscar código sin consumidores, nuevas copias, ramas inalcanzables y comentarios narrativos. No cambiar formato ni limpiar zonas vecinas.
- Actualizar la documentación funcional, versiones y pruebas que correspondan. Separar cambios editoriales, refactorización y reglas. Registrar limitaciones, mediciones y decisiones de conservación.
- Ejecutar pruebas dirigidas y la suite del plan con el mundo acordado. Para cambios de rendimiento, mismo escenario antes y después. Para comentarios comprobar además ejemplos y documentación afectada. Registrar lo que no se pudo comprobar.
- Tras la revisión independiente comprobar el diff final, actualizar las filas afectadas y enlazar la evidencia de cierre. No marcar una deuda resuelta solo porque la PR se fusionó.

## Bloque para copiar

```md
### Reutilización y deuda técnica
- /ponytail-review pasado y hallazgos resueltos o justificados
- Versión de cada crate tocado (y contrato si cambia proto/)
- Comentarios añadidos: ninguno salvo `shortcut:` con límite y condición de retirada
- Casos y base de comparación
- Funciones y pruebas existentes revisadas, con rutas
- Qué se reutilizó, simplificó o conservó y por qué
- Deuda pendiente con ID, motivo y condición de cierre
- Comentarios o decisiones trasladadas y destino
- Verificación, diferencias frente a la base y alcance no probado
```

## Primera aplicación preparada · bloque 5

| Casos | Revisar antes de implementar | Control que conservar |
|---|---|---|
| MUN-02 y RUT-10 | D02. Comparar Mundo::transitable_en, la rejilla de rutas y nucleo/zonas.rs. Buscar dónde se conoce el ancho físico. | Un punto en x = 2667,5 queda fuera de un mundo de ancho 2667. Probar también el último punto interior y los vados. |
| RUT-01, 04 y 05 | D01, D02, M02 y DT-08. Revisar predicados geométricos, consultas espaciales y límites de búsqueda. No mezclar la clave de caminos salvo que intervenga. | Esquina cerrada entre muestras, quinto candidato conectado y primer cruce con ambos extremos fuera. |
| MIL-03 | D04. Comparar el resultado del repostaje militar con el consumidor de avance y avisos en núcleo. | Transferencia cero sin progreso falso y transferencia positiva contabilizada una vez. |
| POL-01 | D04. Revisar la retirada de cargos y los consumidores de salida y despido. | Proteger la embajada del rey cuando sale un tercero. Probar la salida del titular por separado. |

La tabla prepara la búsqueda y las pruebas. No implica que esos casos ya estén corregidos.

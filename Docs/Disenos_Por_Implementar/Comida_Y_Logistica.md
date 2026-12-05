# Food & Logistics System v2.1 — Especificación para revisión e implementación

**Estado:** diseño consolidado para revisión técnica previa a implementación. Las constantes nuevas son candidatos de balance para pruebas, no resultados verificados en ejecución.

**Baseline:** motor Rust, main `3b600e7`, núcleo 0.75.0, según auditoría del 05-12-2026 y revisión posterior de v1.0. Este documento sustituye íntegramente a `Food_Logistics_System_v1.md` y a la v2.0. Si existe conflicto con una propuesta anterior, prevalece v2.1; si existe conflicto con el código no previsto aquí, documentarlo antes de alterar otras reglas.

## 0. Cambios de v2.1 respecto a v2.0

Decisiones del usuario del 05-12-2026 tras la revisión de v2.0 contra el motor. Lo marcado **[v2.1]** en el texto es nuevo.

1. **Enfriamiento de 24 h al cambiar de política alimentaria** (§6): impide alternar Racionamiento y Normal para ahorrar comida sin perder nutrición (−0,02/min frente a +0,25/min).
2. **Cobertura calculada con cantidades exactas, restos incluidos, sobre la ventana de 15 min** (§5 y §7): en poblaciones pequeñas el redondeo por minuto sacaba a Austeridad y Racionamiento de su estado (23 habitantes al 65 % daban 64,8 %).
3. **Víveres de campaña ÷10** (§5.1): la campaña dura lo mismo y cuesta diez veces menos trigo. Los víveres dejan de estar fuera de alcance.
4. **Hallazgo del motor:** la ración por soldado es **una sola constante** para guarnición y columnas (`MILITAR.racionPorSoldadoPorMinuto`). Cambiarla a 0,015 ya afecta a las columnas; la decisión 3 completa el ajuste.
5. **Segunda ronda:** se retira el cargo de Sacerdote con sus políticas (§6.1) y se cierran los detalles de §18.

## 1. Objetivo y alcance

Convertir la alimentación en una mecánica de supervivencia, prosperidad y logística estratégica. Dar margen de reacción en un mundo persistente sin impedir que los jugadores recluten y repongan tropas. Calibrar N1–N4; N5 mantiene crecimiento abierto hasta 40.000 habitantes, sin objetivo de autosuficiencia a máxima ocupación.

- Reescalar alimentación tomando ÷10 como referencia, con excepciones deliberadas para ganadería, cultivos comerciales y transformación.
- Mantener la saciedad, clases sociales, viviendas, palacios, cupos rurales, flotas, animales, rutas comerciales y almacenamiento existentes.
- Implementar estados alimentarios, nutrición acumulada, mortalidad, crecimiento, cuatro políticas alimentarias y acarreo por volumen o tiempo.
- **[v2.1]** Reescalar ÷10 todo el consumo militar de trigo: ración por soldado (guarnición y columnas, misma constante), consumo por participante y capacidad de víveres del héroe (§5.1). No cambiar el resto del sistema de campaña (moral, deserción, repostaje, marcha forzada, factores en marcha y estacionado).
- No reescalar industria, madera, minerales, piel, costes generales, mantenimiento ni tiempos de construcción. Sí aplicar los modificadores de productividad no alimentaria y recaudación definidos expresamente aquí.
- No introducir emigración, inventarios por clase, desnutrición adicional, edificios, recursos ni vehículos nuevos.
- No rediseñar todavía el panel visual; exponer el contrato de datos y preservar la interfaz funcional.
- No implementar migraciones de partidas ni compatibilidad retroactiva de saves. Se pueden crear partidas nuevas tantas veces como sea necesario. Guardado/carga dentro de una partida de la nueva versión debe funcionar normalmente.

## 2. Baseline demográfico y logístico

Ciclo económico: 1 minuto de mundo. Fundación: 20 campesinos, 3 viviendas, 1 granja y centro urbano. Cada vivienda proporciona simultáneamente 15 plazas campesinas y 10 artesanales. Artesanos requieren taller habilitante; nobleza requiere palacio activo y al menos tres ciudadanos. Palacio único, capacidad 80/240/400 según nivel.

| Plaza | Viviendas máx. | Campesinos | Artesanos efectivos | Nobles | Capacidad efectiva | Cupo rural compartido |
|---|---:|---:|---:|---:|---:|---:|
| 1 | 29 | 435 | 0 | 0 | 435 | 2 |
| 2 | 82 | 1230 | 820 | 80 | 2130 | 3 |
| 3 | 162 | 2430 | 1620 | 240 | 4290 | 4 |
| 4 | 322 | 4830 | 3220 | 400 | 8450 | 5 |
| 5 | 2667 | según capacidad | según capacidad | 400 | 40000 (techo global) | 6 |

Conservar requisitos de ascenso, techos del motor y reglas residenciales. Los pueblos y aldeas alcanzan nivel 3. Conservar requisitos de desbloqueo reales del motor (los documentos difieren sobre ascenso de aldeas). Cinco pueblos: piedra, hierro, cobre, estaño, oro. Seis aldeas: trigo, cebada, vid, sésamo, olivo, ganado.

## 3. Constantes de balance

| Parámetro | Baseline | v2.0 |
|---|---:|---:|
| Consumo civil por habitante/min | 0.1 | 0.01 |
| Acompañamiento por bien y habitante/min | 0.002 | 0.0002 |
| Ración por soldado/min (guarnición y columnas) **[v2.1]** | 0.15 | 0.015 |
| Consumo por participante de columna/min **[v2.1]** | 0.5 | 0.05 |
| Capacidad de víveres por héroe **[v2.1]** | 350 | 35 |
| Carro del jugador en columna | 500 | 500 (sin cambio) |
| Granja de trigo/min antes de factores | 80 | 8 |
| Granja cebada/vid/min | 80 | 2 |
| Granja sésamo/olivo/min | 80 | 1 |
| Carne por sacrificio | 240 | 60 |
| Leche por cabeza/hora | 12 | 6 |
| Piel por sacrificio | 60 | 60 (sin cambio) |
| Crecimiento campesino/min | 0.12 | 0.024 |
| Crecimiento artesanal/min | 0.15 | 0.03 |
| Crecimiento noble/min | 0.01 | 0.002 |
| Mortalidad campesino/artesano/min | 0.05 | 0.0005 |
| Mortalidad noble/min | 0.01 | 0.0001 |
| Ventana de cobertura | — | 15 min |
| Umbral de recuperación demográfica | 100 tras tocar cero | 40 (amarillo) |
| Acarreo máximo de espera | — | 30 min |
| Tolerancia clasificación de cobertura | — | 0.001 (0.1 puntos porcentuales) |
| Enfriamiento al cambiar de política alimentaria **[v2.1]** | — | 1440 min (24 h) |
| Bonanza: objetivo | — | 1.10 |
| Bonanza: multiplicador demográfico | — | 1.25 |
| Austeridad: multiplicador fiscal | — | 0.90 |

## 4. Producción y transformación

### 4.1. Agricultura

Mantener fertilidad, mano de obra, edictos y tecnologías existentes. Producción = número de granjas × tasa del cultivo × fertilidad × ratio de mano de obra × modificadores aplicables. Granja interna única de trigo: 8/min antes de factores. Aldeas con 2/4/6 granjas.

| Cultivo | Base/granja/min | N1 | N2 | N3 |
|---|---:|---:|---:|---:|
| Trigo | 8 | 16 | 32 | 48 |
| Cebada | 2 | 4 | 8 | 12 |
| Vid (uva) | 2 | 4 | 8 | 12 |
| Sésamo | 1 | 2 | 4 | 6 |
| Olivo (aceituna) | 1 | 2 | 4 | 6 |

Valores con fertilidad 100%, mano de obra completa, sin políticas. A fertilidad 75%, trigo N1/N2/N3 = 12/24/36; cebada/vid = 3/6/9; sésamo/olivo = 1.5/3/4.5. No convertir redondeos de interfaz en reglas del motor.

### 4.2. Ganadería

Conservar 1/2/4 corrales, pie de cría 20 por corral, tope 40, crecimiento 15%/hora, trabajadores, sacrificio discreto y lógica de rebaño. Solo cambiar carne por cabeza a 60 y leche por cabeza/hora a 6. Piel intacta.

| Nivel | Carne/min | Leche/min | Piel/min | Queso potencial/min | Carga total cruda/min |
|---|---:|---:|---:|---:|---:|
| 1 | 3 | 2 | 3 | 1 | 8 |
| 2 | 6 | 4 | 6 | 2 | 16 |
| 3 | 12 | 8 | 12 | 4 | 32 |

Medias nominales en régimen estable, no cuotas constantes. Una ganadera N3 llena un carro en unos 15.6 min de producción media. A fertilidad 75%, una aldea de trigo N3 genera 36 alimentos/min; una ganadera N3 genera 12 carne + 4 queso potencial/min y 12 piel/min. La ganadería aporta variedad y materias industriales, pero no sustituye al trigo como fuente principal de volumen.

### 4.3. Transformación

| Receta | Entrada/min | Salida/min |
|---|---|---|
| Molino | 2 trigo | 4 harina |
| Molino con buey | 4 trigo | 8 harina |
| Horno | 4 harina | 4 pan |
| Quesera | 8 leche | 4 queso |
| Bodega vino | 2 uva | 1 vino |
| Bodega cerveza | 2 cebada | 1 cerveza |
| Prensa oliva | 2 aceitunas | 1 aceite de oliva |
| Prensa sésamo | 2 sésamo | 1 aceite de sésamo |

Conservar proporciones de recetas, costes, trabajadores, desbloqueos, reservas de insumos y límites. No consumir insumos para producción que no cabe. Un molino normal abastece un horno; con buey, dos. Una ganadera N3 abastece nominalmente una quesera. No alterar recetas industriales.

## 5. Consumo civil y saciedad

Mantener el reparto actual: trigo, carne, pan y queso son básicos, repartidos a partes iguales entre candidatos; faltantes los cubren los demás básicos. Vino, cerveza y aceites tienen ración de acompañamiento pequeña. Mantener pausa individual. Leche no se consume directamente. Todas las clases comen del mismo almacén y tienen la misma tasa base.

| Bien | Aporte S | Modificador demográfico a cobertura completa |
|---|---:|---|
| Trigo | 0 | ninguno |
| Carne | 0.15 | todas ×1.2 |
| Pan | 0.15 | campesinos ×2 |
| Queso | 0.15 | artesanos ×1.5 |
| Cerveza | 0.30 | nobles ×1.25 |
| Vino | 0.30 | nobles ×1.5 |
| Aceite sésamo | 0.50 | nobles ×1.25 |
| Aceite oliva | 0.50 | nobles ×1.5 |

```text
S = 1 + sum(aporte_bien * cobertura_bien)      # máximo 3.05
N = población * 0.01 / S                      # necesidad normal de referencia
T = N * factor_política                        # objetivo de distribución
acompañamiento_objetivo = población * 0.0002 * factor_política / S
C_instantánea = clamp(consumo_civil_real / N, 0, 1.10)
```

Restar acompañamientos realmente consumidos del objetivo total antes del reparto básico. Conservar cobertura parcial y modificadores por bien `1 + (M−1) × cobertura`, multiplicativos entre bienes. No añadir umbral mínimo artificial de consumo. Resolver saciedad y reparto de forma coherente (punto fijo actual, máximo 8 vueltas como baseline); verificar convergencia, no descontar inventario durante iteraciones tentativas. Utilizar necesidad del mismo resultado final que determina consumo y cobertura. La política no debe generar saciedad artificial por reducir raciones: mantener cobertura por bien acotada a 1 y comprobar que con disponibilidad equivalente no se obtienen bonificaciones espurias. La cobertura general siempre se calcula respecto a N, nunca T. Si no converge, registrar diagnóstico y garantizar conservación; no ocultar déficit material con tolerancia.

La tolerancia de 0.001 se aplica a comparaciones de estado, no a inventarios ni a creación de comida. Ejemplo: 99.98% cuenta como alimentación completa; 64.98% como moderada. Usar una única función de comparación para evitar contradicciones. Probar poblaciones pequeñas y milésimas; si la cuantización supera la tolerancia, revisar el cálculo coherente y restos antes de ampliar el margen.

**[v2.1] Cobertura con cantidades exactas.** El motor guarda cada recurso como unidades enteras más un resto oculto en milésimas. Los pares (consumido, necesidad) de cada minuto se anotan con el consumo **exacto** (lo que sale del almacén contando el resto), no con las unidades enteras que cambian de mano ese minuto. La cobertura instantánea y la media se calculan sobre esas cantidades exactas; la media, como suma de la ventana entre suma de la ventana. Además, el objetivo de la política `T` se **redondea hacia arriba** a la milésima, para que la cuantización nunca deje el consumo por debajo de la ración elegida. Queda un error residual de hasta media milésima por minuto, que solo supera la tolerancia de 0,001 por debajo de unos 50 habitantes y que la suma de 15 minutos reduce. La tolerancia se conserva como salvaguarda, no como mecanismo principal. Si con poblaciones mínimas aún se cruza una frontera, documentar el caso antes de tocar umbrales.

### 5.1. Consumo militar **[v2.1]**

En el motor la ración es una sola regla para guarnición y columnas:

```text
ritmo columna/min = (soldados × ración_por_soldado + participantes × consumo_por_participante)
                    × factor_en_marcha (0.25) × [factor_estacionado 0.1 si está parada] × [2 en marcha forzada]
guarnición/min    = soldados × ración_por_soldado ÷ saciedad de su plaza   (factor 1)
```

- `racionPorSoldadoPorMinuto`: 0.15 → **0.015**. Afecta a guarnición y columnas a la vez.
- `consumoPorParticipante`: 0.5 → **0.05**.
- `capacidadViveresPorHeroe`: 350 → **35**. El bono de tecnología ×1,5 sigue (52,5).
- Con los tres cambios, **la autonomía de una columna en minutos es idéntica a la actual** y reponerla cuesta diez veces menos trigo. Referencia del motor: tropa prestada completa más héroe ≈ 0,33/min en marcha (antes 3,3).
- No cambian: factores de marcha, estacionado y marcha forzada; moral y deserción; reglas de repostaje y su factor en zona (1,25); víveres solo en trigo; carro del jugador (500, es carga general).
- Guarnición: mantener reparto, prioridad (come después de la población) y saciedad de su plaza. No incluir consumo militar en el numerador de la cobertura civil. Medir la competencia por inventarios.
- Los víveres se guardan hoy en enteros en héroes y columnas: verificar que 35 de tope y ritmos de centésimas no dejan a un héroe solo sin poder cargar o consumiendo cero.

## 6. Políticas alimentarias permanentes

Selector independiente por asentamiento, una política activa, Normal por defecto. Gobernador/Tesorero con permisos existentes. No ocupa huecos del Sacerdote ni caduca.

**[v2.1] Enfriamiento.** Tras cada cambio de política alimentaria, la plaza no puede volver a cambiarla durante **24 h de mundo (1440 min)**. La orden dentro del plazo se rechaza con un motivo propio e indica cuándo se podrá. El instante del último cambio se guarda en la partida y va en el contrato (`policyChangeAvailableAt`). Una plaza recién fundada nace en Normal **sin** enfriamiento: su primer cambio es libre. Con 24 h, alternar ya no compensa: un día en Racionamiento baja 28,8 de nutrición y la obligación de quedarse un día entero en la política siguiente elimina el ciclo de 13 h + 1 h. Retirar la política temporal de Racionamiento y, con ella, el cargo de Sacerdote entero (§6.1). Sin automatización adicional en esta versión.

| Política | Ración | Crecimiento con suministro objetivo | Nutrición | Fiscalidad adicional |
|---|---:|---:|---|---:|
| Bonanza | 110% | ×1.25 | recuperación normal | ×1 |
| Normal | 100% | ×1 | recuperación normal | ×1 |
| Austeridad | 85% | ×0.5 | estable | ×0.90 |
| Racionamiento | 65% | ×0 | deterioro lento | ×1 |

Consecuencias alimentarias derivadas del suministro efectivo, no solo del selector. Bonanza es una política, no un sexto estado: concede el bonus completo exclusivamente si está activa y la cobertura instantánea y media alcanzan 110% dentro de tolerancia. Sin excedente completo, no hay bonus (sustituye el bonus proporcional de v1.0). No acelera recuperación nutricional ni supera saciedad máxima. Al cambiar política, retirar inmediatamente bonus Bonanza y penalización fiscal propia de Austeridad cuando corresponda. La penalización fiscal se aplica durante toda Austeridad, independientemente de ocupación o suministro.

### 6.1. Retirada del cargo de Sacerdote **[v2.1]**

Decisión del usuario: el Sacerdote desaparece como cargo de plaza, con sus dos políticas. Racionamiento pasa al selector alimentario y Culto a la Fertilidad (nobleza ×1,5) se elimina sin sustituto: el crecimiento por dieta y Bonanza cubren esa función. Consecuencias que la implementación debe recoger, verificadas en el motor:

- **Aedas:** hoy dirigen las épicas el Rey de la Facción dueña, el Gobernador o el Sacerdote de la plaza. Quedan el Rey y el Gobernador.
- **Catálogo de políticas:** de 16 a 14; desaparecen el hueco del Sacerdote y el factor `factorCrecimientoNobleza`.
- **Cargos de plaza:** de 6 a 5 (Gobernador, Tesorero, General, Maestro de Obras, Maestro de Caravanas). Afecta a designación y cese, permisos, misiones recurrentes ligadas a cargos, foto de la partida y contrato (`sacerdote_id`).
- **Fuera del motor:** el cliente TS, Conquest, BotsBrain y el panel de administración pueden mostrar o usar el cargo (sin revisar todavía); se adaptan en sus propias tandas. El simulador por lotes del motor sí nombra hoy un Sacerdote.
- Sin código muerto: no dejar el cargo como reserva sin uso.

## 7. Estado alimentario y nutrición acumulada

Un único medidor acumulativo de nutrición [0,100], inicialmente 100. No crear bienestar ni desnutrición separados. Guardar 15 pares por minuto (consumido civil, necesidad normal). Cobertura media = suma consumido / suma necesidad. Inicializar fundación con historial equivalente a cobertura 100%; no reiniciar al cambiar política ni al cargar una partida de v2. Si no hay población, no consumir ni deteriorar nutrición por alimentación; reiniciar historial neutro al repoblar, sin borrar nutrición ni bloqueo de recuperación existente de forma artificial.

| Estado | Cobertura media nominal | Nutrición/min | Multiplicador crecimiento |
|---|---|---:|---:|
| Bien alimentada (verde) | ≥100% | +0.25 | ×1 |
| Escasez leve (oliva) | ≥85%, <100% | 0 | ×0.5 |
| Escasez moderada (amarillo) | ≥65%, <85% | −0.02 | ×0 |
| Escasez grave (naranja) | ≥35%, <65% | −0.06 | ×0 |
| Hambruna (rojo) | <35% | −0.14 | ×0 |

Aplicar tolerancia de comparación del §5. Limitar nutrición a [0,100]. Hambruna sostenida desde 100: 715 ciclos completos a −0.14/min hasta alcanzar cero, más transición inicial del promedio; aproximación continua 714.29 min. Recuperación desde cero: 400 ciclos a +0.25/min, más transición si corresponde. No aplicar penalización de talleres basada directamente en estado alimentario: se sustituye por nutrición acumulada (§8).

## 8. Consecuencias económicas por nutrición

| Nutrición acumulada | Estado físico | Producción no alimentaria | Recaudación |
|---|---|---:|---:|
| [80,100] | Saludable | ×1 | ×1 |
| [60,80) | Debilitada | ×0.95 | ×0.95 |
| [40,60) | Desnutrida (amarillo) | ×0.90 | ×0.90 |
| [20,40) | Muy debilitada | ×0.85 | ×0.80 |
| [0,20) | Crítica | ×0.75 | ×0.65 |

Aplicar el multiplicador a la producción efectiva de talleres no alimentarios, preservando proporciones de recetas y consumo proporcional de insumos. No penalizar directamente granja, aldeas, ganadería, pueblos extractores ni transformación de alimentos. No cambiar costes de mantenimiento ni reglas de degradación por mantenimiento. No degradar nivel por pérdida de población alimentaria.

Recaudación efectiva = recaudación según reglas existentes × factor nutrición × factor fiscal Austeridad (0.90 si activa, 1 en otro caso). Ejemplo: nutrición 10 en Austeridad = 58.5% de recaudación base. No aplicar dos veces estos factores. El objetivo es que Racionamiento y Austeridad permanentes tengan un coste incluso en ciudades llenas; no se garantiza que nunca sean económicamente óptimas. Validar estrategias en ciudades productoras, comerciales y militares, incluidos casos con baja recaudación o industria.

## 9. Mortalidad y recuperación demográfica

### 9.1. Mortalidad

Activar únicamente cuando coincidan nutrición == 0, estado medio Hambruna y cobertura instantánea inferior al umbral 35% (misma comparación tolerante que clasificación). Detener en el mismo ciclo al recuperar cobertura instantánea suficiente, aunque el promedio siga en Hambruna. Tasas por minuto: campesinos/artesanos 0.0005, nobleza 0.0001. Conservar restos fraccionarios; no forzar muerte mínima ni población negativa. 24 h de mortalidad continua dejan aproximadamente 48.67% de campesinos/artesanos, si no hay otros cambios.

### 9.2. Recuperación tras nutrición cero

Sustituir el bloqueo histórico hasta nutrición 100 por un umbral de recuperación de **40/100 de nutrición acumulada**, inicio del tramo amarillo del §8. Este umbral interpreta la decisión del usuario de no permitir crecimiento desde cero; no confundirlo con el 65% de cobertura del estado amarillo alimentario.

```text
si nutrición llega a 0: recuperación_pendiente = true
si recuperación_pendiente y nutrición >= 40: recuperación_pendiente = false
si recuperación_pendiente: crecimiento = 0
si no: aplicar fórmula demográfica normal modificada
```

El bloqueo se mantiene incluso con suministro completo hasta alcanzar 40. Desde cero, requiere 160 ciclos de recuperación efectiva (+0.25/min), aproximadamente 2h40m, más transición del promedio. Después, crecimiento progresivo mediante factor de nutrición existente (0.52 al llegar a 40). No exigir 100 ni crear un bloqueo nuevo cada vez que se baja de 40 sin haber tocado cero; si vuelve a tocar cero, reactivar. Guardar el indicador en la partida. Respetar bloqueo y estado alimentario también en primera entrada de artesanos/nobles; conservar condiciones de habilitación existentes. No cambiar reglas de recolonización de una clase a cero si no están definidas: registrar comportamiento y comprobar posibilidad de recuperación.

### 9.3. Fórmula

```text
crecimiento_clase = población_clase * tasa_nueva
  * (0.2 + 0.8 * nutrición/100)
  * espacio_residencial * felicidad * modificadores_bienes
  * multiplicador_estado * bonus_bonanza
```

Aplicar solo si no existe bloqueo de recuperación. Conservar techos, redondeo y modificadores específicos de clase existentes. No introducir requisito de reservas para crecer. Reclutamiento y reposición siguen sujetos a las reglas actuales; probar varios jugadores reclutando repetidamente. No ajustar tasas de guerra sin evidencia de simulación.

## 10. Acarreo local por volumen o tiempo

Aplica a aldeas y pueblos, no a caravanas comerciales. Almacén local compartido 1000, carro actual 500. Velocidad buey y rutas intactas.

```text
sale = carro_disponible_en_origen
    && mercancía_disponible > 0
    && (mercancía_disponible >= capacidad_carro
        || minutos_desde_última_salida >= 30)
```

Primer temporizador desde disponibilidad inicial del carro. Si vence mientras está fuera, reevaluar al regresar. Nunca enviar vacío ni duplicar carro. Mantener selección de carga y descarga existentes. **Si el destino está lleno, mantener pérdida de excedente y contabilización de solvencia sobre toda la mercancía llegada**, tal como funciona hoy. No implementar regreso con excedente, espera por espacio receptor ni cambios de reglas comerciales. Verificar trazas de carga, entrega, pérdida y solvencia; la pérdida prevista no es un error de conservación.

## 11. Transporte, reservas y cantidades externas

Carros 500/800, capacidad unitaria por recurso, buey 24 u/min (×1 carga), camello 28.5 (×0.75), caballo 36 (×0.5). Preparación, carga y descarga según motor; no modificar velocidad, flotas, políticas logísticas ni rutas automáticas. Almacenes por recurso sin cambios (base 800, +600 por almacén); granero solo trigo. Verificar niveles de granero N2/N3 en código debido a discrepancias documentales.

Reescalar recompensas alimentarias y cantidades de alimentos de fundación ÷10: ejemplo recompensa 300 trigo → 30; fundación 100 trigo → 10. Revisar todas las fuentes equivalentes, no tocar recompensas de oro, equipo u otros bienes no alimentarios. Si una cantidad no es divisible por diez, usar regla de redondeo documentada compatible con el motor, sin crear recompensa cero involuntaria. Comprobar autonomía de fundación y capacidad de granja inicial.

Precios base de alimentos y requisitos de ascenso (incluidos 1000 de cada bien de lujo para N5): **auditar y evaluar, no cambiar automáticamente en esta tanda**. Presentar resultados y propuesta separada si se detecta desbalance. No cambiar costes de construcción ni valores no alimentarios.

## 12. Precisión y representación

El motor usa milésimas y restos ocultos según auditoría. Reutilizar ese sistema, no crear una segunda capa incompatible. Verificar especialmente 0.0002 por habitante/min, mortalidad 0.0001 y tasas pequeñas: representar o acumular con suficiente precisión antes de cuantizar, sin redondear a cero por habitante. Guardar restos e historial en partidas de v2. Recursos visibles y comercio en unidades enteras; no perder ni crear mercancía por redondeo. La pérdida de descarga prevista en §10 es excepción explícita y contabilizada.

Ejemplo 4.5/min: 4,5,4,5 unidades visibles en cuatro ciclos, total 18. Mostrar tasas muy bajas por hora; nutrición entera, tiempos legibles, coeficientes internos ocultos por defecto. No confundir redondeo visual con lógica.

## 13. Contrato de datos para futura interfaz

No implementar mockups definitivos ni convertir el panel en consola administrativa. Exponer mediante contrato compatible (nombres conceptuales, adaptar a código):

- `nutrition`, `nutritionBand`, `nutritionTrend`, `foodState`, `coverageInstant`, `coverageAverage`, `mortalityActive`, `recoveryPending`, `recoveryThreshold`, `policy`, `bonanzaBonusEffective`.
- `consumptionTotal`, `satietyMultiplier`, `growthMultiplier`, `nonFoodProductionMultiplier`, `taxMultiplier`; por alimento: stock, consumo, entradas, producción, pausa, tendencia y tiempo estimado de agotamiento.
- Autonomía sin ingresos y estimación con balance local cuando existan datos suficientes. Si se agota un bien y cambia saciedad, simular secuencialmente o marcar como estimación. No confundir autonomía de reservas con tiempo hasta mortalidad.

Dirección artística futura: barra superior con longitud de nutrición, color del estado alimentario e icono al extremo; legibilidad sin depender únicamente del color. Distinguir estado de suministro del tramo físico de nutrición (especialmente recuperación a partir de amarillo). Panel visual propio de juego de estrategia: iconografía e ilustraciones de alimentos y raciones, composición visual de abundancia/escasez, selector gráfico de cuatro políticas, animaciones o señales si aportan claridad; evitar radio buttons, exceso de texto y cifras. Detalle técnico opcional en tooltip. Modelado visual pendiente de fase independiente.

## 14. Referencias de calibración N1–N4

| Nivel | Población | Solo trigo/min | Cuatro básicos/min (S=1.45) | Cuota ideal por básico | Autonomía 500 trigo (min) |
|---|---:|---:|---:|---:|---:|
| 1 | 435 | 4.35 | 3.00 | 0.75 | 114.94 |
| 2 | 2130 | 21.30 | 14.69 | 3.67 | 23.47 |
| 3 | 4290 | 42.90 | 29.59 | 7.40 | 11.66 |
| 4 | 8450 | 84.50 | 58.28 | 14.57 | 5.92 |

Dieta ideal supone todos los bienes disponibles en cantidad suficiente; N1 no produce queso localmente. Una ganadera N2 cubre nominalmente 163% de cuota de carne y 54% de queso de N2; una ganadera N3 cubre 162% y 54% en N3, 82% y 27% en N4. Con trigo y otros básicos sobrantes puede seguir existiendo autosuficiencia parcial o total, pero no necesariamente variedad completa. Probar distribución real y saciedad parcial, no usar únicamente demanda ideal para concluir necesidad de importar.

Hornos y molinos normales para cuota ideal de pan: N2=1 de cada, N3=2, N4=4; queseras equivalentes 1/2/4 si hay leche. A saciedad completa S=3.05, N4 consume ~0.554/min de cada acompañamiento en Normal. Una aldea de vid N1 a fertilidad 100% produce 4 uva/min, equivalente a 2 vino/min si hay capacidad de transformación. La especialización comercial debe seguir teniendo excedentes exportables, sin trivializar la logística.

Guarnición de 300 soldados: 4.5/min antes de saciedad, frente a 45/min actuales. Una población civil de 1600 en dieta de trigo: consumo normal 16/min; Bonanza 17.6; Austeridad 13.6; Racionamiento 10.4.

## 15. Orden de implementación

1. Inspeccionar código y pruebas reales, localizar bloques de parámetros y consumidores. Referencias: `Docs/Mechanics/Economia_Construccion.md`, `Comercio_Caravanas.md`, `Heroe_Y_Tropa.md`, `crates/asentamiento/src/datos.rs`. Documentar discrepancias; no asumir que estos son todos los archivos.
2. Ajustar producción agrícola/ganadera, recetas, consumo civil y guarnición, recompensas y fundación. Verificar precisión existente.
3. Implementar selector permanente, retirar placeholder, resolver consumo/saciedad/cobertura y estados, añadir nutrición, factores económicos, mortalidad y bloqueo de recuperación.
4. Implementar acarreo por volumen/tiempo sin cambiar pérdida ni solvencia.
5. Exponer contrato de datos y mantener UI funcional. Actualizar documentación de parámetros y decisiones antiguas sustituidas (incluidas D7/D8 de recuperación y política temporal). Crear partidas nuevas para pruebas, sin migraciones.
6. Ejecutar pruebas unitarias, integración y simulaciones N1–N4; reportar resultados antes de recalibrar o implementar diseño visual.

## 16. Pruebas de aceptación obligatorias

- [ ] Consumo 1600, solo trigo: Normal 16, Bonanza 17.6, Austeridad 13.6, Racionamiento 10.4 por minuto; coberturas 100/110/85/65%. Bonanza sin excedente completo no concede bonus; con 110% instantáneo y medio sí concede ×1.25. Al cambiar política se retira bonus.
- [ ] Saciedad completa 3.05, cuatro básicos 1.45; pausa/agotamiento redistribuyen y recalculan sin duplicar comida. Probar baja población, acompañamientos, escasez básica, no convergencia y ausencia de ventajas artificiales por reducir raciones.
- [ ] **[v2.1]** Enfriamiento: cambio de política rechazado a los 1439 min y aceptado a los 1440; primer cambio tras fundar, libre; guardado/carga conserva el plazo; la conquista devuelve Normal y borra el plazo; no hay vuelta anticipada a Normal.
- [ ] **[v2.1]** Sin Sacerdote: el cargo no existe en órdenes, permisos, foto ni contrato; las épicas de Aedas las dirigen Rey y Gobernador; el catálogo tiene 14 políticas.
- [ ] **[v2.1]** Cobertura exacta: 23, 37 y 151 habitantes en Austeridad y Racionamiento se clasifican en leve y moderada de forma estable durante 60 min; el estado no parpadea.
- [ ] **[v2.1]** Víveres: una columna de referencia dura los mismos minutos que en el baseline y gasta la décima parte de trigo; héroe solo, marcha forzada y estacionado; repostaje completo de un héroe retira como mucho 35 (52,5 con tecnología).
- [ ] Fronteras 35/65/85/100/110 con tolerancia; 99.98% no cae a escasez leve. Verificar cantidades reales no modificadas por tolerancia; guardado/carga no reinicia historia ni bloqueo.
- [ ] Hambruna desde 100: 715 ciclos completos de deterioro hasta cero (más transición); 24h de mortalidad dejan ~48.7% de campesinos/artesanos. Escasez grave a cero no mata. Suministro instantáneo suficiente detiene muertes inmediatamente.
- [ ] Recuperación: tras tocar cero, con cobertura completa y nutrición 0/20/39.99 no crece ninguna clase; a 40 se desbloquea y aplica factor 0.52; a 100 factor 1. Si vuelve a cero, bloquear otra vez. Probar primera entrada de clases y guardado/carga.
- [ ] Racionamiento permanente 24/48/72/96h desde 100: nutrición nominal 71.2/42.4/13.6/0, sin contar transición; verificar factores económicos. Austeridad permanente a nutrición 100 aplica recaudación 90%, crecimiento 50%. Validar coste real de ambas en ciudades llenas de distintos perfiles.
- [ ] Producción alimentaria/extractiva no recibe penalizaciones nutricionales directas. Taller no alimentario y recaudación reciben factores exactos, sin duplicados; mantenimiento sigue intacto.
- [ ] Reclutamiento de varios jugadores repetidamente, medir reposición y acceso a tropas antes/durante/después de crisis. Guarnición 300 consume 4.5/min antes de saciedad; víveres de campaña según §5.1.
- [ ] Ganadería N1–N3: medias esperadas, piel intacta; quesera N3 abastecida por 8 leche/min; sacrificios discretos y restos correctos. Probar cadenas agrícolas comerciales y molino/horno con proporciones intactas.
- [ ] Acarreo: lleno antes de 30, salida parcial al minuto 30, carro fuera al vencer plazo, inventario vacío, destino lleno, varios recursos. Verificar pérdida de excedente y solvencia exactamente como baseline; no retorno con excedente nuevo.
- [ ] N1–N4 ocupaciones parciales/máximas, fertilidad 30/75/100%, distintos patrones dietarios, rutas reales cortas/largas, interrupciones 1/8/12/24/48h, con guarniciones y reclutamiento. Medir flujo entregado, autonomía, viajes, importaciones y pérdidas demográficas.
- [ ] N5 crece respetando techo 40000; no exigir autosuficiencia a máximo.
- [ ] Fundación con 10 trigo, recompensa de referencia 30; verificar otras fuentes de alimentos, precios y requisitos de ascenso sin ajustes silenciosos.
- [ ] Regresión: industria salvo factor nutricional aprobado, mantenimiento, piel/cuero, costes, reclutamiento, moral y deserción de campaña, rutas comerciales, permisos y save/load de partida nueva.

## 17. Riesgos y pendientes de revisión

- La tolerancia puede ocultar pequeñas diferencias reales; verificar cuantización y punto fijo. Confirmar precisión efectiva para tasas menores a una milésima.
- El umbral amarillo se fija en 40 de nutrición acumulada como interpretación de la decisión del usuario. Revisar que no exista incompatibilidad con la semántica de colores del motor/UI.
- Austeridad y Racionamiento tienen costes, pero todavía podrían resultar óptimos económicamente para ciertos perfiles (especialmente sin talleres o con baja recaudación). Medir, no añadir penalizaciones sin revisar resultados.
- La nueva ganadería y los cultivos comerciales siguen siendo candidatos: comprobar si la escasez relativa y las exportaciones generan dependencia logística suficiente. No reducir piel para compensar.
- La penalización fiscal podría afectar indirectamente la solvencia y mantenimiento en oro; probar para evitar una nueva espiral de ruinas. No alterar las reglas de mantenimiento sin decisión separada.
- La producción de pan permite duplicar unidades de trigo y aporta saciedad: relación heredada; comprobar si se vuelve dominante con la nueva escala.
- Medir rutas reales A* y rendimiento efectivo del acarreo, incluyendo pérdidas por almacén lleno; los cálculos de producción son nominales.
- Revisar precios de alimentos, requisitos de ascenso y recompensas. Los víveres de campaña quedan reescalados en §5.1; no rediseñar campaña en esta revisión.
- Confirmar requisitos de granero y aldeas en código. No dar por definitivo el balance sin simulaciones del motor.

## 18. Decisiones cerradas en la segunda ronda (05-12-2026) **[v2.1]**

1. **Conquista:** la política alimentaria vuelve a Normal y el enfriamiento se borra, como la pausa de consumo.
2. **Plazo de 24 h igual para las cuatro políticas**, Bonanza incluida.
3. **Sin salida de emergencia:** no se puede volver a Normal antes de cumplir el plazo.
4. **El pan se queda como está** (1 trigo da 2 panes). Es intencionado: rendir más es la razón de existir del molino y el horno; sin esa ventaja bastaría con comer trigo.
5. **Se retira el cargo de Sacerdote con todas sus políticas** (§6.1).

Pendientes técnicos que se resuelven al implementar, no decisiones de diseño:
- Víveres en enteros: si el tope de 35 da problemas de redondeo en héroes solos, presentar el caso antes de cambiar nada.
- Reserva manual del Tesorero (hasta 999): comprobar que sigue teniendo sentido con flujos diez veces menores.

## Fuentes y decisiones

- `propuesta-economia-rellena-2026-12-05.md`
- `valores-economia-motor-2026-12-05.md`
- `Food_Logistics_System_v1.md`
- Revisión técnica de v2.0 contra main 3b600e7 (05-12-2026) y decisiones del usuario: enfriamiento de 24 h, cobertura con restos, víveres ÷10.
- Revisión técnica de v1.0 contra main 3b600e7 y decisiones posteriores del usuario: aceptar correcciones propuestas, mantener partidas nuevas sin migración, recuperación progresiva a partir del amarillo.

**Fin de especificación.**

# Orden Público — diseño consolidado (v2.4, al día el 13-12)


**Fase 1 implementada el 2026-12-13** (medidor, factores sin incidentes, efectos en producción y demografía, límite al conquistar, contrato y avisos de cambio de estado; núcleo 0.106.0, contrato 0.65.0, foto BAN84). **Fase 2 implementada el 2026-12-13** (campamentos interiores, fundacionales y de descontento, y saqueo de caravanas, que sustituye al acoso). Lo implementado vive en `Docs/Mechanics/Orden_Publico.md`. Este documento sigue hasta que estén todas las fases (faltan resistencia, ocupación, levantamiento y plaza tomada).
**Estado:** diseño aprobado por el autor (v2.3 el 10-12-2026; decisiones de la revisión técnica el 12-12-2026); pendiente de implementación y balance.
**Base:** v2.3 revisada contra main b1ac73c (10-12), puesta al día contra main 75bf95c (12-12: núcleo 0.99.0, contrato 0.58.0, foto BAN79) y otra vez contra main dae4c26 (13-12: núcleo 0.105.0, contrato 0.64.0, foto BAN83). Las referencias [C] proceden de esas revisiones (`Public_Order_System_v2.3_revision_motor_2026-12-12.md`). [P] identifica propuestas técnicas pendientes de verificar; los parámetros de diseño aprobados siguen sujetos a calibración. [D] indica diseño o inferencia.
**Alcance:** documento autocontenido que sustituye a la v2.3. No requiere migración de partidas. Conquest y BotsBrain actuales no se han verificado.

### Cambios aprobados en v2.4 (12-12-2026)

- La producción de comida queda exenta del factor de orden (§5.2).
- El saqueo sustituye al acoso en todos los campamentos, también los exteriores; los exteriores roban según su nivel (§8).
- La composición de los bandidos es del servidor de batallas: el motor solo da nivel y dificultad (§7.2, §8.2).
- Botín de los campamentos interiores con la regla general (monedas sin tope) (§7.6).
- Ocupaciones con poder por tipo de estructura; fuertes y ciudadelas no se ocupan; una estructura ocupada la defienden los rebeldes contra cualquiera y, si pierden, vuelve a su dueño (§10).
- Plaza tomada: la mortalidad se detiene en un suelo bajo; el dueño conserva su cupo de nivel; la cola de construcción se devuelve; las órdenes de mercado se cancelan; no se puede volver a la base a ella (§11.4).
- Correcciones de hechos del motor: no hay puesta al día tras una parada del servidor; versiones vigentes; guarnición por héroe (§3.3, §4.3, §14, §17).

### Puesta al día con main del 13-12 (PR #88 a #91)

- **Mercenarios sin orden** (#88): un contrato es temporal, permanente o del Séquito; el del pool entra «disponible» (sin orden) y defiende su plaza; las órdenes son guardar (plaza, pueblo, avanzada o caravana), unirse a un ejército y atacar campamentos de bandidos. La escolta de mercenarios de una caravana sigue en `Caravana.escolta_mercenarios` (§8.3). Los mercenarios del pool que guardan la plaza no entran en `escuadras_de_guarnicion` y **no cuentan para G** (decidido el 13-12, §4.3).
- **Caravana en taller** (#89): estado `EnTaller` nuevo; no viaja, así que no se saquea. En una plaza tomada, crear, editar, terminar o descartar caravanas es administración y se rechaza (§11.4).
- **Retirar trueque** (#90, #91): el proponente puede retirar un trueque propuesto. La conquista ya anula los trueques de la plaza (`Motivo::Conquista`); en una plaza tomada **se anulan todos** igual (decidido el 13-12, §11.4).
- **Caravanas perdidas** (#90): `perder_caravana` lleva causa (`CausaPerdida::Bandidos`, …), aviso y ficha gris 24 h (foto BAN82). El acoso de hoy pierde la caravana entera por esa vía; el saqueo roba un porcentaje y la caravana sigue, así que no la usa (§8.5).
- Versiones: núcleo 0.105.0, contrato 0.64.0, foto BAN83 (§14). No hay citas nuevas: la etiqueta 18 o superior para el levantamiento sigue libre (§11.1).
- **Interfaz del cliente decidida** (12-12 y 13-12): §13.

### Cambios aprobados en v2.3

- Orden estructural de diagnóstico y retroalimentación persistente de incidentes; colapso sin requisito alimentario.
- Saqueos repetidos por viaje, protección individual y exclusión de combates simultáneos.
- Ocupaciones cada 4 h, poder por nivel y gravedad, liberación progresiva.
- Plaza tomada: consumo, mortalidad y deserción continúan; entrega de comida permitida; incidentes congelados salvo campamentos activos.
- Retoma con protección de 48 h; conquista conserva orden limitado a [−40,+30].
- BotsBrain progresivo, protocolo batch hasta 30 días e integración determinista.

---

## 0. Decisiones heredadas de la v2.2 respecto a la v2.1

| Tema | v2.1 | Cerrado |
|---|---|---|
| Austeridad y Racionamiento | −10 / −25 de orden | **Sin puntos propios.** Ya fuerzan hambre leve y moderada aunque sobre comida [C] (`asentamiento/src/poblacion.rs:925`); solo cuenta el hambre que provocan |
| Fondo de la escala | −100 inalcanzable (suelo sostenido −85) | Los **incidentes sin atender restan** (apartado 3.1) |
| Mantenimiento | de −25 a +10 según el medidor | **−25 mientras el nivel operativo esté por debajo del nivel de la plaza.** Sin bonus |
| Guarnición | peso por tier, objetivos 60/120/240/400/600 | **Liderazgo × soldados vivos**, objetivos **45 / 90 / 180 / 270** para los niveles 2 a 5. Sin bonus en nivel 1 |
| Ocupación tras conquista | −30 durante 90 min | **−30 durante las 24 h de protección** |
| Doble efecto (Presión Fiscal, Plazas Mayores, Aedas, ocupación) | sin decidir | Se **mantienen los dos efectos**: el directo que ya tienen y los puntos de orden |
| Saqueo | tirada o batalla sin definir | **Batalla de Conquest con convocatoria de 30 s**, defiende la escolta de la caravana (apartado 8.3) |
| Victoria rebelde | «ciudad libre gobernada por IA» | **Estado «tomada»** (apartado 11.4). No hay ciudad libre ni Facción nueva |
| Levantamiento y entrada 81 | esperaba ventanas de asedio | **Va aparte**: aviso de 24 h, sin ventanas |
| Resistencia y ocupación en aldeas | sin límite | Nunca sobre la última aldea agrícola de la plaza que no tenga ya un incidente |

---

## 1. Objetivo

Representar la estabilidad social, la aceptación de las autoridades y la capacidad de una Facción para mantener el control de una plaza y su zona de influencia. Recompensar la buena administración, generar PvE dinámico y conectar economía, población, alimentación, comercio, políticas y guarniciones. La expansión territorial no recibe límites artificiales: mantener territorios implica responsabilidades proporcionales.

Se reutilizan las entidades y los combates existentes. El motor decide eventos y consecuencias persistentes; Conquest interpreta los indicadores y compone los enfrentamientos, sin que el motor especifique tropas rebeldes concretas.

**Principio.** El orden público representa la capacidad de gobernar, no solo de combatir. Bandidaje: pérdida del respeto por las leyes. Resistencia: pérdida de colaboración. Ocupación: pérdida de control territorial. Levantamiento: disputa de legitimidad.

**Hecho de partida [C].** Hoy no hay nada de orden público en el motor. La «felicidad» es un factor oculto de crecimiento de población (políticas × ocupación × Aedas, `asentamiento/src/asentamiento.rs:467`, `nucleo/src/nucleo/construccion.rs:53-57`) que no se ve ni afecta a nada más.

---

## 2. Medidor y estados

Escala de −100 a +100, guardada en **milésimas enteras** [C] (−100.000 a +100.000), como la nutrición y el mantenimiento: sin coma flotante ni fracciones que acumular. Valor inicial al fundar y base de cálculo: **+30**.

Cada estado se define por su cota inferior, comparando en milésimas, sin huecos:

| Estado | Condición del orden efectivo | Manifestación |
|---|---|---|
| Prosperidad | ≥ +80 | Bonificaciones superiores |
| Estabilidad | ≥ +50 | Bonificaciones moderadas |
| Normalidad | ≥ +20 | Funcionamiento ordinario |
| Tensión social | ≥ −10 | Advertencias administrativas |
| Descontento | < −10 y ≥ −40 (tramo duro: < −25) | Bandidos interiores |
| Insurgencia | < −40 y ≥ −70 | Bandidaje intensificado y resistencia civil |
| Rebelión | < −70 y > −100 | Ocupaciones rebeldes |
| Colapso social | = −100 | Posible levantamiento popular |

El estado «tomada» (apartado 11.4) no es un tramo del medidor: es un estado aparte de la plaza.

---

## 3. Cálculo

Se distinguen el orden **estructural** (base y factores no asociados a incidentes, sin limitar), el **objetivo** (estructural menos penalizaciones de incidentes, limitado según §3.2) y el **efectivo** (estado real). El estructural es un cálculo intermedio de diagnóstico, sin efectos propios ni nuevo medidor persistente. Los incidentes pueden perpetuar indefinidamente una crisis hasta que exista intervención suficiente; no se reducen artificialmente sus penalizaciones. El objetivo se recalcula en el paso de minuto de la plaza, **antes** del resto del paso y con el estado alimentario del minuto anterior [C] (un minuto de retraso, sin importancia). El efectivo se acerca al objetivo sin sobrepasarlo.

### 3.1 Factores

| Factor | Puntos |
|---|---:|
| Hambre leve / moderada / grave / hambruna | −10 / −25 / −45 / −70 |
| Presión Fiscal | −20 |
| Mantenimiento degradado: nivel operativo por debajo del nivel de la plaza | −25 |
| Ocupación tras conquista, durante las 24 h de protección | −30 |
| Campamento de descontento sin atender | −5 cada uno (máximo −30) |
| Resistencia civil sin atender | −5 cada una |
| Ocupación rebelde sin atender | −10 cada una |
| Retoma por el dueño (48 h) | +20 |
| **Positivos** | |
| Bonanza **cumplida** (política Bonanza con cobertura ≥ 110 %, la condición del bonus actual) | +10 |
| Plazas Mayores | +10 |
| Cada Aeda residente | +5 (máximo acumulado +15) |
| Guarnición local | hasta +30 (apartado 4) |
| Abundancia alimentaria sostenida: 24 h seguidas en estado `bien` | +10 |

- **Austeridad y Racionamiento no puntúan.** Su efecto ya entra por el estado alimentario.
- **Sin bonus de mantenimiento.** El medidor de mantenimiento baja 10 por minuto sin pagar y sube 5 pagando, y al llegar a 0 la plaza pierde un nivel operativo y el medidor vuelve a 100 [C] (`asentamiento/src/mantenimiento.rs:163-170`): como factor gradual oscilaría. Por eso el factor mira el nivel operativo, que es estable.
- **Abundancia sostenida** no existe en el motor [P]: contador nuevo de minutos seguidos en `bien`; se alcanza a 1.440 y se pierde al salir de `bien`.
- **Los estados alimentarios son excluyentes** [C]: `bien` (cobertura ≥ 100 %), `leve` (≥ 85 %), `moderada` (≥ 65 %), `grave` (≥ 35 %) y `hambruna`, sobre una ventana de 15 minutos. El «Normal» de la v2.1 es `bien`.
- **Doble efecto, decidido mantenerlo.** Presión Fiscal (×0,8 al crecimiento), Plazas Mayores (×1,25), cada Aeda (+5 %) y la ocupación (×0,5) siguen con su efecto directo en la «felicidad» actual **y además** puntúan en el orden.
- **Una política nunca está activa dos veces en la misma plaza** (regla del autor, 13-12). Hoy el motor solo lo impide dentro del mismo cargo (`asentamiento/src/politicas.rs:93`): el Gobernador puede activar Presión Fiscal mientras la tiene el Tesorero. Es un fallo que hay que corregir; con él corregido no hay doble cuenta.

### 3.2 Objetivo y máximo alimentario

Objetivo = clamp(+30 + suma de factores con signo, −100, +100). Después se aplica el máximo alimentario, que solo afecta al objetivo y no directamente al efectivo:

| Estado alimentario | Máximo del objetivo |
|---|---:|
| `bien` | +100 |
| Hambre leve | +60 |
| Hambre moderada | +20 |
| Hambre grave | −20 |
| Hambruna | −50 |

La presencia militar no puede convertir una hambruna en prosperidad. En hambre grave y hambruna mandan estos máximos: el objetivo es como mucho −20 y −50 aunque la suma dé más.

### 3.3 Evolución del efectivo

- Deterioro: 6 puntos por hora (100 milésimas por minuto).
- Recuperación: 3 puntos por hora (50 milésimas por minuto).
- Todos los efectos económicos y los eventos usan el efectivo.
- El paso de minuto ocurre exactamente una vez por minuto y plaza [C]. **Con el servidor apagado el reloj de mundo se congela** y no se procesa nada de lo vencido durante la caída (`Docs/Mechanics/Reloj_Y_Eventos.md` §10.2): no hay puesta al día ni hace falta lógica de recuperación; en modo acelerado el paso a paso da el mismo resultado.

### 3.4 Qué valores se alcanzan

| Situación | Objetivo | Estado |
|---|---:|---|
| Plaza recién fundada, sin guarnición | +30 | Normalidad |
| Sana 24 h, sin guarnición | +40 | Normalidad |
| Sana 24 h con guarnición completa | +70 | Estabilidad |
| Sana con guarnición, Bonanza y Plazas Mayores | +90 | Prosperidad |
| Todo a favor | +100 (tope) | Prosperidad |
| Austeridad (hambre leve) | +20 | Normalidad |
| Racionamiento (hambre moderada, tope +20) | +5 | Tensión |
| Hambre moderada y Presión Fiscal | −15 | Descontento |
| Hambre grave (tope −20) | −20 | Descontento |
| Hambruna | −50 | Insurgencia |
| Hambruna y Presión Fiscal | −60 | Insurgencia |
| Lo anterior con cuatro campamentos y una resistencia sin atender | −85 | Rebelión |
| Hambruna, Presión Fiscal, seis campamentos, dos resistencias y dos ocupaciones sin atender | −100 (clamp) | Colapso |

- **+100 es alcanzable** con políticas compatibles (Presión Fiscal y Plazas Mayores van en cargos distintos y pueden coexistir).
- **−100 puede alcanzarse por cualquier combinación válida de factores.** No se exige hambruna ni incidentes para el colapso; el levantamiento sí tiene requisitos propios (§11).
- **Sin hambre también pueden existir crisis graves.** Con abundancia, fiscalidad, mantenimiento degradado y seis campamentos, dos resistencias y dos ocupaciones: +30+10−20−25−30−10−20 = −65. Con ocupación tras conquista y sin abundancia, la suma puede alcanzar −105 si concurren los incidentes; su alcanzabilidad temporal depende de la simulación.
- **La comida castiga antes que el orden.** Desde +50, una hambruna total tarda algo más de 10 h en entrar en Descontento y casi 17 h en llegar a −50; la nutrición llega a 0 en unas 12 h y entonces empieza la mortalidad. El orden pesa de verdad en las crisis largas y en la recuperación.

---

## 4. Guarnición

La aportación es abstracta: representa autoridad militar, no patrullas ni escoltas. **No cambia ninguna regla de guarnición.**

### 4.1 Funcionamiento existente [C]

- No hay tropas propias de la plaza: son escuadras prestadas por héroes.
- Residentes: marcan escuadras de su campamento en guarnición (`Contenedor::Campamento` con `en_guarnicion`); no pueden sacarlas hasta retirarlas. Visitantes de la Facción: dejan escuadras de su columna (`Contenedor::Plaza`). Vuelven intactas al campamento del dueño si este abandona la Facción, la plaza se conquista o cae en ruinas.
- Asignación y retirada también desde la puerta; al retirar se respeta el Liderazgo de la columna. Lo prestado no consume el Liderazgo de la columna.
- Mercenarios personales excluidos (`nucleo/src/nucleo/salidas.rs`, `escuadras_de_guarnicion`). Los del pool que tienen orden de guardar la plaza tampoco están ahí: defienden como héroes que están dentro (`defensores_de_dentro`), no como guarnición [C, 13-12].
- Defiende asedios incluso con el dueño herido o desconectado: primero la guarnición, después residentes sanos con tropa y, hasta 15 héroes, visitantes o aliados (`nucleo/src/nucleo/combates.rs`, `defensa_de_plaza`).
- Consumo: 0,015 raciones por soldado y minuto, dividido por la saciedad, después de la población. Sin ración pierde moral y, con moral 0, deserta el 5 % por minuto (`nucleo/src/nucleo/heroes.rs:1114-1150`).
- No sale de la plaza ni defiende pueblos ni avanzadas: estos tienen guarniciones propias.
- No hay reposición automática: es volver a reclutar, a mano y pagando.

### 4.2 Cupos por héroe (Liderazgo)

| Edificio | Nivel 1 | Nivel 2 | Nivel 3 |
|---|---:|---:|---:|
| Barracón | 7 | 14 | 22 |
| Galería de tiro | 7 | 14 | 22 |
| Caballerizas | 0 | 14 | 32 |
| Muralla | +10 | +15 | +20 |

Cuenta el primer Barracón y Galería activos de cada tipo. Muralla: mejor recinto entero, solo si hay edificio militar habilitante. Levas de guarnición: +14. Sin Barracón, Galería ni Caballerizas, cupo 0. Si baja el cupo, lo asignado permanece y solo se impiden nuevas asignaciones.

Los edificios militares piden plaza de **nivel 2** [C]: en nivel 1 el cupo es 0 y la guarnición es imposible. Por eso **el nivel 1 no tiene bonus de guarnición**.

### 4.3 Valor militar

El motor lee `escalon` (1 a 5, que fija Liderazgo, oro y clase de población), no `tier`, que solo existe para Conquest y el cliente [C]. Se mide en la moneda que ya usa el motor:

> **G = Σ (Liderazgo de la escuadra × soldados vivos ÷ tamaño completo de la escuadra)**

Soldados vivos = `Escuadra.cantidad`; una escuadra aniquilada sigue ocupando cupo y cuenta 0. Cuentan residentes y visitantes asignados válidamente, aunque estén desconectados. No cuentan tropas de paso, mercenarios personales ni guarniciones de pueblos y avanzadas. Tampoco cuentan los mercenarios del pool que guardan la plaza (decidido el 13-12: así el orden no se compra solo con oro; hoy no son guarnición para el motor [C]).

| Nivel de plaza | Cupo por héroe | G requerido | Héroes con el cupo lleno |
|---|---|---:|---:|
| 1 | 0 | sin bonus | — |
| 2 | 42 a 66 | 45 | 2 sin muralla; 1 con empalizada o Levas |
| 3 | 76 a 105 | 90 | 2 sin muralla; 1 con muralla o Levas (casi exacto) |
| 4 | 76 a 110 | 180 | 3 sin muralla; 2 con muralla o Levas |
| 5 | 76 a 110 | 270 | 4 sin muralla; 3 con muralla o Levas |

**Bonus = 30 × min(1, G ÷ G requerido).** Sin penalización por ausencia de guarnición y sin beneficio por exceso.

- **Actualización.** G se recalcula en cada paso de minuto dentro del recorrido que ya da de comer a la guarnición [P]. Hay unos 12 sitios en 7 ficheros que cambian la guarnición: un valor mantenido por eventos se desincronizaría.
- **Coste de referencia** [C]: 0,9 de trigo por soldado y hora, dividido por la saciedad. Unos 200 soldados son 180 por hora. Ese consumo y la indisponibilidad de las tropas son el coste de esta bonificación.
- **Riesgo conocido.** Tras una hambruna larga la guarnición deserta antes de que el orden llegue al fondo: el bonus y la defensa del levantamiento se esfuman solos.
- Los escalones 4 y 5 salen de la nobleza y piden Palacio. El tope de 15 héroes es de la defensa de asedio, no de la guarnición [C].
- **Alternativa descartada.** Medir por tier exigiría añadirlo al catálogo del motor y bajar los objetivos.

---

## 5. Consecuencias económicas y demográficas

| Estado | Producción | Modificador demográfico propio |
|---|---:|---:|
| Prosperidad | +10 % | +15 % |
| Estabilidad | +5 % | +5 % |
| Normalidad | 0 % | 0 % |
| Tensión social | 0 % | 0 % |
| Descontento | −5 % | −10 % |
| Insurgencia | −10 % | −25 % |
| Rebelión / Colapso | −20 % | −50 % |

### 5.1 Demografía: factor independiente

El modificador demográfico del orden es un factor **separado** del de Comida y logística, que no se toca. Hoy [C] (`asentamiento/src/poblacion.rs:356-358`):

> `tasa = base × comida × espacio × felicidad × modificador de bienes`, con `comida = 0,2 + 0,8 × nutrición ÷ 100`.

Integración [P]: un factor nuevo `orden`, en ppm, en `Exterior`, multiplicado en la tasa y guardado aparte:

> `tasa_final = tasa_existente × orden`

Se conservan íntegramente los factores existentes, incluido el modificador de bienes y cualquier factor alimentario vigente. El nuevo factor no altera mortalidad ni habilita crecimiento cuando la tasa existente es cero.

No toca `nutrir` ni el modificador alimentario, y se puede consultar por separado. Se respetan la mortalidad, la recuperación (al tocar nutrición 0 no crece nadie hasta volver a 40, lo que el diseño llama «amarillo») y la ausencia de recuperación automática desde población cero.

El producto es la única forma que respeta las reglas alimentarias: una suma permitiría crecer con Prosperidad en plena hambre moderada. En la práctica el factor actúa sobre todo **durante la recuperación**: el efectivo tarda horas en subir cuando la comida ya ha vuelto.

| Caso (pesants, espacio 0,5, nutrición 100) | Alimentario | Orden | Tasa por minuto |
|---|---:|---:|---:|
| Bien y Normalidad | ×1 | ×1 | 0,0120 |
| Bien y Prosperidad | ×1 | ×1,15 | 0,0138 |
| Bien y Rebelión (durante la recuperación) | ×1 | ×0,5 | 0,0060 |
| Hambre leve y Descontento | ×0,5 | ×0,9 | 0,0054 |
| Hambre moderada o peor | ×0 | — | 0 |
| En recuperación (nutrición < 40) | — | — | 0 |

### 5.2 Producción

- **Qué afecta:** extractores, talleres y pueblos extractores. **No** la producción de comida (granjas, talleres de comida y aldeas agrícolas: en un desorden la gente prioriza la comida, y así se evita el bucle hambre → menos comida → más hambre; el motor ya exime la comida del factor de nutrición, `asentamiento/src/produccion.rs:150` [C]) ni la recaudación, que ya tiene sus factores.
- **Cómo:** un factor nuevo en el contexto de producción, aplicado en los cinco sitios en que se calcula (granja, leñera y extractores, recetas, pueblos y aldeas) [C], y un parámetro en `Pueblo::produccion` (`asentamiento/src/pueblos.rs:347`), que usan a la vez el motor y la vista. Redondeo con `por`, en ppm.
- **Se acumula con el tramo de nutrición:** en hambruna los talleres que no son de comida ya van a ×0,75; con Rebelión quedarían en ×0,60.
- No hay «XP de plaza» [C]: la plaza sube por requisitos (`asentamiento/src/nivel.rs:98`). El retraso del desarrollo solo puede venir de la población y la producción.

---

## 6. Manifestaciones del descontento

Progresión: tensión social (avisos) → bandidaje → resistencia civil → ocupación rebelde → levantamiento popular. Insurgencia y rebelión **no** son Facciones nuevas ni ejércitos autónomos. No hay bloqueos de caminos, campamentos fortificados ni patrullas de guarnición.

### 6.1 Límites acumulativos

| Orden efectivo | Campamentos de descontento | Resistencias | Ocupaciones | Levantamientos |
|---|---:|---:|---:|---:|
| ≥ −10 | 0 | 0 | 0 | 0 |
| < −10 y ≥ −25 | 1 | 0 | 0 | 0 |
| < −25 y ≥ −40 | 2 | 0 | 0 | 0 |
| < −40 y ≥ −70 | 4 | 1 | 0 | 0 |
| < −70 y > −100 | 6 | 2 | 2 | 0 |
| = −100 | 6 | 2 | 2 | 1 (sujeto a las condiciones del apartado 11) |

Los topes no implican aparición instantánea. Los excedentes durante la recuperación y los levantamientos ya convocados siguen sus propias reglas. La disponibilidad de objetivos limita los incidentes estructurales.

---

## 7. Campamentos

### 7.1 Orígenes [P sobre C]

Hoy `OrigenBandidos` es {Plaza, Anillo, Veta, Admin} (`nucleo/src/estado_combate.rs:65-75`). Se añaden dos variantes: **`Fundacional(plaza)`** y **`Descontento(plaza)`**. No se reutiliza `Plaza(p)`: rompería la cuenta de los 10 exteriores (`nucleo/src/nucleo/bandidos.rs:240`).

- **Exteriores:** los diez de la fundación y los del anillo y las vetas, fuera de las zonas. Su aparición no cambia; **saquean con el mismo mecanismo que los interiores** (§8), que sustituye al acoso.
- **Fundacionales:** se crean al fundar de verdad (tras el aviso de mudanza, `fundar_ya`), junto con el +30 inicial. **Tres** de nivel 1 dentro de la zona, repartidos sin depender de caminos. Combatibles desde el inicio, pero sin asaltar caravanas durante las primeras 24 h. No cuentan para el tope de descontento ni se dispersan por mejora del orden. Pasadas las 24 h roban con el tramo más suave (15 % cada 60 min). No reaparecen.
- **Descontento:** aparecen dentro de la zona de su plaza y se dispersan al mejorar el orden.

### 7.2 Aparición por descontento

| Orden efectivo | Intervalo de generación | Tope activo | Robo de carga | Intervalo mínimo por campamento |
|---|---|---:|---:|---|
| ≥ −10 | ninguno | 0 | — | — |
| < −10 y ≥ −25 | 4 h | 1 | 15 % | 60 min |
| < −25 y ≥ −40 | 2 h | 2 | 20 % | 45 min |
| < −40 y ≥ −70 | 1 h | 4 | 25 % | 30 min |
| < −70 | 30 min | 6 | 30 % | 30 min |

Al alcanzar el tope se detiene la generación.

**Ubicación [P]:** dentro de la zona, a ≥ 12 u de la plaza, a 3–6 u de un camino o de una ruta de acarreo, lejos de pueblos, aldeas, nodos y ríos, sobre terreno válido. Los candidatos son las aristas de la red de caminos (`comercio/src/red_caminos.rs:57`) y las rutas de acarreo dentro de la zona (`nucleo/src/estado_comercio.rs:64-75`); hasta 20 intentos. Sin caminos (plaza recién fundada), una corona de 12 u al borde de la zona. Sin posición válida, se pospone.

**Nivel del campamento** (independiente de la gravedad social):

| Nivel de plaza | Nivel del campamento |
|---|---|
| 1 | 1 |
| 2 | 1 o 2 |
| 3 | 2 |
| 4 | 2 o 3 |
| 5 | 3 |

**La composición de las batallas es cosa del servidor de batallas:** el motor solo da indicadores de nivel y dificultad, y cada cliente lo acomoda como considere. Hoy el acoso la compone el motor (una escuadra de milicia por nivel, `nucleo/src/nucleo/batallas.rs:475-479` [C]): eso se quita. Para la resolución con números el motor usa su propio poder por nivel (20 / 60 / 120).

### 7.3 Temporizadores [P]

- **Una cita por plaza** en la cola, con **entidad propia** (si usara la de la plaza se cancelaría junto con la oleada de los exteriores) y el instante guardado en el estado.
- La cita vence en `ancla + intervalo del tramo actual`; el ancla es la última aparición, la entrada en Descontento o la última destrucción con el tope lleno. **Nunca aparece uno al entrar en el tramo sin haber cumplido su intervalo.** Si al recalcular el vencimiento ya pasó, se ejecuta como máximo un evento en el siguiente paso válido.
- Al cambiar de tramo se recalcula con la misma ancla. Con el tope lleno no hay cita.
- Sin sitio válido se reintenta a los 30 minutos, sin gastar la tirada de nivel.
- La dispersión usa su propio instante y se cancela si el orden vuelve a empeorar.

### 7.4 Dispersión

Al bajar el tope se dispersa un campamento cada 2 h hasta alcanzarlo (seis campamentos y nuevo máximo dos: ocho horas), el **más antiguo primero**, **saltando los que están en batalla**. Con orden ≥ −10 se dispersan todos los de descontento. No afecta a fundacionales ni exteriores. Sin tirada y **sin botín**: ya existe el borrado sin botín en la ruina [C].

### 7.5 Inmunidad de la zona [C+P]

Hoy `es_presa_de_bandidos` (`nucleo/src/nucleo/bandidos.rs:388`, cinco llamadas) da inmunidad a todo lo que está dentro de una zona y no recibe el campamento. Regla nueva: es presa quien está **fuera de toda zona** (como hoy) **o dentro de la zona de origen de un campamento interior** (`en_zona(plaza, punto)`, `nucleo/src/nucleo/zonas.rs:211`). Los campamentos interiores solo actúan dentro de su propia zona; los exteriores no cambian.

### 7.6 Botín

Los campamentos interiores siguen la **regla general del botín** (decisión del 12-12): monedas del nivel siempre y sin tope; recursos y objetos solo en las 8 primeras destrucciones de cada héroe en 24 h (desde el 11-12 [C]). Solo el anillo tiene regla propia. No se añaden penalizaciones especiales contra el farmeo (ya existen bajas permanentes, menor crecimiento, menor producción, consumo de guarnición y riesgo territorial); se evalúa la explotación financiada desde otras plazas antes de añadir medidas.

---

## 8. Saqueo de caravanas

**El saqueo es la ampliación del acoso y lo sustituye** (decisión del 12-12): un solo mecanismo para todos los campamentos. Los interiores interceptan caravanas dentro de su zona y alteran las rutas comerciales; los exteriores, fuera de las zonas, como hoy. Hoy el acoso es un cruce exacto del radio de 7 u (`programar_acosos`) y los de nivel 1 nunca vencen a los carreteros por tirada (defensa 26 frente a 17-23) [C], por eso el flujo es una batalla y no una tirada.

### 8.1 Cuándo se dispara

La caravana cruza el radio de **7 u** de un campamento (un interior solo dentro de **su zona de origen**; un exterior, fuera de toda zona) y pasa estas comprobaciones:

- La carga no está vacía (un carro vacío no se asalta ni gasta el intervalo).
- No está bajo la **protección de 60 minutos** de su último saqueo, frente a cualquier campamento (campo `protegida_hasta` en la caravana [P]).
- Se ha cumplido el intervalo mínimo del campamento: el del tramo (§7.2) para los interiores; para los exteriores, por nivel: 60 / 45 / 30 min (confirmado el 13-12).
- Los campamentos fundacionales no actúan en sus primeras 24 h.

**Cuánto roban:** los interiores, el porcentaje del tramo (§7.2); los exteriores, según su nivel: **nivel 1 el 15 %, nivel 2 el 20 % y nivel 3 el 30 %**. Valen todas las caravanas, incluidos los carros de acarreo de pueblos. Los campamentos excedentes que se están dispersando roban con el porcentaje del tramo vigente (si el tramo es «ninguno», no roban).

### 8.2 Flujo

1. **La caravana se para** y empieza una **convocatoria de 30 segundos**, como la de un asedio. El motor avisa a la Facción de la caravana.
2. Empieza la **batalla en el servidor de batallas**: un contexto PvE nuevo, como el de un campamento de bandidos. El motor da el nivel y la dificultad; el servidor compone a los bandidos. Se enfrentan a los **héroes que se hayan unido y a la escolta de la caravana**.
3. Duración máxima 15 minutos, cinco por bando, **se permite entrar tarde** (columna a ≤ 2 u, un héroe sano que no esté ya en otra batalla; no echa a nadie). Si se agota el tiempo gana el defensor.
4. **Ganan los defensores:** cae el campamento con su botín y su experiencia; la caravana sigue sin pérdida.
5. **Ganan los bandidos:** roban el porcentaje del tramo mediante `Caravana::perder_fraccion_de_carga` [C] (`comercio/src/caravana.rs:1086`; lo robado desaparece). La caravana sigue y queda **protegida 60 minutos**. Los defensores sufren las bajas normales.
6. **Sin escolta y sin nadie que se una en los 30 s:** no se abre batalla; el robo es **directo, sin tirada**, con el mismo porcentaje y la misma protección.
7. **Caravanas que van con una columna** (13-12): la columna y su escolta defienden juntas en una sola batalla y, si ganan los bandidos, el robo se aplica a cada caravana.
8. **Caravana de fundación** (13-12): se pierde entera, como hoy (`caer_fundacion`); no se le roba un porcentaje.
9. **Botín** si ganan los defensores: va a la caravana, como hoy (`Botin::Caravana`); las monedas, a los héroes que lucharon.
10. **Sin servidor de batallas:** se resuelve con números (el poder del campamento frente a la escolta, o a los carreteros), con las mismas consecuencias: si ganan los bandidos, roban el porcentaje y la caravana sigue; si gana la defensa, cae el campamento.

### 8.3 Quién defiende

La **escolta de la caravana**, si la lleva: hoy tropas cedidas más mercenarios (`Caravana.escolta` y `Caravana.escolta_mercenarios`, `comercio/src/caravana.rs:181-184`; desde el 13-12 un mercenario escolta con la orden de guardar esa caravana), más cualquier héroe que se una. **La guarnición de la plaza no interviene.**

### 8.4 Pérdidas acumuladas y exclusión de eventos

No existe máximo de saqueos por viaje. Cada robo aplica el porcentaje a la carga restante: cuatro robos del 30 % dejan el 24,01 % de la carga inicial. La protección de 60 min pertenece a la entidad caravana, se conserva al cambiar zona, escolta o destino y se elimina al desaparecer la entidad. Solo se concede tras saqueo exitoso, no tras defensa exitosa. Vale frente a todos los campamentos. No hay inmunidad especial para carros agrícolas ni para abastecimiento de plazas tomadas.

Campamento y caravana se reservan desde la convocatoria; no pueden participar en otro enfrentamiento incompatible. El campamento reservado no se dispersa. El intervalo mínimo comienza al resolverse el saqueo, incluido el directo. Con carga suficiente y sin defensores, los máximos teóricos por hora son 1 / 2,67 / 8 / 12 según tramo; no son garantías de flujo. Medir pérdidas y retrasos reales.

### 8.5 Integración (revisión del 10-12, al día el 13-12)

- Hoy, si gana el bandido, el acoso pierde la caravana entera con `perder_caravana(…, CausaPerdida::Bandidos)` (`bandidos.rs:450` y `:554`), que da el aviso «caravana perdida» y la ficha gris (BAN82). El saqueo no pierde la caravana: su resultado va en su propio aviso (§13).

- Es un camino nuevo: hoy una caravana suelta nunca abre batalla (`acosar` siempre resuelve con números) y solo una columna con héroe sano la abre (`apertura_de_acoso`). Solo el asedio tiene convocatoria (`combate/src/ciclo.rs:73`).
- Hoy, si una caravana pierde una batalla en disputa, pierde carros enteros (`batallas.rs:1637-1658`); en aguante pierde el 70 % de la carga (`combate/src/caravana.rs:157`). El saqueo aplica el porcentaje con `Caravana::perder_fraccion_de_carga` y la caravana sigue.
- El campamento solo cae hoy si hay columna en el bloqueo (`batallas.rs:1394-1398`): hay que hacerlo caer también con la caravana sola.
- El id de la caravana es estable entre viajes; el carro de acarreo repuesto tiene otro id y pierde la protección. Llamar a casa ya queda bloqueado durante la convocatoria y la batalla.
- `Modalidad::Disputa` va fija porque «el acoso no ocurre dentro de una zona» (`batallas.rs:518-519`): con los interiores deja de ser cierto.
- Faltan el contexto nuevo en el contrato (con nivel), la convocatoria para él, la protección, el intervalo por campamento y que el tiempo agotado dé la victoria al defensor también sin resultado de Unity.

---

## 9. Resistencia civil

Disponible desde Insurgencia (orden efectivo < −40). Los pueblos extractores y las aldeas agrícolas pueden negarse a colaborar. No afecta a las avanzadas militares.

- Conservan propietario, nivel, construcciones y guarnición. **Producción local ×0,5** sobre la ya modificada por el orden (base 100, Insurgencia −10 %, resistencia −50 % = 45).
- Máximo simultáneo: 1 en Insurgencia, 2 en Rebelión. Limitado por las estructuras disponibles. No coexiste con una ocupación en la misma estructura.
- **No es un combate** ni se resuelve atacando la estructura: se resuelve mejorando el orden.
- **Cadencia** (confirmada el 13-12): una nueva cada 2 h hasta el máximo del tramo, elegida al azar entre las estructuras activas sin incidente. Al bajar el máximo se retira una cada 2 h, la más antigua primero.
- **Nunca sobre la última aldea agrícola de la plaza que no tenga ya un incidente** (decisión del autor): protege la recuperación de la comida, que si no se alargaría el hambre que la provocó.
- **Dónde se guarda [C+P]:** un pueblo solo puede estar `Pendiente`, `EnObra` o `Activo`, y `activo()` arrastra mantenimiento, requisito del nivel 2, pesants reservados, reposición de carros, ataque y proyección (`asentamiento/src/pueblos.rs:339`). El incidente es un **campo aparte** del pueblo, no un estado nuevo. El ×0,5 va dentro de `Pueblo::produccion` (`pueblos.rs:347`).
- El carro de acarreo sigue sacando lo ya almacenado [C]: no hay que tocarlo.

---

## 10. Ocupación rebelde

Disponible desde Rebelión (orden efectivo < −70). Máximo dos simultáneas. Estado temporal de pérdida de control: no cambia el propietario legal, el nivel ni las construcciones, y no arrasa ni crea ruinas.

| Objetivo | Efecto mientras está ocupado |
|---|---|
| Pueblo extractor | Suspende la extracción |
| Aldea agrícola | Suspende la producción alimentaria |
| Atalaya | Suspende sus funciones |

**Fuertes y ciudadelas no se ocupan** (decisión del 12-12): su defensa de serie (unos 378 y 735) los hace inalcanzables con cualquier poder razonable.

- No coexiste con la resistencia civil ni se duplica sobre la misma estructura. Misma restricción sobre la **última aldea agrícola** que la resistencia (apartado 9).
- **Cadencia:** primer intento tras 4 h continuas por debajo de −70; un intento cada 4 h, hasta dos ocupaciones. Selección aleatoria entre estructuras activas y operativas, no en construcción, ruinas, combate ni con otro incidente. Si no hay objetivo válido o se alcanza el tope, no se genera ocupación; reintentar en intervalo válido, sin acumulación.
- **Resolución inicial numérica:** reutilizar combate existente frente a la guarnición local. Sin defensores, éxito directo. Victoria defensora mantiene la estructura operativa con bajas normales; victoria rebelde suspende funciones, añade −10 al objetivo y conserva almacenes y edificios. Las escuadras prestadas supervivientes derrotadas regresan al campamento de su dueño con sus bajas.
- **Poder abstracto por tipo de estructura** (decisión del 12-12): no equivale a soldados ni a G de orden público. No depende de población actual ni fuerza defensora. Valores iniciales [P], sujetos a calibración, frente a la defensa de serie (pueblo o aldea 30,9; atalaya 51,5):

| Estructura | Base / baja | Media ×1,25 | Alta ×1,5 | Colapso ×2 |
|---|---:|---:|---:|---:|
| Pueblo extractor o aldea agrícola | 200 | 250 | 300 | 400 |
| Atalaya | 300 | 375 | 450 | 600 |

Valores ×5 sobre la primera propuesta (decisión del 12-12): la guarnición de serie no aguanta nunca una ocupación; solo la frenan la guarnición de jugadores y los héroes de dentro.

Gravedad baja: −80 < orden < −70; media: −90 < orden ≤ −80; alta: −100 < orden ≤ −90; colapso: orden = −100. La gravedad queda fijada al éxito de la ocupación. Hace falta una función de combate nueva con poder fijo (hoy `resolver_emboscada` solo acepta niveles 1 a 3) y un camino que devuelva las escuadras prestadas derrotadas a su dueño con sus bajas (hoy un pueblo derrotado no libera a nadie y una avanzada las libera a 0).
- **Una estructura ocupada atacada por cualquiera** (decisión del 12-12): la defienden los rebeldes; se dispara el evento sea quien sea el atacante. Si pierden, la estructura **vuelve siempre a su dueño**, nunca a quien venció a la ocupación.

- **Recuperación militar:** la lanza cualquier héroe de la Facción propietaria con su columna junto a la estructura, con 30 s para que se unan otros (13-12). Si se pierde se puede repetir enseguida; el precio son las bajas. Recompensa: experiencia, sin monedas ni botín (13-12). Indicadores: tipo de evento, identificador, tipo y nivel de estructura, nivel de plaza y gravedad fijados. Conquest compone tropas; alternativa numérica si no disponible. Victoria libera; derrota mantiene; bajas y recompensas habituales. No hay incremento instantáneo del efectivo.
- **Recuperación administrativa:** al alcanzar −70 o superior, liberar una cada 4 h, más antigua primero. Cancelar si vuelve a caer por debajo de −70. No liberar durante combate. Reiniciar intervalo al reanudar.


- **Avanzada «en ruinas» no es «ocupada»** [C]: las ruinas borran guarnición, obra y ocupantes (`nucleo/src/nucleo/avanzadas.rs:846`).
- **Se reutiliza** [C]: la resolución con poder fijo contra un bando (`combate/src/bandidos.rs:118`, `resolver_emboscada`), las guarniciones y los bloqueos de batalla. **Es nuevo:** el campo de incidente en pueblo y avanzada, comprobarlo en cada función de la avanzada (visión, depósito, reabastecimiento, entrada), impedir que salga el carro, un contexto de batalla para recuperar la estructura y los indicadores del contrato.

---

## 11. Levantamiento popular y estado «tomada»

El levantamiento es un evento PvE de asedio contra la plaza. No hay ejército rebelde persistente ni Facción rebelde.

### 11.1 Activación y convocatoria

Condiciones simultáneas:

- Orden efectivo **exactamente −100** durante **12 h consecutivas**. Reiniciar contador si abandona −100 antes de convocatoria. No se exige hambruna.
- Al menos **cuatro campamentos de descontento** activos (no cuentan fundacionales ni exteriores).
- Sin protección fundacional, sin levantamiento activo, sin asedio incompatible y sin la protección posterior.

Se convoca con **24 h de antelación** y se notifica a la Facción. **No hay ventanas de asedio** ni se espera a la entrada 81 de `Mecanicas a desarrollar.md` (conquista programada, sin implementar). Desde +30, con objetivo constante −100, el mínimo teórico hasta el combate es 57 h 40 min (21 h 40 min de descenso, 12 h de colapso y 24 h de aviso), sujeto a los demás requisitos. Desde +100 son 69 h 20 min; desde −100 son 36 h. Si en el momento fijado la plaza tiene otra batalla (`bloqueos()` [C]: dos batallas sobre la misma plaza son imposibles), el levantamiento se **aplaza**. El motor comunica plaza objetivo, nivel, gravedad, cantidad y niveles de campamentos y momento; Conquest decide la composición exacta y la dificultad. El motor no reserva escuadras rebeldes.

Técnicamente [C+P]: una cita cancelable por generación, con entidad propia (etiqueta 18 o superior), como el fin de la protección (`nucleo/src/nucleo/conquistas.rs:114-118`). Mientras el levantamiento esté convocado **no se puede volver a la base** a esa plaza (decisión del 12-12).

### 11.2 Prevención

Se cancela antes del combate si el orden efectivo llega a **−40 o más**, o si quedan **menos de dos** campamentos de descontento activos. La Facción puede actuar militar o administrativamente.

### 11.3 Defensa y resolución

Se reutilizan las reglas de asedio y guarnición, incluida la participación de tropas prestadas con el dueño desconectado o herido.

- **Victoria defensora:** conserva la plaza. **48 h sin nuevas convocatorias**, con campo propio (no sirve `protegida_hasta`, que también bloquea los asedios de jugadores, `combates.rs:730` [C]). No se recupera el orden automáticamente.
- **Victoria rebelde:** la plaza pasa al estado **«tomada»** (apartado 11.4).
- **Cancelación:** conserva la plaza; los incidentes restantes siguen su ciclo normal.

No hay pérdida automática de propiedad por llegar a −100. No se paga recompensa en monedas: solo se pagan contra otra Facción [C].

**Reglas de la batalla:** nadie puede unirse al bando rebelde; salir de la batalla no la cancela; un levantamiento defendido no cuenta como asedio resistido para misiones, logros ni épica; sin servidor de batallas se resuelve con números (hoy un asedio sin atacante con Facción da la victoria al defensor en silencio).

**Lo que falta en el motor [C]:** un asedio exige hoy un ejército con Facción (`combates.rs:751-752`, `batallas.rs:1560`: «sin Facción, no se conquista nada») y no se puede cancelar una batalla abierta por el motor. Hace falta abrir un asedio sin ejército atacante, poder cancelarlo antes de que empiece y que ningún enemigo del dueño pueda sumarse al bando rebelde. El ticket sí admite un bando sin Facción ni héroes: el acoso de bandidos ya lo usa (`batallas.rs:507-521`).

### 11.4 El estado «tomada»

**Cuándo:** los rebeldes ganan el levantamiento. **No cambian el dueño ni la Facción.** No hay «ciudad libre», ni Facción nueva (`Asentamiento.faccion` es un `u32` obligatorio con unos 300 usos [C]).

**Mientras dura:**

- El orden efectivo queda **congelado en su valor** (−100).
- La **producción vale 0, fija**.
- **Crecimiento, producción, recaudación, administración, acarreo ordinario y funciones de estructuras suspendidos.** Continúan consumo de población y guarnición, nutrición, mortalidad y deserción según reglas existentes. **La mortalidad se detiene en un suelo bajo**: 100 habitantes o el 10 % de la población que tenía al quedar tomada, el que sea más bajo (decisión del 12-12).
- **Cola de construcción:** lo pagado se devuelve al almacén al quedar tomada (y lo que no cabe se pierde); se rechazan las mejoras, que hoy arrancan al dar la orden, fuera del paso de minuto.
- **Órdenes de mercado:** se cancelan al quedar tomada y lo apartado vuelve al almacén, como en la conquista.
- **Trueques:** se anulan todos al quedar tomada, propuestos y activos, como en la conquista (`Motivo::Conquista`) (decidido el 13-12).
- **Caravanas:** crear, editar, terminar o descartar en el taller (`EnTaller`, 13-12) es administración y se rechaza. La flota no sale con carga del almacén.
- **Mercenarios del pool:** se quedan y defienden; las órdenes que se dan desde la plaza (guarnición, escolta, ejército) se rechazan como el resto de la administración [P].
- **Volver a la base** (entrar al instante sin pasar por la puerta) a una plaza tomada se rechaza. **Entrar por la puerta sí se puede**, como siempre: dentro se ve la plaza con la barra de «tomada». Se permite depositar alimentos, sin retirar recursos ni administrar la plaza.
- **Políticas en vigor:** se anulan al quedar tomada, como en la conquista (13-12). No hay inmunidad de caravanas de suministro.
- Su dueño **no puede dar órdenes administrativas** sobre ella (código de rechazo nuevo); se permiten abastecimiento, salida de residentes y operaciones militares autorizadas.
- Los **residentes y la guarnición se quedan dentro**. Los residentes **pueden salir y volver a entrar por la puerta**, aunque no puedan mandar sobre la plaza, y pueden mudarse a otra plaza de la Facción con las reglas de siempre (13-12).
- Se **deteriora**: baja **un nivel operativo cada 24 h hasta el nivel 1**, sin llegar nunca a ruinas. **El dueño conserva reservado su cupo de nivel** mientras está tomada: otra plaza de la Facción no puede ocuparlo (hoy bajar el nivel operativo libera cupo).
- **Cualquier enemigo puede asediarla y conquistarla** con las reglas normales (si no, serviría de defensa contra asedios inminentes, y el sabotaje de rutas facilita tomarla). Al conquistarla se borra el estado.

**Incidentes mientras está tomada:** cancelar generación de campamentos de descontento, resistencias, ocupaciones y levantamientos; no acumular eventos. Campamentos existentes siguen activos, saquean según sus reglas y pueden eliminarse con recompensas habituales; no se dispersan administrativamente ni reaparecen. Fundacionales y exteriores mantienen reglas propias. Resistencias y ocupaciones se conservan congeladas, sin recuperación administrativa ni recuperación militar individual de ocupaciones; no añaden efectos sobre la producción ya suspendida.

**Cómo se retoma:** la Facción lanza y gana una **batalla PvE** contra los rebeldes: cualquier héroe de la Facción con su columna a la puerta, con 30 s para que se unan otros, como un asedio (13-12). Si se pierde se puede repetir enseguida; el precio son las bajas. Recompensa: experiencia, sin monedas ni botín, igual que al defender un levantamiento (13-12). **Poder de los rebeldes** con números, en el levantamiento y en la retoma: **400 por nivel de plaza** (400 a 2.000), punto de partida para el batch (13-12). Al retomarla, bonificación para recuperarse más rápido: el **orden efectivo pasa a −40** y el **objetivo recibe +20 durante 48 h** (sujeto a límites alimentarios). Se aplica protección exclusiva frente a nuevos levantamientos durante 48 h; se conservan campamentos y resistencias, se liberan ocupaciones, se reinician ciclos de incidentes sin acumulación. El nivel operativo perdido no se restaura automáticamente: se recupera mediante mantenimiento.

**Cómo encaja en el motor [D sobre C]:**

- El flag `economia.ocupado` solo congela el mantenimiento (y por eso no hay ruina); el ×0,5 de crecimiento y recaudación viene de `ocupada_hasta`, y `fin_de_ocupacion` pone `ocupado = false` [C]. Hace falta un flag `tomada` propio y `ocupado || tomada` en la llamada al mantenimiento.
- Las órdenes del dueño se rechazan en una puerta nueva antes del despacho (hoy hay cuatro en `ejecutar`) o en `autorizar_en_plaza`; `es_de_plaza()` no vale como lista de órdenes administrativas.
- Campo nuevo `tomada_desde` en la plaza (foto nueva), código de rechazo para las órdenes del dueño y una **rama nueva en `consecuencias_de_batalla`**, que hoy solo conquista (`nucleo/src/nucleo/batallas.rs:1552-1570`).
- El retomar del dueño puede quedar bloqueado si un enemigo ya tiene la plaza en batalla (`bloqueos()`).

---

## 12. Propiedad: conquista, ruina y cambio de dueño

Al **conquistar** una plaza:

- Se cancela el levantamiento convocado y se borra el estado «tomada».
- Se dispersan los campamentos de descontento **sin botín**; se liberan resistencias y ocupaciones.
- Se reinician los temporizadores y el orden efectivo se fija en `clamp(efectivo_anterior, −40, +30)` (si estaba tomada, −40), con el −30 de ocupación durante las 24 h de protección. El −30 necesita una **marca propia de conquista**: `protegida_hasta` también se pone al fundar y daría −30 a toda plaza nueva.
- **Los fundacionales se quedan.** No restaurar automáticamente el nivel operativo perdido por estado tomada; limpiar bonificaciones y protecciones de orden anteriores incompatibles.

En la **ruina** se amplía el filtro que hoy solo limpia los campamentos exteriores (`nucleo/src/nucleo/bandidos.rs:136-149`). Hoy la conquista no toca los campamentos de la plaza y sí resetea las políticas, la política alimentaria y el medidor de mantenimiento [C]. La ocupación tras conquista dura 90 minutos en el motor (`Docs/Mechanics/Murallas.md:310`), pero el −30 de orden dura las 24 h de protección.

---

## 13. Representación e interfaz

Decidida con el autor en maquetas el 12-12 y el 13-12. **Regla:** lo que ya existe en el cliente se queda igual y solo se añade lo nuevo; se prefiere lo que ya existe a piezas nuevas. Al jugador nunca se le dice «objetivo», sino «hacia dónde va».

**Qué ve cada uno.** El valor del orden solo lo ven los de dentro de la plaza (todos los que están en ella, también los visitantes, no solo los cargos). En el mapa del mundo, a la vista de todos, solo se ve si la plaza está **tomada** o tiene un **levantamiento convocado**, los campamentos de descontento y los pueblos o avanzadas en resistencia u ocupados. No hay cambios por tramo ni en el mapa ni en la vista de dentro de la plaza.

- **Placa «Orden» en la barra de la plaza:** barra de placas de bronce remachadas con el esmalte de cada tramo y greca; fuego a la izquierda (−100), disco solar en el 0 y corona de olivo a la derecha (+100); etiqueta colgante en cinta de bronce con cola de golondrina, solo con la cifra; el letrero «Orden» debajo, en el lado contrario a la etiqueta. Abre la pestaña «Orden».
- **Pestaña «Orden» de la ventana Estado:** tira de 20 placas con los nombres de los tramos y la raya de hacia dónde va; placa del tramo actual con su efecto y ritmo; «Por qué» (lo que suma y lo que resta, cerrando con «= Hacia aquí va el orden»); el tope por comida solo cuando frena, explicado con palabras; «Qué está pasando» con efectos y fichas de incidentes.
- **Pueblos, aldeas y atalayas:** en el mundo, resistencia = su bandera a media asta, hoguera y campos en rastrojo; ocupado = bandera rebelde negra, carros volcados en la entrada, hogueras y tiendas oscuras. En la fila de pueblos, brasas desde el borde inferior (ocupado, además, oscurecido). En la tarjeta: resistencia con el medallón de la ascua, «Produce la mitad» y la barra del orden con raya en −40; ocupado con la banda de los rebeldes (puño con lanza, gravedad 1-4 en llamas, fuerza) y «Recuperar», los efectos como iconos apagados con candado, el orden −10 y «Se van solos al pasar de −70». «Destruir» sigue.
- **Levantamiento:** convocado = estandarte rojo colgado a la derecha de la placa (puño con lanza, tiempo, llamas); cuando empieza = franja «¡Levantamiento!» con «Unirse a la defensa». En el mundo, estandartes negros en corro fuera de la muralla con hogueras y tiendas.
- **Plaza tomada:** la barra se oscurece y un sello rayado «TOMADA» tapa la placa; franja con el nivel que baja y su reloj, «no baja de 100» habitantes, llamas y «Retomar». En el mundo, banderas rebeldes, carros volcados en la puerta, hogueras y casas ardiendo. Las ventanas del riel se ven todas, pero las que no se pueden usar salen apagadas con candado («Tomada: no se puede usar»); siguen Defensa, Territorio, Estado (ver el hambre) y Almacén (solo dejar comida). «Salir al mundo» igual, sin carga del almacén ni caravanas.
- **Saqueo de caravanas:** aviso con el medallón de la carreta en llamas, el destino, reloj redondo con los 30 s y «Unirse»; lo reciben los héroes de la Facción conectados. La ficha de la batalla lleva la barra de lo que queda para entrar y la escolta; la flota, «¡Asaltada!» con cuenta atrás y luego «🛡 42 min»; en Avisos, el resultado (lo robado, o que cae el campamento y el botín).
- **Campamentos de descontento:** los mismos campamentos de hoy con la bandera rebelde negra; los exteriores y fundacionales siguen con la roja. La ficha no cambia.
- **Políticas** (Gobierno › Políticas): Presión Fiscal y Plazas Mayores llevan un chip más con el disco solar (−20 y +10).
- **Guarnición** (Defensa › Guarnición): un chip con el disco solar junto a «Tu cupo» con el orden que da (+21); en el tooltip, el máximo (+30) y G frente a G requerido. En nivel 1, el chip apagado con candado.
- **Avisos:** categoría nueva «Orden público», la primera: cuando una plaza baja a Descontento, Insurgencia, Rebelión o Colapso, cuando vuelve a Tensión o mejor y cuando aparecen campamentos, resistencias u ocupaciones, con «Ver en el mapa». El levantamiento va en Urgentes.

No se simulan ciudadanos individuales, bloqueos físicos ni ejércitos rebeldes en desplazamiento.

---

## 14. Motor y Conquest

- **Motor:** simula el orden, genera eventos, decide ubicación, objetivo, nivel, gravedad, ciclo de vida y consecuencias persistentes.
- **Conquest:** interpreta los indicadores, compone las tropas PvE, decide dificultad, escenarios y objetivos tácticos, y devuelve el resultado. El motor aplica las consecuencias al mundo. El motor no almacena composiciones de tropas rebeldes.

### Contrato [P], todo aditivo

- **Plaza propia** (el canal que ya manda nutrición y mantenimiento cada minuto): efectivo, objetivo, estructural, desglose de factores, G y G requerido. El estado lo deduce el cliente de los umbrales. El paso de minuto no sube la versión del mundo [C]. El orden **no viaja** a quien está fuera de la plaza (§13).
- **Mapa del mundo, a la vista de todos:** `tomada_desde`, el levantamiento convocado, el `origen` de los campamentos y el `Incidente` de pueblos y avanzadas (§13).
- **Campamento de bandidos:** campo `origen` (la plaza ya viaja en `asentamiento_id`).
- **Pueblo y avanzada:** mensaje `Incidente` (tipo, gravedad, desde cuándo, nivel de plaza fijado para ocupación).
- **Plaza:** `tomada_desde`.
- **Batalla:** contexto nuevo para el saqueo; otro para la estructura ocupada y para retomar la plaza; el levantamiento, como asedio con indicadores.
- **Eventos nuevos:** cambio de estado del orden, caravana saqueada, resistencia, ocupación y liberación, levantamiento convocado, cancelado y resuelto, plaza tomada y retomada.
- La aplicación de resultados de batalla ya es idempotente [C]: no hace falta un flujo nuevo.
- Sube el contrato y la foto: con el motor del 13-12 (contrato 0.64.0, foto BAN83), como mínimo 0.65.0 y BAN84, y otra vez en cada tanda. **Pide partida nueva.** `CampamentoBandidos` no tiene hoy `origen` y su `asentamiento_id` solo se rellena para el origen de plaza.

---

## 15. Recuperación e IA (BotsBrain)

Integrar prioridades en decisiones existentes, sin IA independiente ni ventajas, recursos gratuitos, inmunidades o conocimiento futuro. Puede cometer errores, colapsar y perder plazas. La resistencia solo se resuelve administrativamente.

| Estado | Prioridad |
|---|---|
| Prosperidad | Desarrollo, expansión e inversión |
| Estabilidad | Reservas, infraestructuras y guarnición |
| Normalidad | Comportamiento ordinario |
| Tensión | Diagnosticar y prevenir deterioro |
| Descontento | Corregir políticas y eliminar campamentos |
| Insurgencia | Alimentación, mantenimiento y seguridad |
| Rebelión | Suspender inversiones no esenciales y recuperar estructuras |
| Colapso | Prevenir levantamiento y organizar defensa |
| Tomada | Abastecer, asegurar rutas y preparar retoma viable |

Usar efectivo, objetivo y estructural para anticipar crisis y distinguir causas de síntomas. Escasez: abastecer y revisar política alimentaria; fiscalidad: valorar desactivación; mantenimiento: priorizar recursos; guarnición: valorar refuerzo; campamentos: misiones de limpieza; resistencias: administración; ocupaciones: recuperación militar; conquista: estabilización. No gastar innecesariamente si la plaza ya se recupera.

Fiscalidad IA: con orden efectivo u objetivo ≥20, normal; entre −10 y <20, solo necesidad económica; <−10, evitar salvo emergencia crítica; <−40, priorizar desactivación. Si discrepan, se propone aplicar el más restrictivo como criterio conservador, a validar técnicamente. No restringe a jugadores.

Redistribuir mediante logística existente, conservando reservas mínimas de donantes y evitando provocar crisis equivalentes. Durante aviso de levantamiento, mejorar orden, reducir campamentos a menos de dos, reforzar defensa y preparar héroes. Retoma según capacidad, sin ataques suicidas.

Despliegue progresivo: interpretar indicadores; políticas fiscales/alimentarias; mantenimiento/guarniciones; limpieza de campamentos; recuperación de ocupaciones; defensa y retoma; optimización logística. Cada capacidad necesaria debe preceder a la activación del incidente correspondiente. La revisión v2.2 solo disponía de copia de BotsBrain del 02-12: fiscalidad por falta de oro, sin política alimentaria ni mantenimiento, guarnición hasta 50 % del cupo y caza sin distinguir origen. Verificar versión actual.

---

## 16. Riesgos y balance

- **Espiral hambre–bandidos–hambre:** saqueo parcial, topes, intervalos, protección por caravana, recuperación y dispersión progresivas; resistencia y ocupación nunca sobre la última aldea agrícola libre.
- **Farmeo autoprovocado:** sin penalizaciones especiales (apartado 7.6).
- **Militarización:** bonus máximo +30, límites alimentarios, consumo y coste de oportunidad; la guarnición deserta con hambre.
- **Desconexión:** evolución gradual y aviso anticipado del levantamiento; no hay pérdida automática. La plaza «tomada» suspende administración y producción, pero mantiene procesos vitales y deterioro operativo sin ruina automática.
- **Equilibrio territorial:** los reinos pequeños pueden concentrar recursos; los grandes tienen más potencial pero más carga administrativa y logística. No hay límites artificiales de conquista.

**Fuera de alcance:** bloqueos de caminos, campamentos fortificados, patrullas de guarnición, ejércitos rebeldes autónomos, Facciones rebeldes permanentes, ciudad libre, composición exacta de tropas PvE desde el motor y penalizaciones especiales contra el farmeo.

---

## 17. Integración técnica y cuestiones abiertas

### 17.1 Pipeline y precisión

Leer estado consolidado del minuto anterior → calcular estructural → sumar incidentes y limitar objetivo → actualizar efectivo → aplicar factores económicos/demográficos → ejecutar sistemas existentes → procesar incidentes → consolidar. Adaptar al pipeline real sin alterar Food & Logistics. Cambios visibles en el siguiente minuto como máximo. Milésimas enteras; sumar contribuciones de guarnición antes de redondear, usando precisión existente.

### 17.2 Temporizadores, concurrencia y persistencia

Tiempo de simulación, no reloj independiente; con el servidor apagado no avanza nada. Recalcular desde ancla válida, como máximo un evento al siguiente paso si vencido; sin acumulación al alcanzar topes o faltar objetivos. Dispersión y liberación pospuestas si combate; reintentar al siguiente intervalo válido si todos bloqueados. Plaza tomada cancela generación; retoma reinicia. Levantamiento aplazado por asedio mantiene condiciones de cancelación antes del combate. Retoma bloqueada por asedio enemigo. Una reserva incompatible por campamento, caravana, héroe, estructura o plaza; reutilizar bloqueos existentes. Limpiar protección al desaparecer caravana, reservas y citas al destruir campamento, incidente al destruir estructura, eventos al arruinar plaza, convocatorias al cancelar y bloqueos al terminar. Resultados idempotentes, sin duplicar bajas, botín o propiedad. No migrar partidas.

### 17.3 Resolución sin Conquest

| Evento | Alternativa numérica | Conquest |
|---|---|---|
| Ataque a campamento | Sí | Sí |
| Saqueo sin defensores | Directo | No |
| Saqueo con defensores | Sí | Preferente |
| Intento de ocupación | Sí | No |
| Recuperación de estructura | Sí | Preferente |
| Levantamiento | Sí | Preferente |
| Retoma de plaza | Sí | Preferente |

Mismas consecuencias persistentes. No crear facciones, héroes ficticios ni escuadras rebeldes persistentes. Levantamientos y retomas necesitan calibración específica del poder numérico frente a asedios; no extrapolar tabla de ocupaciones. Conquest recibe indicadores, no composición.

### 17.4 Preguntas al agente técnico

*Respondidas en `Public_Order_System_v2.3_revision_motor_2026-12-12.md`; las decisiones que pedían están en esta v2.4.*

1. ¿Dónde incorporar orden en pipeline sin ciclos ni cambios en Food & Logistics? ¿Cómo conservar todos los factores demográficos y restricciones?
2. ¿Cómo calcular G con precisión y sin recorridos innecesarios? ¿Son alcanzables los objetivos N2–N5 con cupos actuales?
3. ¿Admite combate numérico atacante abstracto sin héroe, facción o escuadras? Calibrar poder, bajas y retorno de guarnición.
4. ¿Admite Conquest nuevos contextos, escoltas, convocatoria y entrada tardía? ¿Cómo compone retoma y levantamiento?
5. ¿Conservan los carros identidad entre viajes? ¿Cómo reservar y limpiar protección?
6. ¿Cómo abrir, aplazar, cancelar y resolver asedio sin facción atacante, impedir unión enemiga y garantizar alternativa numérica?
7. ¿Cómo suspender funciones de plaza tomada conservando nutrición, consumo, mortalidad, deserción, entrega de comida y salida de residentes? ¿Cómo impedir acarreo y retirar recursos?
8. ¿Cómo conservar deterioro operativo tras retoma/conquista y restaurarlo por mantenimiento?
9. ¿Qué acciones y prioridades existen hoy en BotsBrain? ¿Qué falta?
10. ¿Cómo garantizar determinismo, persistencia, idempotencia, limpieza, eventos tras desconexión y rendimiento con cientos de plazas?
11. Verificar contrato y versión de foto vigentes; 0.54.0/BAN77 son propuestas históricas, no versiones confirmadas.
12. Precisar reglas de recompensas de recuperación y casos de conflicto con ataques enemigos sobre estructuras ocupadas, sin introducir inmunidades no aprobadas.

## 18. Fases de implementación

Decidido el 13-12: se implementa por fases, con un PR de motor y otro de cliente por fase. Mientras Conquest no tenga las batallas nuevas, el motor las resuelve con números. BotsBrain tiene que manejar cada fase antes de activarla.


1. Medidor visible sin efectos, contrato y cliente; diagnóstico estructural y BotsBrain capaz de leer indicadores.
2. Batch inicial 24–72 h, calibrar medidor y escenarios; usar incidentes simulados de forma controlada si aún no existen, sin sustituir el motor. Repetir pruebas completas al activar cada subsistema.
3. Consecuencias económicas y demográficas independientes; políticas y mantenimiento IA.
4. Campamentos interiores y saqueos; antes de activar, BotsBrain debe gestionar alimentación, fiscalidad y limpieza.
5. Resistencia y ocupación; capacidad IA de recuperar estructuras antes de activar.
6. Levantamientos y tomada; defensa y retoma IA, alternativas numéricas y contrato antes de activar.
7. Batch integral hasta 30 días, optimización logística y calibración final.

## 19. Pruebas y balance

Usar motor real, al menos cinco semillas por escenario. 24 h para fórmulas; 72 h para incidentes; 7 días para crisis; 14 días para economía/explotación; 30 días para mundo persistente.

| Escenario | Duración | Resultado esperado |
|---|---|---|
| Plaza sana | 7 d | Estabilidad sin descontento |
| Crisis alimentaria temporal | 48 h | Deterioro y recuperación gradual |
| Hambruna prolongada | 7 d | Incidentes y posible colapso |
| Recuperación del colapso | 7 d | Vía administrativa, logística y militar viable |
| Explotación fiscal | 14 d | Beneficio inmediato frente a coste posterior |
| Facción pequeña bien administrada | 30 d | Viabilidad |
| Facción grande mal administrada | 30 d | Crisis según decisiones |
| Farmeo deliberado | 14 d | Comparar gestión sana, farmeo local y subvencionado |
| Plaza tomada | 7 d | Deterioro, consumo y mortalidad activos |
| Mundo autónomo BotsBrain | 30 d | Sin tendencia inevitable al colapso generalizado |

Registrar efectivo/objetivo/estructural y tiempo por estado; población, nacimientos, mortalidad y factores separados; reservas, nutrición, consumo y cobertura; producción, impuestos y pérdidas; carga enviada/recibida/robada y retrasos; incidentes, duración, recompensas, bajas, deserción, reposición; levantamientos convocados/cancelados/defendidos/perdidos; nivel operativo y coste de recuperación; decisiones IA. Contabilizar tiempo de héroes y subvenciones externas al evaluar farmeo. No añadir medidas especiales sin evidencia. No penalizar tamaño de facción. Mantener espirales negativas con vías de intervención, sin garantizar recuperación desde población cero.

Ajustar de forma aislada: factores objetivo → velocidades → frecuencias → efectos económicos/demográficos → poder rebelde → saqueos → condiciones y tiempos de levantamientos. Valores aprobados son baseline, no balance verificado.

### 19.1 Pruebas funcionales (archivo propuesto `crates/nucleo/tests/orden_publico.rs`)

1. Fundación +30 y tres fundacionales sin saqueo 24 h; diez exteriores excluidos del tope.
2. Hambre 24 h sin sobrepasar objetivo; 72 h respetando topes de generación y excedentes temporales en recuperación.
3. Intervalos y cambios de tramo sin aparición prematura ni acumulación; reintentos sin posición válida.
4. Saqueo conserva resto, protección 60 min entre zonas, múltiples saqueos tras expirar, limpieza al desaparecer; no crea recursos.
5. Escolta y convocatoria, entrada tardía, robo directo sin defensores, reserva exclusiva y timeout defensor.
6. Dispersión de uno cada 2 h, hasta cero con ≥−10, sin botín; no dispersar campamento reservado/en combate.
7. G cambia con bajas y asignaciones; precisión independiente de distribución de escuadras equivalentes.
8. Resistencia y ocupación excluyentes; proteger última aldea libre; intento 4 h, bajas, retorno, poder fijado y liberación 4 h.
9. Colapso sin requisito alimentario, contador consecutivo, convocatoria, aplazamiento, cancelación, protección y resolución offline.
10. Tomada: producción/crecimiento cero, consumo/mortalidad/deserción activos, entrega alimentos, sin administración, deterioro cada 24 h, campamentos activos sin nuevas apariciones.
11. Retoma −40, +20/48 h, protección 48 h, liberar ocupaciones, conservar resistencias y campamentos, no restaurar nivel operativo.
12. Conquista clamp anterior, limpieza incidentes, fundacionales conservados; ruina limpia referencias.
13. Demografía conserva bienes y Food & Logistics; sin crecimiento prohibido ni recuperación desde cero.
14. Abastecimiento entre plazas sin duplicar recursos; protección de reservas donantes IA.
15. Misma semilla determinista, equivalencia guardado/carga y recuperación tras parada; sin duplicación de recompensas o eventos.
16. Rendimiento con múltiples facciones y cientos de plazas; validar todas las alternativas numéricas y bloqueos.

---

## 20. Documentación que hay que actualizar al implementar

- **Mechanics:** `Combate.md` §6, §7.2, §8 y §9; `Generacion_Del_Mundo.md` §13; `Economia_Construccion.md` §9.1, §10, §12 y §14.6 (el archivo tiene dos apartados «14»); `Heroe_Y_Tropa.md` §7; `Murallas.md` (OCUPACION); `Diplomacia_Facciones.md` §5 y §8; `Batalla_Unity_Ciclo.md` §4; `Reloj_Y_Eventos.md`. Documento nuevo de Orden Público con sus bloques `parametros`.
- **Canon:** 1.9 (bandidos), 4.4 y 4.5, 5.12.4, 5.12.9, 5.15.3 y el glosario. El canon no tiene apartado de felicidad.
- Al implementar, este documento y la entrada 89 de `Mecanicas a desarrollar.md` se borran.

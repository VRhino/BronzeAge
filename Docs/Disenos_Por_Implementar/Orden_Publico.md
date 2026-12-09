# Orden Público — diseño cerrado (v2.2)

**Estado:** diseño **cerrado con el autor, sin implementar**. Nada de esto está todavía en `Docs/Game/` ni en `Docs/Mechanics/`.
**Origen:** «Public Order System v2.1» del autor (2026-12-09), que nació como «bandidos por descontento». Revisado contra el motor (`main` a977f7c, núcleo 0.92.0, contrato 0.53.0, foto BAN76) y cerrado con el autor el 2026-12-09.
**Cifras:** las de balance son provisionales y se calibran con un batch (fase 2). Las marcadas **[P]** son propuestas de la revisión que el autor no ha confirmado cifra a cifra.
**Sin comprobar** (fuera del repositorio del motor): lo que Conquest admite hoy y el estado actual de BotsBrain. Ver el apartado 17.

Marcas: **[C]** hecho comprobado en el código del motor; **[P]** propuesta de la revisión, sin confirmar.

---

## 0. Qué cambia respecto a la v2.1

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

Se separan el orden **objetivo** (condiciones actuales) y el **efectivo** (estado real). El objetivo se recalcula en el paso de minuto de la plaza, **antes** del resto del paso y con el estado alimentario del minuto anterior [C] (un minuto de retraso, sin importancia). El efectivo se acerca al objetivo sin sobrepasarlo.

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
- **Dos Presiones Fiscales** (el Gobernador puede activar la política de otro cargo, `asentamiento/src/politicas.rs:93`): puntúan **una vez** [P].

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
- El paso de minuto ocurre exactamente una vez por minuto y plaza, y se pone al día tras una parada del servidor [C].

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
| Hambruna | −40 | Descontento |
| Hambruna y Presión Fiscal | −60 | Insurgencia |
| Lo anterior con cuatro campamentos y una resistencia sin atender | −85 | Rebelión |
| Hambruna, Presión Fiscal, seis campamentos, dos resistencias y dos ocupaciones sin atender | −100 (clamp) | Colapso |

- **+100 es alcanzable** con políticas compatibles (Presión Fiscal y Plazas Mayores van en cargos distintos y pueden coexistir).
- **−100 solo se alcanza si además de pasar hambre nadie atiende los incidentes**, que es justo la condición del levantamiento.
- **Sin hambre no hay estados negativos graves**: lo peor sin hambre es Presión Fiscal con mantenimiento degradado (+30 −20 −25 = −15).
- **La comida castiga antes que el orden.** Desde +50, una hambruna total tarda unas 10 h en llegar a Descontento y casi 17 h en llegar a −50; la nutrición llega a 0 en unas 12 h y entonces empieza la mortalidad. El orden pesa de verdad en las crisis largas y en la recuperación.

---

## 4. Guarnición

La aportación es abstracta: representa autoridad militar, no patrullas ni escoltas. **No cambia ninguna regla de guarnición.**

### 4.1 Funcionamiento existente [C]

- No hay tropas propias de la plaza: son escuadras prestadas por héroes.
- Residentes: marcan escuadras de su campamento en guarnición (`Contenedor::Campamento` con `en_guarnicion`); no pueden sacarlas hasta retirarlas. Visitantes de la Facción: dejan escuadras de su columna (`Contenedor::Plaza`). Vuelven intactas al campamento del dueño si este abandona la Facción, la plaza se conquista o cae en ruinas.
- Asignación y retirada también desde la puerta; al retirar se respeta el Liderazgo de la columna. Lo prestado no consume el Liderazgo de la columna.
- Mercenarios personales excluidos (`nucleo/src/nucleo/salidas.rs`, `escuadras_de_guarnicion`).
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

Soldados vivos = `Escuadra.cantidad`; una escuadra aniquilada sigue ocupando cupo y cuenta 0. Cuentan residentes y visitantes asignados válidamente, aunque estén desconectados. No cuentan tropas de paso, mercenarios personales ni guarniciones de pueblos y avanzadas.

| Nivel de plaza | Cupo por héroe | G requerido | Héroes con el cupo lleno |
|---|---|---:|---:|
| 1 | 0 | sin bonus | — |
| 2 | 42 a 66 | 45 | 1 |
| 3 | 76 a 105 | 90 | 1 |
| 4 | 96 a 110 | 180 | 2 |
| 5 | 96 a 110 | 270 | 3 |

**Bonus = 30 × min(1, G ÷ G requerido).** Sin penalización por ausencia de guarnición y sin beneficio por exceso.

- **Actualización.** G se recalcula en cada paso de minuto dentro del recorrido que ya da de comer a la guarnición [P]. Hay unos 12 sitios en 7 ficheros que cambian la guarnición: un valor mantenido por eventos se desincronizaría.
- **Coste de referencia** [C]: 0,9 de trigo por soldado y hora, dividido por la saciedad. Unos 200 soldados son 180 por hora. Ese consumo y la indisponibilidad de las tropas son el coste de esta bonificación.
- **Riesgo conocido.** Tras una hambruna larga la guarnición deserta antes de que el orden llegue al fondo: el bonus y la defensa del levantamiento se esfuman solos.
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

> `tasa = base × comida × espacio × felicidad × modificador alimentario × orden`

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

- **Qué afecta:** extractores, granjas, talleres, pueblos y aldeas. **No** la recaudación, que ya tiene sus factores.
- **Cómo:** un factor nuevo en el contexto de producción, aplicado en los cinco sitios en que se calcula (granja, leñera y extractores, recetas, pueblos y aldeas) [C], y un parámetro en `Pueblo::produccion` (`asentamiento/src/pueblos.rs:347`), que usan a la vez el motor y la vista. Redondeo con `por`, en ppm.
- **Se acumula con el tramo de nutrición:** en hambruna los talleres ya van a ×0,75; con Rebelión quedarían en ×0,60.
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

- **Exteriores:** los diez de la fundación, fuera de la zona, con su comportamiento actual. Sin cambios.
- **Fundacionales:** **tres** de nivel 1 dentro de la zona, repartidos sin depender de caminos. Combatibles desde el inicio, pero sin asaltar caravanas durante las primeras 24 h. No cuentan para el tope de descontento ni se dispersan por mejora del orden. Pasadas las 24 h roban con el tramo más suave (15 % cada 60 min). No reaparecen.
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

El motor solo manda «campamento, nivel N» (contrato 0.44.0); Conquest compone las escuadras por plantilla.

### 7.3 Temporizadores [P]

- **Una cita por plaza** en la cola, con **entidad propia** (si usara la de la plaza se cancelaría junto con la oleada de los exteriores) y el instante guardado en el estado.
- La cita vence en `ancla + intervalo del tramo actual`; el ancla es la última aparición, la entrada en Descontento o la última destrucción con el tope lleno. **Nunca aparece uno de inmediato.**
- Al cambiar de tramo se recalcula con la misma ancla. Con el tope lleno no hay cita.
- Sin sitio válido se reintenta a los 30 minutos, sin gastar la tirada de nivel.
- La dispersión usa su propio instante y se cancela si el orden vuelve a empeorar.

### 7.4 Dispersión

Al bajar el tope se dispersa un campamento cada 2 h hasta alcanzarlo (seis campamentos y nuevo máximo dos: ocho horas), el **más antiguo primero**, **saltando los que están en batalla**. Con orden ≥ −10 se dispersan todos los de descontento. No afecta a fundacionales ni exteriores. Sin tirada y **sin botín**: ya existe el borrado sin botín en la ruina [C].

### 7.5 Inmunidad de la zona [C+P]

Hoy `es_presa_de_bandidos` (`nucleo/src/nucleo/bandidos.rs:385`, cuatro llamadas) da inmunidad a todo lo que está dentro de una zona y no recibe el campamento. Regla nueva: es presa quien está **fuera de toda zona** (como hoy) **o dentro de la zona de origen de un campamento interior** (`en_zona(plaza, punto)`, `nucleo/src/nucleo/zonas.rs:211`). Los campamentos interiores solo actúan dentro de su propia zona; los exteriores no cambian.

### 7.6 Botín

Un origen nuevo paga a todos por defecto [C]. Los rendimientos decrecientes son por héroe, no por plaza: frenan el farmeo pero no lo impiden. No se añaden penalizaciones especiales contra el farmeo (ya existen bajas permanentes, menor crecimiento, menor producción, consumo de guarnición y riesgo territorial); se evalúa la explotación financiada desde otras plazas antes de añadir medidas.

---

## 8. Saqueo de caravanas

Los campamentos interiores interceptan caravanas por sí mismos y alteran las rutas comerciales. Hoy el acoso es un cruce exacto del radio de 7 u (`programar_acosos`) y los de nivel 1 nunca vencen a los carreteros por tirada (defensa 26 frente a 17-23) [C], por eso el flujo es una batalla y no una tirada.

### 8.1 Cuándo se dispara

La caravana cruza el radio de **7 u** de un campamento interior de **su zona de origen** y pasa estas comprobaciones:

- La carga no está vacía (un carro vacío no se asalta ni gasta el intervalo).
- No está bajo la **protección de 60 minutos** de su último saqueo (guardada en un mapa caravana → instante; solo frente a campamentos interiores).
- Se ha cumplido el intervalo mínimo del campamento (apartado 7.2).
- Los campamentos fundacionales no actúan en sus primeras 24 h.

Valen todas las caravanas, incluidos los carros de acarreo de pueblos. Los campamentos excedentes que se están dispersando roban con el porcentaje del tramo vigente (si el tramo es «ninguno», no roban).

### 8.2 Flujo

1. **La caravana se para** y empieza una **convocatoria de 30 segundos**, como la de un asedio. El motor avisa a la Facción de la caravana.
2. Empieza la **batalla en Conquest**: un contexto PvE nuevo, como el de un campamento de bandidos. El motor manda «campamento, nivel N»; Conquest compone a los bandidos. Se enfrentan a los **héroes que se hayan unido y a la escolta de la caravana**.
3. Duración máxima 15 minutos, cinco por bando, **se permite entrar tarde** (columna a ≤ 2 u, un héroe sano que no esté ya en otra batalla; no echa a nadie). Si se agota el tiempo gana el defensor.
4. **Ganan los defensores:** cae el campamento con su botín y su experiencia; la caravana sigue sin pérdida.
5. **Ganan los bandidos:** roban el porcentaje del tramo mediante `Caravana::perder_fraccion_de_carga` [C] (`comercio/src/caravana.rs:1026`; lo robado desaparece). La caravana sigue y queda **protegida 60 minutos**. Los defensores sufren las bajas normales.
6. **Sin escolta y sin nadie que se una en los 30 s:** no se abre batalla; el robo es **directo, sin tirada**, con el mismo porcentaje y la misma protección.

### 8.3 Quién defiende

La **escolta de la caravana**, si la lleva: hoy tropas cedidas más mercenarios (`Caravana.escolta` y `Caravana.escolta_mercenarios`, `comercio/src/caravana.rs:146-191`), más cualquier héroe que se una. **La guarnición de la plaza no interviene.** Los exteriores no cambian.

### 8.4 Techo de pérdidas [D]

Un carro pierde como mucho el porcentaje del tramo (15 a 30 %) por viaje y, con la protección de 60 minutos y salidas cada 30, alrededor de la mitad de eso sobre el flujo del pueblo. No ahoga la plaza. Una caravana puede estar parada hasta unos 16 minutos por un solo campamento (30 s de convocatoria más 15 min de batalla como máximo); la protección posterior no la para.

### 8.5 Lo que falta en el motor [C]

- Contexto de batalla nuevo y su aplicación de resultado (el motor ya tiene `CampamentoBandidos`, `Caravana`, `SaqueoPueblo`…).
- **Convocatoria para ese contexto:** hoy solo el asedio la tiene (`combate/src/ciclo.rs:71`, 30 s); las demás batallas salen a Unity al abrirse.
- **Abrir la batalla sin columna con héroe:** hoy `apertura_de_acoso` (`nucleo/src/nucleo/batallas.rs:506`) solo la abre si la caravana va adjunta a una columna con algún héroe sano; una sin escolta se resuelve con números. La batalla que abre el motor (`SIN_HEROE`) no se puede cancelar por orden (`combate/src/ciclo.rs:545-555`).
- Reglas de unión para las batallas de este contexto, aviso a la Facción y contexto en el `proto/`.
- **Conquest:** en el mundo de Conquest un ataque a caravana genera una batalla que dura lo que tenga que durar y los héroes pueden entrar a defenderla. No se ha comprobado que valga para este contexto nuevo.

---

## 9. Resistencia civil

Disponible desde Insurgencia (orden efectivo < −40). Los pueblos extractores y las aldeas agrícolas pueden negarse a colaborar. No afecta a las avanzadas militares.

- Conservan propietario, nivel, construcciones y guarnición. **Producción local ×0,5** sobre la ya modificada por el orden (base 100, Insurgencia −10 %, resistencia −50 % = 45).
- Máximo simultáneo: 1 en Insurgencia, 2 en Rebelión. Limitado por las estructuras disponibles. No coexiste con una ocupación en la misma estructura.
- **No es un combate** ni se resuelve atacando la estructura: se resuelve mejorando el orden.
- **Cadencia [P]:** una nueva cada 2 h hasta el máximo del tramo, elegida al azar entre las estructuras activas sin incidente. Al bajar el máximo se retira una cada 2 h, la más antigua primero.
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
| Atalaya, fuerte, ciudadela | Suspende sus funciones |

- No coexiste con la resistencia civil ni se duplica sobre la misma estructura. Misma restricción sobre la **última aldea agrícola** que la resistencia (apartado 9).
- **El intento se resuelve siempre con números** [P], porque puede no haber nadie conectado. Si la estructura tiene guarnición, debe poder resistir con los mecanismos de combate existentes y no se ignora. Los rebeldes necesitan una **tabla de poder propia** (un campamento de nivel 1, de poder 20, perdería siempre contra los 30 mineros de serie, de 30,9): propuesta 40 / 80 / 160 según gravedad [P].
- **Recuperación militar:** una batalla como la de un campamento (el motor manda tipo, nivel y gravedad; Conquest compone las fuerzas), con resolución numérica si no hay servidores. Victoria: restablece las funciones; derrota: la ocupación sigue. Bajas y recompensas según las reglas de cada una.
- **Recuperación administrativa:** dispersión o rendición progresiva al mejorar el orden.
- **Guarnición de jugadores derrotada** [P, sin confirmar]: vuelve al campamento de su dueño con sus bajas.
- **Avanzada «en ruinas» no es «ocupada»** [C]: las ruinas borran guarnición, obra y ocupantes (`nucleo/src/nucleo/avanzadas.rs:846`).
- **Se reutiliza** [C]: la resolución con poder fijo contra un bando (`combate/src/bandidos.rs:118`, `resolver_emboscada`), las guarniciones y los bloqueos de batalla. **Es nuevo:** el campo de incidente en pueblo y avanzada, comprobarlo en cada función de la avanzada (visión, depósito, reabastecimiento, entrada), impedir que salga el carro, un contexto de batalla para recuperar la estructura y los indicadores del contrato.

---

## 11. Levantamiento popular y estado «tomada»

El levantamiento es un evento PvE de asedio contra la plaza. No hay ejército rebelde persistente ni Facción rebelde.

### 11.1 Activación y convocatoria

Condiciones simultáneas:

- Orden efectivo **exactamente −100** durante **12 h consecutivas**.
- Al menos **cuatro campamentos de descontento** activos (no cuentan fundacionales ni exteriores).
- Sin protección fundacional, sin levantamiento activo, sin asedio incompatible y sin la protección posterior.

Se convoca con **24 h de antelación** y se notifica a la Facción. **No hay ventanas de asedio** ni se espera a la entrada 81 de `Mecanicas a desarrollar.md` (conquista programada, sin implementar). Si en el momento fijado la plaza tiene otra batalla (`bloqueos()` [C]: dos batallas sobre la misma plaza son imposibles), el levantamiento se **aplaza**. El motor comunica plaza objetivo, nivel, gravedad, cantidad y niveles de campamentos y momento; Conquest decide la composición exacta y la dificultad. El motor no reserva escuadras rebeldes.

Técnicamente [C+P]: una cita cancelable por generación, como el fin de la protección (`nucleo/src/nucleo/conquistas.rs:114-118`).

### 11.2 Prevención

Se cancela antes del combate si el orden efectivo llega a **−40 o más**, o si quedan **menos de dos** campamentos de descontento activos. La Facción puede actuar militar o administrativamente.

### 11.3 Defensa y resolución

Se reutilizan las reglas de asedio y guarnición, incluida la participación de tropas prestadas con el dueño desconectado o herido.

- **Victoria defensora:** conserva la plaza. **48 h sin nuevas convocatorias**, con campo propio (no sirve `protegida_hasta`, que también bloquea los asedios de jugadores, `combates.rs:730` [C]). No se recupera el orden automáticamente.
- **Victoria rebelde:** la plaza pasa al estado **«tomada»** (apartado 11.4).
- **Cancelación:** conserva la plaza; los incidentes restantes siguen su ciclo normal.

No hay pérdida automática de propiedad por llegar a −100. No se paga recompensa en monedas: solo se pagan contra otra Facción [C].

**Lo que falta en el motor [C]:** un asedio exige hoy un ejército con Facción (`combates.rs:751-752`, `batallas.rs:1560`: «sin Facción, no se conquista nada») y no se puede cancelar una batalla abierta por el motor. Hace falta abrir un asedio sin ejército atacante, poder cancelarlo antes de que empiece y que ningún enemigo del dueño pueda sumarse al bando rebelde. El ticket sí admite un bando sin Facción ni héroes: el acoso de bandidos ya lo usa (`batallas.rs:507-521`).

### 11.4 El estado «tomada»

**Cuándo:** los rebeldes ganan el levantamiento. **No cambian el dueño ni la Facción.** No hay «ciudad libre», ni Facción nueva (`Asentamiento.faccion` es un `u32` obligatorio con unos 300 usos [C]).

**Mientras dura:**

- El orden efectivo queda **congelado en su valor** (−100).
- La **producción vale 0, fija**.
- **Todo lo demás queda congelado**: el consumo de comida (nadie come ni muere), el crecimiento, los pueblos, las aldeas, los carros de acarreo y las avanzadas.
- Su dueño **no puede dar ninguna orden** sobre ella (código de rechazo nuevo).
- Los **residentes y la guarnición se quedan dentro**. Los residentes **pueden salir**, aunque no puedan mandar sobre la plaza.
- Se **deteriora**: baja **un nivel operativo cada 24 h hasta el nivel 1**, sin llegar nunca a ruinas.
- **Cualquier enemigo puede asediarla y conquistarla** con las reglas normales (si no, serviría de defensa contra asedios inminentes, y el sabotaje de rutas facilita tomarla). Al conquistarla se borra el estado.

**Cómo se retoma:** el dueño lanza y gana una **batalla PvE** contra los rebeldes. Al retomarla, bonificación para recuperarse más rápido: el **orden efectivo pasa a −40** y el **objetivo sube +20 durante 48 h**.

**Cómo encaja en el motor [D sobre C]:**

- Reutiliza el flag `ocupado` de la economía (mantenimiento congelado, crecimiento y recaudación a la mitad: `nucleo/src/nucleo/construccion.rs:263,297`), pero **sin plazo y con producción 0**.
- Campo nuevo `tomada_desde` en la plaza (foto BAN77), código de rechazo para las órdenes del dueño y una **rama nueva en `consecuencias_de_batalla`**, que hoy solo conquista (`nucleo/src/nucleo/batallas.rs:1552-1570`).
- El retomar del dueño puede quedar bloqueado si un enemigo ya tiene la plaza en batalla (`bloqueos()`).

---

## 12. Propiedad: conquista, ruina y cambio de dueño

[P] Al **conquistar** una plaza:

- Se cancela el levantamiento convocado y se borra el estado «tomada».
- Se dispersan los campamentos de descontento **sin botín**; se liberan resistencias y ocupaciones.
- Se reinician los temporizadores y el orden efectivo se fija en un valor conocido (la base, +30), con el −30 de ocupación durante las 24 h de protección.
- **Los fundacionales se quedan.**

En la **ruina** se amplía el filtro que hoy solo limpia los campamentos exteriores (`nucleo/src/nucleo/bandidos.rs:136-149`). Hoy la conquista no toca los campamentos de la plaza (`conquistas.rs:62`) y sí resetea las políticas, la política alimentaria y el medidor de mantenimiento [C]. La ocupación tras conquista dura 90 minutos en el motor (`Docs/Mechanics/Murallas.md:310`), pero el −30 de orden dura las 24 h de protección.

---

## 13. Representación e interfaz

Se usa la representación existente de campamentos con un indicador de origen. La resistencia civil y su penalización se muestran sobre la estructura; la ocupación, con indicador visible y acceso al PvE; el levantamiento, sobre la plaza con la fecha prevista. No se simulan ciudadanos individuales, bloqueos físicos ni ejércitos rebeldes en desplazamiento.

**Panel de la plaza:** orden efectivo, objetivo, tendencia, estado, desglose de factores, cobertura militar (G y G requerido), efectos económicos y demográficos por separado, incidentes activos y límites, avisos de levantamiento. Se notifican los cambios relevantes, la aparición de incidentes y las convocatorias, no cada variación del medidor.

---

## 14. Motor y Conquest

- **Motor:** simula el orden, genera eventos, decide ubicación, objetivo, nivel, gravedad, ciclo de vida y consecuencias persistentes.
- **Conquest:** interpreta los indicadores, compone las tropas PvE, decide dificultad, escenarios y objetivos tácticos, y devuelve el resultado. El motor aplica las consecuencias al mundo. El motor no almacena composiciones de tropas rebeldes.

### Contrato [P], todo aditivo

- **Plaza propia** (el canal que ya manda nutrición y mantenimiento cada minuto): efectivo, objetivo, desglose de factores, G y G requerido. El estado lo deduce el cliente de los umbrales. El paso de minuto no sube la versión del mundo [C].
- **Campamento de bandidos:** campo `origen` (la plaza ya viaja en `asentamiento_id`).
- **Pueblo y avanzada:** mensaje `Incidente` (tipo, gravedad, desde cuándo).
- **Plaza:** `tomada_desde`.
- **Batalla:** contexto nuevo para el saqueo; otro para la estructura ocupada y para retomar la plaza; el levantamiento, como asedio con indicadores.
- **Eventos nuevos:** cambio de estado del orden, caravana saqueada, resistencia, ocupación y liberación, levantamiento convocado, cancelado y resuelto, plaza tomada y retomada.
- La aplicación de resultados de batalla ya es idempotente [C]: no hace falta un flujo nuevo.
- Sube el contrato (0.54.0 desde el actual) y la foto (BAN77). **Pide partida nueva.**

---

## 15. Recuperación e IA

- **Vía administrativa:** alimentos, impuestos, mantenimiento, políticas, Aedas y guarnición. **Vía militar:** limpiar campamentos, escoltar caravanas, recuperar estructuras, defender asedios. Combatir los síntomas no resuelve las causas; corregir las causas no elimina al instante los incidentes. La resistencia civil solo se resuelve por la vía administrativa.
- **BotsBrain y la administración IA** siguen las mismas reglas que los jugadores, sin inmunidades. Según una copia del 02-12 [C] activa Presión Fiscal cuando le falta oro, no usa la política alimentaria, no mira el mantenimiento y guarnece hasta el 50 % del cupo; su caza de campamentos no distingue dentro o fuera de la zona.
- **Reglas mínimas antes de desplegar los campamentos interiores:** no activar Presión Fiscal con el orden bajo, usar la política alimentaria. Sin ellas los bots entrarían en espiral.
- **Coste [D]:** el medidor y los temporizadores son unas sumas por plaza y minuto; lo único caro es recorrer héroes, que ya se hace dos o tres veces por paso (`heroes.rs:141`, marcado como atajo) y de donde debe salir G. Hasta 9 campamentos más por plaza no cambian el coste de forma apreciable.

---

## 16. Riesgos y balance

- **Espiral hambre–bandidos–hambre:** saqueo parcial, topes, intervalos, protección por caravana, recuperación y dispersión progresivas; resistencia y ocupación nunca sobre la última aldea agrícola libre.
- **Farmeo autoprovocado:** sin penalizaciones especiales (apartado 7.6).
- **Militarización:** bonus máximo +30, límites alimentarios, consumo y coste de oportunidad; la guarnición deserta con hambre.
- **Desconexión:** evolución gradual y aviso anticipado del levantamiento; no hay pérdida automática. La plaza «tomada» se congela, no se arruina.
- **Equilibrio territorial:** los reinos pequeños pueden concentrar recursos; los grandes tienen más potencial pero más carga administrativa y logística. No hay límites artificiales de conquista.

**Fuera de alcance:** bloqueos de caminos, campamentos fortificados, patrullas de guarnición, ejércitos rebeldes autónomos, Facciones rebeldes permanentes, ciudad libre, composición exacta de tropas PvE desde el motor y penalizaciones especiales contra el farmeo.

---

## 17. Valores provisionales y huecos conocidos

- **Cifras por calibrar con el batch** (fase 2): los puntos de los factores, los tramos, los porcentajes de robo y los pesos demográficos y de producción.
- **Poder de los rebeldes de una ocupación** 40 / 80 / 160, por encima de la guarnición de serie [P].
- **Orden inicial tras conquistar** (+30) y destino de la guarnición de jugadores derrotada en una ocupación [P].
- **Conquest, sin comprobar:** si admite un atacante PvE sin composición del motor en un asedio, campamentos dentro de una zona, el contexto de saqueo con escolta y la convocatoria de 30 s para él.
- **BotsBrain,** solo se leyó una copia del 02-12.
- **Mecánica sin definir de la tomada:** cómo se compone la batalla PvE para retomarla (Conquest).

---

## 18. Fases de implementación

1. **Medidor visible, sin efectos.** Estado nuevo por plaza, objetivo y efectivo, factores, guarnición, bloque de parámetros en Mechanics, contrato y cliente. Foto BAN77. Permite verlo en un playtest antes de encender nada.
2. **Batch de orden público.** Simulación de crisis de 24 a 72 h para calibrar los valores. Va antes que los efectos [C: ningún batch actual simula una crisis de hambre con políticas].
3. **Consecuencias económicas y demográficas.** Factor de producción y factor demográfico independiente.
4. **Campamentos interiores y saqueo.** Orígenes, inmunidad, temporizadores, dispersión, contexto de saqueo con convocatoria, contrato y Conquest. Antes de desplegar: reglas mínimas en BotsBrain.
5. **Resistencia civil y ocupación rebelde.**
6. **Levantamiento y estado «tomada».** Requiere abrir un asedio sin ejército atacante y cancelarlo.

---

## 19. Pruebas previstas

Archivo nuevo `crates/nucleo/tests/orden_publico.rs`:

1. Plaza recién fundada: objetivo inicial y tres fundacionales que no asaltan 24 h.
2. Los diez exteriores no cuentan para el tope.
3. Hambre de 24 h: el efectivo baja hacia el objetivo sin pasarlo.
4. Hambre de 72 h: nunca más campamentos que el tope del tramo.
5. Ninguna aparición antes de su intervalo ni en bucle al cambiar de tramo.
6. Caravana saqueada: conserva el resto y no se la saquea dos veces en su protección.
7. El saqueo toma el porcentaje del tramo y no crea recursos; con escolta se abre la batalla, sin escolta y sin nadie, robo directo.
8. Recuperación: el orden sube y se dispersa uno cada 2 h.
9. Con ≥ −10 se dispersan todos, sin botín.
10. Un campamento en combate no se dispersa.
11. Retirar la guarnición baja el objetivo; devolverla lo sube.
12. Levantamiento: se convoca, se aplaza si hay otra batalla, se cancela si mejora y se resuelve sin jugadores.
13. Plaza tomada: congelada, producción 0, sin órdenes del dueño, deterioro cada 24 h, retomada con −40 y +20 durante 48 h, y conquista por un enemigo.
14. Conquista: se reinician efectivo, temporizadores e incidentes.
15. Una plaza sana que abastece a otra no duplica recursos.
16. Sin nadie conectado evoluciona igual y el hash coincide tras guardar y cargar.

---

## 20. Documentación que hay que actualizar al implementar

- **Mechanics:** `Combate.md` §6, §7.2, §8 y §9; `Generacion_Del_Mundo.md` §13; `Economia_Construccion.md` §9.1, §10, §12 y §14.6 (el archivo tiene dos apartados «14»); `Heroe_Y_Tropa.md` §7; `Murallas.md` (OCUPACION); `Diplomacia_Facciones.md` §5 y §8; `Batalla_Unity_Ciclo.md` §4; `Reloj_Y_Eventos.md`. Documento nuevo de Orden Público con sus bloques `parametros`.
- **Canon:** 1.9 (bandidos), 4.4 y 4.5, 5.12.4, 5.12.9, 5.15.3 y el glosario. El canon no tiene apartado de felicidad.
- Al implementar, este documento y la entrada 89 de `Mecanicas a desarrollar.md` se borran.

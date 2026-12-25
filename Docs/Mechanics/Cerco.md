# El cerco

El cerco es la única forma de asediar una ciudad, para conquistarla, arrasarla o hacer vasalla a su Facción (decisión del autor, 2026-12-22; arrasar sustituye a saquear desde el 2026-12-23). `Atacar` contra una ciudad se rechaza con `cerco.hace_falta`. La guerra contra todo lo demás (columnas, caravanas, pueblos, avanzadas, campamentos) no cambia.

Las cifras salen del bloque `CERCO` (§6) y aquí se citan por su nombre.

> **Implementado en Rust (2026-12-24, rediseño del 23-12).** Arrasar (§3.8), reconquista y turno sin tope (§3.4) y el tablón del cerco de los dos bandos (§3.11).
>
> **Implementado en Rust (2026-12-25).** Armas de asedio (§3.12).

## 1. Alcance y fuentes

- **Reglas puras:** `crates/combate/src/cerco.rs` (cifras, hora local, peso, turno, descanso, horario de Madrid).
- **Estado:** `crates/nucleo/src/estado_cercos.rs` (foto `BAN101`).
- **Núcleo:** `crates/nucleo/src/nucleo/cerco.rs` y `cerco/{plantar,campamento,armas,turno,asalto,brechas,salidas,finales}.rs`; el tablón del cerco, en `crates/nucleo/src/nucleo/{tablon,tablon_cerco}.rs` (§3.11).
- **Fuera de esa carpeta:** `batallas.rs` (ticket, unirse, fin de batalla, bloqueos), `combates.rs` (números), `dentro.rs` (entrar y salir), `murallas.rs`, `levantamiento.rs`, `rebeldes.rs`, `pueblos.rs`, `columnas.rs`, `traslado.rs`, `proyeccion/`.
- Cómo se resuelve el choque: [`Combate.md`](Combate.md) §6 y [`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md).

## 2. Modelo de datos

`EstadoCercos`:

| Campo | Qué guarda |
|---|---|
| `cercos` | Cada `Cerco`: plaza, atacante, defensor, líder que lo plantó, posición del campamento, `plantado_en`, `hora`, `primera_hora`, lo pagado, si es de `reconquista`, la `dotacion` (soldados y héroes al plantar), almacén y sus `ampliaciones`, `armas` de cada clase y la que se está `armando`, `sin_viveres_desde`, última salida ganada, cita, batalla, elección |
| `plazas` | Brechas abiertas, descanso, `arrasada_hasta` y `reconquista` (Facción y hasta cuándo) de una ciudad |
| `vetos` | `(facción, plaza)` → no puede cercarla hasta |
| `horas` | Hora de asalto de cada Facción y su cambio pendiente |
| `dias_cerrados` | Por Facción defensora, último día con el turno cerrado |

El campamento es un lugar: `Ubicacion::Cerco`, `Contenedor::Cerco`, id `cerco-N`. `Estado.desfase_local` pasa del tiempo de mundo a la hora de Madrid.

Todo lo mueve el paso de minuto de la plaza (`sincronizar_cercos`), sin citas propias en la cola: reconciliar, alimentar, brechas, armas, cerrar el turno, abrir asaltos y cerrar elecciones, en ese orden.

## 3. Algoritmos

### 3.1 La hora de asalto

- Cada Facción tiene una hora en punto entre `horaMinima` y `horaMaxima`, la misma para todas sus ciudades. Nace con `horaDePartida`. Es pública.
- La cambia solo el Rey (`FijarHoraDeAsalto`). Vale pasados `cambioDeHoraMinutos`. Pedir la vigente cancela el cambio pendiente.
- Un cerco guarda la hora del defensor al plantarse. Un cambio posterior no la mueve.
- Es hora de Madrid. El servidor manda `AjustarHora` y los asaltos ya citados conservan su hora de reloj ([`Reloj_Y_Eventos.md`](Reloj_Y_Eventos.md)). Un nivel 5 sin jugar reserva también al ajustar sus dos días. Sin servidor (pruebas, batch) el desfase es 0.

### 3.2 Plantar

`PlantarCerco` lo da el Líder de un ejército, sano, fuera de batalla y que no sea formación, con la columna a `radioEncuentro` o menos del borde de la ciudad. El campamento queda donde está la columna. Se exige, además:

1. Que la ciudad sea de otra Facción, sin alianza ni vasallaje en ningún sentido y sin señora común (`son_amigas`). No vale la traición al atacar.
2. `prestigioMinimo` de prestigio (no se pide al reconquistar, §3.4).
3. Que la ciudad no esté protegida.
4. Que la Facción no tenga ya un cerco allí ni un veto.
5. Que el héroe sea el Rey o un General.
6. Que los carros (los de la columna y sus caravanas adjuntas) traigan `costePorNivel` por el nivel de la ciudad; reconquistando, esa cifra × `fraccionCosteReconquista`.
7. Que no esté junto a un campamento de mercenarios.
8. Que el campamento admita a todos los héroes del ejército.

Plantar es la declaración de guerra: sin guerra, se rechaza con `guerra.confirmar` salvo `declara_guerra`, que la declara con su arrastre por vasallaje. Se cobra, se pone el cerco, se avisa (`cerco.plantado`) y el ejército entra en el campamento. `primera_hora` es la primera hora de asalto del defensor pasados `avisoMinimoMinutos`.

### 3.3 El campamento

- **Quién entra:** la Facción atacante y, si su Rey admite otras en ataques, quien podría unirse a ellos (`cerco_admite`). Se entra y se sale como en una avanzada (`EntrarEnCerco`, `SalirDeCerco`).
- Al entrar en el campamento el ejército se deshace, como al entrar en una avanzada (`dentro.rs::entrar_en_sitio` → `desarmar_columna`).
- Al salir, cada héroe sale con su columna personal, y vuelven a juntarse con `OrganizarEjercito` y `UnirseEnCampo` (`salir_de_sitio`; prueba `al_salir_del_campamento_cada_heroe_va_en_su_columna_y_se_vuelven_a_juntar`).
- **Guarnecer y retirar** (`GuarnecerCerco`, `RetirarDeCerco`): desde dentro o a la puerta. Retirar respeta el Liderazgo. Quien cambia a una Facción que el campamento no admite recupera su guarnición en su campamento base.
- **Desconectarse** dentro es salir del mundo, como en el mapa (decisión del autor, 2026-12-23: quien está desconectado no está en el mundo, ni dentro ni fuera del campamento). Se va con su columna y con los de su Séquito que estén en el campamento y no combatan; no come, no ataca, no defiende y nadie puede atacarle. La guarnición que dejó se queda. Al volver aparece en el sitio del campamento: si sigue en pie y le admite, dentro (`volver_al_campamento`); si no, en el mapa ([`Presencia_Y_Convocatoria.md`](Presencia_Y_Convocatoria.md) §7).
- **El almacén tiene tope** (decisión del autor, 2026-12-23): de cada recurso cabe hasta `almacenInicial` al plantar. El tope es por recurso: llenarlo de trigo no quita sitio a la madera.
- **Ampliar** (`AmpliarAlmacenDeCerco`): el Rey, un General o el Líder que lo plantó, dentro o a la puerta. Cada ampliación sube el tope al siguiente de `almacenAmpliaciones`, vale al momento y se paga con la madera y la piedra que guarda el campamento. No se devuelve al levantarlo. Con una batalla en curso, `batalla.bloqueado`.
- **Depositar** (`DepositarEnCerco`): cualquier recurso de los carros, hasta el tope (el sitio libre se cuenta en unidades enteras). Lo que no cabe se queda en el carro; si no cabe nada, `cerco.almacen_lleno`. **Repostar** (`RepostarEnCerco`): el Líder llena sus víveres con trigo del almacén.

**La comida** (`alimentar_cercos`):

- Necesidad = `comidaDelCampamento` × la ración de una columna acampada, por la tropa y los héroes que hay (guarnición y columnas de los de dentro). Nunca menos que la de la `dotacion`: vaciar el campamento no lo abarata.
- Sale primero del trigo del almacén y después de los víveres de las columnas de dentro. Esas columnas no consumen por su cuenta.
- Si falta, se avisa una vez (`cerco.sin_viveres`, solo al atacante) y la tropa pierde ración y deserta con las reglas de siempre.
- Un cerco sin cita cuya `primera_hora` ya pasó, con `hambreEsperandoTurnoMinutos` seguidos sin víveres, se levanta. Sin castigo y sin devolución.

**Levantar** (`LevantarCerco`): el Rey, un General o el Líder que lo plantó, dentro o a la puerta.

- Sin cita: vuelve `fraccionReembolso` de lo pagado y el almacén, lo que quepa en el carro de su columna. El resto se pierde.
- Con cita: cuenta como no presentado (§3.8).
- Con el asalto en curso o la elección pendiente: `cerco.en_asalto`.

### 3.4 El turno

Una Facción defensora sufre un asalto al día como mucho, sea cual sea la ciudad. `cerrar_turno` lo decide `cierreDeTurnoMinutos` antes de la hora de asalto más temprana de ese día.

```
peso          = prestigio × (1 + reputación ÷ divisorDeReputacion)
peso de turno = peso × (1 + esperaPorDia × días enteros desde primera_hora)
```

1. Aspiran los cercos contra esa Facción cuya `primera_hora` cae a esa hora o antes.
2. No pueden: el que ya tiene cita, batalla o elección, el que frena el descanso y el de una ciudad protegida a esa hora.
3. Va delante de todos quien reconquista. Va detrás de todos quien, hace menos de `lazoRotoMinutos`, rompió con el defensor una alianza o un vasallaje, o se rebeló contra él.
4. Después, mayor peso de turno. Empate: el que plantó antes.

El elegido recibe la cita con su peso de ese momento (`cerco.turno_cerrado`). El día queda cerrado aunque nadie pueda. Una ciudad de nivel 5 recibe dos fases y reserva también el día siguiente.

La espera suma **sin tope** (decisión del autor, 2026-12-23): un cerco que lleva el tiempo suficiente adelanta a cualquiera.

**Descanso.** Frena a quien pese igual o menos que quien asaltó, hasta `descansoMinutos` contados por días: un asalto del día en que vence ya pasa. Es por ciudad. La espera sigue sumando pero no lo salta. **Una ciudad arrasada** descansa `descansoArrasadaMinutos` y frena a cualquiera, pese lo que pese, también a quien reconquista.

**Reconquista.** Quien pierde una ciudad porque otra Facción **se la queda** tiene `plazoReconquistaMinutos` para plantarle un cerco con ventaja: cuesta `fraccionCosteReconquista`, no pide `prestigioMinimo`, va el primero del turno (por delante del lazo roto y del peso) y no lo frena el descanso normal. El derecho se gasta al plantar; los demás rechazos (protección, veto) siguen. No lo da una anexión, una fusión, un levantamiento ni una ruina. Si la ciudad vuelve a cambiar de manos por `quedarsela`, pasa a la nueva perdedora y los cercos de reconquista ajenos pierden la ventaja.

### 3.5 El asalto

- La convocatoria se abre `convocatoriaMinutos` antes de la cita y cierra a la hora en punto (`mirar_asaltos`, `cerco.asalto_convocado`). Si la ciudad está bloqueada por otra batalla o una elección, espera. Si el bloqueo acaba dentro de la convocatoria, se abre recortada; si a la hora sigue (p. ej. un levantamiento o una retoma alargados por reasignaciones), la cita pasa al siguiente día libre a la misma hora, como con el servidor parado, y las dos Facciones reciben `cerco.asalto_aplazado` con la hora nueva (`turno.rs::aplazar_cita`).
- Es una batalla `Contexto::Asedio`, con `BATALLA.capacidad.asedio` héroes por bando. Dura `duracionSinMurallaMinutos` sin ningún recinto en pie y `duracionConMurallaMinutos` con alguno, aunque esté dañado. Las dos fases del nivel 5 (Murallas e Interior) usan la duración con muralla.
- Se abre sin héroes. La guarnición de la ciudad entra sola. El atacante se une (`UnirseABatalla`) desde **dentro del campamento**; el defensor, desde dentro de la ciudad. Durante la convocatoria se puede entrar en la ciudad y en el campamento.
- Quien cambió de Facción después de `plantado_en` no entra en ningún bando (`cerco.recien_llegado`), ni él ni su guarnición.
- Los mercenarios de Séquito «Contigo» que están en el campamento entran con su comandante: al cerrarse la convocatoria llenan los huecos libres en el orden de `combate::seleccion::seleccionar`, sin quitar plaza a quien ya está (`sumar_sequitos_al_asalto`). Si el comandante se une más tarde, entran con él mientras quepan; si no se une, no entran.
- Los mercenarios de Facción no atacan plazas (`mercenario.sin_orden`).
- Ningún mercenario cuenta para «presentado» ni para «jugado de verdad».

**Con números** (partida sin servidores de batalla; `resolver_asalto_con_numeros`): a la hora atacan todos los héroes de dentro del campamento que puedan, hasta la capacidad, sin unirse. Defiende la defensa de la plaza de siempre, con su muralla menos las brechas. Sin defensores con soldados, gana el atacante.

**Sin resultado:**

| Caso | Qué pasa |
|---|---|
| Con servidores y nadie en el ataque a la hora | No presentado |
| Ningún servidor la coge y vence | Se resuelve con números |
| En curso y se agota el tiempo | Gana el defensor |
| Empate | Gana el defensor |

**Jugado de verdad:** `descansoHeroes` héroes no mercenarios en el ataque y, además, ganar o que la batalla dure `descansoBatallaMinutos`. Con números bastan los héroes.

**Dos fases:** ganar Murallas cita Interior al día siguiente a la misma hora (`cerco.fase_ganada`). No hay nada entre medias. La bandera del Tesoro sigue igual ([`Combate.md`](Combate.md) §8.1).

### 3.6 Brechas y muralla

`mirar_brechas`:

- Como mucho una brecha cada `brechaCadaMinutos` por ciudad, la cerquen cuantos la cerquen, y `brechasAbiertas` a la vez.
- La abre el primer cerco del turno que lleve `brechaCadaMinutos` puesto, tenga `brechaMadera` en su almacén, no esté sin víveres (no hace falta trigo en el almacén: el campamento come también de las columnas de dentro) y no haya sufrido una salida ganada en `salidaCadaMinutos`.
- Son `brechaCeldas` celdas de muro seguidas (sin puertas) y levantadas del recinto de referencia, elegidas con el generador. Sin sitio, ni se abre ni se cobra.

`RepararBrecha` (Gobernador o Maestro de Obras) paga esas celdas a su precio. Tarda `brechaObraMinutos` con algún cerco puesto y, sin cerco, lo que tarden en levantarse. Las brechas no se cierran solas, tampoco al irse el cerco. Abandonar el recinto las borra.

Una brecha resta sus celdas a la muralla con números (`multiplicador_de_plaza`) y va en el ticket. **Puerta abierta:** si la ciudad tiene un cerco y su orden está en colapso, resta otras `brechaCeldas` y el ticket lo dice (`puerta_abierta`).

### 3.7 Salidas y lo que corta el cerco

**Salida:** `Atacar` contra el campamento (`atacar_cerco`). La da un ejército de cualquier Facción en guerra con la atacante (o que la declare), a cualquier hora, salvo con el campamento en batalla, el cerco asaltando, el asalto inminente o una salida ganada hace menos de `salidaCadaMinutos`.

- Defienden la guarnición del campamento y quien esté dentro.
- Con servidores y alguien que defienda: batalla `Contexto::Cerco`, como la de una avanzada, sin convocatoria. Si no, números al momento, sin muralla.
- Si gana: se lleva hasta `fraccionSalidaViveres` del trigo, lo que quepa en sus carros, destruye un arma de asedio (§3.12) y no hay brecha ni otra salida en `salidaCadaMinutos`. El campamento sigue en pie. La chatarra es suya.
- Si pierde: la chatarra va al almacén del campamento, hasta su tope; la que no cabe se pierde. Hecho en los dos casos: `cerco.salida`.

**Con un cerco puesto:**

- Los carros de pueblos y aldeas no salen (`salir_acarreo`).
- No se convoca un levantamiento. Uno ya convocado sigue ([`Orden_Publico.md`](Orden_Publico.md)).
- No se traslada la capital (`cerco.capital_cercada`).
- La puerta de la ciudad sigue como siempre: sus dueños pueden volver a defenderla.

**Asalto inminente** (desde `bloqueoMinutos` antes de la cita hasta que se abre la batalla): no hay salida, ni retoma, ni sofocar, y el levantamiento convocado espera (`cerco.asalto_inminente`).

### 3.8 Finales

**Gana el atacante:** se abre la elección (`cerco.eleccion`) durante `eleccionMinutos`. Elige el Rey atacante o, si no está conectado, el Líder que lo plantó (`ElegirFinDeCerco`). Sin respuesta, quedársela. Mientras, la ciudad y el campamento están bloqueados como en batalla: el perdedor no vacía nada.

| Fin | Qué pasa |
|---|---|
| **Quedársela** | La conquista de siempre ([`Combate.md`](Combate.md) §8) con el saqueo del oro. El almacén del campamento pasa a la ciudad, lo que quepa. Da el derecho de reconquista (§3.4) |
| **Arrasarla** | El saqueo del oro. El almacén del campamento vuelve a los carros. La ciudad baja a `nivelTrasArrasar` (abajo) y sigue con su dueño, o cae en ruinas (`cerco.arrasada`) |
| **Vasalla** | Acaba la guerra entre las dos y nace el vasallaje, con un tributo opcional de un recurso, hasta `tributoMaximo` de lo que la vasalla produce de él. No puede rebelarse en `sinRebelionMinutos`. Solo si la ciudad ganada es su **capital** (`capital_de`; decisión del autor, 2026-12-23): con otra, `cerco.no_es_la_capital`. No se ofrece si ya es vasalla de otra. El almacén vuelve a los carros. Hay descanso con `descansoHeroes` (`cerco.vasallaje`) |

**Arrasar** (decisión del autor, 2026-12-23; `finales.rs::arrasarla`, `combate::conquista::aplicar_arrasado`). `nivelTrasArrasar` da el nivel en que queda según el que tenía: del 1 al 5, ruinas, 1, 2, 2 y 3. En orden:

1. Se saquea el oro, antes de dañar el Tesoro. Los demás recursos de la ciudad no se tocan.
2. Bajan el nivel alcanzado y el operativo; la obra de ascenso se pierde, las decisiones de la ciudad de los niveles perdidos se borran y sobra la población que no cabe en el techo nuevo. El nivel más alto que tuvo queda apuntado: volver a subir no premia ni canta otra vez.
3. Los edificios que no están en `edificiosQueSeSalvan` quedan arrasados: repararlos cuesta y tarda `fraccionReconstruccionArrasado` de **todo lo invertido, mejoras incluidas**, y vuelven con su nivel interno ([`Economia_Construccion.md`](Economia_Construccion.md) §8). Uno que pide un nivel perdido no se repara.
4. La muralla se queda sin levantar; volver a levantarla cuesta y tarda `fraccionReconstruccionArrasado` ([`Murallas.md`](Murallas.md)). Las brechas se borran.
5. El medidor de mantenimiento vuelve al inicial y no se cobra durante `sinMantenimientoArrasadaMinutos`.
6. La ciudad descansa `descansoArrasadaMinutos` (§3.4) y pierden su cita los cercos que la tenían sin batalla abierta.

Dueño, cargos, residentes, pueblos y avanzadas siguen igual, y la tierra no encoge. Los residentes que siguen son los héroes: los Aedas residentes viven donde hay un Palacio activo, así que al arrasar se van. Una ciudad tomada por los rebeldes se arrasa igual y sigue tomada. La de nivel 1 cae en ruinas (motivo `arrasada`, con quien la arrasó de ganador): sus residentes se reubican y, si era la última plaza de su Facción, queda derrotada.

**Antes de elegir se ve lo que daría cada final** (`opciones_de_fin`, decisión del autor, 2026-12-23): el oro del saqueo, el nivel en que quedaría la ciudad al arrasarla (`nivel_al_arrasar`; 0 = ruinas), el tributo máximo por minuto de cada recurso y, si no puede hacerse vasalla, por qué. Sale de las mismas cuentas que aplica cada final y se rehace cada minuto mientras dura la elección.

El oro saqueado es `OCUPACION.fraccionSaqueoOro` del robable, directo a las plazas de residencia de los héroes de las columnas vencedoras ([`Combate.md`](Combate.md) §8.1).

**Pierde el atacante** (`perder_asalto`):

- `fraccionBotinDelDefensor` del almacén pasa al defensor, hasta donde quepa. El resto se destruye.
- Veto de `vetoMinutos` sobre esa ciudad.
- Si se jugó de verdad, la ciudad descansa.
- La guarnición vuelve viva al campamento base de cada héroe y los de dentro salen a la puerta.

**No presentado:** lo mismo, sin descanso y con `noPresentarseReputacion`.

### 3.9 Cuándo se levanta solo o cambia de defensor

`reconciliar_cercos`, en el paso de minuto y tras una conquista. Un cerco con batalla no se toca hasta que acaba.

Cuando un cerco se levanta, por lo que sea, quien estaba dentro del campamento sale al mapa con lo suyo (`heroe.expulsado`, `motivo` 5, `cerco_levantado`).

- **Se levanta sin castigo ni devolución:** la ciudad desaparece (ruinas), la Facción atacante desaparece, deja de haber guerra con el defensor (paz, alianza, vasallaje) o la ciudad pasa a una Facción amiga de la atacante.
- **La ciudad cambia de dueño** (conquista, anexión, fusión) a una no amiga: el cerco sigue contra el nuevo, con guerra declarada si no la había, su hora, `primera_hora` nueva, sin cita ni elección y sin la espera acumulada (`cerco.cambia_de_defensor`).
- **La atacante es anexionada o fusionada:** el cerco pasa a la Facción que queda, que declara la guerra a la defensora si no la tenía; si son amigas, se levanta sin castigo.
- **Ciudad tomada por los rebeldes:** se conquista también con cerco. Su dueño puede retomarla mientras tanto.

### 3.10 `AbrirAsalto` (administración)

Para probar en vivo y en las pruebas. Planta sin prestigio, coste ni veto, mete a todos en el campamento y cita a `convocatoriaMinutos`, con la convocatoria ya abierta. Mantiene los demás rechazos y exige soldados.

### 3.11 El tablón del cerco

El cerco tiene tablón desde que se planta, con dos clasificaciones: la del campamento (`Cerco.clasificacion`, la ven la Facción atacante y quien está dentro) y la de la ciudad cercada (`Cerco.clasificacion_defensora`, solo la Facción defensora). Las acciones que ayudan (abastecer, materiales, y en la salida y el asalto los dos bandos; escolta y cortar convoyes solo el atacante) suman en el momento, sin aceptarlas, y dan Participación en la plaza de residencia. El Rey, un General o quien plantó cuelgan hasta `delMando` encargos, que pagan solo Participación. Al acabar, `cerco.acabado` lleva los tres primeros atacantes (`primeros`), que van a la crónica; si la ciudad cambia de defensor, la clasificación defensora empieza de cero. Tareas, puntos, cifras (`ENCARGOS.cerco`) y pruebas, en [`Participacion.md`](Participacion.md) §6. Cada suma emite `cerco.ayuda`.

### 3.12 Las armas de asedio

El asalto lleva las escalas, arietes y torres que el atacante haya armado en su campamento con madera llevada hasta allí (decisión del autor, 2026-12-24; `cerco/armas.rs`). No salen de la Carpintería ni viajan: solo hace falta la tecnología. La madera se trae en los carros, como cualquier otro recurso (`DepositarEnCerco`).

`armas` (§6) da, de cada una, su `madera`, los `minutos` de obra, la `tecnologia` que ha de tener la Facción atacante, el nivel de muralla desde el que sirve (`murallaMinima`) y cuántas caben a la vez en un asedio (`tope`; sin él, las que se quieran). Unas `escalas` son un juego de cuatro.

**Armar** (`ArmarEnCerco`): lo ordena quien puede ampliar el almacén, dentro o a la puerta.

- Se arma **una cada vez**. La madera sale del almacén al empezar y no se devuelve.
- El arma sirve si algún recinto en pie de la ciudad es de `murallaMinima` o más. Sin muralla no se arma nada y contra una empalizada, solo arietes.
- El `tope` cuenta las armadas y la que se arma. Una destruida deja su hueco.
- Al acabar la obra (`mirar_armas`) queda armada y se avisa al atacante (`cerco.arma_lista`).
- En una ciudad de nivel 5, tras ganar las Murallas ya no se arma (`cerco.en_asalto`).

**En el asalto:**

- El ticket lleva las que están armadas al abrirse la convocatoria (`ContextoAsedio.armas`), y en ese momento salen del campamento: se gastan, se usen o no. La que se está armando no va.
- En una ciudad de nivel 5 van a la fase de Murallas; la de Interior va sin ninguna.
- Con números no cambian nada (decisión del autor, 2026-10-19).

**Se pierden:** una salida ganada destruye la que se está armando o, si no hay, la que más madera cuesta de las armadas (`cerco.salida` lleva `armaPerdida`). Al levantarse el cerco se pierden todas.

El campamento pide en el tablón la madera del arma más cara que aún puede armar, si es más que la de una brecha o la próxima ampliación (`madera_de_la_mejor_arma`): traerla suma en «Materiales» (§3.11).

Fuertes, ciudadelas, retomas y levantamientos no tienen campamento de cerco: su ticket no lleva armas.

## 4. Qué ve cada uno

- **El tablón**: clasificación, encargos del mando y lo que falta en el campamento (atacante y quien está dentro); clasificación defensora y lo que falta en la ciudad (defensora).
- **La reconquista** (`reconquista_faccion_id`, `reconquista_hasta_ms`), `arrasada_hasta_ms` y `Cerco.reconquista` se ven en la ciudad y en el cerco.
- **Las dos Facciones** reciben el cerco. En la vista, también quien ve el campamento o la ciudad.
- **Público:** atacante, defensor, líder, posición, hora, `primera_hora`, cita, peso, peso de turno, lazo roto, elección, salidas vetadas y batalla.
- **Solo la Facción atacante y quien está dentro:** almacén, sus ampliaciones, las armas de asedio y la que se arma, consumo, `sin_viveres_desde`, guarnición y, con la elección abierta, lo que daría cada final.
- La ciudad muestra brechas y descanso a quien la ve. La hora de asalto y su cambio pendiente van en la Facción y en el directorio.
- La crónica cuenta a las dos Facciones: plantado, turno cerrado, asalto convocado, asalto aplazado, brecha abierta, elección y acabado.
- El peso, el peso de turno y el lazo roto se rehacen al tocarse el cerco, no con el paso del tiempo (`shortcut:` en `proyeccion/propios.rs`).

## 5. Rechazos

| Código | Cuándo |
|---|---|
| `cerco.hace_falta` | `Atacar` contra una ciudad |
| `cerco.desconocido` | No hay tal cerco |
| `cerco.amigos` | Alianza, vasallaje o señora común |
| `cerco.sin_prestigio` | Menos de `prestigioMinimo` |
| `cerco.ya_la_cercas` | La Facción ya tiene un cerco allí |
| `cerco.derrota_reciente` | Veto vigente |
| `cerco.solo_rey_o_general` | Plantar, levantar, ampliar el almacén o armar sin mando |
| `cerco.sin_materiales` | No llega para plantar, para ampliar el almacén, para armar o para cerrar una brecha |
| `cerco.faccion_ajena` | El campamento no admite a un héroe |
| `cerco.fuera_de_la_puerta` | Ni dentro ni a la puerta |
| `cerco.no_estas_dentro` | Salir o retirar lo que no está dentro; unirse al asalto desde fuera del campamento |
| `cerco.nada_que_depositar` | La columna no lleva ese recurso |
| `cerco.almacen_lleno` | No cabe ni una unidad más de ese recurso |
| `cerco.almacen_al_maximo` | No quedan ampliaciones |
| `cerco.sin_tecnologia` | La Facción atacante no tiene la tecnología del arma |
| `cerco.arma_no_sirve` | La ciudad no tiene una muralla contra la que sirva |
| `cerco.armas_al_maximo` | Ya están todas las que admite el `tope` |
| `cerco.ya_se_arma` | El campamento está armando otra |
| `cerco.en_asalto` | Levantar o atacar el campamento en pleno asalto o elección; armar tras ganar las Murallas |
| `cerco.asalto_inminente` | Salida, retoma o sofocar con el asalto encima |
| `cerco.salida_reciente` | Ya se le ganó una salida |
| `cerco.recien_llegado` | Cambió de Facción después de plantarse |
| `cerco.hora_invalida` | Fuera de `horaMinima`–`horaMaxima` |
| `cerco.sin_eleccion` | No hay nada que elegir |
| `cerco.no_eliges_tu` | No te toca elegir |
| `cerco.vasallaje_imposible` | El defensor ya es vasallo |
| `cerco.no_es_la_capital` | Hacer vasalla a la Facción sin haber ganado su capital |
| `cerco.tributo_excesivo` | Tributo sobre `tributoMaximo` |
| `cerco.sin_rebelion_aun` | Rebelión antes de `sinRebelionMinutos` |
| `cerco.brecha_desconocida` | La ciudad no tiene esa brecha |
| `cerco.brecha_en_obra` | Ya se está cerrando |
| `cerco.capital_cercada` | Trasladar la capital con una ciudad cercada |

Además usa `guerra.confirmar`, `combate.plaza_propia`, `combate.plaza_protegida`, `combate.solo_un_ejercito`, `combate.sin_faccion`, `combate.sin_atacantes`, `combate.lejos`, `combate.proteccion_de_campamento`, `batalla.bloqueado` y `murallas.sin_cargo`.

## 6. Parámetros

Las cifras las aprobó el autor el 2026-12-22 (las del almacén, el 2026-12-23; las de las armas, el 2026-12-24) y están por calibrar.

<!-- parametros:CERCO -->
```json
{
  "horaMinima": 18,
  "horaMaxima": 23,
  "horaDePartida": 21,
  "cambioDeHoraMinutos": 10080,
  "avisoMinimoMinutos": 2880,
  "costePorNivel": { "madera": 750, "oro": 300 },
  "comidaDelCampamento": 4,
  "prestigioMinimo": 50,
  "divisorDeReputacion": 200,
  "esperaPorDia": 0.25,
  "lazoRotoMinutos": 10080,
  "cierreDeTurnoMinutos": 1440,
  "descansoMinutos": 4320,
  "descansoHeroes": 5,
  "descansoBatallaMinutos": 10,
  "brechaCadaMinutos": 1440,
  "brechasAbiertas": 3,
  "brechaMadera": 200,
  "brechaCeldas": 4,
  "brechaObraMinutos": 1440,
  "salidaCadaMinutos": 1440,
  "fraccionSalidaViveres": 0.3,
  "noPresentarseReputacion": -25,
  "vetoMinutos": 10080,
  "fraccionReembolso": 0.5,
  "fraccionBotinDelDefensor": 0.5,
  "tributoMaximo": 0.1,
  "sinRebelionMinutos": 10080,
  "nivelTrasArrasar": [0, 1, 2, 2, 3],
  "edificiosQueSeSalvan": ["centroUrbano", "vivienda", "granja", "lenera", "almacen", "granero"],
  "descansoArrasadaMinutos": 10080,
  "sinMantenimientoArrasadaMinutos": 1440,
  "plazoReconquistaMinutos": 10080,
  "fraccionCosteReconquista": 0.5,
  "duracionSinMurallaMinutos": 30,
  "duracionConMurallaMinutos": 45,
  "bloqueoMinutos": 60,
  "convocatoriaMinutos": 10,
  "eleccionMinutos": 10,
  "hambreEsperandoTurnoMinutos": 1440,
  "almacenInicial": 1500,
  "almacenAmpliaciones": [
    { "tope": 3000, "madera": 300, "piedra": 150 },
    { "tope": 4500, "madera": 600, "piedra": 300 },
    { "tope": 6000, "madera": 900, "piedra": 450 }
  ],
  "armas": {
    "escalas": { "madera": 100, "minutos": 15, "tecnologia": "carpinteria_militar", "murallaMinima": 2 },
    "ariete": { "madera": 400, "minutos": 60, "tecnologia": "carpinteria_militar", "murallaMinima": 1, "tope": 2 },
    "torre": { "madera": 1200, "minutos": 240, "tecnologia": "trabajos_asedio", "murallaMinima": 2, "tope": 4 }
  }
}
```
<!-- /parametros -->

## 7. Hechos

Entrar y salir usan además `jugador.entra_en_cerco`, `ejercito.entra_en_cerco` y `jugador.sale_de_cerco`.

<!-- eventos -->
```json
[
  "cerco.plantado", "cerco.acabado", "jugador.entra_en_cerco", "ejercito.entra_en_cerco", "jugador.sale_de_cerco",
  "cerco.sin_viveres", "cerco.arma_lista", "cerco.turno_cerrado", "cerco.hora_cambiada", "cerco.asalto_convocado", "cerco.asalto_aplazado", "cerco.fase_ganada",
  "cerco.brecha_abierta", "cerco.brecha_en_obra", "cerco.brecha_cerrada", "cerco.salida", "cerco.ayuda",
  "cerco.eleccion", "cerco.arrasada", "cerco.vasallaje", "cerco.cambia_de_defensor"
]
```
<!-- /eventos -->

`cerco.acabado` lleva `motivo`: 0 retirada, 1 sin castigo, 2 hambre, 3 asalto perdido, 4 no presentado, 5 quedársela, 7 vasalla, 8 arrasarla (el 6, saquearla, ya no existe). `cerco.acabado` lleva además `primeros` (§3.11).

## 8. Invariantes y pruebas

Pruebas en `crates/nucleo/src/nucleo/cerco/pruebas*.rs`.

| Regla | Prueba |
|---|---|
| Solo el cerco asalta una ciudad | `atacar_una_ciudad_se_rechaza_y_solo_el_cerco_la_asalta` |
| Plantar y sus rechazos | `plantar_cobra_declara_la_guerra_mete_al_ejercito_y_guarda_la_dotacion`, `plantar_rechaza_cada_condicion_que_no_se_cumple`, `planta_el_lider_del_ejercito_y_no_otro_general_que_va_en_el`, `dos_vasallas_de_la_misma_senyora_no_se_cercan` |
| Comida y mínimo de la dotación | `el_campamento_come_cuatro_veces_una_columna_acampada_y_no_baja_de_su_dotacion`, `sin_viveres_la_guarnicion_deserta_y_el_cerco_que_espera_turno_se_levanta_a_las_24_horas`, `con_el_carro_y_los_viveres_llenos_el_campamento_aguanta_casi_tres_dias` |
| Almacén: tope, ampliaciones y quién las manda | `el_almacen_del_campamento_tiene_tope_y_se_amplia_con_la_madera_y_la_piedra_que_guarda`, `levantar_y_ampliar_son_del_rey_un_general_o_quien_lo_planto` |
| Turno, un asalto al día, descanso | `el_turno_se_cierra_24_horas_antes_y_lo_gana_el_de_mas_peso`, `un_asalto_al_dia_por_faccion_aunque_le_cerquen_dos_ciudades`, `el_descanso_frena_a_quien_pesa_igual_pero_no_a_quien_pesa_mas_y_esperar_no_lo_salta`, `con_el_triple_de_peso_enfrente_nueve_dias_de_espera_se_llevan_el_turno`, `arrasada_nadie_la_asalta_durante_7_dias_tampoco_quien_pesa_mas_ni_quien_reconquista`, `el_descanso_es_por_ciudad_la_otra_de_la_misma_faccion_se_puede_asaltar`, `jugado_de_verdad_pide_cinco_heroes_y_diez_minutos_de_batalla`, `con_numeros_el_descanso_pide_cinco_heroes` |
| Hora de reloj | `al_cambiar_la_hora_de_verano_los_asaltos_conservan_la_hora_de_reloj`, `con_el_servidor_parado_a_la_hora_del_asalto_pasa_al_siguiente_dia_libre`, `al_ajustar_la_hora_el_nivel_5_sin_jugar_reserva_tambien_su_segundo_dia`, `cambiar_la_hora_de_asalto_no_mueve_un_cerco_ya_plantado`, `si_otra_batalla_tiene_la_ciudad_a_la_hora_el_asalto_pasa_al_siguiente_dia_libre` |
| Armas de asedio | `armar_pide_mando_tecnologia_muralla_que_la_admita_madera_y_sitio`, `el_arma_se_paga_al_empezar_tarda_lo_suyo_y_solo_la_armada_va_al_asalto_y_se_gasta`, `una_salida_ganada_destruye_la_que_se_arma_o_la_de_mas_madera_y_deja_su_hueco`, `el_campamento_pide_la_madera_del_arma_mas_cara_que_aun_puede_armar` |
| Asalto | `solo_quien_esta_en_el_campamento_ataca`, `nadie_en_el_campamento_a_la_hora_es_no_presentado`, `si_ningun_servidor_la_coge_se_resuelve_con_numeros_al_vencer`, `el_nivel_5_se_juega_en_dos_dias_y_solo_la_segunda_decide`, `perder_las_murallas_no_lleva_al_interior`, `con_numeros_quien_cambio_de_faccion_no_pelea_en_ningun_bando` |
| Mercenarios | `crates/nucleo/tests/mercenarios_cerco.rs` |
| Brechas y salidas | `sin_hacer_nada_llegan_varias_brechas_reparando_solo_la_ultima_y_ganando_salidas_ninguna`, `diez_cercos_abren_una_sola_brecha_al_dia_y_la_abre_el_primero_que_puede`, `una_salida_ganada_se_lleva_el_treinta_por_ciento_y_no_se_repite_en_un_dia`, `la_brecha_no_exige_trigo_en_el_almacen_solo_no_estar_sin_viveres`, `en_una_salida_defiende_el_campamento_quien_este_dentro` |
| Finales | `quedarsela_conquista_y_pasa_el_almacen_del_campamento`, `arrasar_deja_cada_nivel_en_el_que_dice_la_tabla_y_la_ciudad_sigue_con_su_duenyo`, `arrasar_la_de_nivel_1_la_deja_en_ruinas_reubica_a_sus_residentes_y_derrota_a_su_faccion`, `arrasar_roba_el_oro_antes_de_dañar_y_deja_en_pie_lo_que_sostiene_la_ciudad`, `una_ciudad_tomada_que_se_arrasa_sigue_tomada`, `una_ciudad_arrasada_sin_ordenes_no_cae_en_ruinas_en_30_dias`, `hacerla_vasalla_acaba_la_guerra_y_no_se_rebela_en_siete_dias`, `solo_la_capital_hace_vasalla_a_su_faccion`, `mientras_se_elige_la_ciudad_y_el_campamento_no_se_tocan`, `arrasar_se_lleva_el_treinta_por_ciento_del_oro_y_nada_de_los_demas_recursos` |
| Reconquista | `quien_la_perdio_la_cerca_a_mitad_de_precio_y_asalta_antes_que_uno_de_mas_peso`, `al_octavo_dia_la_reconquista_ya_no_vale`, `el_derecho_pasa_al_siguiente_perdedor_y_quedarsela_se_lo_quita_al_cerco_de_reconquista_ajeno` |
| Tablón del cerco | `crates/nucleo/src/nucleo/cerco/pruebas_tablon.rs`: `abastecer_guarda_el_resto_y_suma_en_el_momento_y_lo_comido_del_campamento_hay_que_reponerlo`, `los_materiales_solo_suman_mientras_hagan_falta`, `el_mando_cuelga_hasta_tres_y_su_encargo_se_suma_al_automatico`, `la_ciudad_cercada_suma_en_su_tablon_lo_que_no_se_llevo_un_encargo_ni_habia_sacado`, `en_la_ciudad_los_materiales_suman_lo_que_piden_las_brechas`, `escoltar_suma_a_quien_llega_con_carga_sin_ser_el_lider_una_vez_al_dia`, `cortar_un_convoy_suma_una_vez_al_dia_por_rival_y_cumple_el_encargo_de_cortarlo`, `rechazar_una_salida_suma_a_los_de_dentro_una_vez_al_dia_por_rival`, `acudir_al_asalto_suma_a_quien_esta_dentro_a_la_hora_de_cada_bando_y_cada_dia` |
| Castigos | `perder_el_asalto_reparte_el_almacen_veta_y_descansa`, `no_presentarse_cuesta_reputacion_y_no_da_descanso` |
| Cambio de dueño | `dejarse_conquistar_por_un_amigo_no_levanta_los_cercos_de_los_demas`, `anexionada_la_atacante_el_cerco_pasa_a_la_que_queda`, `anexionada_o_fusionada_la_defensora_los_cercos_siguen_contra_la_que_queda`, `el_dueno_retoma_la_ciudad_tomada_y_el_cerco_sigue` |
| Entrar y salir del campamento | `un_tercero_entra_en_el_campamento_si_el_rey_admite_otras_y_no_es_amigo_del_defensor`, `al_levantarse_el_cerco_los_de_dentro_salen_con_el_motivo_cerco_levantado` |
| Quien está desconectado no está en el campamento | `quien_se_desconecta_en_el_campamento_sale_del_mundo_y_al_volver_esta_dentro_y_se_une_al_asalto`, `si_el_cerco_se_levanta_con_un_heroe_desconectado_no_sale_al_mapa_hasta_que_vuelve_y_con_lo_suyo`, `quien_esta_desconectado_ni_come_en_el_campamento_ni_se_presenta_al_asalto`, `al_caer_la_ciudad_quien_estaba_dentro_desconectado_no_sale_al_mapa_hasta_que_vuelve`; `mercenarios_cerco.rs`: `el_sequito_sale_del_mundo_con_su_comandante_y_vuelve_con_el_al_campamento`, `el_mercenario_que_combate_no_sale_del_mundo_con_su_comandante` |
| Lo que corta y lo que no | `con_la_ciudad_cercada_su_dueno_se_muda_a_ella_y_vuelve_a_la_base`, `con_un_cerco_puesto_se_atacan_las_caravanas_y_columnas_de_la_sitiadora` (`crates/nucleo/tests/combate.rs`), `con_un_cerco_puesto_la_plaza_no_manda_carros` (`crates/nucleo/tests/pueblos.rs`) |
| Unirse durante la convocatoria | `entrar_o_salir_durante_la_convocatoria_reenvia_el_lado_para_unirse` (`crates/nucleo/tests/batalla_unity.rs`) |
| Lo que se ve | `el_almacen_el_consumo_y_la_guarnicion_solo_los_ve_el_atacante_y_quien_esta_dentro`, `lo_que_daria_cada_final_lo_ve_solo_el_atacante_y_se_rehace_cada_minuto_mientras_elige` |

## 9. Casos límite

- Un amigo con mucho prestigio puede dar descanso con un asalto amañado. Le cuesta tropa, campamento y el veto.
- Arrasarla da su propio descanso, aunque el asalto no llegara a «jugado de verdad».
- Al retirarse solo vuelve lo que cabe en el carro de quien da la orden. El ejército ya está deshecho dentro del campamento.
- Con números atacan todos los de dentro del campamento, también un «Contigo» cuyo comandante no esté.
- Quien estaba en el mapa justo en el punto del campamento y se desconecta, al volver aparece dentro si el campamento le admite.
- Las caravanas adjuntas de quien se desconecta en el campamento vuelven solas a su origen, como en el mapa.

## 10. Divergencias

Ninguna abierta.

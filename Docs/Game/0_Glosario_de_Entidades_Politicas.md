# Glosario de Entidades Políticas

Consultar este documento ante cualquier duda de terminología — el resto de documentos asume estas definiciones.
## Jugador
Persona real que juega. En cada mundo juega con **un único Héroe** (abajo): todo lo que hace dentro del mundo —residir, liderar, poseer escuadrones, ocupar cargos, combatir— lo hace su Héroe. Cuando el canon dice que un jugador hace algo en el mundo, lo hace a través de él.

## Héroe
El personaje con el que un Jugador está en el mundo (Doc 5.16). **Cada Jugador tiene exactamente un Héroe en cada mundo**: pertenece a esa partida, no a la cuenta, y no se puede cambiar por otro dentro de ella. Pertenece a como mucho una Facción (puede no tener) y reside en un único sitio: un asentamiento de su Facción o un campamento de mercenarios (Doc 2.5).

Es el dueño de sus escuadrones: **los escuadrones son del Héroe, no del asentamiento** (Doc 5.4), estén donde estén, y tiene como mucho UNO de cada tropa (Doc 5.8). Tiene un valor de **Liderazgo** (Doc 5.11) que limita cuántos puede llevarse consigo a la vez.

**Está SITUADO en el mundo** (Doc 1.10): en todo momento está dentro de un asentamiento, dentro de una columna en el mapa, dentro de un campamento de mercenarios, o desconectado. No es un observador que flota sobre el mapa: **solo ve el interior del asentamiento en el que está físicamente**, y solo puede dar órdenes ahí. Nace dentro de un campamento de mercenarios que elige; sale al mundo cuando quiere y funda con una Caravana de Fundación (Doc 1.3, 1.8).

**Combate por sí mismo**, como un personaje de Conquest: clase, nivel y experiencia, atributos, perks, equipo e inventario (Doc 5.1 y 5.16). No muere: al perder una batalla queda **Herido** (abajo) y, si fue en mundo abierto, entrega la mitad de su carro.

## Héroe bot
Héroe que maneja un programa en vez de una persona (2026-10-04, D52-D58). Nace como cualquiera, dentro de un campamento de mercenarios (Doc 1.9b), y juega por los mismos comandos que un humano; ninguna Facción nace asentada ni es «NPC» (Doc 1.3, 5.15.6). En batalla lo maneja la IA de Conquest.

## Mercenario contratado
Héroe que **crea y mueve el juego** (sin cuenta ni jugador detrás, 2026-12-03; Doc 7.9) y que un cargo de una Facción humana contrata en el tablón de un campamento de mercenarios (Doc 7). Es **ciudadano con marca** (temporal o permanente) de esa Facción mientras dura el contrato, y su contrato cuelga de una **plaza** (Doc 7.3): nunca Rey ni cargo, no deja la Facción por su cuenta y solo ataca o se une a un ejército con la orden que se lo permite, que el juego cumple por él. No tiene economía propia (Doc 7.10). Ningún jugador ni cuenta se ofrece como mercenario.

## Séquito
Los hasta cuatro mercenarios que un **jugador** lleva a sus órdenes (Doc 7.8, 2026-12-02): contratados por él con un **contrato personal**, que paga él y no los hace miembros de su Facción, o **cedidos** por su Facción de entre sus permanentes. Solo les manda ese jugador, su **comandante**. Las plazas las abre su **Mando**, una carrera aparte del nivel del héroe (1 plaza, 2 con Mando 10, 3 con 25 y 4 con 50), y cada pareja de comandante y mercenario tiene su **lealtad**, que abarata sus contratos personales. Por defecto cada uno va **con su comandante** («Contigo»). El comandante elige y fija el equipo de cada uno (con piezas suyas en préstamo, que vuelven a su mochila o a su consigna) y su loadout, y puede juramentar a uno para que su contrato no venza nunca.

## Recluta y Miembro
Los dos rangos corrientes de un ciudadano (rediseño del 23-12; Doc 2.5). Quien entra en una Facción es **Recluta**: no saca del almacén, no funda para ella ni recibe cargos. Lo asciende a **Miembro** el Rey, el Embajador o el Gobernador de la ciudad donde reside. Por encima están el Embajador y el Rey.

## Encargo
Tarea con paga que un cargo cuelga en el tablón de su ciudad o de su Facción, o que aparece en el tablón de un cerco (Doc 2.5.2). Cumplirlo da Participación.

## Columna personal
Un Héroe solo, moviéndose por el mapa. Nace cuando sale de su residencia por su cuenta (Doc 1.10), lleve tropas o no. Es la misma ENTIDAD que un Ejército en el motor, pero **no es un Ejército** a efectos de reglas: elige destino libremente y lo rectifica cuando quiera, no puede llevar caravanas adjuntas, y nadie puede unirse a ella: dos viajeros que se cruzan no forman un ejército por sí solos, aunque tres o más sí pueden organizar uno en campo (Doc 5.12.1, 5.14.4).

Se disuelve al entrar en su residencia, o al unirse a un Ejército o a una formación en campo (Doc 5.14).

## Escuadrón / Tropa / Unidad
Son **tres conceptos distintos** y conviene no mezclarlos — la jerarquía de entidades es **Héroe → Escuadrón → Unidad**, y "tropa" es el TIPO, no la instancia:

- **Escuadrón:** la entidad. El grupo de soldados que un Héroe recluta y comanda como un bloque. Un Héroe tiene muchos escuadrones, pero **no más de uno de cada tropa en toda la partida**, esté donde esté. Persiste como identidad (nombre, nivel y experiencia) aunque se quede sin unidades (Doc 5.4). Nunca queda herido: sus bajas son siempre permanentes. Es lo que se cuenta: "tres escuadrones".
- **Tropa:** el TIPO de escuadrón — "Milicia de lanceros", "Honderos", "Arqueros con arco compuesto"… El catálogo completo está en Doc 5.8. Determina el poder por unidad, el equipo que cuesta reclutarlo, cuántas unidades trae y su coste de Liderazgo (Doc 5.11). Un escuadrón **jamás cambia de tropa**: subir de nivel lo hace más fuerte, nunca lo convierte en otro (Doc 5.8).
- **Unidad:** cada soldado individual dentro de un escuadrón. Las bajas son permanentes (permadeath, Doc 5.4).

> **"Tropa" se usa además en sentido colectivo** en todos los documentos ("las tropas consumen raciones", "mantenimiento de tropas", "reclutar tropas"), igual que en castellano corriente. Eso es deliberado y no choca: en singular y referido a un catálogo es el tipo; en plural y genérico es el colectivo. **La entidad contable es siempre el escuadrón** — y por eso lleva ese nombre, para que "tropa" quede libre para los otros dos usos.
## Campamento de mercenarios
Enclave neutral del mundo abierto (Doc 1.9b): no es de ninguna Facción, no tiene zona de influencia, no se puede atacar y no desaparece. Se puede residir en él, y es la casa de quien se queda sin asentamiento; también se puede reclutar, comprar y refundar desde él (Doc 1.9b). No confundir con el *Campamento* de un héroe (arriba) ni con un campamento de bandidos (Doc 1.9).

## Guarnición
Los escuadrones que cada Héroe residente **asigna** a la guarnición de su asentamiento, dentro de un cupo por héroe que dan los edificios de ese asentamiento, por el factor de las decisiones de la ciudad; no gasta su Liderazgo. Los maneja la IA del juego y defienden aunque su héroe no esté. El resto de escuadrones guardados en el asentamiento no combaten sin su héroe. Un asentamiento recién conquistado queda sin guarnición (Doc 5.15.3 y 5.15.5). El Liderazgo de la guarnición de la plaza suma además al **orden público** (Doc 4.7.2).

## Campamento
Donde un Héroe guarda los escuadrones que no lleva consigo; está en el asentamiento donde reside. Puede estar en un asentamiento o en un campamento de mercenarios (abajo). El estado de huérfano ya no existe (Doc 5.15.2).

## Ejército
Una columna nacida de **salir con su Líder** (con política de unión) desde un asentamiento, que se mueve por el mapa como **una sola entidad** (Doc 5.12). Lo que la hace un Ejército es cómo salió, no cuántos van dentro: puede empezar con uno solo y crecer según se le suman los demás. Cada uno sigue limitado por su propio Liderazgo, y **todos son de la misma Facción**: ni aliados ni neutrales pueden marchar dentro de una columna ajena (Doc 5.14.1).

**Se origina en un asentamiento o se forma en campo con tres o más héroes** (Doc 5.14.4), y **ser un Ejército es una identidad, no un recuento**: uno al que se le van separando miembros hasta quedar en uno solo **sigue siendo un Ejército** — conserva su Líder, su identidad de ejército y sus caravanas. Lo contrario también: una Columna personal no se convierte en Ejército porque alguien se le sume. La diferencia práctica está en Doc 5.12.1.

Un Ejército **nunca se queda vacío en campo abierto**: el último miembro es siempre su Líder y el Líder no puede separarse, así que para deshacerlo se entra en una plaza o campamento (Doc 5.14).

Mientras está en campaña, un ejército **no come del almacén de su asentamiento**: lleva sus víveres (tope por Héroe, Doc 5.13) y, aparte, un carro de carga por Héroe, de capacidad fija. Puede además llevar **caravanas adjuntas** que amplían su alcance, y que pueden ir cargadas de mercancía (escolta de caravanas, Doc 5.13.2-5.13.3). Si el ejército es derrotado en campo abierto, entrega la mitad de su carro y cada caravana adjunta pierde la mitad de sus carros con su carga, que van al botín del vencedor (la que se queda sin carros desaparece). Si lleva la Caravana de Fundación, el encuentro con otro ejército es una **batalla de caravana**: se disputan los carros, con su carga dentro, y no hay mitad del carro (Doc 5.15.1c; decisiones de Víctor, 2026-12-11 (batallas de caravana)).

Cancelar la marcha **detiene la columna donde está** (no hay vuelta automática); para deshacerla se entra en una plaza o campamento (Doc 5.12.6).

## Líder (de un Ejército)
El Héroe que **formó** el Ejército. No es un cargo político —no tiene nada que ver con los de Doc 2.2— sino el mando de una columna concreta mientras dura su campaña.

**El Líder no puede separarse** (Doc 5.14): para irse tiene que **elevar a otro integrante a Líder**, y entonces sí. De ahí sale, sin necesidad de enunciarla aparte, que un Ejército nunca se quede vacío en campo abierto — el último que queda es siempre el Líder.

Si se **desconecta**, el mando pasa solo al integrante con más antigüedad: no puede irse queriendo, pero una caída de conexión no deja a la columna sin mando. Y nunca falta candidato —todos los que van dentro son de su misma Facción—, así que mientras quede alguien hay Líder.

Fija además la **política de unión** de su columna al formarla, responde las peticiones cuando esa política es *preguntar* —y si no contesta en 10 segundos, la petición se da por rechazada—, y es **el único que puede cancelar la marcha**: el resto, si no quiere seguir, se separa.

## Herido
Estado de un Héroe tras perder una batalla. Lo sufre **todo héroe que Unity da por derrotado y que participó**, y dura **2 minutos**. Mientras dura, nadie puede perseguirle ni atacarle, y él tampoco puede perseguir ni entrar en batallas: lo primero evita el acoso en cadena al mismo viajero; lo segundo, que la inmunidad se use de escudo para depredar sin riesgo. Como es por héroe, una columna se puede atacar mientras lleve algún héroe sano; si todos sus héroes están heridos, nadie puede tocarla (Doc 5.16.4).

Los escuadrones nunca quedan heridos: sus bajas son siempre permanentes.

## Batalla
Con servidores de batalla, todo combate se juega como una partida aparte en Unity, también bot contra bot; sin ellos se resuelve con números (Doc 5.10). Mientras dura, **el mundo sigue**: solo queda bloqueado lo que interviene —la plaza asediada, o las columnas y la caravana que combaten, que en el mapa se ven como la batalla en su punto— y los héroes que combaten. Los héroes de la Facción de un bando pueden **unirse** a él mientras quede sitio. Quien la inició puede cancelarla antes de que empiece la partida (Doc 5.15.1). Los héroes del bando que pierde quedan **Heridos**, salvo en las batallas contra rebeldes (Doc 5.16.4).

## Cerco
La única forma de atacar una ciudad: un ejército planta un campamento a su puerta, el asalto se cita a la hora que tiene fijada la Facción defensora y quien gana elige quedársela, arrasarla o, si es la capital, hacer vasalla a su Facción (Doc 5.6).

## Huérfano
**Ya no existe** (2026-10-02). Era el héroe sin residencia ni campamento. Ahora quien pierde su casa —por conquista, ruina o dejándola— pasa en el acto a residir en el campamento de mercenarios más cercano al sitio que perdió (Doc 1.9b, 5.15.5), con sus escuadrones. Solo quedan sin campamento los héroes aún sin Facción.

## Almacén personal
Lo que un Héroe guarda para sí: hasta 2000 unidades en total, de cualquier recurso (`ALMACEN_PERSONAL`, placeholder; 1000 hasta el 2026-11-05). Viaja con él en cada cambio de residencia —es lo único que se mueve sin caravana— y lo gasta quien lo tiene. Se llena y se vacía con el carro de su columna (Doc 2.5); nunca toca el almacén de una plaza.

## Liderazgo
Valor del Héroe que limita **cuánto puede llevarse consigo a la vez** — no cuánto puede poseer. Cada tropa tiene un coste de Liderazgo según su escalón; la suma de lo que un Héroe se lleva no puede exceder su Liderazgo (Doc 5.11). Lo que se queda en su campamento no defiende: solo la guarnición que asigna, que tiene su propio cupo (ver Guarnición). La selección de qué llevarse se puede guardar como **loadout** (abajo).

## Loadout
Selección de escuadrones que un Héroe deja guardada para salir a mundo abierto o unirse a un Ejército, limitada por su Liderazgo. Es una comodidad: no cambia lo que puede llevarse, solo lo deja preparado (Doc 5.16.5).

## Almacén y Granero

La despensa general de un asentamiento es su **almacén** (`Asentamiento.almacen`): guarda todos los recursos, y su capacidad la amplía el edificio **Almacén**. De ahí come la población y la tropa que no está en campaña, y de ahí se carga el carro de un ejército.

El **Granero** es un edificio que amplía solo la capacidad de **trigo**, mucho más que un Almacén (Doc 4.2.1). No confundir con el **rol** de especialización de un asentamiento que se dedica a producir trigo, que también se llama granero, junto a Aserradero, Cuenca Minera, Dehesa y Ciudad (`typescript-final:Consideraciones/Fase_0_5_Definicion_Especializacion_y_Cupos.md` §4): uno es un edificio; el otro, la vocación de un asentamiento entero.

## Asentamiento
Unidad territorial con zona de influencia, edificios (auto-construidos), población NPC (Pesants/Artesanos/Nobleza), y cargos LOCALES (Gobernador, Tesorero, General, Maestro de Obras, Maestro de Caravanas). Pertenece a 1 y SOLO 1 Facción. Una Facción puede tener muchos asentamientos.

## Nivel de asentamiento / Obra de ascenso
El nivel de un asentamiento (1 a 5) **no sube solo**. Cuando cumple los requisitos del nivel siguiente, su **Gobernador** puede pedir la subida: paga del almacén del asentamiento el coste de una **obra de ascenso**, y el nivel sube cuando la obra termina. Solo se puede pedir con cupo de la Facción libre (la solvencia en el nivel nuevo es, desde el 2026-11-10, una advertencia que no bloquea); si lo conquistan a mitad de obra, la obra se pierde (Doc 4.5). Distinto del nivel de Facción (sube por experiencia) y del nivel interno de un edificio.

## Facción (pieza central)
Entidad política soberana que agrupa héroes y asentamientos. Una Facción puede tener muchos héroes y muchos asentamientos. Tiene cargos de NIVEL FACCIÓN: Rey y Embajador. La ciudadanía de un héroe se extiende a TODOS los asentamientos de su propia Facción (no a la Liga completa).

El VASALLAJE y las ALIANZAS ocurren entre FACCIONES enteras, nunca entre asentamientos individuales sueltos. Un asentamiento nunca es vasallo por sí solo; es su Facción la que lo es o no.

## Liga
NO es una entidad con cargos propios ni ciudadanía propia. Es la RED de Facciones conectadas entre sí, sin importar si el vínculo interno de cada conexión es de Vasallaje o de Alianza.

## Vasallo / Señor
Relación ATADA entre dos Facciones (una Facción señora, una Facción vasalla).

## Aliado
Relación LIBRE entre dos Facciones, revocable en cualquier momento, con consecuencias.

## Gran Rey
Título dinámico de PRESTIGIO (no cargo mecánico nuevo) otorgado al Rey de la Facción cuya Liga incluye otras Facciones enteras sometidas como vasallas.

---

## Cargos (nivel Facción)
- **Rey:** autoridad sobre vasallaje, designación de Gobernadores y todas las funciones del Embajador. Cargo de Facción: lo asigna el anterior Rey, sin votación (Doc 2.2). **Fase 0: una Facción SIEMPRE tiene Rey** — quien la crea lo es, y al abandonarla el trono pasa al siguiente ciudadano (ver Doc 2.2).
- **Embajador:** crea alianzas y declara guerras (la guerra también la declara cualquier héroe al atacar con confirmación, Doc 2.4.1). Designado por el Rey.

## Cargos (nivel asentamiento, uno de cada por asentamiento)
- **Gobernador:** máxima autoridad del asentamiento, designa al resto de cargos locales. Canónicamente electo por ciudadanos; **en Fase 0 lo designa el Rey de la Facción** (ver Doc 2.2).
- **Tesorero:** gestión económica (Mercado).
- **General:** mando militar del asentamiento.
- **Maestro de Obras:** gestiona prioridades de auto-construcción, bonus de tiempos de construcción.
- **Maestro de Caravanas:** da, cambia y cancela los encargos de las caravanas de su plaza (el Tesorero y el Gobernador también pueden).

## Población NPC: Pesants / Artesanos / Nobleza
Las 3 clases de población NPC de un asentamiento (distintas de los Héroes).
- **Pesants:** base, crecimiento rápido; trabajan los recursos genéricos y se reclutan como tropa de escalón 1-2.
- **Artesanos:** operan los edificios de transformación y se reclutan como tropa de escalón 3.
- **Nobleza:** crecimiento lento; aparece con Palacio y un mínimo de ciudadanos (Héroes) en el asentamiento. Es la clase que más oro recauda y se recluta como tropa de escalón 4-5 (Doc 5.8).

## Aedas / Poetas
Mismo rol: NPCs de dos clases que dan acceso a la tecnología y narran el lore del servidor. **Itinerantes** (recorren los caminos): difunden y venden tecnología. **Residentes** (viven en un asentamiento con Palacio y Nobleza): desbloquean tecnología con una épica por capítulos. Ambos cantan la crónica: títulos de prestigio, descubrimientos, caídas, guerras y logros del servidor. Ver Doc 6.7.

## Era
Cada uno de los cinco tramos de la season (Reinos palaciales, Crisis y adaptación, Polis e imperios, Profesionalización, Hegemonía macedónica; de ~1300 a 323 a. C.). Una Era termina al cumplirse todos sus logros del servidor o al agotarse su plazo (Doc 6.2).

## Tecnología
Lo que adopta una Facción para desbloquear tropas, edificios, niveles internos o recetas. Es de una Era, está oculta hasta que aparece y la adopta el Rey en la capital (Doc 6).

## Logro del servidor / Hito de la Facción
Las dos condiciones de aparición de una tecnología: algo que ha pasado en todo el mundo (público, fijado para siempre, no dice qué tecnología abre) y algo que ha conseguido la propia Facción (Doc 6.3).

## Capital
El asentamiento de la Facción donde el Rey adopta tecnología y que paga su adopción; también es el centro de poder del mantenimiento por distancia (Doc 4.5). La designa el Rey en un asentamiento con Palacio (Doc 2.2); mientras no la designa, o si la pierde, es el asentamiento vivo más antiguo de la Facción. Una plaza **tomada** por los rebeldes no hace de capital mientras lo esté: la capital pasa a la siguiente plaza y vuelve al retomarla (Doc 2.2, 4.7.6).

## Orden público
Medidor de cada plaza, de −100 a +100, que dice cuánto se deja gobernar: empieza en 30 y se acerca despacio a lo que suman y restan el hambre, las decisiones de la ciudad, la guarnición, el mantenimiento, los saqueos, el Gobernador, el tesoro, la muralla, la capital, los Aedas, una conquista reciente, los incidentes y lo demás de Doc 4.7.2. Según su **tramo** (Prosperidad, Estabilidad, Normalidad, Tensión, Descontento, Insurgencia, Rebelión y Colapso) multiplica la producción de lo que no es comida y el crecimiento de población. Es información interior de la plaza (Doc 4.7).

## Tramo (de orden público)
Cada uno de los ocho escalones del orden público de una plaza, de Prosperidad (desde +80) a Colapso (−100 exacto), con su multiplicador de producción y de crecimiento (Doc 4.7.1).

## Incidente
Lo que el mal orden hace aparecer en una plaza y resta orden mientras dura y no se resuelve: un campamento de descontento, la resistencia civil de un pueblo o la ocupación rebelde de un pueblo o una atalaya. Los incidentes no se compensan con otros factores: restan mientras existan (Doc 4.7.2).

## Campamento de bandidos
Entidad del mundo, de nivel 1 a 5, que saquea caravanas y no es de nadie: los diez de cada plaza, los del anillo de los campamentos de mercenarios y las vetas actúan fuera de toda zona; los **interiores** (los tres fundacionales y los de descontento) actúan solo dentro de la zona de su plaza (Doc 1.9). Se destruyen con una columna y dan botín.

## Campamento de descontento
Campamento de bandidos que el mal orden de una plaza hace aparecer dentro de su zona: más cuanto peor el orden (hasta seis). Cada uno resta 5 puntos de orden (hasta −30) y se dispersa al mejorar el orden o conquistar la plaza (Doc 4.7.3).

## Saqueo
Lo que hace un campamento de bandidos a una caravana que pasa cerca: tras una convocatoria de 30 segundos para acudir a defenderla, se resuelve con números (le roba un porcentaje de la carga y la caravana sigue su viaje; solo la de Fundación se pierde entera) o, con héroes que la defiendan y servidores de batalla, en una batalla de caravana en la que los bandidos destruyen los carros que se quedan (Doc 4.7.3 y 5.15.1c). La caravana que sigue queda a salvo 60 minutos. No confundir con el saqueo de un pueblo (Doc 4.2.2) ni con el de una plaza conquistada (Doc 5.12.9).

## Resistencia civil
Incidente de un pueblo (extractor o aldea) de una plaza con el orden bajo −40: el extractor produce la mitad (la aldea, igual) y resta 5 puntos de orden, sin combate; se va sola al mejorar el orden (Doc 4.7.4).

## Ocupación rebelde
Incidente de un pueblo, una aldea o una atalaya de una plaza con el orden bajo −70 durante horas: los rebeldes ganan un intento de ocupación y la estructura deja de producir o funcionar y resta 10 puntos de orden, sin cambiar de dueño. Se libera con **Recuperar** o al mejorar el orden (Doc 4.7.4).

## Recuperar
Orden de un ejército de la Facción dueña: sobre una estructura ocupada por los rebeldes la libera; sobre una plaza tomada es la **retoma** (Doc 4.7.4 y 4.7.6).

## Levantamiento popular
Batalla de los rebeldes contra una plaza cuyo orden llega a −100, convocada con 12 horas de aviso. Si ganan los rebeldes, la plaza queda tomada (Doc 4.7.5).

## Plaza tomada
Estado de una plaza cuyo levantamiento ganaron los rebeldes: sigue siendo de su dueño y de su Facción, pero con el orden fijo en −100 no produce ni crece, su dueño no puede administrarla, no hace de capital y pierde un nivel operativo cada 24 horas. Dura hasta que se retoma o un enemigo la conquista (Doc 4.7.6).

## Retoma
Recuperar una plaza tomada: un ejército de su Facción, a su puerta, vence a los rebeldes. La plaza vuelve a gobernarse con el orden en −40 y 48 horas de ayuda (Doc 4.7.6).

## Oro
Recurso/medio de intercambio: metal precioso en bruto pesado (no moneda acuñada), origen en minas ubicadas en el mapa. Se usa para servicios/NPCs (sueldos, mercenarios, tecnología) y también como recurso más del comercio entre Facciones. Es un recurso del **almacén del asentamiento**: no confundir con las monedas propias del héroe (bronce/plata/oro, Doc 5.16.1), que no tienen relación con él.

## Nodo / Zona de Influencia
Al fundar un asentamiento se genera automáticamente su zona de influencia (también llamada nodo, usado como sinónimo del área territorial del asentamiento — NO como los "nodos" de grid fijo de proyectos previos; aquí la posición es libre en el mapa continuo).

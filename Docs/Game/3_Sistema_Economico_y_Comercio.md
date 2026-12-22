# 3. Sistema Económico y de Comercio

## 3.1 Oro
- NO es moneda acuñada: es METAL PRECIOSO EN BRUTO PESADO (sistema tipo siclo/shekel).
- ORIGEN: mina de oro en el mapa, mismo patrón que cantera/mina de cobre (nodo que se agota y se regenera tras un cooldown corto (10 min) — ver Doc 4.2), aunque desde el 2026-12-16 rinde solo 3 / 6 / 9 por minuto según su nivel; comisiones del comercio entre Facciones (3.5); y **recaudación en el asentamiento según población y clase** (Doc 4.1).
- USO: medio de pago en Mercado (3.3) y en comisiones (3.5); **coste de reclutamiento** salvo la milicia inicial (Doc 5.8); **compra de animales de arrastre para caravanas**, buey incluido (3.13.2); **compra de cabezas para la aldea ganadera** (Doc 4.2.2); Maravilla (Doc 4.2.1); **compra de tecnología a Aedas** (Doc 6); **miradas e informes** de la taberna; y **mercado de mercenarios** (3.3b), donde el oro cobrado se destruye. Desde el 2026-12-16 la guarnición de una plaza cobra un sueldo diario en oro (Doc 5.8), y el Palacio, la Sala del Consejo y el Tesoro cuestan oro de mantenimiento (Doc 4.5); las murallas piden oro por celda al levantarlas (Doc 4.2.1).
- **El oro obliga a elegir** (`typescript-final:Consideraciones/Economia_Del_Oro_Definicion.md`): es la única moneda que convierte entre ambiciones (ejército / flota comercial / información), y no se puede ir a por todas a la vez. La recaudación por población es la FUENTE que lo hace pagable sin mina; el reclutamiento en oro y los animales en oro son los SUMIDEROS; y la política "Presión Fiscal" (Tesorero, Doc 4.4) cambia más oro por menos crecimiento.
- ENTRE JUGADORES: recurso más de trueque, sin restricción especial.

## 3.2 Trueque de materiales (acuerdos entre Facciones)
- **Quién comercia por la plaza** (decidido el 2026-10-12): el Tesorero o el Gobernador (Doc 2.2), residente y dentro de ella. Vale para proponer un trueque, para contestarlo (`aceptarTrueque`/`rechazarTrueque`, desde el lado receptor) y para las órdenes de Mercado.
- Contrato MARCO abierto en el tiempo: `proponerTrueque` crea el acuerdo (lo pactado por cada lado, plazo por defecto de **un día de mundo**: lo que hace falta para que las caravanas vayan y vuelvan).
- **Trueque compuesto** (2026-10-02): cada lado ofrece **una o varias líneas**, cada una un recurso con su cantidad (`lineasA` / `lineasB`); un lado no repite recurso. Cada línea lleva su propio progreso. El acuerdo se **cumple cuando están saldadas todas las líneas de los dos lados**. Las líneas de un lado salen en **un solo cargamento**: la caravana carga las líneas en el orden del acuerdo hasta llenarse (y hasta donde llega el stock de cada una), y lo que no cabe va en el siguiente viaje. Al vencer sin cumplir, cada lado recibe la penalización de reputación (Doc 2.7) **en proporción a lo que dejó sin entregar** de lo pactado; lo ya entregado no se devuelve.
- **PROPUESTA → ACEPTACIÓN**: el acuerdo nace `'propuesto'` y **no obliga a nadie** hasta que el lado receptor (B) contesta con `aceptarTrueque` o `rechazarTrueque`. Ninguna caravana lo mira mientras siga propuesto, y mientras tanto quien lo propuso (A) puede retirarlo (`retirarTrueque`, 2026-12-12).
  - **El plazo se cuenta desde el sí**: una propuesta contestada al filo no puede nacer ya sin tiempo material de cumplirse, porque entonces el que acepta de buena fe se comería la penalización por incumplir (Doc 2.7).
  - **Un trueque aceptado no se cancela** (2026-10-12): una vez arrancado, o se cumple o caduca; la caducidad con lo prometido sin entregar es la penalización de reputación (Doc 2.7).
  - Una propuesta **sin contestar caduca sin penalizar a nadie** (no hubo promesa que romper); una **rechazada** queda como `'rechazado'` y no se borra: una respuesta es información, y es distinta de un silencio.
  - Aceptar no traza ningún camino: los caminos los hacen las caravanas que viajan (red de caminos, Doc 1.6).
  - **Contesta siempre un jugador** —humano o bot, con el cargo que toca (2026-10-04, D52)—: no hay plazas NPC que contesten solas.
- **Cada envío sale en una caravana propia**: exige tener una caravana PROPIA **'disponible'** en el asentamiento origen (ver 3.12). `asignarCaravanasATrueque` la asigna automáticamente al envío pendiente; si no hay ninguna disponible, el envío espera hasta que quede libre una caravana (la asignación se reevalúa en ese momento). Para entregar a mano en un trueque, se engancha la caravana a un ejército y se entrega al llegar (Doc 5.13.3); el lanzamiento manual de 3.13.3 no se vincula a trueques.
- Cuando hay menos caravanas disponibles que envíos pendientes en un mismo asentamiento (varios acuerdos compitiendo a la vez), se prioriza por un SCORE ponderado (ver 3.12: urgencia por expiración del acuerdo, urgencia por volumen pendiente, cercanía del destino) — no por orden de llegada.
- La caravana viaja de verdad por el mapa, sobre una RUTA calculada por pathfinding (rodea terreno costoso, ver Doc 1.6/3.6), con la velocidad modulada por el coste del terreno que cruza en cada momento — y entrega al llegar. Al entregar, la caravana pasa a `retornando` y vuelve a estar 'disponible' al llegar al origen (3.13.3): es un activo persistente y con coste (3.12), no un objeto de un solo uso. (La que lleva un encargo, 3.13.9, no vuelve necesariamente vacía.)
- Cumplir o incumplir un trueque ajusta el score de reputación de Facción (Doc 2.7) **solo entre Facciones distintas**: un trueque entre plazas de la misma Facción no mueve la reputación (decidido el 2026-10-11).

## 3.3 Órdenes de mercado (comercio abierto)
- Un asentamiento coloca órdenes de compra/venta; cualquier jugador puede dejar lo pedido o comprar lo ofrecido.
- Se pagan con ORO.
- Colocar una orden exige tener un Mercado activo (ver 3.12).
- **Una plaza tomada por los rebeldes** (Doc 4.7.6) no comercia: al quedar tomada se cancelan sus órdenes de mercado (lo apartado vuelve al almacén) y todos sus trueques, propuestos y activos, con aviso a la otra plaza, y no puede colocar ni tomar órdenes ni proponer trueques mientras lo esté.
- **Como mucho una orden activa de venta y una de compra por recurso en cada plaza** (2026-12-11, decisión del autor). Una segunda del mismo recurso y sentido se rechaza; para cambiarla, se borra y se pone otra. Se rechazan también las órdenes que nunca se pueden servir: las de **oro** y las de precio cero o negativo.
- **Cada orden lleva la cuenta de la comisión que ha cobrado**, separada en dos: la cobrada a su propia Facción y la cobrada a las demás. Solo la ve la Facción de la plaza.
- **Lo que la orden promete, se aparta** (2026-12-11): al colocar una **venta**, la mercancía sale del almacén a un **espacio de comercio** de la plaza; al colocar una **compra**, sale el **oro** que cuesta (cantidad × precio; 1 de oro ocupa como 1 unidad). El espacio lo da el Mercado y son **dos espejo** (2026-12-11): uno de **mercancía**, que ocupan las ventas, y otro de **oro**, que ocupan las compras, cada uno de **1.000 unidades a nivel 1, 3.000 a nivel 2 y 5.000 a nivel 3**; si la orden no cabe en lo que queda libre del suyo, se rechaza. Lo apartado no se puede tocar ni usar para nada (ni consumo, ni obras, ni caravanas): solo sirve a su orden, que al servirse lo gasta. Lo apartado se puede **saquear o perder** con la plaza, como el almacén. Al **cancelar** una orden (queda `cancelada`), al **caducar** o si le sobra algo al cumplirse, lo apartado **vuelve al almacén**; lo que no cabe se pierde.
- **EL MOSTRADOR**: una orden es una **oferta en pie EN UNA PLAZA**, no una entrada en una bolsa global. Se cumple **allí**, con alguien que ha ido hasta la plaza con su columna (`comerciarEnPlaza`). No hay emparejamiento automático entre asentamientos: nada cambia de manos sin que alguien recorra el mapa.
  - **La plaza VENDE**: el jugador paga oro DE SU CARRO y la mercancía (la apartada) sube AL CARRO. **La plaza COMPRA**: descarga mercancía DEL CARRO y el oro sube AL CARRO. El viaje completo son cuatro actos —cargar en tu plaza, llegar, comerciar, volver y depositar al entrar en tu residencia (Doc 1.10.3)—.
  - **El oro pesa y ocupa carro** (3.1: es metal precioso pesado, no moneda acuñada). Eso pone un techo físico a cuánto se mueve de una tacada: comprar barato lejos y vender caro en casa cuesta viajes, no un clic.
  - **Manda el Líder de la columna**: el carro es común (Doc 5.13.2), y sin esa condición cualquiera que se uniera en campo podría gastarse el oro de todos.
  - **Sirve lo que puede** en vez de fallar cuando se pide de más —el tope sale a la vez de la orden, de lo que tiene apartado, del hueco del almacén de la plaza, del carro y de lo que se lleve encima—, pero **falla si no puede servir nada**.
  - **Las órdenes CADUCAN** (`MERCADO.plazoOrdenMinutos`, 200 minutos): sin emparejamiento automático nada las cerraría nunca, y una plaza acumularía ofertas eternas a precios viejos.
  - **Una caravana con un envío programado (3.13.9) también toma las órdenes de una plaza ajena** sin héroe ni columna: vende a las órdenes de compra y compra a las de venta, con estas mismas cuentas.
  - **Visibilidad**: el escaparate de una plaza ajena se ve **al estar dentro de ella** (o con una caravana propia dentro, 3.13.9), y solo lo que sigue en pie. Un mercado enseña sus ofertas a quien está dentro; una lista global dejaría leer los precios del mundo entero sin moverse. **La excepción de pago** es el informe de órdenes de la región que vende la taberna (Doc 5.12.10): durante 200 minutos enseña las órdenes en pie de todas las plazas de esa región que no son tuyas ni de una Facción en guerra contigo, **solo para verlas**. Con un **acuerdo comercial** (o alianza o vasallaje, Doc 2.4) ves **en vivo** las órdenes de las plazas de esa Facción, y solo con él se pueden tomar a distancia (3.13.9).

### 3.3b El mercado de un campamento de mercenarios (2026-10-02, Doc 1.9b)
Un vendedor **neutral** que solo **vende**, con stock limitado: los bienes con precio de referencia (hoy, los recursos en bruto) a **+30 %** sobre ese precio. **El oro que cobra se destruye** (sumidero). El héroe residente compra directo (`comprarEnCampamento`), pagando del oro de su almacén personal y recibiendo en él; sirve lo que puede (stock, oro, sitio) y falla si no puede servir nada. **Se repone con el pulso de la economía real**: cada trueque cerrado entre Facciones **distintas** (los dos lados) y cada venta o compra en el mostrador de una plaza ajena suma lo intercambiado a un **contador global por bien**; cada **3 horas** cada campamento recibe el **3 %** de esos contadores, con tope de **300 por bien**, y los contadores vuelven a cero. El comercio de una Facción consigo misma no cuenta (en la Era II medida eran 2 910 de 2 919 trueques). Un bien que nadie comercia no se repone. Nace con 100 de cada bien en venta. **Salvo madera, piedra y trigo** (2026-10-04, D41): tienen **pila propia** (300, 60 y 300), con la que nacen y a la que vuelven en cada reposición sin depender del comercio; **cupo por héroe y día** en madera (60) y piedra (10). Desde el 2026-12-16 los **cinco materiales raros** (alumbre, cobre arsenical, casiterita pura, hierro meteórico y piel de toro) se venden a un **precio fijo de 50** de oro, sin el +30 %, con un cupo de 20 al día por material y por héroe residente; su precio base de referencia es 40. **Cualquier héroe que no resida** compra **desde la puerta cualquiera de los bienes en venta** —cobre, estaño y las demás materias primas, **menos el trigo**: el trigo se reposta **gratis y para todos, solo a víveres y nunca al carro** (D44, 2026-10-11)— **al mismo precio, pagando con el oro de su carro y llevándoselo al carro** de su columna, sin cupo diario (2026-10-11); compite por el mismo stock que el residente. **El mercado ve también el carro** (2026-11-02): quien compra puede elegir pagar con el almacén personal (solo si reside allí) o con el carro que lleva (dentro, el que trajo o, si reside, el suyo; en la puerta, el de su columna), y lo comprado va adonde salió el oro; el residente que paga con el carro sigue con su cupo diario y tampoco se lleva trigo al carro. **Solo los héroes interactúan con el campamento, yendo en persona**: una plaza no encarga compras. Para llevar lo comprado a casa, el héroe sale con su carro (o con una caravana enganchada a su columna, 3.7).

## 3.4 Precios dinámicos
- Precio de referencia por defecto: precio base escalado por escasez/abundancia GLOBAL (stock objetivo de referencia = 500, con clamp entre ×0.4 y ×3).
- El jugador puede sobreescribir el precio manualmente al colocar una orden.
- NO existe mercado NPC de respaldo.

## 3.5 Comisiones de comercio
- Comisión del 3% dentro de la misma Facción vs. 8% externa (desde el 2026-12-16 la de dentro **no acuña** oro: solo el comercio entre Facciones lo genera, y con un flujo neto semanal; ver Mechanics/Comercio_Caravanas §3.5), aplicada tanto en trueque como en mercado, modulable por política ("Aranceles Proteccionistas" y "Comercio Abierto" del Tesorero, "Arterias Comerciales" del Maestro de Obras; se multiplican y solo tocan la comisión externa). Corregido el 2026-10-18 al contrastar con Mechanics.
- **En un trueque o una entrega de caravana entre dos Facciones distintas el comercio genera el oro de la comisión** (desde el 2026-12-16 dentro de una misma Facción no acuña; se acuña en el almacén de la **capital** de la Facción del destino; sin capital, en el propio destino), **pero solo entre dos asentamientos distintos**: llevarse la carga al propio origen no rinde nada (2026-10-11). **Una ruta permanente no cobra comisión** y un envío programado a otra plaza propia tampoco acuña nada (3.13.9). **Anti-bucle** (2026-12-16): entre dos Facciones y para un mismo bien, lo que solo devuelve lo que la otra mandó en los últimos 7 días no acuña ni cuenta para la tecnología Camino Real (Doc 6); cambiar un bien por otro acuña entero.
- **Reputación baja = recargo de su bolsillo** (2026-10-11): si la Facción de origen, distinta de la del destino, tiene reputación en el umbral bajo, paga además el 50 % extra de la comisión, sacado del oro de su almacén de origen y entregado al destino.
- **Todo en unidades enteras** (2026-10-24, C3b; ver Doc 4.3): lo que se pacta, se carga, se entrega, se cobra de peaje o se acuña de comisión va en unidades enteras **redondeando hacia abajo** (una comisión de 11,25 acuña 11). Lo que se paga por un lote (el oro del mostrador, una compra en el campamento) se redondea hacia arriba. **El peaje se paga en oro** (2 % del valor de la carga a los precios de referencia, redondeado hacia arriba) desde la capital de la Facción de la caravana hasta la capital de la Facción de la ciudad cruzada; **lo que el oro no alcanza se cobra en especie** de la carga, y esa parte cobra como mínimo una unidad (el 2 % de 40 cobra 1), **pero nunca deja la carga en cero**: una caravana de una sola unidad pasa sin pagar. **Cada comercio entre Facciones repone como mínimo una unidad** de ese bien en los campamentos de mercenarios. Una línea de un trueque solo se cumple **entregada entera** (se retira la regla de 2026-10-19 que saldaba una línea a la que faltaba menos de una unidad).
- **En el mostrador (3.3), la paga quien toma la orden y se la queda la plaza donde ocurre**: comprando se paga de más, vendiendo se cobra de menos. El oro **se conserva** en lo que se paga: la comisión sale de quien comercia y se queda en la plaza; entre Facciones, además, se acuña aparte oro nuevo en la capital de quien recibe la mercancía (2026-12-16, Mechanics/Comercio_Caravanas §3.5). En un trueque, la comisión la cobra el destino al recibir cada entrega (`comisionDeEntrega`).

## 3.6 Categorías de caravana (heredado de Iberia)
1. **Comercial**: la que se usa en Trueque y Mercado, y la única que es un activo PROPIO y persistente (ver 3.12). Es una caravana **compuesta** —lista de carros, cada uno con su animal— y deriva de ahí capacidad y velocidad (3.13).
2. **Militar**: lleva equipo militar antes de un asedio. Capacidad y velocidad propias (`CARAVANA_CATALOGO`).
3. **De construcción**: la Caravana de Fundación (Doc 1.8), un mecanismo aparte del de Trueque/Mercado — no forma parte de la flota propia de 3.12.
4. **De contrabando**: detección reducida; solo datos, sin flota ni disparador.
5. **De acarreo** (3.13.8): la caravana de plan fijo de un pueblo extractor, que lleva lo extraído a su plaza madre; no es de la flota propia.
- **Movimiento con coste de terreno** (ver Doc 1.1/1.6): la velocidad es la base, y el avance se resuelve con un plan por la ruta, con el coste de terreno evaluado a lo largo de cada tramo (Movimiento_Ejercitos §4.2) (llano≈1, colina/montaña más lento, cima muy caro; el agua no se cruza) — cruzar relieve accidentado tarda más. El bosque también frena y los ríos solo se cruzan por un vado. Cada caravana calcula su RUTA por pathfinding en cada lanzamiento (rodea el relieve costoso y se arrima a los caminos ya transitados), y avanza más rápido en cada tramo que sea camino (Doc 1.6). Una comercial que cruce la zona de una ciudad ajena pasa por ella y deja un peaje en especie del 2 % de su carga.

## 3.7 Transporte individual espontáneo (heredado de Iberia)
- **El inventario personal es el carro de la columna** (`Ejercito.suministro`, capacidad `LOGISTICA.capacidadCarroPorJugador` por héroe más las caravanas adjuntas, Doc 5.13.2): admite cualquier recurso, incluido el oro. Se carga al salir eligiendo qué llevar (Doc 1.10.2) y se vuelca al almacén al entrar en tu residencia (Doc 1.10.3).
- Es **la única vía por la que la mercancía de una orden de mercado cambia de manos** (3.3): el transporte físico no es opcional.

## 3.8 Bonificación por distancia (heredado de Iberia)
- Aplica como bonus a la comisión de trueque: bonus lineal hasta ×1.5, que se alcanza a 120 unidades de distancia en línea recta entre origen y destino.
- NO aplica al mostrador (3.3): el bonus está definido sobre la distancia que recorre una CARAVANA de un acuerdo, y en el mostrador el viaje lo hace el jugador.

## 3.9 Dependencia logística real (heredado de Iberia)
No hay un sistema que detecte explícitamente "cortar una ruta" como evento de guerra económica. Si no llegan caravanas, el receptor simplemente no recibe el recurso: es una consecuencia natural del modelo de trueque, no una mecánica dedicada.

## 3.10 Combate de caravanas
- **Interceptar no es un comando**: es lo que puede hacer un **ejército** que se cruza con una caravana enemiga en el mapa, si elige interceptarla (Doc 5.12.3); una columna personal no puede (decisiones de Víctor, 2026-12-11, batallas de caravana). No hace falta General porque no hace falta orden: hace falta tener un ejército ahí, que es más caro y más interesante. El botín viaja en su carro y llega a casa cuando la columna entra en una plaza propia (se vuelca al almacén, Doc 1.10.3).
- La caravana se defiende con **tres capas**: sin nada → la defensa base fija (`defensaBaseCaravana`); con escolta sin héroe (escuadrones cedidos, 3.13.4) → la escolta, manejada por la IA del juego; adjunta a un ejército → el ejército (Doc 5.13.3).
- **UNA CARAVANA SOLA SE DEFIENDE DE UN JUGADOR SOLO.** El héroe combate por sí mismo (Doc 5.1), así que la defensa base deja clara una frontera: **un jugador solo no roba caravanas**. La caravana lleva carreteros y guardias; un hombre a caballo no la para.
  - La defensa base son los **carreteros**: una escuadra de milicia de lanceros sin dueño, manejada por la IA del juego. Es lo que combate en Unity contra un héroe que intercepta la caravana (Doc 5.15), y lo que pesa contra bandidos en la Caravana de Fundación que vuelve sola (la comercial sin escolta no tiene defensa: el robo es directo, `Docs/Mechanics/Orden_Publico.md` §7).
  - Su valor es una **constante superior al poder de un héroe solo** (`defensaBaseCaravana` = **26**, unos 13 milicianos de poder 2; decidido el 2026-10-17): un héroe solo (15) no puede ganar a una caravana sin escolta ni con la mejor tirada. Con la varianza de combate (±15% por bando, Doc 5.2.5), para ganar SIEMPRE hace falta superar `1.15 / 0.85 = 1.353`; 26 frente a 15 es ×1,73, con margen. Está lejos de una milicia completa (50), así que cualquier escuadrón real gana siempre. Es una constante, no se deriva del roster: si cambia el poder del héroe hay que revisarla a mano para que siga por encima.
  - Lo que esto cierra: el rol de **salteador unipersonal** —rápido, barato y sin nada que perder—. Depredar caravanas exige tropa.
- **Se acabó la inmunidad (2026-10-11).** Ninguna zona protege del todo a una caravana: lo que cambia según la zona es el **tipo de batalla**. Se mira la posición de la caravana en el momento del ataque, contra los polígonos de zona (las zonas no se solapan, Doc 1.2):

  | Dónde está la caravana | Tipo |
  |---|---|
  | Zona de influencia **del dueño** o de un **aliado del dueño** (alianza o vasallaje, el mismo predicado de 5.15.1b) | **B — Aguante** |
  | Zona de un enemigo, de un aliado de un enemigo, de un neutral, o **fuera de toda zona** | **A — Disputa de carros** |

  - Desde el 2026-12-11, en una batalla de caravana jugada en Unity (abajo), **disputa y aguante no cambian el reparto**: solo importa qué bando se queda cada carro, y si se agota el tiempo es empate. Lo que sigue de A y B vale **con números**.
  - **A — Disputa**: los carros cambian de manos dentro de la partida.
  - **B — Aguante**: las caravanas están protegidas en la parte trasera del mapa.
- **Batalla de caravana con servidores de batalla** (decisiones de Víctor, 2026-12-11 (batallas de caravana); reglas completas en Doc 5.15.1c). Lo que se disputa son los **carros**, no las caravanas, y los carros **sí cambian de manos, con su animal y con la carga dentro**: quien gana un carro gana lo que lleva, y quien lo pierde lo pierde con ella. Por eso:
  - Los carros comerciales robados salen de su caravana y forman, con lo que llevan, una **caravana nueva** del ejército que los gana.
  - **Cupo** (decisiones de Víctor, tercera ronda (2026-12-11)): la caravana nueva cuenta en el cupo de caravanas y en el de carros de su plaza de origen (la de su Facción más cercana a la batalla) **aunque lo supere**; esa plaza no puede crear caravanas ni añadir carros hasta que se libere sitio.
  - La batalla admite **15 héroes por bando y dura hasta 30 minutos**, como un asedio (decisiones de Víctor, tercera ronda (2026-12-11)); el saqueo de bandidos a una caravana va con 5 héroes por bando y 15 minutos (Doc 5.15).
  - El carro de la Caravana de Fundación que pierde su dueño pasa, con los materiales dentro, como un carro más a esa caravana nueva; la caravana de fundación del perdedor deja de existir, también en aguante.
  - **No hay 70 % del aguante**, ni se salva un carro por tener tracción, ni el bando que pierde entrega la mitad de la carga de su ejército: nada se desvía a la carga del ejército ni se pierde por no caber. La chatarra de las bajas sigue como en cualquier batalla: al ganador, hasta su capacidad.
  - Los bandidos que ganan destruyen lo que se llevan.
- **Con números** (sin servidores de batalla; también bot contra bot, 5.2.5): los carros no cambian de manos en el mundo, solo la carga. El atacante se queda con lo que le **quepa en los carros de sus columnas**; el resto de lo perdido se destruye. Los carros perdidos se destruyen con su animal y la caravana sigue con los que le queden (si los pierde todos, se elimina, 3.13.6; en B no puede perderlos todos).
  - **A**: si gana el atacante, el dueño pierde la mitad de los carros, redondeando hacia arriba (placeholder), y la carga perdida es la de esos carros.
  - **B**: si gana el atacante, el dueño pierde el **70 %** de la carga, recurso a recurso, y la mitad de los carros; el **30 % se salva siempre** y llega a su destino en los carros que queden: **en el aguante nunca se pierde el último carro** (si el cálculo los diera todos por perdidos, el primero de la caravana se queda con ese 30 %). Si gana el defensor, no se pierde nada.
  - B usa una `ventajaDefensor` ×1,25 (placeholder) y A ×1; el atacante tira una sola vez (Combate §7.1; corregido el 2026-10-18).
- Atacar una caravana de otra Facción **exige guerra con su dueño en cualquier sitio, o la declara** (2.4.1), de modo que el paso forzoso por una ciudad ajena (peaje, Doc 1.6) no se convierte en una trampa.
- **Los bandidos** (Doc 1.9) **saquean** las caravanas que pasan cerca de su campamento (`Docs/Mechanics/Orden_Publico.md` §7). Desde el 2026-11-06 es un combate de verdad: la columna o la escolta que las lleva sufre bajas, y si gana, el campamento cae (Doc 1.9). Los bandidos no son bots ni jugadores: al dispararse el saqueo la caravana se para y hay 30 segundos para acudir a defenderla; si la defiende algún héroe sano (los de la columna a la que va adjunta, también si solo lleva la de fundación; mercenarios de su escolta, o quienes acudan) y hay servidores de batalla, es una batalla de caravana en Unity: los carros que se queden los bandidos se destruyen con su carga (decisión de Víctor, 2026-12-13). Si todos los héroes están heridos no hay batalla, y una caravana que ningún héroe defiende —de un bot o de un jugador, aunque lleve escolta de tropa cedida— se resuelve siempre con números, haya o no servidores: si gana el bandido roba un porcentaje de la carga. Tras un saqueo que ganan los bandidos, la caravana que queda sigue, a salvo de todos los campamentos 60 minutos.
- Los bandidos exteriores **siguen sin actuar dentro de ninguna zona**, y los interiores solo dentro de la de su plaza (`Docs/Mechanics/Orden_Publico.md` §6); la regla entre Facciones de arriba no se aplica al PvE.

**ESCOLTA POR EJÉRCITO (Doc 5.13.3).** Una caravana puede ir **adjunta a un ejército** y hacer su entrega normal mientras marcha con él. Deja de defenderse con la defensa base fija y pasa a estar protegida por el poder de combate real del ejército. Se autoequilibra con la regla de velocidad (Doc 5.12.5): el ejército va al ritmo de su integrante más lento, así que escoltar una caravana comercial (24) frena a un ejército ligero (30) y le quita la capacidad de cazar otras caravanas — **no se puede escoltar y depredar a la vez**. Si el ejército es derrotado en campo abierto, la caravana escoltada pierde la mitad de sus carros con su carga (la que se queda sin carros desaparece). Si el ejército o el que lo ataca llevan la Caravana de Fundación, el encuentro es una batalla de caravana y rige lo de arriba: los carros, con su carga, y no la mitad.

**Pero quedarse sola no es lo mismo que ser capturada.** Si el ejército se deshace sin que nadie lo venciera —porque todos sus integrantes se desconectaron y cada uno se llevó lo suyo (Doc 1.10.6)—, la caravana **vuelve por su cuenta al asentamiento de origen**, haciendo el camino y siendo interceptable durante el regreso. Al derrotado se las quita un enemigo, porque el tren de suministros es objetivo militar; a estas no las venció nadie y los carreteros se vuelven a casa. Si su origen ya no existe, se pierden.

**LAS CARAVANAS NO CRUZAN EL AGUA** (Doc 1.0b): si no hay ruta por tierra entre origen y destino, la caravana **no sale** y la carga se queda en el almacén; tampoco suma camino a la red. Aplica igual a las Caravanas de Fundación, que además no pueden fundar en un punto inalcanzable. Comerciar entre dos costas enfrentadas exigiría comercio marítimo, fuera de alcance (3.11).

**LA INTERCEPCIÓN ES EMBOSCADA, NO PERSECUCIÓN**: con las velocidades de tropa de Doc 5.12.5, solo un ejército de infantería **ligera** (30) supera a una caravana comercial tirada por bueyes (24) y puede darle caza. Un ejército medio (24) la iguala y uno pesado (18) no la alcanza jamás; la caravana tirada por caballos (36, 3.13.2) escapa de todo lo que va a pie: **solo la caballería (42) la alcanza**. Interceptar con tropa pesada solo es posible **estando ya apostado en la ruta**, no persiguiendo.

## 3.11 Comercio marítimo — fuera de alcance de Fase 0
Requiere tecnología de barcos + puertos. Fase 0 es 100% terrestre (eje naval pospuesto a fase completa).

## 3.12 Mercado como edificio y flota de caravanas propias

**Mercado (edificio, Doc 4.2.1)**: adición MANUAL de Gobernador/Maestro de Obras (ver Doc 4.2), no auto-construcción. Gatea DOS cosas: colocar órdenes de mercado (3.3) y crear caravanas propias (más abajo). Sus niveles internos administran el cupo de flota (2/4/6), el de **carros de toda la flota** (3/9/18, 3.13.2) y el de escolta por caravana (100/200/300 pts de Liderazgo, 3.13.4) — ver catálogo completo en Doc 4.2.1.

**Flota de caravanas propias**: activo persistente, no efímero. Se crea como un casco vacío y gratis **en el taller** (`crearCaravana`, 3.13.2; 2026-12-12: se arma allí y hasta terminarla nada la usa) que cuenta contra `cupoCaravanas` (nivel de Mercado + el **Albergue de caravanas**, +3 / +6 / +12 por su nivel, Doc 4.2.1 + política "Ampliación de Flota", +1 aditivo) hasta que se pierda: capturada en combate (3.10), destruida o por la ruina de su plaza, también si va adjunta a un ejército: se pierde con su plaza y con su carga (decidido el 2026-10-25; Comercio_Caravanas §5.2 y §10). **Una caravana comercial en el taller se puede descartar, con sus carros y animales y sin recuperar nada** (2026-12-12; si no, solo se pierde como se dice arriba; una disponible se lleva antes al taller). Se reutiliza, no se reconstruye en cada viaje: su ciclo de estados está en 3.13.3, y puede además trabajar sola en rutas y envíos programados (3.13.9).

**Cooldown de creación**: tras crear una caravana desde un asentamiento —comercial o de Fundación (Doc 1.8), COMPARTIDO entre las dos— hay que esperar `CARAVANA_COOLDOWN` (10 minutos, parametrizable) antes de poder crear otra desde el mismo asentamiento. Evita que se spamee la creación cuando una caravana recién salida es destruida (combate de caravanas, 3.10) y el cupo y los recursos vuelven a estar disponibles de inmediato. Es regla del MOTOR, así que gatea igual la creación de un jugador que la de la gobernanza NPC.

**Scoring de asignación** (`asignarCaravanasATrueque`, ver 3.2): cuando hay menos caravanas disponibles que envíos pendientes en un asentamiento, se ordenan por un score 0-100 ponderado:
- Urgencia por expiración del acuerdo (50%): cuánto del plazo ya se consumió.
- Urgencia por volumen pendiente (30%): qué fracción del total pactado sigue sin entregar.
- Cercanía del destino (20%): destinos más cercanos rinden más envíos por caravana disponible.

Pesos y distancia de referencia (120 unidades) placeholder.

**Políticas (Tesorero, Doc 4.4)**:
- "Ampliación de Flota": +1 cupo de caravanas (aditivo).
- "Carga Ampliada": ×1.5 la capacidad de carga de las caravanas propias, **también adjuntas a un ejército o aparcadas** (2026-10-11).
- "Rutas Rápidas": ×1.5 la velocidad de las caravanas propias.

## 3.13 La caravana compuesta

Una caravana `comercial` es un contenedor de **carros, animales y escolta**, y de lo que se le monta deriva su
capacidad y su velocidad. Diseño y representación en el motor en `typescript-final:Consideraciones/Revamp_Caravanas_Definicion.md`.
Todas las cifras (`CARRO_CATALOGO`, `ANIMAL_CATALOGO`, `CARAVANA_PREPARACION`, `CARAVANA_ESCOLTA`) son placeholder.

### 3.13.1 Tres partes

| Parte | Qué aporta | Modelo |
|---|---|---|
| **Carros** | Capacidad de carga; y cuanto más carros, más tarda en prepararse | Lista de carros; cada carro lleva **como mucho un animal** |
| **Animales de carga** | Qué carros pueden moverse y a qué ritmo | Un animal por carro; sin animal, el carro no sale |
| **Escolta** | Defensa propia sin ningún héroe acompañando | Escuadrones cedidos por un héroe, **por viaje** (3.13.4) |

- **Solo viajan los carros con animal.** Un carro sin animal se queda `'disponible'` en el origen — no es lastre en ruta, simplemente no sale en ese envío.
- **Nombre** (2026-11-02): quien reside en el origen de una caravana le puede poner nombre para reconocerla (`renombrarCaravana`); no cambia nada del juego, no tiene que ser único y vacío la deja sin nombre.
- **Capacidad de viaje** = suma de (`capacidadBase` del carro × `factorCarga` del animal) sobre los carros con animal.
- **Velocidad** = la del animal **más lento** de la caravana.

### 3.13.2 Carros y animales

La caravana comercial nace como un **casco vacío y gratis** (`crearCaravana`) — cuenta contra el cupo del
Mercado y arranca el cooldown de creación, pero no puede viajar hasta que se le montan piezas. Todo el coste
está en las piezas, que se construyen y compran **sobre una caravana concreta** (no hay piezas sueltas).

**Tope de carros** (decisión del autor, 2026-10-09): el Mercado del origen limita cuántos carros puede tener **en total la flota del asentamiento**, repartidos como se quiera entre sus caravanas: **3 / 9 / 18** según el nivel interno 1 / 2 / 3 (`cupoCarros`), más **5 / 10 / 22** del Albergue de caravanas si lo hay (2026-11-03, Doc 4.2.1). Se mira al **fabricar** un carro (`agregarCarroCaravana`): con la flota llena se rechaza. Mover carros entre caravanas propias no lo toca, los **carros libres** (abajo) siguen contando, y los carros de una caravana capturada vuelven a dejar sitio.

**Carros libres** (2026-12-11, decisión del autor): el **Mercado** (no hace falta Albergue de caravanas) permite **quitar un carro** de una caravana en el taller, en su plaza y sin carga: queda **libre en la plaza**, con su animal, y no se puede usar para nada hasta que se **asigne** a otra caravana del taller de la plaza. Se pueden **destruir** carros libres y **descartar** caravanas del taller, sin recuperar nada. Sin Mercado activo no se fabrica ninguno.

**Carros:**

| Carro | Dónde se fabrica | Coste | Rol |
|---|---|---|---|
| Básico | Mercado | 20 madera | `capacidadBase` ancla — un carro básico + un buey dan 500 de capacidad a velocidad 24 |
| Reforzado | Carpintería | 40 madera | Más `capacidadBase` (800) |

**Animales** — se compran sobre una caravana y se enganchan a un carro sin tracción:

| Animal | `factorCarga` | Velocidad | Coste | Nota |
|---|---|---|---|---|
| Buey | 1.0 | 24 | **~12 oro** | El ancla |
| Caballo | 0.5 | 36 | 60 oro | A esta velocidad **escapa de todo lo que va a pie**; solo la caballería la alcanza (3.10, "emboscada, no persecución") |
| Camello | 0.75 | ~28 | 40 oro | Opción intermedia |

**El buey se paga en ORO, no en madera.** La fundación entrega 100 oro (`FUNDACION.materialesIniciales`) y la
recaudación de oro por población (3.1 / Doc 4.1) lo repone aunque no haya mina, así que un asentamiento nuevo
se paga su primera caravana (20 madera + 12 oro) con lo de fundar. Buey barato para que sea una decisión de
*cuántas* caravanas montar, no un muro. Los animales solo se compran: el rebaño del Corral (Doc 1.4), del que salen la carne, la piel y la leche, es un
recurso distinto.

**El Mercado NO regala ninguna caravana.** Con los 100 oro de fundación cubriendo el arranque, una caravana
gratis solo amplificaría la fuente de oro: todo asentamiento comerciando desde el primer minuto, más
comisiones, más oro.

### 3.13.3 Preparación y lanzamiento manual

Además del reparto automático (3.13.5), un residente del origen **lanza una caravana a mano**
(`prepararCaravana`): elige **carga** —del almacén del origen, hasta la capacidad de la caravana— y
**destino**. La caravana pasa por un estado `'preparando'` en el origen durante
`prepMinutos = max(2, CARAVANA_PREPARACION.kPorCarro × (nº carros − 1))`: nunca menos de **2 minutos**, aunque sea de
1 carro (2026-11-23), y las grandes tardan más. La carga se **reserva del almacén ya** (se descuenta al preparar).

- **Salida programada** (2026-10-02): `prepararCaravana` admite `salirEn`, una hora de mundo futura (hasta
  `CARAVANA_PREPARACION.maxProgramacionDias` = 3 días, placeholder). La caravana pasa a `'preparando'` y **espera en el
  origen hasta esa hora**, o hasta acabar la preparación si esta tarda más: nunca sale antes de estar lista. **Carros, animal,
  carga y escolta se reservan al programar, no al salir**, así que a la hora de salida no puede faltar nada; no hay
  estado nuevo ni rechazo por falta de recursos en ese momento.
- **Cancelar durante la preparación** devuelve al almacén de origen solo lo que cabe de cada recurso. El resto sigue a bordo. La caravana queda disponible, pero para preparar otro envío o entrar en el reparto automático del trueque debe estar vacía. En tránsito ya no se puede cancelar.
- **Desechar** destruye una cantidad elegida o todo un recurso del carro del héroe o de la caravana, previa confirmación. Funciona incluso en marcha, sin almacén cercano. No da compensación, no genera avisos y conserva el vehículo y el resto de la carga. En batalla queda bloqueado. Decide el dueño del carro, el Líder para carga común o el Gobernador, Tesorero o Maestro de Caravanas de la plaza de origen para la caravana. Descargar sigue siendo la alternativa para conservar los bienes.
- Al vencer la preparación, pasa a `'en_transito'` sobre la ruta ya calculada (si al preparar no había ruta
  por tierra, el comando se rechaza — el agua es infranqueable, Doc 1.0b).
- Una caravana `'preparando'` **no es interceptable**: está en su ciudad, no en el camino.
- Al llegar a destino, **vuelca la carga en su almacén y paga la comisión de comercio** (3.5), como cualquier
  entrega; luego hace el viaje de vuelta (`'retornando'`). El lanzamiento manual **no se vincula a un trueque**
  — es logística de recursos (mover mercancía a una plaza de la misma Facción; desde el 2026-12-11 no se regala carga a plazas ajenas, y para comerciar con otra Facción está el encargo, 3.13.9); los trueques los cubre el reparto
  automático o la entrega con ejército (3.2).

Ciclo completo: `en_taller → disponible → preparando → en_transito → retornando → disponible` (al taller se vuelve desde `disponible`, 2026-12-12). Al volver desanda su ruta:
una caravana nunca se teletransporta. (La caravana con un encargo, 3.13.9, no desanda: traza una ruta nueva en cada salida.)

### 3.13.4 Escolta sin héroe

Distinta de la escolta por ejército (Doc 5.13.3), que exige a un héroe marchando con la caravana.

- Un héroe **residente del asentamiento de origen** cede escuadrones de su campamento a la caravana **al
  lanzarla** (`prepararCaravana` con `escoltaEscuadronIds`). No necesita estar presente ni acompañar el viaje;
  lo que viaja son sus escuadrones (`Caravana.escoltaIds`). Quien ve la caravana propia ve de quién es cada escuadra de la escolta, con su tropa y sus soldados (2026-11-07).
- **De visita en el origen** (decidido el 2026-11-04): un héroe de la Facción del asentamiento de origen que está dentro sin residir en él cede
  escuadrones de la columna con la que entró a las caravanas de ese asentamiento que están en casa, con el mismo cupo; no se van con él al
  salir y, si los retira estando dentro, vuelven a su columna.
- **Siguen con la caravana hasta que termina el viaje o es destruida** — cesión **por viaje**, no enganche
  permanente. Al terminar vuelven al campamento de su héroe. **Su héroe las puede recuperar antes**, esté donde esté la caravana (en ruta, en destino, aparcada o enganchada a un ejército): todas sus escuadras de esa escolta vuelven al instante a su campamento. No se puede con la caravana (o la columna que la lleva) en batalla o mientras la asaltan. Con una ruta o un envío (3.13.9) el "viaje" es el encargo entero: viajan en todas las vueltas y vuelven al terminar el encargo. Si la caravana es destruida o capturada, por el
  motivo que sea, quedan a 0 unidades y vuelven igualmente al campamento de su héroe (Doc 5.15.4); en una batalla de caravana con servidores, solo si su bando pierde: en empate (o si gana) conserva a sus soldados, aunque pierda un carro, y sigue con su caravana.
- Mientras están cedidos no están en el campamento, así que tampoco pueden estar en guarnición. **No gastan el
  Liderazgo del héroe que las presta**: el Liderazgo de un héroe solo lo afecta lo que él carga consigo (mundo
  abierto, batallas…). Prestar tropa afecta siempre al cupo de quien la **recibe**, aquí la caravana (la
  guarnición ya funciona así: cupo propio, Doc 5.15.3). Ver cupo abajo y Doc 5.11.
- **No consumen ración.** Una escolta no es una campaña; se abstrae el suministro (a diferencia de Doc 5.13).
- **Cupo por nivel interno de Mercado**: cada caravana tiene su **propio cupo de Liderazgo**, que crece con el Mercado de su origen:
  **100 / 200 / 300 puntos** (nivel 1 / 2 / 3; `CARAVANA_ESCOLTA.liderazgoPorNivelMercado`, placeholder a calibrar). Cada escuadra cedida
  suma su **coste de Liderazgo** (Doc 5.11.1, por escalón: leva 7 … élite 45; no depende de cuánta gente le quede) hasta llegar al tope. Se
  cede la escuadra **entera**, nunca tropas sueltas, y no hay otro límite de nº de escuadras. El cupo es **de la caravana, no de cada héroe**:
  lo comparten todos los residentes que ceden a ella. Lo limitan además, para cada escuadra: ser del héroe, estar en su campamento (no en la
  guarnición, ni de columna, ni ya cedida a otra caravana) y tener gente. El Liderazgo del que presta no interviene. La proyección del
  jugador da `caravanas[].escoltaLiderazgo { usado, cupo }`.
- **Mercenarios en la escolta**: aparte de la escolta de tropas, la caravana lleva **mercenarios**, cada uno con su columna entera y la tropa
  que le da su propio Liderazgo; no entran en el cupo de arriba. Viajan dentro de la caravana como un solo ente (su posición es la suya, a la
  velocidad del más lento) y comen de sus propios víveres. Quien la prepara añade, con la caravana parada en su origen, los mercenarios
  presentes en la plaza que puede mandar (de la plaza o de su Séquito); con la caravana en marcha, la orden **Guardar** hace que el mercenario
  la alcance y entre. Con encargo siguen vuelta tras vuelta; en un viaje suelto salen al volver al origen; si acaba su contrato o se pierde la
  caravana, salen al mapa donde esté. Si la atacan, defienden junto a la escolta de tropas, y la caravana cuenta como escoltada por héroes.
- **Ceder por adelantado** (2026-10-08): `asignarEscolta` cede escuadrones a una caravana **parada en su origen** (`disponible`, o esperando en él con un encargo, 3.13.9) sin
  lanzarla, y `quitarEscolta` retira las propias mientras siga parada. El reparto automático (3.13.5) la manda **ya escoltada**, y la escolta
  vuelve a su campamento al acabar el viaje como siempre. Lanzarla a mano con más escuadras suma lo ya cedido al cupo. Nadie cede ni retira a
  nombre de otro y hay que residir en el origen.
- **Combate**: la escolta combate manejada por la IA del juego. Contra un héroe que intercepta la caravana
  (3.10) es una batalla de Unity; contra bandidos (Doc 1.9), el saqueo se resuelve con
  números si ningún héroe se une a defenderla (Doc 5.15.6, 5.2.5, 4.7.3). Sus bajas son permanentes y no queda herida: los escuadrones no tienen ese estado (Doc
  5.16).

### 3.13.5 Reparto automático vs preparación manual

- `asignarCaravanasATrueque` (3.2) reparte para trueque las caravanas **no reservadas** y libres: una caravana con un encargo (3.13.9) no entra en el reparto hasta que lo termina.
- Una caravana con `reservadaManual = true` sale del pool automático **sea cual sea su tamaño**. Una de 1
  carro se puede reservar; una de 5 puede seguir en automático. La señal es explícita, no se infiere de la
  composición.
- El reparto automático **no compone** caravanas multi-carro ni asigna escolta: es cosa del jugador.
- La caravana es **persistente y se reconfigura**: entre viajes el jugador le añade carros y animales, y
  **mueve carros entre dos caravanas suyas** (`moverCarroCaravana`) — libre, sin coste ni tiempo, mientras
  ambas estén `'disponible'` en el mismo asentamiento. Un carro no se quita suelto: se mueve a otra caravana.

### 3.13.6 Captura

Si el atacante gana **con números**, **pierde los carros que fije la regla de 3.10**, con su animal; la parte de la carga que le quepa va al carro del atacante y el resto se destruye. Si pierde todos los carros, **la caravana se elimina** (solo en A: en el aguante nunca se pierde el último, 3.10). **Con servidores de batalla** (decisiones de Víctor, 2026-12-11 (batallas de caravana)) lo que cambia de manos son los carros que dice la batalla, cada uno con su carga y su animal, a una caravana nueva del ejército que los gana; sin 70 % ni «la parte que le quepa». El dueño reconstruye contra su cupo con el `CARAVANA_COOLDOWN` de
siempre. Su escolta sin héroe queda a 0 unidades y vuelve al campamento de su héroe (3.13.4).

### 3.13.7 Caravana aparcada

Un ejército con caravanas adjuntas que **entra en una plaza** (Doc 5.12.4) no las pierde: entran con él y salen con él, sean del origen que sean
(2026-10-22; antes quedaban aparcadas solas). **En su plaza de origen, en cambio, se desenganchan solas** (2026-12-02): vuelven a su flota
como disponibles, su carga pasa al almacén y lo que no cabe se queda en ellas. Para dejar en otra plaza de su Facción una caravana de fuera, el
jugador la **suelta** a mano dentro de ella; así queda **aparcada** en esa plaza. **La carga sigue a los carros** (decisión del autor, 2026-10-24): lo que el ejército llevaba gracias a los carros de la
caravana y ya no le cabe sin ellos se queda en ella al aparcarla; si la caravana se pierde por el camino, se pierde con ella. Una caravana aparcada:

- **Sigue siendo de su origen.** No la reparte el comercio automático de la plaza anfitriona, no cuenta contra
  su cupo de Mercado, y los bandidos no la tocan (está en una plaza amiga). Si la plaza anfitriona está **tomada** por los rebeldes (Doc 4.7.6), nadie opera las aparcadas en ella.
- **Intercambia con el almacén de la anfitriona.** Un residente de su origen presente en la plaza puede cargar
  recursos del almacén al carro y descargar del carro al almacén.
- **Una caravana en casa también se descarga a mano** (2026-11-04): la que está en su origen, libre o esperando con su ruta o su envío, la descarga en el almacén de su plaza quien reside en ella y está dentro, todo o una parte, y solo entra lo que cabe. Cargarla a mano sigue siendo solo de la aparcada.
- **Solo sale de dos formas:** enganchada a un ejército de la Facción que esté dentro de esa plaza (cualquiera, no solo el que la trajo; Doc 5.13.2), o
  **enviada a su origen** — solo si va vacía y sin escolta aparece allí al instante. Con carga o escolta recorre el mapa de vuelta y deposita lo que lleve al llegar.

**Si cae la plaza anfitriona, las caravanas aparcadas en ella se destruyen** (decidido el 2026-10-13): carros, animales y carga se pierden, sin captura.

### 3.13.7b Las plazas del camino (2026-11-23)

Una caravana comercial **atraviesa** las plazas que encuentra en su camino, propias o ajenas, y no las rodea (las columnas y los ejércitos sí). En cada una entra por el borde, desaparece del mapa y para un rato: la descarga de sus carros, nunca menos de 2 minutos. Dentro no se ve ni se le puede atacar. Al acabar sale por el otro lado y sigue. En una plaza ajena paga el peaje al entrar; en una propia no paga nada. En estas paradas no comercia.

### 3.13.8 Carro de acarreo (2026-10-11)

Cada pueblo extractor (4.2.2) tiene un carro propio, una caravana de tipo `acarreo` ligada a él: **1 carro básico con buey** (500 de capacidad, velocidad 24) que hace una ruta fija entre el pueblo y su plaza madre. Con Carpintería en la madre se puede mejorar a **carro reforzado con buey** (800 de capacidad, 40 de madera del almacén de la madre); el carro de cada pueblo sale con la capacidad del suyo.

- **Sale con el carro lleno o a los 30 minutos de espera.** Cada viaje es un botín grande con un ritmo previsible, que se puede vigilar y defender. Vuelca en el almacén de la madre y vuelve vacío.
- **Entra en su plaza** (2026-11-23): sale del borde de su pueblo y, al llegar al borde de la plaza, entra y desaparece del mapa. Dentro descarga (el tiempo de descarga, nunca menos de 2 minutos) y sale otra vez al mapa de vuelta a su pueblo, donde entra y desaparece hasta el viaje siguiente. Dentro no se le puede atacar.
- **No cuenta contra los cupos del Mercado** (caravanas y carros) ni exige Mercado.
- **Se puede escoltar**: con escolta sin héroe de los residentes de la madre (cupo del Mercado de la madre si lo tiene, 100/200/300; **100** si no) o con escolta por ejército (5.13.3).
- **Casi siempre lucha en B**, porque viaja dentro de la zona del dueño; si una frontera recorta la zona y la ruta sale de ella, ese tramo es A.
- **Si se destruye**, se compra otro en la plaza madre, solo si el pueblo no tiene ninguno, al coste de carro más buey (20 madera + ~12 oro); el repuesto es siempre básico y se puede volver a mejorar. Mientras no tenga carro, el pueblo acumula hasta llenar su almacén.

### 3.13.9 Rutas y envíos de caravana (2026-10-31)

Una caravana comercial de la flota puede recibir un **encargo**: un transporte por un **circuito de paradas**, su plaza de origen, un destino y, si se quiere, hasta tres paradas más (**rutas compuestas**, 2026-11-23; cinco paradas como mucho, el origen incluido). En cada parada se fija qué deja y qué recoge. Tras la última, la caravana cierra el círculo y vuelve al origen (A → B → C → A), sin desandar el camino, así que puede recoger en C lo que deja en A. Mientras lo cumple va sola, con la escolta que ya tuviera cedida, sin héroe ni columna. Hay dos tipos:

- **Ruta permanente:** da vueltas al circuito sin parar, hasta que se cancela, se detiene, no le queda ninguna parada que valga o la destruyen. Puede parar en plazas de otra Facción, comerciando con precio en su mercado, solo con acuerdo comercial (abajo).
- **Envío programado:** una sola vuelta al circuito, ya o a la hora elegida (hasta 3 días de mundo por delante). Al volver deja lo que traiga y queda libre. Puede ir a cualquier plaza propia con camino por tierra; en una de otra Facción (con acuerdo comercial) vende y compra con las órdenes de su mercado.

Las reglas:

- **Quién lo da:** el Gobernador, el Tesorero o el Maestro de Caravanas de la plaza de origen, residentes y dentro; los mismos lo cambian y lo cancelan. La caravana ha de estar disponible y con algún carro con animal. Los carros, los animales y la escolta son los que ya tiene; no gasta cupo nuevo ni hay más tope de rutas que el cupo de caravanas.
- **Qué hace en cada parada:** primero deja y luego recoge. Al dejar elige recurso y, si quiere, un tope (sin tope, deja todo lo que lleve de ese recurso); lo que no cabe en el almacén se tira o se queda a bordo, según lo elegido. Solo se deja lo que alguna parada del circuito recoge (o el oro que se cobra al vender). Al recoger elige recurso y cantidad y puede esperar a que el almacén tenga todo lo pedido (sin plazo; se ve qué falta y se cancela a mano) o salir con lo que haya. Al crear el encargo se simula una vuelta con todo lo pedido y ningún tramo puede pasar de la capacidad de la caravana. Lo que sobra sigue a bordo de vuelta en vuelta: al recoger solo toma lo que cabe.
- **Una parada que deja de valer** (ya no existe, o en una ruta deja de ser de la Facción sin ser una parada de mercado ajeno) se salta y se avisa; si no queda ninguna, el encargo termina.
- **Paradas en plazas de otra Facción** (2026-12-11, decisión del autor): solo con **acuerdo comercial vigente** (o alianza o vasallaje) y Mercado activo en el destino. Se comprueba contra las **órdenes reales**: cada línea de **venta** (dejar en parada ajena) necesita una orden de **compra** activa de ese recurso con precio igual o mayor que el mínimo de la línea, y cada línea de **compra** (recoger en parada ajena) una orden de **venta** activa con precio igual o menor que el máximo; solo se pueden elegir recursos que estén en órdenes. **Al llegar**, si la orden ya no está (o ya no hay acuerdo), se **avisa y se cancela la ruta entera**: la caravana vuelve a su origen y queda disponible, y descarga allí lo que lleve.
- **Cuánto tarda:** cargar y descargar cuestan un tiempo por cada carro que mueve algo (placeholder, 2 minutos por carro). Cada parada dura **como mínimo 2 minutos** (2026-11-23), aunque no mueva nada. El envío programado empieza a cargar a su hora y sale al acabar la carga.
- **Dentro de la plaza** (esperando su hora o las existencias, o mientras carga y descarga) la caravana no se ve en el mapa ni se ataca: la protege la plaza. Solo es vulnerable en el camino, como cualquier caravana comercial; si pierde carros sigue con los que le queden y, sin carros, desaparece y el encargo con ella.
- **Comisión:** la ruta no cobra ninguna, porque si no ir y venir entre dos plazas propias acuñaría oro sin fin. El envío tampoco acuña nada dentro de la Facción (desde el 2026-12-16). En una plaza ajena no hay entrega sino comercio: paga la tasa del mercado y, desde el 2026-12-16, la orden servida entre Facciones además acuña oro (3.5).
- **Peajes:** se pagan en oro, desde la capital de la Facción dueña (Doc 1.6), en cada tramo que cruza una zona ajena, a la ida y a la vuelta, sobre lo que lleve en ese momento: la vuelta cargada paga; la vacía no tiene nada que pagar.
- **Escolta:** viaja en todas las vueltas y vuelve al campamento al terminar el encargo, o antes si la caravana se pierde.
- **Cancelar:** si la caravana espera en el origen, queda libre al instante; si espera en otra parada, sale ya de vuelta al origen, sin pasar por las que faltan; si va de camino, acaba el tramo, vuelve sin comerciar y deja todo en el origen. **Detener la ruta** (2026-11-04): si va de camino o está fuera, acaba esa vuelta al circuito comerciando como siempre, deja en el origen lo de su parada y se queda sin ruta; si espera en el origen, queda libre al instante. **Cargar y descargar se ven de principio a fin**: cada paso dice cuándo empezó y cuándo acaba. **Cambiar:** las plazas del circuito (cuáles y en qué orden) solo se cambian con la caravana esperando en su origen; lo que se deja y se recoge en cada una, en cualquier momento, y vale para los pasos que aún no han empezado.
- **Fin del encargo:** la caravana queda disponible en el origen, vuelca allí todo lo de a bordo (lo que no cabe en el almacén se pierde) y su escolta vuelve al campamento. Si el destino de una ruta deja de ser de la Facción (se arruina o lo conquistan), la caravana en camino da la vuelta y el encargo termina al llegar a casa.
- **Si cae una plaza:** la caravana que espera dentro del destino se destruye con su carga, como la aparcada (3.13.7); si se arruina su origen, se pierde, esté donde esté, como el resto de su flota (3.12); si conquistan el origen con la caravana esperando dentro, pasa con la flota al conquistador, el encargo termina y su carga vuelve al almacén.
- **Tomar una orden a distancia** (2026-11-08): con **acuerdo comercial** (el informe de órdenes de la taberna, Doc 5.12.10, es solo para ver) con la Facción de la plaza de la orden, quien da los encargos de la plaza (el Gobernador, el Tesorero o el Maestro de Caravanas, residentes y dentro) puede, **desde el Mercado activo de la plaza**, elegir una orden en pie de otra plaza (de compra o de venta) y una cantidad, que no pasa de lo que le queda a la orden. Sale al momento un **envío de una sola línea** con la primera caravana comercial libre de la plaza (la de menor número) cuya capacidad llegue a la cantidad: si la otra plaza vende, la caravana le compra allí, y si compra, le lleva de tu almacén lo que ofrece, siempre sin pasar del **precio de la orden**. **La orden no se reserva**: la caravana comercia al llegar con lo que quede de ella, que puede ser menos de lo pedido o nada. La mercancía viaja; el oro no (sale y entra en la capital, como en el resto del comercio entre plazas). Hace falta que la plaza de la orden sea de una Facción con la que se comercia (la propia, acuerdo comercial, alianza o vasallaje; no en guerra) y que haya una caravana libre con capacidad.
- **En una plaza ajena:** dejar es vender a las órdenes de compra de la plaza con un precio mínimo, y recoger es comprar a sus órdenes de venta con un precio máximo. Primero vende y luego compra, así que lo cobrado paga la compra del mismo viaje; el oro con que comprar sale del almacén de la **capital** de la Facción (la caravana ya no lleva oro encima: lo que cobra de la venta y lo que paga de la compra se ajusta contra ese almacén al terminar la parada). No espera órdenes ni tira ni regala nada: lo que no se vende vuelve a bordo. Si al llegar la plaza ya no tiene Mercado activo, o ya no hay orden que sirva la línea o acuerdo, se cancela el encargo (arriba).

# 7. Mercenarios

> Implementado el 2026-11-01 (entrada 48). El cómo exacto (fórmulas, orden de las comprobaciones, rechazos, hechos y cifras) está en
> [`Docs/Mechanics/Mercenarios_Por_Contrato.md`](../Mechanics/Mercenarios_Por_Contrato.md), que manda si los dos se contradicen. Todas las cifras son borradores que se calibran con bots. El **Séquito** (7.8) se implementó el 2026-12-02 (entrada 82). **Desde el 2026-12-03 (entrada 85) los mercenarios son del motor**: los crea y los mueve el juego, y nadie se ofrece ni los lleva (7.1, 7.9). (El nombre del fichero, «Bots mercenarios», es el de antes de ese cambio.)

## 7.1 Qué es y para qué sirve

Un mundo con pocos jugadores humanos tiene que seguir teniendo juego. El **mercenario** es un héroe que vive en un campamento de mercenarios y se ofrece en su tablón; un cargo
de una Facción humana lo contrata y, mientras dura el contrato, es un ciudadano más de esa Facción: defiende, escolta, ataca o forma parte de su ejército. **Los mercenarios los crea y los mueve el
juego** (7.9): no hay cuenta ni jugador ni bot detrás, y el mercenario no piensa, solo obedece sus órdenes y vuelve a su campamento. El juego guarda el contrato, cobra, pone los límites, lleva su progresión
y hace que cumpla la orden, pero no comprueba si lo hace bien; para eso están la valoración de quien le pagó y su historial.

- Los bots **libres** crean Facciones y juegan como siempre; los mercenarios no son bots libres ni los lleva nadie.
- **Las Facciones de bots no contratan**, y el contrato es la única vía por la que un mercenario entra en una Facción humana.
- No existe alquilar escuadras sin héroe, ni que un humano o una cuenta se ofrezca como mercenario.
- Un contrato es **de una plaza** o **personal**: no hay contrato de la Facción entera (7.3).
- Un **jugador** también contrata mercenarios para sí, con cargo o sin él y con Facción o sin ella: su **Séquito** (7.8).

## 7.2 Ciudadano con marca

El mercenario contratado por una Facción es **ciudadano** de ella con una marca, **temporal** o **permanente**. Para todo lo demás (bando en las batallas, puertas, visión, convocatorias) es de la
Facción que le paga. La marca le pone límites:

- nunca es Rey ni Embajador ni tiene cargos locales;
- no deja la Facción por su cuenta: sale cuando acaba el contrato;
- nunca declara la guerra ni acepta las misiones del tablón de la Facción o de la plaza;
- no gana Participación, aunque lo que hace cuenta para las misiones colectivas;
- el directorio cuenta solo a los ciudadanos sin marca, y si se van todos los ciudadanos sin marca, todos los contratos caen.

## 7.3 Aparecer y contratar

**Aparición.** Los mercenarios **nacen del juego**, sin cuenta, de nivel 1 y rango «a sueldo», y esperan **ofrecidos** en su campamento. Cada campamento tiene siempre **al menos tres** ofrecidos: cuando uno se
contrata, nace otro. Además, por cada jugador **humano** que entra al mundo, nace uno más en el campamento más cercano a donde nace él (los bots no cuentan). Un campamento admite **como mucho cien** ofrecidos:
si pasa de ahí se va el menos apto (el de menor nivel, luego el de menos tropa, luego el de menos renombre y, si todo es igual, el más antiguo), y desaparece del mundo con su ficha, su renombre y sus medallas.
Un mercenario al que acaba su contrato vuelve solo a su campamento, repone su tropa y se ofrece de nuevo.

**Contratar.** Se le contrata **en persona**, en su campamento, o **desde la taberna de una plaza propia de su misma región del mapa** (más abajo): quien firma llega con su columna y paga con el oro de su carro o, si reside en ese
campamento, también desde dentro, con su almacén personal o con el carro que tiene allí (como en el mercado del campamento). La **tarifa** la fija
el juego por el nivel del héroe, lo que vale su tropa completa y su equipo propio, multiplicada por el plazo y por su rango; el permanente es caro a propósito. Se paga **en oro** (el de su carro o su almacén personal, como arriba) o **con las monedas del héroe que firma**, en cualquier sitio y sin carro ni almacén, a 100 monedas por cada oro de la tarifa. **Lo que se paga desaparece**: el mercenario no recibe nada, no tiene monedas ni almacén (7.10), y nunca se devuelve. Vale al contratar y al prorrogar. Cuando se contrata o se renueva, el mercenario **llega con su tropa completa**.

**Contratar desde la taberna (2026-11-08).** La **taberna activa de una plaza** enseña, **gratis**, el tablón de los mercenarios de todos los campamentos de su región del mapa, cada oferta con el campamento donde se ofrece, y se les puede contratar desde allí sin ir al campamento, estando dentro de la plaza. Se paga con el **almacén de la plaza** (es lo que se toma por defecto; firma entonces el Rey, el Embajador o el Gobernador, como la intel de la taberna), con el **fondo de la plaza** (desde el 2026-11-12: las monedas del impuesto de su forja, Doc 5.16.1, a la tarifa en monedas; firman los mismos) o con las **monedas** del héroe que firma (el cargo que alcance el trabajo, como siempre). No se puede pagar allí con el almacén personal ni con el carro, el campamento ha de caer en la región de la plaza, y **prorrogar sigue siendo en persona**. El mercenario contratado recibe su primera orden y se pone en camino solo. **Una plaza tomada por los rebeldes no contrata** (Doc 4.7.6): su taberna rechaza cualquier contrato, se pague con lo que se pague.

**De qué plaza es el contrato** (decisión del autor, 2026-12-03). Lo que firma un cargo local cuelga **de su plaza**; lo que firman el **Rey** o el **Embajador** cuelga **de la plaza donde residen** (si no residen en una plaza de su Facción, no firman). El
permanente cuelga de la plaza donde reside. El contrato se ve en la plaza, no en la Facción.

| Trabajo | Tipo | Quién lo firma |
|---|---|---|
| Temporal | 1, 3 o 7 días | Rey, Embajador, o el Gobernador, el General o el Maestro de Caravanas de esa plaza |
| Permanente (ser parte del ejército de la Facción) | sin plazo | Rey o Embajador |

Al contratar **no se elige qué hacer**: el mercenario de plaza entra **sin orden**, como **disponible** en el pool de la plaza. Un disponible que está dentro de su plaza la defiende si la atacan como si la guardara; si está fuera, vuelve solo a ella. Lo que haga después lo dicen las órdenes (7.4).

El temporal sigue viviendo en su campamento (el del Séquito, donde reside su comandante: 7.8); el permanente pasa a vivir en la plaza que elige quien firma. Un temporal se puede **prorrogar** en persona (el del Séquito, también a distancia: 7.8). Tras un **despido**, la
misma Facción no puede recontratarlo hasta pasados unos días. **Los permanentes se mudan** de una plaza a otra por traspaso (Rey o Embajador); el tope de permanentes sigue siendo por Facción.

## 7.4 Órdenes

Una orden le dice al mercenario qué hacer y le da permiso para lo que sin ella no puede: **sin orden, solo se defiende**.

| Orden | Le deja |
|---|---|
| **Guardar** algo suyo (plaza, pueblo, avanzada, caravana) | guarnecer esa avanzada aunque no viva en su madre, escoltar esa caravana, defenderlo en batalla |
| **Atacar** unos bandidos (nunca una plaza, un ejército, una caravana, un pueblo o una avanzada) | atacarlos y unirse a la batalla contra ellos |
| **Unirse** a una convocatoria o un ejército de su Facción | unirse a ese y a ningún otro |

**En una plaza tomada por los rebeldes** (Doc 4.7.6) los mercenarios de su pool se quedan en ella y la defienden, pero no reciben órdenes, y a ningún mercenario se le manda **guardarla** (ni a sus pueblos, avanzadas o caravanas) mientras lo esté.

Una orden se **termina** a mano (`terminar_orden_mercenario`, la da quien podría darla) y acaba sola al cumplirse, al caducar o si lo que acompañaba se deshace o se cancela; el de plaza queda entonces sin orden, disponible, y vuelve a su plaza.

Cada trabajo admite unas órdenes. **Un contrato de plaza lo mandan los cargos de esa plaza, el Rey y el Embajador**, que también son los únicos que lo despiden y lo prorrogan. El General, el Gobernador y el Maestro de Caravanas ordenan con menos órdenes. Una orden solo la
cambia quien tiene igual o más rango que quien la dio. **Atacar es un solo ataque**: se cumple en su primera batalla contra ese
objetivo, gane o pierda, y nunca declara la guerra.

**El juego mueve al mercenario.** Con una orden, el mercenario la cumple solo: sale de donde esté, marcha, entra en el sitio que guarda o deja su tropa en su guarnición, entra en la caravana que escolta (con su columna entera: Doc 3.13.4), se une al ejército
y ataca. Si no puede ahora, reintenta al cabo de un rato. Si hay una batalla donde puede defender lo que guarda, se une antes que nada: también si es el saqueo de una caravana que escolta, donde cuenta como escolta con héroe (Doc 4.7.3). Sin contrato no caza: espera ofrecido en su campamento.

## 7.5 Fin del contrato

Acaba por plazo, por despido, si el mercenario deja de ser ciudadano de la Facción o si en ella no queda nadie sin marca. **Si cae la plaza de la que cuelga el contrato**, los **temporales** acaban y los
**permanentes pasan a la capital** (acaban solo si era la última plaza). **En mitad de una batalla, el fin espera a
que acabe.** Al acabar se separa de su ejército donde esté, sale de la Facción y vuelve a su campamento, donde repone su tropa y se ofrece de nuevo. Si una plaza veta a un permanente que vive en ella, vuelve a su
campamento sin perder el contrato.

**Fundar.** Al mercenario que va en la columna que funda no se le pregunta si se muda ni se muda como fundador (el del Séquito sigue a su comandante: 7.8).

## 7.6 Progresión

El mercenario tiene experiencia propia, el **renombre**, que solo gana bajo contrato: al terminar un temporal sin despido, al **ganar una batalla en la que está su tropa** (5 × nivel contra bandidos, 10 en cualquier
otra; con cualquier orden o sin ella, también «Contigo») y con cada medalla nueva. Un empate no da nada, ni escoltar, defender o acompañar sin batalla, y el que entra herido en una batalla con números no gana; en una jugada gana aunque caiga. Si su bando gana defendiendo y tiene tropa en la guarnición, lo gana aunque él no esté allí (solo el renombre). El de las batallas y las medallas se
apunta en el momento y no se pierde con el despido; el del plazo de un temporal se apunta al acabar (con despido lo pierde). Quien lo firmó o el Rey lo **valora** al acabar: buena suma la mitad otra vez, mala se lo quita.

| Rango | Le da |
|---|---|
| 1. A sueldo | al nacer, una escuadra suya de cada tropa de la leva (lanceros de milicia, granjeros, mineros y leñadores), que repone gratis |
| 2. Lanza · 3. Capitán · 4. Veterano · 5. Señor de la guerra | un **premio de tropa** por rango y una tarifa más alta |

**Premios de tropa.** Se ganan **uno por rango** y **uno por cada grado nuevo de una medalla**, y se acumulan. Los gasta **quien manda al mercenario** (su comandante, si va en un Séquito; quien firmó, si el contrato es de plaza), eligiendo
una tropa **que se entrene hoy en su plaza**, hasta el escalón del rango del mercenario: el premio le da una escuadra completa de esa tropa. No se ofrece ni se acepta una tropa que ya tiene, aunque vaya a medias. Sin contrato los premios no se gastan.

**Puntos de atributo.** Los que gana el mercenario bajo contrato los reparte quien lo manda; si no hay contrato, o no los reparte antes de que acabe, se reparten solos según su clase.

**El Liderazgo no cambia con el rango**: es igual para todos los héroes.

**Medallas**, con bronce, plata y oro, que no se pierden: Palabra cumplida, Cazador de bandidos, Muralla, Buen camino, Campaña, Bien valorado y Leal.

## 7.7 Lo que ve cada uno

El mercenario ve su contrato, su orden, su ficha y lo de su Facción a lo que apunta su trabajo, pero no los miembros, relaciones, tecnología ni el mapa de la Facción. Su memoria del mapa sigue siendo suya. Los ciudadanos ven los contratos de **cada plaza** en su interior; todos ven si un héroe es mercenario, su
rango y sus medallas; el tablón, desde dentro del campamento o, gratis, desde la taberna de una plaza de su región, muestra a cada ofrecido con su ficha, su tropa y su tarifa. Nadie ve para quién trabajó ni quién le valoró.

## 7.8 El Séquito

Cada **jugador** puede llevar consigo hasta **cuatro mercenarios** a sus órdenes: su Séquito. Llegan por dos vías, que ocupan las mismas plazas: el **contrato personal**, que paga
él, y la **cesión** de un permanente de su Facción. Un bot no tiene Séquito, y si el héroe deja de ser de un jugador su Séquito acaba en ese momento.

**El contrato personal.** Lo firma cualquier jugador en el tablón (o desde la taberna de una plaza de su Facción, solo con sus monedas), a 1, 3 o 7 días, nunca permanente, y lo paga
él: la Facción no pone nada ni se entera. El mercenario comparte su bando, sus puertas y sus batallas, pero **no es miembro de su Facción**: no tiene cargos, no cuenta en sus misiones
ni gana Participación, no usa sus almacenes (plaza, pueblo, avanzada ni caravana) y no se lleva su mapa. Si el comandante cambia de Facción, le sigue (y la columna en la que solo van él y los suyos cambia con él); si se queda sin ella, también.
Si el comandante sale del mundo, los que van en su columna salen con él y vuelven con él; los que tiene prestados a otro se quedan.
**Solo le manda su comandante**: unirse a su columna, guardar algo de su Facción; nunca atacar por su cuenta. Despedirlo deja la misma espera de recontrato que en una Facción, pero solo con ese jugador.

**«Contigo».** La orden normal de un Séquito es **ir con su comandante**, y el juego la cumple: sale y entra con él de plazas, pueblos, avanzadas y campamentos, se suma a su columna (que pasa a ser un ejército)
con la tropa que cabe en su Liderazgo, o la de su loadout si el comandante se lo fijó, y si están separados va a buscarlo. Una columna de un jugador sin Facción solo se junta con su propio Séquito.
**Residencia.** El mercenario del Séquito reside donde reside su comandante, plaza o campamento, y se muda con él en cuanto este cambia de residencia; los cedidos no se mudan. Residir en la plaza no lo hace miembro de ella (cargos, misiones, guarnición), y al acabar el contrato vuelve a su campamento.
**Preparar el ejército**: los «Contigo» presentes entran solos en la convocatoria del comandante, y este puede **añadir** a un mercenario de su Séquito presente (o **quitarlo**, y el mercenario vuelve a su orden anterior).

**Mando.** Es la carrera del comandante, aparte de su nivel de héroe y de su Liderazgo, y **solo abre plazas del Séquito**: una al empezar, dos con Mando 10, tres con 25 y cuatro con
50. Nunca baja. Se gana estando conectado y combatiendo junto a algún mercenario del Séquito: una batalla contra otra Facción (más si se gana), un asedio a una plaza o su defensa (más
aún; la defensa ganada de lo que el mercenario guarda suma aparte), la escolta que llega a destino y, poco, los bandidos. No se multiplica por el número de mercenarios.

**Quién entra en la batalla.** Cuando en un bando hay más héroes que plazas y alguno es humano, entran **primero los humanos**, luego los **mercenarios de los Séquitos por rondas**
(en cada ronda uno por comandante presente, en el orden de prioridad que ese comandante fijó para los suyos) y al final los **demás bots**. Un bando sin humanos se ordena como siempre
(Doc 5.15.6). El ticket de una batalla de Unity lleva ya ese orden y dice de qué comandante es cada mercenario.

**Cesión.** El Rey o el Embajador proponen ceder un **permanente** de la Facción a un miembro; este acepta o no, y la propuesta caduca a las 48 h. El cedido sigue siendo permanente de
la Facción (ella lo pagó) pero obedece solo a su comandante y sigue las reglas de los personales (va con él, se equipa con lo que le presta), hasta que el comandante lo devuelve, el Rey o el Embajador lo reclaman, o el comandante deja la Facción o deja de ser
jugador. Si está en una batalla, el cambio espera a que acabe. **Un cedido no se puede juramentar.**

**Renovación, retención y juramento.** El contrato personal se renueva en persona o **a distancia** (a distancia, solo con monedas), y el plazo nuevo se suma al vencimiento que había. El
comandante puede encender, por mercenario, la **renovación automática** con el plazo que elija: al vencer se renueva sola si tiene las monedas. El
juego le avisa 24 h y 1 h antes del vencimiento. **Si el contrato vence sin renovarse, el mercenario no se va al instante**: queda **retenido** en el Séquito, obedeciendo y ocupando su plaza, de **6 h** (lealtad baja) a **48 h**
(lealtad 100), y en ese tiempo el comandante aún puede renovarlo. Con la lealtad en 100 puede **juramentarlo**: paga **una sola vez** la tarifa de 30 días y el contrato **no vence nunca**, ocupa su plaza del Séquito para
siempre y solo se va por despido.

**Lealtad.** Cada pareja de comandante y mercenario tiene su **lealtad**, de 0 a 100, que no baja con el tiempo ni se pierde al acabar el contrato:
sube por cada día en que ganan Mando juntos, por las victorias conjuntas y por las renovaciones, y baja 10 al despedir antes de tiempo a un personal. Da un **descuento** en los
contratos personales entre esos dos: 5 % desde 25, 10 % desde 50, 15 % desde 75 y 20 % con 100; la retención y el juramento dependen de ella. No da ninguna ventaja de combate.

**Equipo y loadout.** El comandante elige lo que lleva cada mercenario de su Séquito, estando los dos juntos dentro de una plaza, un pueblo o un campamento. **Le presta** piezas de su mochila (cualquiera de los siete huecos, también el arma),
con las mismas condiciones de clase, fuerza y nivel de equiparse un héroe; la pieza que el mercenario llevaba ahí se aparta y se la pone de nuevo al acabar el préstamo. Elige también su **loadout** entre las escuadras que el mercenario ya tiene; las tropas no se prestan. Lo
que el comandante elige queda **fijado**: el mercenario no lo cambia hasta que el comandante lo suelta o acaba el contrato, y lo demás lo sigue eligiendo él. Cuando acaba el contrato
personal o el cedido vuelve a la Facción, lo prestado vuelve a la **mochila** del comandante y, si no cabe, a su **consigna**, de donde lo recoge: nunca se pierde.

## 7.9 Quién los crea y los mueve

Decisión del autor del 2026-12-03: los mercenarios son del motor. **Ninguna cuenta ni ningún jugador se ofrece como mercenario**, y los bots libres no los llevan; los crea el juego (7.3), los mueve el juego (7.4,
7.8) y los despiertan solo los avisos del propio juego y unas citas, sin que nada los piense por minuto. Lo que decide una persona es lo que decide **quien manda** al mercenario (el comandante o el firmante del contrato de plaza): qué
pieza gana al completar un contrato, qué tropa elige con un premio, cómo reparte sus puntos de atributo, y en el Séquito, si lo renueva, lo retiene o lo juramenta (7.6, 7.8, 7.10).

## 7.10 Sin economía propia

Un mercenario **no tiene economía propia** (decisión del autor, 2026-12-03): repone su tropa gratis en su campamento (y, si va en un Séquito, su comandante puede pagar con sus monedas para reponerla estando los dos en la residencia del comandante), no recluta, su paga desaparece (7.3), no tiene almacén personal ni mochila (solo los huecos de armadura,
armas y montura), no consume víveres mientras está solo, y lo que un jugador le pone es un préstamo (7.8). Su equipo propio crece por su trabajo: empieza en el escalón más bajo (**tier I**) y, al subir de nivel
o al **completar un contrato** (no con un despido; uno de un día cuenta como uno de siete), recibe una pieza forjada para su peor hueco, del **tier** que permita su nivel (II desde el nivel 10, III desde el 20, IV desde el 30, V desde el 40) y la
Era, solo si es mejor que lo que lleva. Al completar un contrato, **quien manda elige una de tres piezas** (de huecos distintos) en tres días; si no, se pone la del hueco que va peor. La montura mejora, pero no se forja.

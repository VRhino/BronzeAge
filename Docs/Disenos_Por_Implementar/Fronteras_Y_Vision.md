# Fronteras según el terreno y visión desde lo construido

> **Diseño cerrado con el autor el 2026-12-23. Sin implementar** (vive en `Docs/Disenos_Por_Implementar/` hasta que se implemente; ver su README). Entrada 99 de `Docs/Mecanicas a desarrollar.md`. Lo marcado **(propuesto)** es de quien lo escribe, para que las piezas encajen, y falta que el autor lo mire. Las cifras son placeholders por calibrar; no hay bloque `parametros` hasta implementarlo.

Las fronteras dejan de ser arcos y rectas: siguen el terreno, avanzan y retroceden con lo que cada Facción construye, y lo construido es también lo que vigila la tierra.

| Pieza | Qué cambia |
|---|---|
| Forma | La tierra es de quien mejor llega a ella por el terreno, no de un disco |
| Provincias | Las ciudades de una Facción se reparten la tierra en vez de solaparse |
| Avanzadas | Empujan la frontera y muerden tierra ajena, sin guerra |
| Pueblos y aldeas | Clavan y sujetan la suya: nunca quedan en suelo del rival |
| Visión | La ciudad ve solo su entorno; el resto lo ven pueblos, aldeas y avanzadas |

**La regla que lo ordena todo:** lo que funciona empuja o sujeta, y además ve. Y la frontera **no tiene memoria**: depende solo de lo que está en pie ahora, así que lo que avanza al construir es lo que retrocede al perderlo.

## 1. De quién es la tierra

### 1.1 La base de la ciudad

- El radio de hoy (`radioInicial`, crecimiento por edificio, `radioMaximoPorNivel`) deja de ser una distancia y pasa a ser una **cantidad de tierra**: sin vecinos ni agua, una ciudad de radio `r` tiene π·r².
- Esa tierra es la que menos cuesta alcanzar andando desde la ciudad. El coste por unidad es `coste³ + 1,2 × bosque`, con `coste` y `bosque` del mundo, más 30 al cruzar un río. El agua no se pasa. El autor vio estas cifras en el mapa y las dio por buenas (2026-12-23).
- El **alcance** de la ciudad es el coste de la última tierra que entra. Un punto se mide por su **proporción**: lo que cuesta llegar a él partido por el alcance. Hasta 1 está dentro.
- La base solo crece, como hoy.

### 1.2 Entre rivales

Un punto al que llegan dos Facciones es de la que tiene la proporción más baja. Con el mismo terreno la línea queda más cerca de quien tiene menos alcance, como hoy; con sierra o río de por medio, se pega a ellos.

### 1.3 Entre ciudades de la misma Facción

Se reparten con la misma regla, para que se vean las provincias. La linde interior la ponen **solo las ciudades**: una avanzada empuja hacia fuera y no le quita tierra a otra ciudad de su Facción. Lo que construye una ciudad es siempre de su provincia.

### 1.4 Tierra de nadie

- Las cumbres y rincones a los que no llega nadie se quedan sin dueño.
- Una bolsa sin dueño de menos de 160 u² rodeada de tierra se la queda quien más la rodea **(propuesto)**.
- La tierra que queda suelta, sin ciudad ni construcción propia dentro, no es de nadie **(propuesto)**.

### 1.5 Lo que no se toca

Las **15 u** alrededor de cada ciudad son suyas pase lo que pase **(propuesto)**.

## 2. Lo que se construye mueve la línea

### 2.1 Dos efectos

| | Guarda su sitio | Empuja o sujeta | Ve |
|---|---:|---:|---:|
| Ciudad | 15 | su base | 20 |
| Pueblo | 4 | 8 | 12 |
| Aldea | 4 | 10 | 12 |
| Atalaya | 4 | 12 | 24 |
| Fuerte | 4 | 18 | 30 |
| Ciudadela | 4 | 24 | 36 |

En unidades de mapa. Las columnas de guardar y empujar son **(propuesto)**.

- **Guarda su sitio** desde que se marca hasta que desaparece, funcione o no. Donde se pisan dos sitios, cada punto es del más cercano.
- **Empuja o sujeta** solo si funciona. Es la misma cuenta de §1: su alcance es el que daría π·r² con esa cifra, y compite con su proporción.
- **Funciona** lo que está terminado, no está en ruinas, no lo ocupan los rebeldes y no ha sido saqueado en las últimas **12 horas**. Durante una mejora sigue funcionando con la etapa anterior.
- **Una ciudad abandonada o tomada por los rebeldes no funciona** (el autor, 2026-12-23): conserva solo sus 15 u, y sus pueblos, aldeas y avanzadas solo sus 4 u, sin empujar, sujetar ni ver. La ciudad tampoco ve **(propuesto)**. Abandonada es desde que se cumplen los 10 días de [`Ciudad_Abandonada_Y_Relevo.md`](Ciudad_Abandonada_Y_Relevo.md) hasta que vuelve alguien; tomada, hasta que la recuperan o la conquistan. Entonces vuelve a contar todo lo que esté en pie, y lo que un vecino haya construido mientras tanto guarda su sitio.

### 2.2 A quién se muerde

A **cualquier otra Facción**: enemiga, neutral, vasalla, señora o aliada. No hace falta guerra, no rompe la alianza y no cuesta reputación. Es la guerra silenciosa por el territorio. Para tirar la avanzada de otro se siguen las reglas de agresión de siempre; quien no quiera romper solo puede responder construyendo.

También se muerde a una ciudad **en su día de protección** (el autor, 2026-12-23): no se la puede atacar, pero solo se salvan sus 15 u y las 4 u de cada cosa que haya construido (§2.1).

**No hay tope** a lo que varias Facciones pueden morderle a una misma ciudad (el autor, 2026-12-24, con la medida de §6): le quedan siempre esas 15 u y esas 4 u.

### 2.3 Dónde se pone una avanzada

Además de lo de hoy (cupo por nivel, suelo, separación):

- En tierra de su ciudad en ese momento.
- Donde llegaría la base de su ciudad si no tuviera rivales. Impide avanzar encadenando avanzadas.
- A **8 u o más** de todo lo construido por otra Facción.

### 2.4 Dónde se pone una aldea

Los anillos de hoy se quedan, pero **se miden por el terreno, como la frontera, y no por distancia** (el autor, 2026-12-23: poder colocar aldeas es muy importante). Cada aldea va en la tierra que la ciudad gana con el primer nivel cuyo cupo llega a ella:

| Aldea | Va en la tierra que la ciudad | Entre estas cantidades de tierra |
|---|---|---|
| 1.ª y 2.ª | tiene en el nivel 1 | Hasta π·30² |
| 3.ª | gana en el nivel 2 | De π·30² a π·50² |
| 4.ª | gana en el nivel 3 | De π·50² a π·70² |
| 5.ª | gana en el nivel 4 | De π·70² a π·80² |
| 6.ª | gana en el nivel 5 | De π·80² a π·90² |

- La tierra se cuenta desde la que menos cuesta alcanzar (§1.1), sin rivales y con el techo de radio de cada nivel (`TERRITORIO.techos`).
- Además ha de ser tierra de la ciudad en ese momento. Lo demás sigue como hoy: fertilidad, separaciones, orilla y ruta.
- Por distancia, en la sierra parte del anillo caía en tierra que la ciudad no alcanza, y quedaba fuera tierra fértil que sí es suya.

### 2.5 El aviso

Al **empezar** una avanzada cuyo empuje alcanzará tierra de otra Facción, esa Facción recibe un aviso **solo si alguno de sus ojos ve la obra**. Si no la ve, se entera cuando se mueve la línea.

## 3. Quién ve

| Ojo | Hoy | Queda en |
|---|---|---|
| Ciudad | Todo su radio, de 24 a 90 | **20**, igual en todos los niveles |
| Pueblo y aldea | Nada | **12** (propuesto) |
| Atalaya, fuerte y ciudadela | 24 las tres | **24, 30 y 36**: crece con la etapa (las cifras, propuesto) |
| Columna con soldados, héroe solo, Mirada | 30, 15 y la suya | Igual |

Cada avanzada ve 12 u más allá de lo que empuja. La atalaya ve menos que un ejército, el fuerte lo mismo y la ciudadela más.

- Se puede tener **tierra propia sin ver**. La línea de la provincia se conoce siempre; quién anda dentro, no.
- La tierra propia cuenta siempre como **explorada**: terreno, nodos y fertilidad. Se puede construir en ella sin verla.
- Lo propio se ve siempre: ciudades, pueblos, avanzadas, caravanas y columnas.
- Aliados, señor y vasallo comparten ojos como hoy, ahora también los de pueblos y aldeas.
- Una **caravana grande** se sigue viendo a 60 u desde ciudades, avanzadas, columnas y Miradas, pero **no** desde pueblos ni aldeas: con tantos ojos se vería en todas partes **(propuesto)**.

## 4. Caso a caso

### 4.1 Hacia delante

| Qué pasa | La línea | La visión |
|---|---|---|
| Marcas un pueblo, una aldea o una avanzada | Guarda sus 4 u | No ve |
| Termina la obra | Empuja o sujeta | Ve |
| Mejoras una avanzada | Sigue como estaba hasta acabar | Igual |
| La ciudad construye y crece | Su base se agranda en todas direcciones, también contra el rival | La ciudad ve lo mismo |
| Un nodo libre entra en tu tierra | Puedes explotarlo. Si el rival ya tiene allí su pueblo, sigue siendo suyo | – |
| Conquistas una ciudad | Toda la provincia pasa a ti y sus construcciones empujan para ti | Sus ojos pasan a ti |
| Una columna tuya cruza tu zona ciega | – | Ve 30 u, como hoy |

### 4.2 Hacia atrás

| Qué pasa | La línea | La visión |
|---|---|---|
| Cae una atalaya | Desaparece, y con ella su sitio | Se pierde |
| Caen un fuerte o una ciudadela | Quedan en ruinas: guardan 4 u y dejan de empujar hasta repararlos | No ven hasta repararlos |
| Los rebeldes ocupan un pueblo, una aldea o una atalaya | Guarda 4 u, no empuja ni sujeta | No ve |
| Te saquean un pueblo o una aldea | Guarda 4 u y no sujeta durante 12 horas | No ve durante 12 horas |
| Destruyes algo tuyo | Se suelta también su sitio | Se pierde |
| El rival rodea tu pueblo | Queda como un islote tuyo dentro de su tierra | Sigue viendo |
| Pierdes tierra con una parcela de bosque en uso | La Leñera la conserva; nadie más puede tomarla mientras la mantengas | – |
| Pierdes tierra vacía | Pasa al rival o queda sin dueño, y quien la tenga puede construir | – |
| Arrasan tu ciudad (entrada 98) | La base no se encoge. Lo construido sigue contando | Igual |
| Tu ciudad queda abandonada o tomada | Se queda en 15 u y sus construcciones en 4 u, hasta que vuelve alguien o se recupera | Dejan de ver |
| Tu ciudad cae en ruinas | Se suelta toda la provincia y los vecinos crecen sobre ella | Se pierde todo |
| Dejas de ver un sitio | – | Lo ajeno construido queda como recuerdo con su fecha; columnas, caravanas y bandidos desaparecen |

### 4.3 Consecuencias de ver menos

- **Un ejército que llega.** La ciudad lo ve a 20 u: unos 40 segundos si viene a pie a 30 u por minuto. Hoy una de nivel 3 puede verlo a 70, más de dos minutos antes. Ese margen pasa a depender de las avanzadas.
- **Bandidos en la zona ciega.** Un campamento de descontento resta orden desde que aparece, se vea o no. La ciudad avisa de que lo hay, **sin decir dónde**. Hoy el hecho lleva el punto y el cliente solo avisa si el campamento está a la vista. Los fundacionales nacen a 18 u o menos y se ven siempre.
- **Caravanas.** El radio sin bandidos de las avanzadas (5, 7 y 10 u, [`Combate.md`](../Mechanics/Combate.md) §7.2) no cambia y sigue protegiendo a las de cualquier Facción (el autor, 2026-12-23). Los bandidos de fuera siguen sin actuar en la tierra de una ciudad, y ahora la avanzada la agranda.
- **La ciudad vecina.** Hoy una ciudad grande ve en directo a sus vecinas. Quedará como recuerdo, salvo que otro ojo la alcance.

## 5. Lo que nunca puede pasar

- Un pueblo, una aldea o una avanzada en suelo de otra Facción.
- Que la línea dependa del orden en que se construyó. Llegar antes solo cuenta porque lo construido ocupa el sitio.
- Que una ciudad pierda sus 15 u.

## 6. Lo medido

Con un prototipo sobre el mundo acordado (`c52c4bc4`) y ciudades inventadas, colocadas con las reglas de fundar de hoy.

| Qué | Resultado |
|---|---|
| Tierra total frente a hoy, 134 ciudades | −5 %; la mitad central, entre −13 % y +1 %; extremos, −22 % y +32 % |
| Frontera exterior que corre junto a un río | 9 %, frente al 2,5 % de hoy |
| Nodos por ciudad | 4,2, frente a 5,6 |
| Tierra que gana una avanzada en un sitio normal | Atalaya 56 u², fuerte 188, ciudadela 344 |
| Una ciudad de nivel 1 a la que la enemiga más cercana dedica todas sus avanzadas | Pierde un 10 % de mediana y un 31 % en el peor caso |
| Una ciudad de nivel 3 en llano con tres enemigas de nivel 3 a unas 70 u | Pierde el 45 % sin avanzadas enemigas y el 64 % con tres ciudadelas de cada una |
| Sitio para la última aldea de cada nivel, en 21 ciudades de ejemplo con rivales (105 casos) | Queda siempre. Por el terreno hay más que por distancia en 98; la mediana pasa de 1.633 a 1.975 u², y el caso más justo, de 14 a 25 |
| Construcciones en suelo ajeno | 0 de 593, con una de cada cinco sin funcionar |
| Provincia que se ve sin construir pensando en ello | 72 % a nivel 1, 63 % a nivel 2 y 55 % a nivel 3 |
| La misma ciudad de nivel 3 con cuatro aldeas y tres atalayas | Ve el 59 % si están amontonadas y el 92 % si están repartidas |

**Coste de la visión**, con el crate `vision` y un mundo sintético de 134 ciudades a nivel 5, 12 Facciones y 1.000 columnas. Sirve para comparar, no como cifra del servidor.

| | Hoy | Más ojos | Más ojos y rejilla de ojos |
|---|---:|---:|---:|
| Ojos fijos | 804 | 1.608 | 1.608 |
| Muestreo de cada 250 ms | 0,8 ms | 0,9 ms | 0,9 ms |
| Vista de una Facción y su aliada (máscara, `ve` y tramos) | 4,2 ms | 5,6 ms | 0,7 ms |

**El coste de calcular las fronteras en el motor no está medido.** En el prototipo son unos 22 ms por ciudad, en Python.

## 7. Lo que cambia en el motor

- **`territorio`**: `en_zona`, `zona` y `contornos` dejan de trabajar con discos. Los usan pueblos, aldeas, avanzadas, parcelas, fundación, bandidos, caravanas, repostaje, tecnologías y combate.
- **`pueblos`**: `anillo_de_aldea` compara la proporción del punto, no su distancia. `pueblo.fuera_de_su_anillo` sigue.
- **Reglas que se van**: «las zonas nunca se encogen», «una avanzada no genera zona» y el solape entre ciudades de una misma Facción. El contacto (`zona.frontera`) puede deshacerse; se sigue anunciando una sola vez por pareja **(propuesto)**.
- **Cálculo entero y determinista**, como el resto del núcleo. El campo de coste de una ciudad o una construcción solo depende del terreno y de su sitio: se calcula una vez y se guarda fuera de la foto. Al cambiar algo se rehace solo la tierra a su alcance.
- **`vision` y `nucleo`**: pueblos y aldeas entran como ojos en `GeneradorVision`, `Mirada` y la memoria (`fijos_de`); la ciudad deja de usar su radio; `VISION.avanzada` pasa a ser por etapa.
- **Rejilla de ojos** en `Mirada::ve` y en `tramo_visible`, en el mismo cambio. Hoy cada cosa se compara con todos los ojos de la Facción, y los ojos se doblan.
- **Saqueo**: la construcción guarda hasta cuándo no funciona.
- **Hechos**: el aviso de avanzada rival; el del campamento de descontento, sin el punto si no se ve.
- **Contrato, foto y partida nueva.** Una ciudad o una avanzada recordada lleva hoy solo un radio: hace falta guardar el contorno que se vio.

## 8. Fuera del motor

- **Cliente de jugador.** Al colocar, enseñar la frontera que saldría y lo que vería. Distinguir en el mapa la tierra propia sin vigilar, la linde entre provincias y lo que está sin funcionar. El aviso de campamento, aunque no se vea.
- **BotsBrain.** Elegir sitio pensando en la línea y en los ojos, y no dar por visto lo que hay en su zona.
- **Conquest.** Pintar contornos irregulares. Sin comprobar cómo los pinta hoy.

## 9. Cómo se sabrá que está hecho

- Un fuerte junto a la linde gana tierra al terminarse, y al caer la línea vuelve exactamente a donde estaba.
- Con las mismas construcciones en cualquier orden, la frontera es idéntica.
- En partidas de simulación, ninguna construcción está nunca en suelo de otra Facción y ninguna ciudad pierde sus 15 u.
- Una avanzada muerde a una aliada y la alianza sigue en pie.
- Una aldea saqueada no sujeta ni ve durante 12 horas, y después sí.
- La tercera aldea de una ciudad entra en un punto a más de 50 u que por el terreno gana en el nivel 2, y se rechaza en uno a menos de 50 u que no gana hasta el nivel 3.
- Una columna ajena dentro de una provincia y fuera del alcance de todo ojo no viaja a su dueño.
- Una ciudad tomada se queda en sus 15 u; al recuperarla sin que nadie haya construido, la frontera vuelve a donde estaba.
- Una avanzada muerde a una ciudad en su día de protección y no le quita sus 15 u.
- El aviso de avanzada llega a quien ve la obra y no a quien no la ve.
- La vista con rejilla de ojos es idéntica a la de comparar uno a uno, y no cuesta más que hoy.
- Medida en el servidor con las ciudades de una partida llena, una construcción que mueve la línea no retrasa las órdenes.

## 10. Por mirar

- **Nodos.** Las ciudades llegan a menos nodos que hoy. Si aprieta demasiado, se ajusta la cantidad de tierra por nivel.

# Armas de asedio en el cerco

> **Diseño acordado el 2026-12-24 con el autor. Sin implementar** (vive en `Docs/Disenos_Por_Implementar/` hasta que se implemente; ver su README). Las cifras son para empezar, por calibrar. Lo marcado **(propuesto)** no lo ha decidido el autor. Entrada 109 de `Docs/Mecanicas a desarrollar.md`.

## 1. Qué es

Hoy cada batalla con muralla trae un número fijo de escalas, torres y ariete. Con este diseño, el asalto de una ciudad trae las que el atacante haya armado en el campamento del cerco, con madera llevada hasta allí.

Decidido por el autor:

- **Se arman en el campamento, no en la Carpintería.** Solo hace falta la tecnología.
- **La madera viaja como hoy**: en los carros de la columna y sus caravanas adjuntas, hasta el almacén del campamento (`DepositarEnCerco`). No hay recurso ni transporte nuevos.
- **Por asedio, cuatro torres y dos arietes como mucho.** Las escalas, sin tope.
- **Al asalto van las armadas y se gastan.**
- **Una salida ganada por el defensor destruye una.**
- **Va antes de abrir la próxima partida.**

## 2. Las armas

| Arma | Madera | Armarla | Tecnología de la Facción atacante |
|---|---|---|---|
| Juego de escalas (4 escalas) | 100 | 15 min | `carpinteria_militar` |
| Ariete | 400 | 60 min | `carpinteria_militar` |
| Torre de asedio | 1.200 | 240 min | `trabajos_asedio` |

Las dos tecnologías existen y hoy no dan nada. No cambian su Era, su logro ni su hito (Carpintería 2). El logro de `carpinteria_militar` es la primera conquista con muralla completa, así que esa conquista se hace sin armas: por una brecha o tirando la puerta a golpes.

## 3. Armar

- Los topes son los mismos con piedra que con adarve y sustituyen al número por muralla de hoy. Sin muralla no se arma nada; contra una empalizada, solo arietes, porque en la batalla no se le apoyan escalas ni torres (propuesto).
- El tope cuenta las que hay a la vez, armadas o armándose: una destruida deja su hueco (propuesto).
- Lo ordena quien puede ampliar el almacén: el Rey, un General o el Líder que plantó el cerco, dentro o a la puerta (propuesto).
- Se arma una cada vez. La madera sale del almacén al empezar y no se devuelve (propuesto).
- Compite por la madera con las brechas (`brechaMadera`) y las ampliaciones del almacén, que empieza en 1.500.

## 4. Usarlas y perderlas

- El ticket del asalto lleva cuántas hay de cada una. La que se está armando a la hora no va (propuesto).
- Se gastan en el asalto, se usen o no. En una ciudad de nivel 5 van a la fase de Murallas; la de Interior no lleva.
- La batalla marca hasta cuatro sitios para torres en la muralla. Por cada torre o ariete que el terreno no deja usar pone un juego de escalas, como ya hace cuando no cabe ninguno (propuesto).
- Con dos arietes, cada uno sale frente a una puerta; con una sola puerta de fuera, los dos frente a ella (propuesto).
- Una salida ganada destruye primero la que se está armando y, si no hay, la de más madera (propuesto).
- Al levantarse el cerco se pierden (propuesto).
- En el combate con números no cambian nada (decisión del autor del 2026-10-19).

## 5. Lo que no cambia

Fuertes, ciudadelas, retomas y levantamientos siguen con las armas que ya trae cada batalla: no tienen campamento de cerco.

## 6. Qué toca

- **Motor:** `nucleo/cerco/` (orden de armar, fin de la obra en el paso de minuto, pérdidas en `salidas.rs`), `Cerco` en el estado y en la foto (**partida nueva**), bloque `CERCO`, rechazos y hechos.
- **Contrato:** la orden, las armas en `Cerco` (las ven los mismos que ven el almacén) y su número en `ContextoAsedio`.
- **Batallas del navegador:** leer el número del ticket en vez de `ESCALA.juegos`, `TORRE.torres` y el ariete fijo, solo en el asalto de un cerco.
- **Cliente de jugador:** armar en la ventana del campamento.
- **Después:** BotsBrain y Conquest.

## 7. Cómo se sabrá que está hecho

- Sin la tecnología, sin madera, con cuatro torres o dos arietes ya, o con un arma que esa muralla no admite, armar se rechaza. El quinto juego de escalas se arma.
- El arma se paga al empezar, tarda lo suyo y aparece en el ticket del asalto; una a medias no aparece.
- Una salida ganada destruye una y deja su hueco.
- La batalla de un cerco sin armas empieza sin escalas, torre ni ariete, y la de un fuerte, con las de hoy.

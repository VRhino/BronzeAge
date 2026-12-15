# Equilibrio del arranque y la progresión

> **Diseño acordado con el autor el 2026-12-15 y el 2026-12-16. Sin implementar** (vive en `Docs/Disenos_Por_Implementar/` hasta que se implemente; ver su README). Entrada 92 de `Docs/Mecanicas a desarrollar.md`. Las cifras del motor de hoy son de `main` del 2026-12-15 (`04b6ddb`, núcleo 0.115.0). Las marcadas **sin confirmar** (§14) son valores iniciales que el autor aceptó como base pero no una a una: se ajustan jugando. No hay bloques `parametros` hasta implementarlo. Pide **partida nueva**.

## 1. Objetivos

Mandan sobre cualquier cifra de este documento:

- **Partidas de 12 meses.** Las cinco Eras suman 52 semanas (5, 6, 7, 8 y 26). Además de crecer tiene que haber sitio para la guerra.
- **Las plazas son de varios jugadores.** Una plaza la comparten héroes de una Facción, y defender bien una plaza pide 15 héroes (el tope por bando). Todo balance se mide contra eso, no contra un jugador solo.
- **El comercio es la mayor fuente de oro**, y el mundo comercial está activo. La variedad de productos y el cupo corto de pueblos y aldeas existen para que haga falta comerciar.
- **Perder tropa cuesta, pero no saca a nadie del juego.** Un héroe derrotado vuelve a salir con tropa decente en horas. La dificultad de tener tropa no frena la guerra.
- **El Liderazgo base se queda en 14**: al arrancar no cabe todo y hay que elegir.
- **Dificultad por nivel de plaza.** El 2 es fácil. El 3 depende de sus aldeas. El 4 es muy difícil de mantener y pide muchas mercancías. El 5 da mucho, pero solo vive con comercio activo. El primer nivel 5 se ve hacia el mes 6.
- **Nada de pagar por ir más rápido ni por ganar.** Ningún gasto de oro acelera obras ni nada.

## 2. Por qué

Población, forja y oro tienen hoy la misma forma: un muro al principio y una inundación después.

| Sistema | El muro | La inundación |
|---|---|---|
| Población | La plaza nace con 20 campesinos y 8 a 12 libres; la milicia pide 25. El nivel 2 llega a las 11 h | Una plaza de nivel 2 repone unos 7 campesinos por minuto: tropa básica sin límite |
| Forja | Pide plaza de nivel 2, tres talleres, mina, aldea ganadera y una tecnología de 2.000 de madera | Una armería de nivel 1 trabaja todas sus recetas a la vez y equipa a 15 héroes en 6 h |
| Oro | 100 al fundar y pocos habitantes | 23.000 al día en nivel 2, con solo 5.600 de almacén |

Pasado el muro nada escasea: perder tropa no cuesta, las piezas no se venden, el oro sobra y no hay botín. Los tiempos de obra tampoco siguen ninguna curva. La dirección del diseño: quitar los muros del arranque, hacer escasos el oro y las piezas avanzadas, dejar la tropa básica siempre barata y atar las plazas altas a mercancías que no producen.

## 3. Obras y ascenso de plaza

Cada paso de obra tarda según el nivel de plaza que pide: minutos en el 1, hasta 2 h en el 2, de 2 a 8 h en el 3 y días en el 4 y el 5. El ascenso de plaza lleva su propia curva, aparte.

### 3.1 Plaza de nivel 1

| Edificio | Paso | Obra hoy | Obra nueva |
|---|---|---|---|
| Vivienda | Construir | 10 min | 10 min |
| Leñera | Construir | 2 min | 2 min |
| Granja (única) | Construir | 5 min | 5 min |
| Molino, horno | Construir | 5 min | 5 min |
| Almacén | Construir | 6 h | 15 min |
| Granero (único) | Construir | 6 h | 20 min |
| Mercado (único) | Construir | 8 h | 30 min |
| Albergue de caravanas (único) | Construir | 4 h | 30 min |
| Estatua | Construir | 1 h | 15 min |
| **Barracón** (único; hoy plaza 2) | Construir | 12 h | 20 min |
| **Galería de tiro** (única; hoy plaza 2) | Construir | 12 h | 20 min |
| **Armería** (hoy plaza 2) | Construir | 5 min | 20 min |
| **Fundición** (hoy plaza 2) | Construir | 5 min | 20 min |
| Pueblo o aldea | Nivel 1 | 4 a 8 h | 20 min el extractor, 30 min la aldea |

### 3.2 Plaza de nivel 2

| Edificio | Paso | Obra hoy | Obra nueva |
|---|---|---|---|
| Curtiduría | Construir | 5 min | 20 min |
| Carpintería | Construir | 5 min | 20 min |
| Quesera | Construir | 5 min | 5 min |
| Taberna (única) | Construir | 6 h | 30 min |
| Caballerizas (únicas) | Construir | 12 h | 30 min |
| **Tesoro** (único, nuevo, §8.4) | Construir | — | 1 h |
| Barracón, galería, caballerizas | Mejora a 2 | 24 h | 2 h |
| Armería, fundición, curtiduría | Mejora a 2 | 10 min | 1 h |
| Mercado, albergue, taberna | Mejora a 2 | 8 a 16 h | 1 h |
| Granero | Mejora a 2 y a 3 | 12 y 24 h | 40 y 80 min |
| Pueblo o aldea | Nivel 2 | 2 h | 1 h |

### 3.3 Plaza de nivel 3

| Edificio | Paso | Obra hoy | Obra nueva |
|---|---|---|---|
| **Palacio** (único; hoy plaza 2) | Construir | 72 h | 8 h |
| Sala del consejo (única) | Construir | 48 h | 8 h |
| Bodega | Construir | 5 min | 5 min |
| Barracón, galería, caballerizas | Mejora a 3 | 48 h | 6 h |
| Armería, curtiduría | Mejora a 3 | 20 min | 6 h |
| Carpintería | Mejora a 2 | 10 min | 6 h |
| Mercado, albergue, taberna | Mejora a 3 | 16 a 32 h | 6 h |
| Tesoro | Mejora a 2 | — | 6 h |
| Palacio | Mejora a 2 | 6 días | 6 días |
| Granero | Mejora a 4 | 48 h | 160 min |
| Pueblo o aldea | Nivel 3 | 2 h | 3 h |

### 3.4 Plaza de nivel 4 y 5

| Edificio | Paso | Obra hoy | Obra nueva |
|---|---|---|---|
| Prensa | Construir | 5 min | 5 min |
| Gran fundición (única) | Construir | 5 min | 24 h |
| Fundición | Mejora a 3 | 20 min | 24 h |
| Tesoro | Mejora a 3 | — | 24 h |
| Palacio | Mejora a 3 (pide Camino Real, §9.3) | 12 días | 12 días |
| Maravilla (plaza 5) | Construir | 28 días | 28 días |

### 3.5 Ascenso de la plaza

| A nivel | Obra hoy | Obra nueva | Requisito de edificios (sin cambios) |
|---|---|---|---|
| 2 | 10 min | 30 min | Leñera y 2 pueblos o aldeas |
| 3 | 10 min | 6 h | Armería, curtiduría, fundición, barracón y galería |
| 4 | 10 min | 24 h | Sala del consejo y recinto de muralla de nivel 2 |
| 5 | 10 min | 72 h | Palacio de nivel 3 |

- El ascenso **no pide Era**: ya lo frenan los edificios, las mejoras y los materiales que piden tecnologías de cada Era.
- **Subir pide comer ya la cesta del nivel nuevo** (§9.2). Si no, la subida se rechaza.

### 3.6 Tropas y talleres que cambian de nivel

- **Hacheros ligeros:** barracón de nivel 1 y tecnología Metalurgia del cobre (hoy Armamento palacial).
- **Lanceros de mimbre y espadachines de cobre** (tier 3 básica): barracón de nivel 2 (plaza 2).
- **Caballerizas:** se quedan en la plaza 2. Los exploradores a caballo son la excepción de tier 2 que no sale en la plaza 1.
- **Palacio:** sube a la plaza 3, y con él la nobleza y la tropa de escalón 4 y 5.
- **Cupo de talleres en la plaza 1** (hoy sin tope): 2 armerías y 2 fundiciones como mucho. Los niveles 2 a 5 siguen como hoy (3 y 5 por tipo).
- **Recetas de nivel 1, solo las de la tropa de barracón y galería de nivel 1.** Armería: arma de madera y arma de cobre. Fundición: lingote de cobre. La **armadura básica pasa a la armería de nivel 2**, con las recetas que ya tenía ese nivel.

## 4. Fundación

| | Hoy | Nuevo |
|---|---|---|
| Campesinos | 20 | 60 |
| Viviendas | 3 | 6 |
| Madera | 50 | 150 |
| Piedra | 20 | 60 |

- **Empuje de fundación:** durante las primeras 24 h desde la fundación la población crece a 0,06 por minuto en vez de 0,024, y los **impuestos se cobran al 100 %**, sin mirar la cesta (§8.1). El cliente muestra en la barra el tiempo que le queda al empuje.
- El oro inicial no cambia (100).

## 5. Talleres

- **Una receta a la vez** en todo taller con varias recetas (hoy trabajan todas en paralelo, cada minuto). Fabricar es una decisión.
- La receta activa la elige el **Gobernador o el Maestro de Obras**, como hoy en la bodega y la prensa (`elegirReceta`).
- Los ritmos de las piezas y el multiplicador por nivel del taller están en §14 (sin confirmar).

## 6. Materiales raros

Cada extractor da su material de siempre y, en mucha menos cantidad, uno raro. Las recetas avanzadas lo piden; las básicas no.

| Extractor | Da siempre | Raro |
|---|---|---|
| Cantera | Piedra | Alumbre |
| Mina de cobre | Cobre | Cobre arsenical |
| Mina de estaño | Estaño | Casiterita pura |
| Mina de hierro | Hierro | Hierro meteórico |
| Aldea ganadera | Piel, carne y leche | Piel de toro |

La mina de oro no da raro. El cupo de 2 a 6 pueblos y aldeas por plaza impide reunir las cinco fuentes con holgura.

| Pieza | Raro que lleva dentro | Total |
|---|---|---|
| Armas de madera, cobre, bronce y hierro; armadura básica | Ninguno | 0 |
| Armadura intermedia | 1 alumbre | 1 |
| Armadura de bronce | 1 alumbre y 1 piel de toro | 2 |
| Arma de bronce de calidad | 2 cobre arsenical y 2 casiterita pura | 4 |
| Arma de hierro de calidad | 4 hierro meteórico | 4 |
| Armadura de bronce de calidad | 2 alumbre, 2 piel de toro, 2 cobre arsenical y 2 casiterita pura | 8 |

El alumbre entra en la curtiduría al curtir, la piel de toro al hacer el cuero de calidad y los raros de metal en la armería. Las recetas intermedias se ajustan para que salgan estos totales.

**Raro en los campamentos de mercenarios:** se vende a 50 de oro la unidad, con un cupo de 20 al día de cada material **por héroe**.

## 7. Tropas

### 7.1 Bandas de reposición

Cada tropa cae en una de cinco bandas según lo que cuesta reponerla. Las horas son las de un héroe con el Liderazgo lleno que lo ha perdido todo, con una armería y una mina de nivel 1.

| Banda | Tropas | Materiales | Raro por soldado | Horas por héroe |
|---|---|---|---|---|
| 1 | Tier 1, 2 y 3 básica | Solo material común de mina y cuero | 0 | 2,5 |
| 2 | Tier 3 experta | Común en más volumen y poco raro | 1 | 4 |
| 3 | Tier 4 básica | Común en alto volumen, raro medio, cadena larga | 2 | 6 |
| 4 | Tier 4 experta | Común en alto volumen, raro alto, cadena larga | 5 o 6 | 14 |
| 5 | Tier 5 | Como la banda 4 | 10 a 12 | 16 |

Las 14 y 16 h son con una sola fuente de raro; con todas en paralelo quedan en unas 8 a 10 h. Jinetes escitas, honderos rodios, jinetes asirios y pródromos están en la banda 1, pero sus armas de bronce o hierro salen de armerías de más nivel, así que las 2,5 h no van con ellos. La escuadra aniquilada vuelve a nacer en nivel 1, como hoy.

### 7.2 Las 37 tropas

Cambian 14 recetas y 23 se quedan. La receta es por soldado.

| Banda | Tropa | Tier | Soldados | Receta | Raro | Cambio |
|---|---|---|---|---|---|---|
| 1 | Leñadores | 1 | 30 | 1 madera | 0 | Igual |
| 1 | Granjeros | 1 | 30 | Nada | 0 | Igual |
| 1 | Mineros | 1 | 30 | 1 piedra | 0 | Igual |
| 1 | Milicia de lanceros | 2 | 25 | 2 madera | 0 | Igual |
| 1 | Honderos | 2 | 20 | Arma de madera | 0 | Igual |
| 1 | Exploradores a caballo | 2 | 20 | Arma de cobre | 0 | Igual |
| 1 | Hacheros ligeros | 2 | 18 | Arma de cobre | 0 | Hoy tier 3, arma de bronce y armadura básica |
| 1 | Lanceros de mimbre | 3 | 25 | Arma de madera, armadura básica | 0 | Hoy sin armadura |
| 1 | Espadachines de cobre | 3 | 20 | Arma de cobre, armadura básica | 0 | Igual |
| 1 | Escaramuzadores con jabalina | 3 | 20 | Arma de cobre, armadura básica | 0 | Igual |
| 1 | Jinetes escitas | 3 | 20 | Arma de bronce, armadura básica | 0 | Igual |
| 1 | Honderos rodios | 3 | 20 | Arma de hierro, armadura básica | 0 | Igual |
| 1 | Jinetes asirios | 3 | 20 | Arma de hierro | 0 | Igual |
| 1 | Pródromos | 3 | 18 | Arma de hierro | 0 | Igual |
| 2 | Espadachines de bronce | 3 | 18 | 2 armas de bronce, armadura intermedia | 1 | Igual |
| 2 | Hacheros armados | 3 | 15 | Arma de bronce, armadura intermedia | 1 | Igual |
| 2 | Arqueros | 3 | 20 | Arma de bronce, armadura intermedia | 1 | Igual |
| 2 | Guerreros filisteos | 3 | 18 | Arma de hierro, armadura intermedia | 1 | Igual |
| 3 | Lanceros pesados | 4 | 15 | 2 armas de bronce, armadura de bronce | 2 | Igual |
| 3 | Arqueros de arco compuesto | 4 | 20 | 3 armas de bronce, 2 armaduras intermedias | 2 | Igual |
| 3 | Hoplitas ciudadanos | 4 | 18 | 2 armas de hierro, armadura de bronce | 2 | Hoy 1 arma de hierro |
| 3 | Caballería asiria | 4 | 18 | 2 armas de hierro, armadura de bronce | 2 | Hoy 1 arma de hierro |
| 3 | Peltastas | 4 | 20 | 2 armas de hierro, armadura de bronce | 2 | Hoy sin armadura |
| 3 | Carros de guerra | 4 | 15 | Carro, arma de bronce, armadura de bronce | 2 | Hoy sin armadura |
| 4 | Epílektoi | 4 | 18 | Arma de hierro de calidad, armadura de bronce | 6 | Igual |
| 4 | Shardana | 4 | 15 | Arma de bronce de calidad, armadura de bronce | 6 | Hoy armadura básica |
| 4 | Caballería tesalia | 4 | 15 | Arma de hierro de calidad, armadura de bronce | 6 | Hoy armadura intermedia |
| 4 | Inmortales | 4 | 15 | Arma de hierro de calidad, arma de bronce, armadura de bronce | 6 | Hoy armadura intermedia |
| 4 | Peltastas de Ifícrates | 4 | 20 | Arma de hierro de calidad, arma de hierro, armadura de bronce | 6 | Hoy 2 armas de calidad y armadura básica |
| 4 | Falangitas | 4 | 32 | Arma de hierro de calidad, armadura intermedia | 5 | Igual |
| 5 | Espartiatas | 5 | 16 | Arma de hierro de calidad, armadura de bronce de calidad | 12 | Igual |
| 5 | Hipaspistas | 5 | 20 | Arma de hierro de calidad, armadura de bronce de calidad | 12 | Igual |
| 5 | Compañeros | 5 | 16 | Arma de hierro de calidad, armadura de bronce de calidad | 12 | Igual |
| 5 | Hequetai | 5 | 18 | Arma de bronce de calidad, armadura de bronce de calidad | 12 | Hoy armadura de bronce |
| 5 | Caballería noble persa | 5 | 16 | Arma de hierro de calidad, arma de hierro, armadura de bronce de calidad | 12 | Hoy 2 armas de hierro y armadura de bronce |
| 5 | Arqueros escitas | 5 | 20 | Arma de hierro de calidad, armadura de bronce de calidad | 12 | Hoy arma de hierro y armadura básica |
| 5 | Agrianos | 5 | 20 | 2 armas de hierro de calidad, armadura de bronce | 10 | Hoy armadura básica |

Los hacheros ligeros bajan del todo a tier 2: escalón 2 (salen de campesinos y cuestan 14 de Liderazgo), barracón de nivel 1 y cifras de combate rebajadas. Los falangitas conservan la armadura intermedia porque su escuadra es de 32.

### 7.3 Oro de reclutar y sueldo

- **Reclutar, por soldado y por banda:** 4, 10, 20, 40 y 80 de oro en las bandas 1 a 5 (hoy de 1 a 11 por escalón). Un héroe con el Liderazgo lleno paga unos 400 por su tropa de banda 1 y unos 2.900 por la de banda 5. Lo paga quien lo paga hoy: la plaza al reclutar en ella, el héroe al reclutar en un campamento.
- **Sueldo de la guarnición, por soldado y día:** un cuarto del precio de reclutar (1, 2,5, 5, 10 y 20). Lo paga la plaza.

## 8. El oro

El oro pasa a depender de lo que la plaza consume y comercia, se guarda en el Tesoro y tiene gastos permanentes. El héroe no genera oro: tiene su bolsillo (almacén personal y carro), que llenan las misiones personales, el botín, lo que vende en un mostrador y lo que carga de su plaza.

### 8.1 Impuestos

La recaudación de hoy se multiplica por:

```
factor = 0,20 + 0,80 × cesta
cesta  = Σ peso(bien) × rinde(bien) / 2,05
peso   : carne, pan y queso 0,15 cada uno; vino y cerveza 0,30; cada aceite 0,50   (la saciedad − 1 que el motor ya calcula)
rinde  : 1 por la parte importada de otra Facción; 0,5 por la producida en la propia Facción
```

- **Cesta importada.** Cada plaza lleva, por bien de la cesta, cuánto le ha llegado de otras Facciones en las últimas 24 h frente a lo que come; esa parte rinde entera y el resto, la mitad. Lo que llega de aliados cuenta como importado. Es un número por plaza y bien que se borra solo en 24 h.
- Durante las primeras 24 h desde la fundación el factor es 1 (§4).

| Qué consume la plaza | Todo importado | Todo propio |
|---|---|---|
| Solo trigo | 20 % | 20 % |
| Trigo, carne, pan y queso | 38 % | 29 % |
| Lo anterior más vino y cerveza | 61 % | 41 % |
| Todo, con los dos aceites | 100 % | 60 % |

Una plaza de nivel 2 llena pasa de 16 de oro por minuto a 3,2 con solo trigo.

### 8.2 Acuñado del comercio

**Solo acuña el comercio entre Facciones**; entre plazas de la misma Facción no se acuña nada.

- **Dejan de acuñar** (hoy el 3 %): la entrega de un trueque entre plazas propias, el envío programado a una plaza propia y la caravana preparada a mano hacia una plaza propia.
- **Pasan a acuñar** (hoy la comisión solo se queda en la plaza dueña de la orden): toda orden de mercado servida entre Facciones, en el mostrador en persona, con una caravana con encargo en una plaza ajena (`Comercio_Caravanas` §5.8.8) o tomada a distancia (§5.8.10).
- **Cuánto y a quién:** lo mismo que un trueque (`Comercio_Caravanas` §3.3): `tasaExterna` (8 %) del valor **a precio de referencia del motor**, nunca al precio de la orden, × el factor de las políticas × hasta 1,5 por distancia, en la capital de la Facción que **recibe la mercancía**. La comisión que hoy cobra la plaza dueña de la orden sigue aparte, como coste de usar su mercado. En el mostrador en persona no hay bonus por distancia.
- **Siguen igual:** el trueque entre Facciones (acuña), las rutas entre plazas propias, el mostrador dentro de la misma Facción (su 3 % se queda en la plaza), los peajes y el recargo por mala reputación (pasan oro de una capital a otra) y el mercado de los campamentos de mercenarios (el oro que cobra se destruye).
- **Sin bucle (flujo neto).** Entre dos Facciones y para un mismo bien, lo que solo devuelve lo que la otra mandó en los últimos 7 días no acuña ni cuenta para Camino Real (§9.3). Un número por pareja de Facciones y bien, que se borra solo en 7 días y solo se toca en cada entrega. Ejemplo: A manda 1.000 de cobre a B y acuña; si B le devuelve 800 de cobre esa semana, esos 800 no acuñan; si le devuelve 1.200, acuñan 200. Cambiar cobre por vino acuña entero.

### 8.3 Minas de oro

Bajan de 10, 20 y 30 por minuto a **3, 6 y 9**. No dan raro.

### 8.4 El Tesoro

Edificio nuevo, único, de tres niveles, que guarda el oro de la plaza como el granero guarda el trigo. Una parte del oro no se puede robar.

| Nivel | Plaza mínima | Capacidad | Parte protegida |
|---|---|---|---|
| 1 | 2 | 20.000 | 2.000 (10 %) |
| 2 | 3 | 60.000 | 12.000 (20 %) |
| 3 | 4 | 150.000 | 45.000 (30 %) |

Sin Tesoro la plaza guarda el oro en sus almacenes, como hoy, y nada está protegido.

### 8.5 Saqueo del oro

- **Solo a enemigos.** No se atacan plazas propias ni de aliados, y atacar a una Facción neutral le declara la guerra (como hoy).
- **Bandera del Tesoro:** en el asedio de una plaza con Tesoro hay una bandera opcional en él, además de la final. Para el motor es un indicador de sí o no en el resultado de la batalla de plaza; una conquista completa siempre lo lleva en sí.

| Resultado del asedio | Oro |
|---|---|
| El atacante toma la bandera final y conquista | Se lleva el 30 % del oro no protegido |
| Toma la bandera del Tesoro pero no la plaza | Se lleva el 30 %: saqueo sin conquista |
| Pierde sin tomar la bandera del Tesoro | Nada |

- El oro robado **no va en carros: llega directo**, a partes iguales a las plazas de residencia de los héroes atacantes. Lo que no cabe en la plaza de destino se pierde. Los demás materiales siguen yendo en carros.
- Tras un saqueo, **el Tesoro** no se puede volver a saquear durante 24 h; la plaza sigue siendo atacable.

### 8.6 Gastos de oro

| Gasto | Cifra |
|---|---|
| Reclutar y sueldo de la guarnición | §7.3 |
| Mantenimiento en oro, por minuto | Palacio 5, 10 y 20 según su nivel; sala del consejo 10; Tesoro 2, 5 y 10. Se suma al mantenimiento de hoy |
| Raro en los campamentos | §6 |
| Fiestas | §11 |
| Murallas | Oro por celda acumulado: 4 la empalizada, 20 la de piedra y 60 el adarve (subir de empalizada a piedra paga 16 y de piedra a adarve 40), con los mismos multiplicadores de puerta (×4) y torre (×3). Sin oro la obra espera, como hoy sin madera o piedra; la reparación tras una conquista también lo paga. Sin mantenimiento en oro |

Primera empalizada (unas 55 celdas) ≈ 240 de oro; muro de piedra de unas 100 celdas ≈ 2.400; adarve de unas 150 celdas ≈ 10.800 en total.

## 9. Plazas altas

### 9.1 Castigos de orden por la cesta

Cada bien de la cesta que falta resta orden público, y los castigos se suman por nivel de plaza:

| Nivel de plaza | Bienes que cuenta | Castigo por bien | Máximo sin cesta |
|---|---|---|---|
| 2 | Carne | −10 | −10 |
| 3 | Además pan y queso | −7,5 cada uno | −25 |
| 4 | Además vino y cerveza | −10 cada uno | −45 |
| 5 | Además aceite de oliva y de sésamo | −15 cada uno | −75 |

- Con cobertura parcial resta la parte que falta (60 % de la carne = −4), mirando lo que comió el minuto anterior, como el hambre.
- Cuentan por el nivel **alcanzado**, aunque se haya perdido el operativo.
- Los efectos de no tener la cesta los llevan **solo el orden público y los impuestos** (§8.1): el techo de población no se toca.

### 9.2 Subir pide la cesta

Para pedir la subida a un nivel, la plaza ha de estar comiendo la cesta de ese nivel (2: carne; 3: además pan y queso; 4: además vino y cerveza; 5: además los dos aceites).

### 9.3 Consumo y Camino Real

- **Vino, cerveza y los dos aceites ×2** en lo que come la gente. A plaza llena: 1,6 por minuto de cada uno en el nivel 4 y 5,2 en el 5.
- **Tecnología nueva «Camino Real»**, Era IV. Sin ella el Palacio no sube a 3. Hito: capital en nivel 4 con Mercado 3. Logro: mercancía vendida entre Facciones distintas (órdenes de mercado servidas y trueques cumplidos), contador nuevo, proporcional a las plazas del mundo: **40.000 por plaza, contando solo desde el inicio de la Era IV** (unas 6 semanas de comercio activo). Lo que el flujo neto no acuña tampoco cuenta (§8.2).
- **Calendario:** con Camino Real, el Palacio 3 (12 días) y la obra de 72 h, el primer nivel 5 sale hacia las semanas 22 a 26.

## 10. Nacimiento del héroe

- Hoy el héroe nace en un campamento de mercenarios y pide prestadas milicia, leñadores y granjeros (`PedirPrestamo`, `ReponerPrestamo`); la misión H1 da 25 de milicia y la H2 pide un préstamo.
- **Nuevo:** nace con las tres levas de escalón 1 (leñadores, granjeros y mineros, 7 de Liderazgo cada una), suyas y con experiencia; con 14 de Liderazgo saca dos. La milicia la sigue dando H1.
- Se reponen en el campamento donde reside con sus reclutas, a **1 de oro por soldado** (el resto de la banda 1 sigue a 4).
- **Fuera** el préstamo de tropa y la misión H2.
- **Reclutas del campamento:** 30 por hora (hoy 10) y tope de 160 más 30 por héroe residente.

## 11. Fiestas

Orden nueva, del Gobernador o del Tesorero. Una a la vez; dura 24 h y deja 48 h de descanso. Paga oro y bienes de la cesta por habitante.

| Fiesta | Desde plaza | Orden | Coste por habitante |
|---|---|---|---|
| Banquete | 1 | +10 | 0,25 de oro, 0,05 de carne y 0,05 de pan |
| Festival | 3 | +20 | 0,5 de oro, lo del banquete y 0,02 de vino y de cerveza |
| Juegos | 4 | +30 | 1 de oro, lo del festival y 0,01 de cada aceite |

El orden sube como mucho 3 puntos por hora, así que una fiesta se nota unas horas y se va en un día.

## 12. Sueltos

- La **Vía Rápida** se queda como herramienta de pruebas.
- Descartado: cuerno y tendón como material raro; acelerar obras pagando oro; sumideros nuevos de oro para el nivel 5.

## 13. Lo que cambia en el motor

| Sistema | Qué | Dónde hoy |
|---|---|---|
| Obras | Tiempos de edificios y del ascenso; barracón, galería, armería y fundición a plaza 1; palacio a plaza 3; cupo de talleres en plaza 1; recetas de nivel 1 de armería y fundición; armadura básica a armería 2 | `EDIFICIO_CATALOGO`, `NIVEL_ASENTAMIENTO` (`Economia_Construccion.md`) |
| Fundación | Población, viviendas y materiales iniciales; empuje de 24 h (crecimiento e impuestos) y su plazo en la proyección | `Fundacion_Y_Refundacion.md`, `Economia_Construccion.md` |
| Talleres | Una receta activa por taller y la orden para elegirla | `elegirReceta` de bodega y prensa (`Economia_Construccion.md` §5.3) |
| Recursos | Cinco raros nuevos en extractores, recetas y almacén; precio de referencia y venta en campamentos con cupo por héroe | `Economia_Construccion.md`, `Comercio_Caravanas.md` §9 |
| Tropas | 14 recetas, hacheros ligeros a tier 2, oro de reclutar por banda, sueldo de guarnición | catálogo de tropas (`Heroe_Y_Tropa.md`); cambia `VERSION_CATALOGO_TROPAS` |
| Oro | Factor de impuestos con cesta importada; contadores de importado por plaza; minas de oro; Tesoro; mantenimiento en oro | `Economia_Construccion.md` |
| Comercio | Acuñado solo entre Facciones, órdenes que acuñan, flujo neto por pareja y bien | `Comercio_Caravanas.md` §3.3, §5.8.6, §5.8.8, §8.3 (`crates/comercio/src/entrega.rs`, `mostrador.rs`) |
| Saqueo | Bandera del Tesoro en el resultado de la batalla de plaza (contrato), oro directo, 24 h del Tesoro | `Combate.md`, `Batalla_Unity_Ciclo.md` |
| Orden público | Castigos por bien de la cesta según nivel alcanzado | `ORDEN_PUBLICO` (`Orden_Publico.md`) |
| Ascenso | Cesta del nivel para subir | `NIVEL_ASENTAMIENTO` |
| Consumo | Vino, cerveza y aceites ×2 | cesta y saciedad (`Economia_Construccion.md` §9.2) |
| Tecnología | Camino Real (Era IV), su hito y su contador; Palacio 3 la pide | `Tecnologia_Aedas.md` |
| Héroe | Levas al nacer, reposición a 1 de oro, fuera préstamo (órdenes 52 y 53) y H2, reclutas del campamento | `Campamentos_Mercenarios.md`, `Misiones.md` |
| Fiestas | Orden nueva con coste, efecto en el orden y descanso | `Orden_Publico.md` |
| Murallas | Oro por celda en la obra y la reparación | `MURALLA` (`Murallas.md`) |

Fuera del motor: el cliente web (Tesoro, bandera, fiestas, receta activa, raros, plazo del empuje, castigos de la cesta), Conquest (bandera del Tesoro y oro directo en la batalla de plaza) y BotsBrain (todo lo que cambia el oro y las recetas).

## 14. Valores iniciales sin confirmar

Base de las horas por banda (§7.1), que sí están aceptadas. Se ajustan jugando.

| Tema | Hoy | Valor inicial |
|---|---|---|
| Ritmo de piezas comunes | 3 por minuto, todas las recetas a la vez | 1 por minuto, una receta a la vez |
| Ritmo de armadura intermedia | 2 por minuto | 0,5 por minuto |
| Ritmo de armadura de bronce | 1 por minuto | 0,25 por minuto |
| Ritmo de piezas de calidad | 1 por minuto | 0,2 por minuto |
| Ritmo por nivel del taller | Solo abre recetas | Además multiplica el ritmo: ×1, ×1,5 y ×2 |
| Caudal de material raro | No existe | 1 cada 3 minutos en un extractor de nivel 1 (1 por cada 30 de común); el doble y el triple en los niveles 2 y 3 |

Con estos ritmos, los 15 héroes de una plaza derrotados a la vez se rearman de tropa básica en unas 12 h con 3 armerías (la armadura básica sale de la de nivel 2) y en unas 4 h con 5 armerías de nivel 3.

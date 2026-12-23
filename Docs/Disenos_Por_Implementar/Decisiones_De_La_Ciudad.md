# Decisiones permanentes de la ciudad

> **Diseño cerrado con el autor el 2026-12-23. Sin implementar** (vive en `Docs/Disenos_Por_Implementar/` hasta que se implemente; ver su README). Entrada 105 de `Docs/Mecanicas a desarrollar.md`. Lo marcado **(propuesto)** es de quien lo escribe, para que las piezas encajen, y falta que el autor lo mire. Las cifras son placeholders por calibrar; no hay bloque `parametros` hasta implementarlo.

Al llegar a cada nivel, la ciudad toma una decisión para siempre. Sustituyen a las políticas de dos horas y media, que son ventajas casi sin precio: gana la ciudad cuyos cargos se conectan más veces a renovarlas ([`Economia_Construccion.md`](../Mechanics/Economia_Construccion.md) §12). Cada opción da algo fuerte y cobra algo que también duele, «para que no sean decisiones sencillas» (el autor, 2026-12-23).

## 1. Las trece opciones

| Nivel | Opción | Gana | Paga | Política de la que sale |
|---|---|---|---|---|
| 1 | Compacta | Murallas −30 % de coste y tiempo | La población crece un 15 % menos | Postura Defensiva |
| 1 | Plazas mayores | La población crece un 25 % más y +10 de orden | Talleres −10 % | Plazas Mayores |
| 1 | Gremial | Talleres +15 % | Espacio de comercio −15 % | Barrios Gremiales |
| 1 | Caminera | Espacio de comercio +25 % | Murallas +30 % de coste y tiempo | Arterias Comerciales |
| 2 | Cosecha | Trigo +40 % | Impuestos −30 % | Edicto de Cosecha |
| 2 | Recaudación | Impuestos +60 % | Trigo −15 % y −10 de orden | Presión Fiscal |
| 3 | Leva | Reclutar cuesta un 25 % menos | Cupo de guarnición −20 % | Leva Forzosa |
| 3 | Guarnición | Cupo de guarnición +30 % | Reclutar cuesta un 15 % más | Levas de guarnición |
| 4 | Flota | +50 % de caravanas y de carros | Hay que comprarlos y escoltarlos | Ampliación de Flota |
| 4 | Carga | +75 % por carro | Velocidad −15 % | Carga Ampliada |
| 4 | Rutas | Velocidad +60 % | Carga −15 % | Rutas Rápidas |
| 5 | Puerto franco | El doble de espacio de comercio | Cobra un 40 % menos de comisión | Comercio Abierto |
| 5 | Aranceles | Cobra un 50 % más de comisión | Espacio de comercio −25 % | Aranceles Proteccionistas |

Salen 96 ciudades distintas. Dos ejemplos de nivel 3:

- **Granero fortificado:** compacta, cosecha y guarnición. Come bien y aguanta un cerco, pero crece despacio, recauda poco y paga más por reclutar.
- **Cuartel de campaña:** gremial, recaudación y leva. Arma ejércitos baratos, pero comercia menos, come justo y defiende con menos guarnición.

## 2. Las reglas

- La elige **siempre el Gobernador**, una al llegar a cada nivel. La de nivel 1, desde la fundación.
- La del nivel 1 es el **trazado**: las cuatro son los perfiles que ya existen, y se ven en la forma de la ciudad.
- Una ciudad **conquistada conserva** sus decisiones.
- La **política de comida** sigue aparte y se cambia como ahora, porque responde a una crisis.

Detalles **(propuestos)**:

- Sin Gobernador, la ciudad espera a tener uno. No hay plazo ni se elige sola.
- Perder niveles, por arrasar o por abandono (entradas 98 y 101), borra las decisiones de esos niveles. Al volver a subir se eligen otra vez.
- Cuenta el nivel alcanzado: bajar el operativo por mantenimiento no quita ninguna.
- El trazado no mueve lo ya construido. Hasta elegirlo vale el de la tradición de la ciudad, como hoy sin política.
- Los efectos que tocan lo mismo se multiplican, como hoy: Caminera y Puerto franco dan 1,25 × 2 de espacio de comercio.
- Tomada por los rebeldes, la ciudad las conserva sin efecto hasta la retoma. Hoy se anulan las políticas.

## 3. Qué cambia en el motor

- **Fuera las políticas**: `activar_politica`, sus huecos por cargo, su caducidad y `POLITICA_CATALOGO`. Vía Rápida es de pruebas y no entra en esto: se queda como herramienta de administración **(propuesto)**.
- **Decisiones** por ciudad y nivel, con su orden y su hecho.
- **Factores nuevos**: coste de la muralla (hoy solo el tiempo), espacio de comercio, cupo de guarnición en porcentaje, y caravanas y carros en porcentaje.
- **Orden público**: `politica:plazas_mayores` y `politica:presion_fiscal` pasan a ser de la decisión, con +10 y −10 (hoy −20).
- **Conquista**: hoy las políticas caen con el gobierno derrotado; las decisiones se quedan.
- **Contrato, foto y partida nueva.**

## 4. Fuera del motor

- **Cliente de jugador.** La elección al subir de nivel, con lo que gana y lo que paga, y las decisiones a la vista en la ciudad, también en la que se va a cercar.
- **BotsBrain.** Elegir según su carácter. Hoy renuevan políticas.

## 5. Cómo se sabrá que está hecho

- Una ciudad de nivel 3 tiene tres decisiones y ninguna caduca.
- Quien no es Gobernador no elige, y sin Gobernador nadie.
- Conquistada, conserva las suyas. Arrasada de 5 a 3, pierde las de los niveles 4 y 5.
- En una simulación con las 96 combinaciones, ninguna opción gana siempre a las de su nivel.

## 6. Por mirar

- **La Sala del Consejo** da hoy un hueco más de política, que desaparece. Sigue haciendo falta para el nivel 4, pero se queda sin efecto propio: hay que darle otro.
- **Las cifras** son cuentas, sin simular. Cosecha rinde algo más en una ciudad de nivel 3 y Recaudación en una grande con muchos artesanos.

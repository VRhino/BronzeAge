# Rangos de Facción y puerta abierta

> **Diseño cerrado con el autor el 2026-12-23. Sin implementar** (vive en `Docs/Disenos_Por_Implementar/` hasta que se implemente; ver su README). Entrada 102 de `Docs/Mecanicas a desarrollar.md`. Lo marcado **(propuesto)** es de quien lo escribe, para que las piezas encajen, y falta que el autor lo mire. Las cifras son placeholders por calibrar; no hay bloque `parametros` hasta implementarlo.

Unirse a una Facción tiene que ser más fácil que fundar una. El rango de Recluta lo permite sin riesgo: vive en la ciudad, trabaja y pelea, pero no vacía el almacén ni mete a la Facción en una guerra.

## 1. Los rangos

| Qué puede hacer | Recluta | Miembro | Embajador | Rey |
|---|---|---|---|---|
| Vivir en la ciudad, hacer encargos y pelear | Sí | Sí | Sí | Sí |
| Dejar material y coger víveres para su columna | Sí | Sí | Sí | Sí |
| Sacar otros recursos del almacén | No | Sí | Sí | Sí |
| Tener un cargo en la ciudad o fundar otra para la Facción | No | Sí | Sí | Sí |
| Atacar algo de otra Facción sin guerra previa, y así iniciarla | No | Sí | Sí | Sí |
| Aceptar gente y ascender Reclutas | No | No | Sí | Sí |
| Tratados, y encargos de la Facción | No | No | Sí | Sí |

- El **Gobernador** también acepta gente, y asciende a los Reclutas de su ciudad.
- Un Recluta lo es **hasta que uno de esos cargos lo asciende**. Nada es automático: es «control total de los miembros de una Facción» (el autor, 2026-12-23).
- Quien crea la Facción es su Rey. Todo el que entra después empieza de Recluta.
- El Recluta ve el tablón del cerco y suma en él.

Detalles **(propuestos)**:

- El Recluta pelea contra jugadores y, con la guerra ya abierta, contra todo. Lo que no puede es dar la orden que la empieza. Si va en el ejército de un Miembro, cuenta la orden del Líder.
- Coger víveres es repostar. `cargar_de_plaza`, cargar una caravana del almacén y salir con carga piden Miembro.
- En una anexión o una fusión, cada uno conserva su rango.
- El trono pasa al primer Miembro por orden de ingreso. Solo si no queda ninguno, a un Recluta.
- El mercenario contratado no tiene rango: siguen sus reglas.

## 2. La puerta de la Facción

La elige el Rey:

| Puerta | Qué pasa al pedir entrar |
|---|---|
| Abierta | Se entra al momento, de Recluta |
| Con permiso | La solicitud espera a que la acepte el Rey, el Embajador o un Gobernador |
| Cerrada | No se puede pedir |

- Una Facción nueva empieza «con permiso», que es lo de hoy **(propuesto)**.
- Lo demás de entrar no cambia (`Diplomacia_Facciones.md` §3.2): el máximo de miembros, las 24 horas tras dejar otra y que los jugadores no entran en Facciones de bots.
- La puerta de la **ciudad** (`fijar_puerta`) es otra cosa y sigue igual.
- **No hay premio a la Facción por acoger**: la actividad del nuevo ya le da experiencia (el autor, 2026-12-23).

## 3. Qué cambia en el motor

- **Rango por ciudadano** en la Facción, y la orden de ascender.
- **`responder_solicitud`** la dan también el Embajador y los Gobernadores. Hoy, solo el Rey.
- **Puerta de la Facción**, su orden y la entrada directa.
- **Autorización**: `cargar_de_plaza`, cargar caravanas, salir con carga, fundar, tener cargo y `declara_guerra` miran el rango.
- **Hechos** de ascenso y de cambio de puerta. La puerta es pública, para el tablón de Facciones del campamento ([`Tutorial_Elige_Casa.md`](Tutorial_Elige_Casa.md) §3).
- **Contrato, foto y partida nueva.**

## 4. Fuera del motor

- **Cliente de jugador.** El rango en la lista de miembros, el botón de ascender, la puerta en la ventana de la Facción y, para un Recluta, solo lo que puede hacer.
- **BotsBrain.** Sus Reyes ascienden a sus bots, o ninguno podrá tener cargo.

## 5. Cómo se sabrá que está hecho

- Con la puerta abierta, un jugador nuevo entra y se muda sin que nadie conteste.
- Un Recluta reposta y no puede sacar madera. Ascendido, sí.
- Un Recluta que ataca una caravana neutral recibe un rechazo y no nace ninguna guerra. En guerra, la ataca.
- Tras 30 días sin que nadie lo ascienda, sigue siendo Recluta.
- Un Gobernador asciende a uno de su ciudad y no a uno de otra.

## 6. Por mirar

- **Echar a alguien.** Hoy ninguna orden expulsa a un ciudadano de su Facción. Con la puerta abierta hará falta, y está sin decidir quién puede y a quién.

# Encargo: el resto del rediseño del 23-12 en el motor (98 y 100 a 107)

Orden de Víctor (24-12, 00:38): «Lo q vamos a implementar no es solo lo de fronteras, sino todo lo que está en el documento de lo q diseñamos aqui». Manda cada documento de `Docs/Disenos_Por_Implementar/`. Lo marcado **(propuesto)** se programa como está escrito. Este encargo reparte y decide lo de debajo; si contradice a un diseño, manda el diseño y me lo dices.

**Objetivo:** «incentivar el juego en comunidad». Más pelea entre jugadores, más cosas que hacer dentro de la ciudad con otros, y que lo abandonado no atasque el mundo.

**Está hecho cuando** cada apartado «Cómo se sabrá que está hecho» tiene sus pruebas con nombre propio, la suite entera pasa y no queda nada de lo que cada diseño quita (saqueo del cerco, recurrentes, políticas, trueque, cadena H14-H19).

**Fuera:** cliente, BotsBrain, Conquest, AdminClient, batallas del navegador, la tanda 6 (final de temporada) y las secciones «Por mirar», salvo lo del §1.

Valen las reglas de trabajo y los límites de `ENCARGO.md` §1 y §4, enteros.

## 1. Decidido por Víctor (24-12, 00:39). No está en los documentos: se añade a Mechanics

1. **Echar de la Facción.** El Rey, a cualquiera menos a sí mismo. El Embajador y los Gobernadores, solo a Reclutas; un Gobernador, solo a los que residen en su ciudad. Lo que le pasa al echado es lo mismo que al que se va (mismo camino de código que `DejarFaccion`, con sus rechazos por ejército o batalla y su espera de 24 horas).
2. **Rey ausente.** A los 10 días sin conectarse, el trono pasa al Embajador y, si no hay, al Miembro con más Participación en la Facción. El heredero tiene que cumplir lo mismo que en el relevo de cargos (Miembro, sin marca, conectado en los últimos 5 días). Si nadie cumple, el Rey sigue.
3. **Sala del Consejo.** El tablón de la ciudad admite 7 encargos abiertos sin ella y 14 con ella activa. El tablón de la Facción, 14.
4. **El +3 de reputación** del primer trato del día entre dos Facciones pide que el trato valga 100 de oro o más (a los precios de las órdenes, antes de comisión).

## 2. Reglas comunes de estas líneas

- **Fundamentos primero** (línea F, §3). Las demás salen de la rama integrada con F dentro, salvo R4 y R6, que pueden salir ya de main.
- **Números reservados.** Nadie usa un número fuera de los suyos; los que sobren quedan libres.

| Línea | Órdenes (proto y códec) | `Asentamiento` | `Faccion` | `Heroe` | Otros |
|---|---|---|---|---|---|
| F | — | — | 32 | 61 | `MiembroFaccion` 6-7; etiqueta de entidad 40 |
| R1 cerco | 287-289 | 101-104 | — | — | `Cerco` 24-26, `OpcionesDeFin` `reserved 2` y 5-6 |
| R2 Facción | 290-294 | — | 33-36 | — | `FaccionDelDirectorio` 12 |
| R3 mundo | — | 105-108 | 37-39 | — | `EstadoTecnologia` 12-14; etiquetas 41-42 |
| R4 héroe | — | — | — | 62-64 | etiqueta 43 |
| R5 ciudad | 295-297 | 109-112 | — | — | |
| R6 mercado | 298-300 | — | — | — | `OrdenMercado` 15-17 |
| R7 tablones | 301-310 | 113-119 | 40-42 | 65-67 | `Cerco` 27-32, `TipoEntidad` 39, etiquetas 44-46 |
| R8 tutorial | 311-316 | — | 43-44 | 68-72 | `FaccionDelDirectorio` 13-16, `CampamentoMercenarios` 26-29; etiqueta 47 |

- Los campos y órdenes que se quitan quedan como `reserved`, con su nombre, como hace la casa.
- **Foto:** un solo BAN para todo (BAN97, el de fronteras). Nadie lo sube más.
- **Estado nuevo en módulos propios** (`estado_encargos.rs`, `codec_encargos.rs`…), para que las líneas no choquen en `estado.rs` ni `codec.rs`.
- **Relojes:** todos de reloj de mundo, como citas de la cola con su generación, nunca mirando cada minuto a todos. Una revisión al día es aceptable donde se dice.
- **Mercenarios con marca** no cuentan como «alguien de la Facción», ni heredan, ni ganan Participación, ni tienen rango.
- Los **batch** (`crates/batch`) que usen lo quitado los adapta la línea que lo quita: sus bots pasan a la herramienta nueva, no se les borra la función.
- `scripts/medidas.mjs` lo adapta quien cambie lo que lee (R1 los finales del cerco, R8 los capítulos), con su prueba.
- Las cifras van a su bloque `<!-- parametros -->` del documento de Mechanics que toque; solo el bloque, la prosa es de la ola de docs.

## 3. Las líneas

### F · Fundamentos (corta; la primera)
1. **Última conexión.** `Presencia` guarda desde cuándo está fuera (`fuera_desde`); quien está dentro cuenta como conectado ahora. Función única `ultima_conexion(heroe)`, y sobre ella `conectado_en(heroe, plazo)`. Un héroe recién creado cuenta desde que nace. Al salir y al volver se avisa a quien tenga una cita que dependa de ello (deja el gancho único; lo usan R3 y R8).
2. **Bajar de nivel.** Una sola operación en `asentamiento`: baja el nivel alcanzado y el operativo a uno dado, cancela la obra de ascenso devolviendo lo que devuelva hoy una cancelación solo si no es por arrasar, y deja al día contadores (`contar_alcanzado`, `contar_nivel`), cupos, techos de población y almacén, y lo que dependa del nivel. `Asentamiento.radio` **no baja** (98 §1.3 «la zona no se encoge»). Con ello cae el invariante «el nivel nunca baja»: busca todo lo que lo dé por hecho.
3. **Rango.** `Faccion.reclutas: BTreeSet<HeroeId>`; Miembro es quien no está ahí. Enum `Rango { Recluta, Miembro, Embajador, Rey }`, función única `rango(faccion, heroe)` y su proyección en `MiembroFaccion`. Todavía nadie es Recluta. El trono pasa al primer Miembro por ingreso y solo sin ellos a un Recluta; un Recluta no recibe embajada ni cargo.
4. **Ruina con motivo.** `arruinar` recibe el motivo (mantenimiento, arrasada, abandonada, tomada) y, si lo hay, quién gana (`registrar_derrota`). Sale en el hecho y en la crónica.

### R1 · El cerco: arrasar, reconquista y turno (98 §1, §2; no el tablón)
- `FIN_ARRASARLA` en vez de `FIN_SAQUEARLA`; fuera `saquearla`, `saqueable`, sus parámetros y `cerco.saqueo`. `OpcionesDeFin` gana el nivel en que quedaría (0 = ruinas).
- Orden del §1.3 tal cual. Los edificios que se salvan son una lista de parámetros. El daño por arrasar es un estado del edificio distinto del de conquista, porque la reparación cobra otra cosa: la mitad de **todo** lo invertido, mejoras incluidas, y vuelve con su nivel interno. Un edificio que pide un nivel perdido no se repara, y si se lo pide solo su nivel interno, tampoco.
- Muralla: cada recinto queda sin levantar, y volver a levantarlo cuesta y tarda la mitad (también si ya iba por piezas). Las brechas y su reparación se borran.
- El descanso de 7 días frena a cualquiera: separa el plazo y la regla del peso, sin pesos inventados.
- Reconquista: Facción y hasta cuándo, por ciudad. Solo por `quedarsela` contra otra Facción. Todo el §2.
- Turno: fuera `esperaMaxima`. El peso sin tope no debe desbordar.
- La ciudad **tomada** que se arrasa sigue tomada; la de nivel 1 cae en ruinas con quien la arrasó de ganador.
- La prueba «30 días sin órdenes y no cae en ruinas» va contra el motor con el mantenimiento de verdad, para cada nivel.

### R2 · La Facción: rangos, puerta y ataques sin guerra (102 y 98 §4, y §1.1 de aquí)
- Todo el que entra es Recluta: solicitud aceptada y puerta abierta. **La administración da de alta como Miembro** (`FijarFaccionDeHeroe`, `otorgar_de_administracion`): así la mayoría de las pruebas sigue valiendo. Anexión, fusión y traslado conservan el rango.
- Órdenes: ascender, echar, fijar la puerta de la Facción (abierta, con permiso, cerrada) y la frase «qué buscan» (texto con el tope de los demás textos de jugador).
- `responder_solicitud` la dan Rey, Embajador y Gobernadores. `solicitar_ingreso` con puerta abierta entra al momento con todas las comprobaciones de hoy (llena, 24 horas, bots, ejército).
- Un sitio único dice si un héroe puede sacar recursos del almacén (Miembro o más): `cargar_de_plaza`, cargar caravanas, salir con carga, y cualquier otra que hoy saque del almacén de la plaza. Repostar víveres no lo mira. Revisa **todas** las órdenes que gastan del almacén y lista en el informe cuáles pide Miembro y cuáles no, con el porqué.
- `declara_guerra` con un Recluta: rechazo con código nuevo. En un ejército cuenta el Líder.
- Ataques sin guerra: la tabla del §4 en `comprobar_agresion`. Una columna sin caravanas de Facción neutral se ataca sin guerra ni confirmación y cuesta 2 de reputación al abrirse la batalla, **también en Unity y en la batalla del navegador**, una vez por batalla. Aliadas, señora y vasalla, como hoy. El acuerdo comercial sigue. Vigila lo que hoy supone «si hay batalla entre Facciones, hay guerra» (contadores, prestigio, persecuciones, uniones, ayuda de aliados): con neutrales sigue contando como batalla entre jugadores.

### R3 · El mundo sin nadie: abandono, relevo y umbrales (101, 100 y §1.2 de aquí). Después de F y de la tierra nueva (L1)
- Relevo a los 5 días de los cinco cargos de la ciudad; el Rey a los 10. La cita sale de cuándo se fue cada uno, se arma al irse y se anula al volver. Vacante si nadie cumple; el Rey nombra después.
- Abandono: 10 días sin ningún ciudadano sin marca conectado; un nivel al cumplirse y otro cada día; en nivel 1, ruinas. La operación de bajar de nivel es la de F, sin dañar edificios ni muralla. Al volver alguien, la cuenta a cero.
- Tomada: ruinas a los 7 días; retomada o conquistada antes, no.
- **Una ciudad abandonada no funciona** para la tierra ni los ojos, igual que la tomada: 15 u y 4 u, sin empujar, sujetar ni ver, hasta que alguien vuelva. Una sola condición `funciona` para las dos en la función de L1/L2.
- Aviso a la Facción cuando falten 2 días para el primer nivel, y los plazos en la proyección de la Facción.
- Umbrales: N son las ciudades con algún residente sin marca conectado en los últimos 7 días, fijadas al tercer día y al empezar cada Era, con una revisión al día que solo baja. Un logro no se cumple antes de que se fije su cifra. `porPlaza` admite medios (guarda enteros en milésimas) y hay forma nueva para «una de cada cuatro» (2 a 12, hacia abajo). La tabla de cifras del §2 del diseño, exacta, con una prueba que recorra las 37 con 12 activas y compare con la columna «Con 12».
- Las simulaciones de 12 y 60 ciudades del §5 van en el batch si caben en su tiempo; si no, prueba con contadores a mano.

### R4 · El héroe: experiencia por rival y medallas de dos horas (104). Puede empezar ya, desde main
- Tabla por rival en `Heroe_Y_Tropa`/`Combate`, para números (la cuarta parte), Unity y navegador. La escuadra, como hoy. Rebeldes, 4 y 1. Una caravana, un pueblo o una avanzada de otra Facción es «otros jugadores»; carreteros solos, también.
- Medalla activa en el héroe: porcentaje y lo que le queda, que solo corre conectado (al irse se guarda el resto, al volver se arma la cita). Solo una a la vez: usar otra con una activa se rechaza sin gastar la medalla. Vale solo para la experiencia de batalla del héroe.
- `experienciaHeroePct` cambia de sentido: 10, 20, 35 y 50.

### R5 · La ciudad decide (105)
- Fuera las políticas enteras. Decisiones por ciudad y nivel, con su orden (solo el Gobernador) y su hecho; catálogo como parámetro. Cada factor nuevo se aplica en **un** sitio.
- Trazado: la de nivel 1. Hasta elegir, el de la tradición. No mueve lo construido.
- Perder un nivel borra las de ese nivel para arriba (gancho en la operación de F). Conquistada, las conserva. Tomada, sin efecto hasta la retoma.
- Vía Rápida: orden solo de administración que la pone y la quita por ciudad, sin catálogo ni caducidad.
- Proyección: las tomadas y las que puede elegir ahora, con lo que gana y paga; las tomadas también en la vista de quien la inspecciona y de quien la cerca.
- Sala del Consejo: aquí solo se quita su hueco de política. Lo del tablón es de R7.
- Prueba del §5 con las 96 combinaciones: en el batch, corta; saca la tabla y dímela. Si alguna opción gana siempre, no cambies cifras: apúntalo.

### R6 · Pagar con órdenes y fuera el trueque (106 y §1.4 de aquí). Puede empezar ya, desde main
- Fuera el trueque entero, con su reparto automático de caravanas, sus hechos, parámetros, rechazos, entidad y la misión F7/F8 vieja.
- El trato a cambio es una función pura del crate `comercio` junto a `servir`: orden de venta, orden de compra de la misma ciudad, cantidad de lo que quieres, oro del resto. La usan el mostrador y la caravana con encargo, sin dos versiones. El ejemplo del §1 es la primera prueba: 40 de cobre, 92 de madera, Micenas conserva su oro.
- Orden «a cambio» de compra, sin oro apartado y sin ocupar espacio de comercio de oro. No la sirve un pago normal.
- Duración como dato de la orden: 3 días por defecto, 7 como máximo.
- Primer trato del día por pareja de Facciones (día de mundo), +3 a cada una y 2 de experiencia, con valor de 100 de oro o más. Cuenta el trato en persona y el de caravana, con órdenes normales o a cambio.
- F7 y F8: tratos con otra Facción, 1 y 5.

### R7 · Los tablones (103 y 98 §3, y §1.3 de aquí). Después de F, R1 y R5
En dos pasos: **R7a**, el tablón y los encargos; luego, a la vez, **R7b** (cerco) y **R7c** (Participación y crónica).
- **R7a.** Fuera las recurrentes enteras (`MISIONES_RECURRENTES`, `elegir_tablon`, `fijar_catalogo_misiones`, renovaciones, el origen `diaria`). Un tipo `Encargo` para los tres dueños (ciudad, Facción, cerco): qué, objetivo concreto, cantidad por persona, puestos, hasta cuándo (tope 7 días), paga, texto, quién lo cuelga y con qué cargo, y cada aceptación con su avance. Órdenes: colgar, aceptar, dejar, retirar, cobrar, y **premiar** (el Gobernador añade medallas o planos del cupo a un encargo abierto de otro cargo).
  - El avance se cuenta **en origen** con el objetivo concreto, desde que se acepta: portes y entregas al depositar, escolta al llegar, limpieza al caer el campamento, guarnición por tiempo continuo, ataque al ganar. Lo que entrega uno cuenta para un encargo a la vez, el que antes venza.
  - Porte con origen: solo Miembros, y cuenta lo que salió de ese almacén y llegó al destino.
  - La paga en monedas se aparta del fondo al colgar; lo no cobrado vuelve al vencer, al retirar o si el objetivo desaparece (campamento que tumba otro, obra acabada, caravana perdida: el encargo se cierra sin castigo). El cupo de medallas y planos es del día o la semana en que se cuelga y no vuelve.
  - Borradores: se calculan al proyectar, de lo que esperan las obras, el almacén bajo mínimos y las brechas; tope 5. A las 24 horas sin ninguno abierto, la ciudad cuelga el primero sola, solo con Participación; si no falta nada, una guarnición o el campamento de bandidos más cercano que conozca.
  - Nadie duplica: sin cuentas de amigos que cobren (tope de 5 medallas de héroe al día por héroe), sin aceptar y cobrar sin hacer nada, sin sacar y meter la misma carga (lo que se saca del almacén de esa ciudad y vuelve no cuenta). **Busca trampas**: es donde más daño haría.
- **R7b.** El tablón del cerco (98 §3) con ese tipo y el dueño cerco, en el campamento y en la ciudad cercada. Los automáticos suman en el momento, con los restos guardados por héroe y tipo. Hasta tres del mando. Clasificación, y los tres primeros en `cerco.acabado` y la crónica.
- **R7c.** Participación por guarnición (media del día sobre el cupo, tope 5, avanzadas, pueblos y aldeas dentro del mismo tope), por batallas sin su héroe (5, tope 10 al día), los tres de la semana en la crónica. Dejar material que nadie pidió no da nada.

### R8 · Quien llega (107). La última
- Cadena nueva con dos ramas, elección guardada y cambiable hasta entrar en una Facción o fundar, saltar capítulo sin cobrarlo, y los contadores nuevos en su origen. Nadie cobra dos veces un capítulo por cambiar de rama. Fuera H14-H19 y `conPlaza`.
- Tablón del campamento: Facciones que buscan gente (con sitio, puerta no cerrada, sin bots, las pequeñas primero, cuántos se conectaron hoy, dónde está su ciudad y su frase) y los tres encargos, una vez por héroe. «Dónde está su ciudad» es dato público a propósito: solo el punto, nada más de una ciudad que no se ve.

## 4. Orden y huecos de compilación

Prioridad cuando quede un hueco: L1, L2, **F**, R6, R4, R1, R2, L3, L4, L5, R5, R3, R7a, R7b, R7c, R8, L6. Integra cada línea en cuanto esté, con sus versiones una sola vez al final de todo, y **commits separados por diseño** (un merge por línea), porque quizá saque un PR por bloque. Suite entera tras: F, L1+L2, y luego cada dos o tres líneas integradas; entre medias, las pruebas de los crates tocados.

Después, la ola de docs del `ENCARGO.md` ampliada con un agente por diseño: Mechanics y canon solo con lo implementado, el diseño y su entrada borrados, lo de fuera del motor a `Mecanicas a desarrollar.md`, y las cuatro reglas cerradas que cambian (tabla del `README.md` de diseños) corregidas en todos los sitios que las dicen. Y un agente de contraste final por bloque que lea el diseño regla por regla y señale fichero y prueba de cada una.

## 5. Avisos que espero

Un mensaje corto al integrar cada línea (qué entró, pruebas, decisiones tomadas), con la rama subida, y enseguida si algo os para más de 20 minutos o si dos diseños se contradicen. Yo reviso cada línea desde la nube y mando correcciones; no me esperes para seguir. Las preguntas, a mí: Víctor duerme.

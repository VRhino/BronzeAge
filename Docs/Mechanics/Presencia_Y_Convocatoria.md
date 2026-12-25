# Presencia y convocatoria

> **Mercenarios por contrato (2026-11-01, en Rust; [`Mercenarios_Por_Contrato.md`](Mercenarios_Por_Contrato.md) §6 y §7).** Un mercenario contratado (marcado) solo se une a una convocatoria o un ejército con la orden `unirse` de ese mismo (`mercenario.sin_orden`); el motor lo une solo cuando la tiene (§6.8 de [`Mercenarios_Por_Contrato.md`](Mercenarios_Por_Contrato.md)). Un mercenario del Séquito con la orden «Contigo» entra solo en la convocatoria que prepara su comandante, y el comandante puede añadir o quitar a uno con `anadir_al_ejercito` y `quitar_del_ejercito` (§3.4). Al partir una convocatoria, las órdenes que la nombraban pasan al ejército que nace; si se cancela la convocatoria, la orden `unirse` caduca y el mercenario vuelve (§6.3). No recibe el mando (`CederLiderazgo` a un marcado: `mercenario.marcado`) y la **sucesión automática del Líder** prefiere a un conectado sin marca, luego a cualquiera sin marca, luego a un conectado y por último a cualquiera. Cuando acaba su contrato se separa de su convocatoria (si la lidera, se cancela) y de su ejército donde esté, cediendo antes el mando si es su Líder.

## 1. Alcance y fuentes

Cubre **dónde está un héroe** (los cuatro sitios posibles y cómo pasa de uno a otro), los comandos de **presencia** —salir al mundo, entrar y salir de una plaza o de un campamento, guarnecer, marchar, conectarse y desconectarse, fijar la puerta y vetar— y la **convocatoria**: un ejército en preparación *dentro* de una plaza o un campamento, antes de salir.

- **Reescrito el 2026-10-13** para el mundo reactivo (planes en vez de ruta por tick, desconexión como evento programado) y la calibración (`radioPuerta` = 2). El «cómo funcionaba» está en `typescript-final:Docs/Mechanics/Presencia_Y_Convocatoria.md`.
- **Fuentes:** `engine/ubicacion.ts`, `engine/presencia.ts`, `engine/convocatoria.ts`, `session/comandos/presencia.ts`, `session/comandos/convocatoria.ts`, `session/comandos/desarmar.ts`, `session/comandos/autorizacion.ts` (quién puede cada uno), `session/proyecciones/jugador.ts` (`convocatoriasDelLugar`), y del motor de ejércitos (`engine/ejercitos.ts`): `entrarEnCampamento`, `salirDelCampamento`, `marcharA`, `exigirPuedeGuarnecer`, `caravanasAlEntrar`.
- **Canon:** [`Docs/Game/1_Sistema_de_Mundo_y_Territorio.md`](../Game/1_Sistema_de_Mundo_y_Territorio.md) 1.10 (el héroe está situado), [`Docs/Game/5_Sistema_Militar_y_Combate.md`](../Game/5_Sistema_Militar_y_Combate.md) 5.12.1 y 5.14.5.
- **No está aquí** (está en su documento):
  - Qué hace por dentro `salirAlMundo` / `salirDelCampamento` / `movilizarEjercito` (elegir tropa, Liderazgo, cargar el carro, ruta) → [`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md) §3; terminar la campaña, `caravanasAlEntrar`, inspeccionar → §11–§12; juntar y separar columnas, formar un ejército en campo → §10.
  - La **desconexión que aplica el evento programado** (`salirDelMundo`: cuándo, aplazamiento, qué pasa con la columna) → [`Reloj_Y_Eventos.md`](Reloj_Y_Eventos.md) §7. Aquí solo los comandos que la piden y la cancelan.
  - La regla de la **puerta** (grupos, capas, exilio) → [`Diplomacia_Facciones.md`](Diplomacia_Facciones.md); aquí, los dos comandos que la fijan.
  - La **niebla** que se graba al salir y la foto del interior → [`Niebla_De_Guerra.md`](Niebla_De_Guerra.md).
  - Dónde defiende un héroe que está dentro de una plaza cuando la atacan → [`Combate.md`](Combate.md) §3.2.

> **Implementado en Rust (2026-10-19, fase 4A-1: reglas puras).** Crate `crates/militar`: `presencia` (§2 y §7: los cuatro sitios, `desconectarse` con su retardo de 2 min 30 s, `conectarse` y qué hace el evento de salida: sale, espera al fin de la batalla o se aplaza hasta `topeAplazamiento` si le persiguen) y `convocatoria` (§9: convocar, unirse con `Aceptar` o `Preguntar`, peticiones de 10 s, cambiar la selección, separarse, cancelar y **partir todo o nada**). «Poder salir con lo elegido» (§9.2) lo simula el núcleo con la salida real y llega a `partir` como una función; el resto de §3-§6 y §8 (las transiciones concretas, la puerta y los vetos) es de la fase 4B y del sistema político.
>
> **Implementado en Rust (2026-10-20, fase 4B-1: presencia mínima).** Del diagrama de §2.1 solo está lo que no mueve columnas: el héroe **nace** en un campamento (`crearHeroe`, [`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md) §3) y **se desconecta y se conecta** (§7). `Desconectarse { heroe }` (63) anota la salida a `ahora + retardoDesconexionMs` (2 min 30 s) y programa **un evento** (`Carga::SalidaDelMundo`, entidad = el héroe, prioridad 1, `PRIO_SALIDA`); `Conectarse { heroe }` (64) lo cancela subiendo la generación del héroe (sin eventos) o, si ya salió, lo devuelve al mundo (`heroe.vuelve_al_mundo`). Al vencer, `militar::presencia` decide (hoy ni se combate ni se persigue: sale; esperar al fin de una batalla y el aplazamiento de 5 min por persecución están en la regla y los dispararán 4C y 4D) y emite `heroe.sale_del_mundo`. Fuera del mundo solo se puede conectar (`heroe.fuera_del_mundo`).
> - **Provisional (resuelto en la 4B-2, nota siguiente):** las transiciones, `marcharA` del héroe y la convocatoria (§3-§6, §9). La administración colocaba al héroe con `ColocarHeroe` (67) mientras tanto y se queda como andamiaje (plaza, campamento o una columna, a la que se suma como participante). Falta la puerta y los vetos (§8, sistema político).
> - Una desconexión pendiente impide colocar al héroe en una columna (`heroe.desconectandose`).

> **Implementado en Rust (2026-10-20, fase 4B-2: presencia completa y convocatorias).** `crates/nucleo/src/nucleo/{salidas,uniones,convocatorias,columnas}.rs`; formato de foto **`BAN10`**. Resuelve lo «provisional» de la nota anterior, salvo la puerta y los vetos (sistema 5).
> - **Transiciones (§3-§5).** `SalirAlMundo` (69, solo desde tu residencia), `SalirDelCampamento` (71), `EntrarEnAsentamiento` (72), `SalirDeAsentamiento` (73), `Guarnecer` (74) y `EntrarEnCampamento` (75) son las órdenes del diagrama de §2.1; el detalle de la salida (los dos tiempos `validar_salida`/`aplicar_salida`), de la entrada y de lo que pasa con el carro, los víveres y la columna está en [`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md). Entra en una plaza quien **reside** en ella o es **ciudadano de su Facción**; los aliados, los vetos y la puerta (`fijarPuerta`, §8) son del sistema político y no están (fila de paridad). `SalirDeAsentamiento` solo retoma la columna aparcada de una plaza ajena y se rechaza desde tu residencia (`salida.desde_tu_residencia`, como en el TypeScript); además exige estar **dentro de esa plaza** (`heroe.no_esta_en_la_plaza`, `columna.no_aparcada`), que el TypeScript no miraba (fila de paridad).
> - **Quien va en una convocatoria no sale por su cuenta (§9.5):** `heroe.en_convocatoria` (en el TypeScript, `movilizacion.invalida`).
> - **`MarcharA` y `Estacionar` (§6)** los da el Líder de la columna (o la administración); la orden de un participante que no manda es `no_autorizado`.
> - **Desconectarse con la columna en el mapa (§7).** Ya se admite. Al vencer el evento (`Carga::SalidaDelMundo`, prioridad 1) el héroe sale con sus escuadras (`Contenedor::Fuera`), su parte del carro (`desgajar`, a prorrata) y de los víveres, que guarda (`carro_fuera`, `Heroe::viveres`). Si era el Líder, el mando pasa al participante **conectado** más antiguo; si era el último, la columna se disuelve (las caravanas comerciales enganchadas vuelven solas a su plaza y se pierden si no hay camino por tierra). `Conectarse` hace nacer su columna personal nueva en el punto donde salió, con sus escuadras y su carro (`heroe.vuelve_al_mundo`).
> - **La convocatoria (§9)** vive en `EstadoMilitar.convocatorias` (ids del contador común, ausente = ninguna) y se guarda en la foto. Las seis órdenes son `ConvocarEjercito` (84), `UnirseAConvocatoria` (85), `ResponderPeticionDeConvocatoria` (86), `CambiarSeleccionDeConvocatoria` (87), `SepararseDeConvocatoria` (88), `CancelarConvocatoria` (89) y `PartirConvocatoria` (90); las reglas son de `militar::convocatoria` y el núcleo pone la comprobación «saldría con eso» (§9.2): **simula la salida real** de cada integrante (`validar_salida`) con lo que eligió, así que «saldría» y «sale» no pueden discrepar. Convocar, unirse, aceptar y cambiar la selección la rechazan si esa simulación falla; la convocatoria **no tiene caducidad** ni evento.
> - **Partir es todo o nada (§9.4).** Simula a todos los integrantes que siguen dentro del lugar, en orden, acumulando lo que gastan en la misma plaza (`Reservas`: el almacén lo comparten, lo que saca el primero no lo tiene el segundo). Si alguien no puede, no sale nadie (`convocatoria.no_puede_salir` con su motivo); si el Líder ya no está dentro, `convocatoria.lider_fuera`. Si todos pueden, el Líder sale como un ejército quieto en la puerta, con la política de la convocatoria, y los demás se suman a él con lo que eligieron. Un integrante **de visita** se suma con la columna que dejó aparcada, que ha de poder fundirse con la del Líder (personal, de la misma Facción, sin formación; si no, `columna.solo_una_personal`/`columna.otra_faccion`). Quien se fue del lugar (o del mundo) mientras tanto se queda fuera sin más.
> - **Único plazo:** la petición de unión de un integrante potencial con la política `Preguntar` (10 s, el silencio vale como «no»): un evento `CaducaPeticionDeConvocatoria` (prioridad 8, entidad = el solicitante) por petición, que se descarta al contestarla. Hechos: `convocatoria.{convocada, unido, union_pedida, union_rechazada, seleccion_cambiada, separado, cancelada, partio, peticion_caducada}`, `jugador.{sale_al_mundo, sale_de_campamento, sale_de_asentamiento, entra_en_asentamiento, entra_en_campamento}`, `ejercito.{movilizado, guarnece, entra_en_campamento}`.
> - **DUDA para el autor:** la convocatoria no tiene el «+30 s» de espera que tiene una batalla de Unity al convocar (§9.4 no lo pide). Resuelta en la 4E (2026-10-21): el «+30 s» es de la convocatoria del **asedio** y de las de batalla del orden público (saqueo de una caravana, intento de ocupación, levantamiento, «Recuperar» y retoma: [`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md) §4) y la convocatoria de ejército sigue sin esperar nada.


```
UbicacionHeroe = asentamiento { asentamientoId }      dentro de una plaza
               | columna      { ejercitoId }          en el mapa, en su columna (personal o ejército)
               | mercenarios  { campamentoId }        dentro de un campamento de mercenarios
               | desconectado { punto }               fuera del mundo (si salió con su columna, del mapa o de un campamento de cerco, o si lo echaron de un lugar estando desconectado; Reloj_Y_Eventos §7)
```

Residir es otra cosa (ciudadanía, Doc 2.5); un héroe de campaña sigue residiendo en su plaza aunque esté en el camino. **Solo los comandos de esta sección escriben la ubicación** (más `fundar`, que deja a la columna dentro de la plaza recién levantada).

**Ubicación deducida** (`ubicacionDeducida`) cuando no hay registro (un héroe que nunca actuó, o una partida anterior a la mecánica): *la columna gana a la residencia* —si va en alguna columna, `columna`—; si no, `asentamiento` de la plaza donde reside; si no, `desconectado` en `(0, 0)` (un punto de relleno).
> **Implementado en Rust (2026-10-22, entrar con todo).** Decisión del autor ([`Consideraciones/Entrar_Con_Todo_Definicion.md`](../../Consideraciones/Entrar_Con_Todo_Definicion.md)): **desaparece la «columna aparcada a la puerta»** del TypeScript. A la puerta se está **fuera**, en el mapa, muy cerca, y no se defiende; **dentro** es haber hecho la interacción de entrar. Quien entra en un lugar fuera del mapa entra **con todo lo suyo** —tropa, carro, víveres y **todas** sus caravanas adjuntas, sean del origen que sean— y al salir se lo lleva. Foto **`BAN17`** (las plazas guardan su acceso). `crates/nucleo/src/nucleo/salidas.rs`; pruebas en `crates/nucleo/tests/entrar.rs`.
> - **De visita** (otra plaza; un campamento que no es su residencia) todo queda en su **columna**, que sigue existiendo pero ya no está en el mapa (no se la ve, ni se la persigue, ni se la ataca: sale de la rejilla de `encuentros`). La tropa de un visitante **come de sus víveres** como un ejército acampado y la plaza anfitriona no gasta trigo por sus visitas (solo da de comer a la guarnición de sus residentes). Salir (`SalirDeAsentamiento`, `SalirDelCampamento`) devuelve la columna al mapa tal cual; quien no trajo columna (lo colocó la administración) sale solo con sus víveres. `columna.no_aparcada` desaparece. A quien no trajo nada no se le deja sacar tropa ni carga de un lugar donde no reside (`salida.solo_de_tu_residencia`): su campamento y su almacén personal están en su residencia.
> - **En su residencia** la tropa vuelve al campamento y los víveres al héroe, pero el **carro no se vacía**: se queda con él (`HeroeNucleo::carro`, el campo de antes `carro_fuera`, que ya estaba en la foto) y al salir se lo lleva; capacidad de 500 u. del carro (`CAPACIDAD_CARRO`), contando lo que ya trae al volver a salir. `VaciarCarro { heroe }` (**118**) lo pasa al **almacén personal** hasta `ALMACEN_PERSONAL.capacidad`, recurso a recurso y por orden; lo que no cabe se queda en el carro (`almacen_personal.lleno` si no cabe nada; sin cambios si no hay carro; `carro.vaciar_solo_en_tu_residencia` fuera de ella). Ya no se vuelca solo ni en un campamento ni en una plaza. Hecho `heroe.vacia_el_carro`.
> - **Caravanas adjuntas**: entrar ya no rechaza por caravanas de otro origen (`caravana.ajena_al_lugar` desaparece) ni las aparca: viajan con la columna. Un ejército que entra (`guarnecer`, `entrarEnCampamento`) se desarma como antes y **su Líder se queda con la columna y las caravanas** (sigue siendo un ejército mientras las lleve); si es residente, la columna sigue dentro, sin tropa, solo para llevarlas, y el carro se queda en ella. Aparcar una caravana en su plaza (Doc 3.13.7) es una orden explícita (`AparcarCaravana`) que no cambia.
> - **Quién entra** (`FijarAcceso { asentamiento, aliados, neutrales, enemigos }`, **117**): el dueño de la plaza decide por **relación** quién puede entrar. La misma Facción y los residentes entran **siempre**. Aliados y vasallos, neutrales (también quien no tiene Facción) y enemigos (en guerra) según lo que fije; **por defecto, hasta el sistema político, entran todos menos los enemigos**. Los pueblos extractores y las avanzadas **heredan** el acceso de su plaza madre (`puede_entrar_en_pueblo`, `puede_entrar_en_avanzada`) y se entra en ellos con sus propias órdenes (nota siguiente). Quién lo ordena: [`Proyecciones_Y_Autorizacion.md`](Proyecciones_Y_Autorizacion.md) §5.1. **Cerrar la puerta echa a quien ya está dentro** y ya no puede entrar (nota siguiente). `EntrarEnAsentamiento` rechaza con `puerta.cerrada`; `Guarnecer` mira a **cada héroe** del ejército. El campamento de mercenarios no es de nadie y está abierto a todos. Hecho `asentamiento.acceso`.
> - **Defensa** ([`Combate.md`](Combate.md) §3.2, [`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md) §7.1): defienden los de dentro de la misma Facción, aliados o vasallos (con números, de oficio; por Unity solo entra de oficio la guarnición y ellos se unen con `UnirseABatalla`, tercera ronda); **neutrales y enemigos no defienden nunca**, aunque estén dentro, ni quien está a la puerta. **Si el lugar cae** (conquista o ruina) quien estaba dentro sin poder defender **sale al mapa con lo suyo sin perder nada** (con la columna con la que entró; el residente sin columna, con una nueva con su carro y sus víveres) y los defensores quedan sujetos al resultado. En una **ruina** salen todos los de dentro al mapa (antes quedaban en el campamento más cercano); el hecho `heroe.reubicado` lleva `alMapa`.
> - **Convocatorias**: quien parte lo hace con todo lo que trajo; el residente, con el carro que no vació; el de visita, con su columna entera, que se funde con la del Líder (`columna.solo_una_personal` si lleva caravanas o es un ejército). Las dos salen del mismo sitio, así que la fusión no mide la distancia entre ellas (2026-11-26: con las plazas de su tamaño real, la puerta por la que entró el visitante podía quedar a más de `radioEncuentro` de la salida del ejército y el núcleo se caía).

> **Implementado en Rust (2026-10-22, entrar con todo, segunda ronda).** Foto **`BAN18`**: el héroe puede estar `Pueblo(id)` o `Avanzada(id)` (etiquetas 4 y 5 de la ubicación en `codec_militar`; BAN17 se rechaza con su motivo). `crates/nucleo/src/nucleo/dentro.rs`; pruebas en `crates/nucleo/tests/{entrar,pueblos,avanzadas}.rs`.
> - **Entrar y salir de un pueblo o de una avanzada**: `EntrarEnPueblo { pueblo, heroe }` (**119**), `SalirDePueblo` (**120**), `EntrarEnAvanzada { avanzada, heroe }` (**121**) y `SalirDeAvanzada` (**122**). Se entra **de visita con todo**, como en una plaza ajena (nadie reside en un pueblo ni en una avanzada, así que no hay rama de residente): la columna entera queda dentro, fuera del mapa, y come de sus víveres; al salir vuelve al mapa tal cual, a la puerta. Entra solo quien va en una columna personal; un ejército (o una personal con compañía) entra por orden de su Líder, se desarma y cada héroe entra como lo haría solo (como `entrarEnCampamento`). Rechazos, en este orden: `pueblo.desconocido` / `avanzada.desconocida` (una ruina sin dueño también), `pueblo.no_esta_activo` / `avanzada.no_operativa` (una obra o unas ruinas no tienen puerta), `no_autorizado`, `heroe.sin_columna`, `columna.en_formacion` / `columna.solo_el_lider`, `pueblo.fuera_de_la_puerta` / `avanzada.fuera_de_la_puerta` (a más de `radioPuerta`; la administración no lo mira) y `puerta.cerrada` (la plaza madre no abre su puerta a algún héroe del ejército: mismo acceso que la plaza, `puede_entrar_en_plaza`). Salir rechaza con `heroe.no_esta_en_el_pueblo` / `heroe.no_esta_en_la_avanzada`. Hechos `jugador.entra_en_pueblo`, `ejercito.entra_en_pueblo`, `jugador.sale_de_pueblo` y los de avanzada (`…_avanzada`), todos atribuidos a la plaza madre. Una batalla sobre el lugar los bloquea (`batalla.bloqueado`), también a quien está dentro (salvo para salir, y solo si no se unió a la defensa: cuarta ronda, nota al final).
> - **Cerrar la puerta expulsa**: al cambiar `FijarAcceso`, quien está dentro de la plaza, de sus pueblos o de sus avanzadas y ya no puede entrar según el acceso nuevo **sale al mapa al instante y con todo lo suyo** (su columna tal cual, a la puerta del sitio; si no trajo ninguna, nace una columna personal con su carro y sus víveres). La misma Facción y los residentes no se expulsan (`puede_entrar_en_plaza` siempre les abre). Una sola mutación; hecho `heroe.expulsado` por cada uno, con `lugar` (0 plaza, 1 pueblo, 2 avanzada), `id`, `ejercito` y `motivo` (0 puerta cerrada, 1 el lugar desaparece, 2 el lugar cambia de dueño). Abrir la puerta no saca a nadie. Mientras un pueblo o una avanzada de la plaza está en una batalla, `FijarAcceso` de un jugador se rechaza con `batalla.bloqueado` (la administración no lleva candado). Cierra la DUDA «cerrar la puerta no echa a quien ya está dentro».
> - **El lugar desaparece o cambia de dueño**: un pueblo destruido a mano, una avanzada destruida (a mano o por un ataque) o en ruinas, la plaza madre en ruinas (sus pueblos y avanzadas) vacían el lugar: todos los de dentro salen al mapa con lo suyo y sin perder nada (`heroe.expulsado` con `lugar` —0 plaza, 1 pueblo, 2 avanzada— y `sitio`; `motivo` 3 si se destruye, a mano o por un ataque, y 1 si queda en ruinas o cae su plaza madre: 4H T7, antes los dos eran 1; 0 es la puerta cerrada y 2 la conquista de la madre). Al levantarse un cerco, quien está dentro de su campamento sale igual, con `lugar` 3 y `motivo` 5 (`MOTIVO_CERCO_LEVANTADO`, [`Cerco.md`](Cerco.md)). La plaza madre conquistada (sus pueblos y avanzadas pasan al conquistador) es distinta desde la tercera ronda (nota siguiente): salen solo los que el acceso heredado ya no deja entrar.
> - **Convocatorias**: `lugar_de` no reconoce un pueblo ni una avanzada como lugar: no se convoca dentro de ellos.

> **Implementado en Rust (2026-10-22, entrar con todo, tercera ronda).** Foto `BAN18` (sin cambios de formato). `crates/nucleo/src/nucleo/dentro.rs` (`vaciar_tras_conquista`) y `salidas.rs` (`acceso_deja_pasar`); pruebas en `crates/nucleo/tests/{pueblos,avanzadas}.rs`.
> - **Conquista de la plaza madre**: sus pueblos y avanzadas pasan al conquistador con el **acceso heredado de la plaza** (en la tercera ronda era el que fijó el dueño anterior; desde la cuarta ronda el acceso de la plaza conquistada vuelve al de por defecto, ver la nota siguiente). De los que estaban dentro de ellos, **salen al mapa con todo lo suyo solo quienes ya no podrían entrar** con el dueño nuevo (sus enemigos y los que el acceso por defecto o el heredado cierran: se mira la relación de su Facción con la del conquistador, **sin** la excepción de la residencia, porque quien residía en la madre la pierde con la conquista); los demás —un aliado, un neutral si el acceso los admite— **se quedan dentro**. Hecho `heroe.expulsado` (`motivo` 2) solo por los que salen. Si la madre cae en ruinas salen todos (`motivo` 1). Cierra la `// DUDA` de la segunda ronda («salen todos»).
> - **Todo defensor derrotado pierde la mitad del carro**, residente o visitante amigo (ver [`Combate.md`](Combate.md) §9); en la conquista, el visitante que defendió ya no «sale con su columna sin perder el carro». Quien no defendió sigue saliendo sin perder nada.

> **Implementado en Rust (2026-10-22, entrar con todo, cuarta ronda).** Foto `BAN18` (sin estado nuevo). Pruebas en `crates/nucleo/tests/{batallas,pueblos,avanzadas}.rs`.
> - **Al conquistar una plaza su acceso vuelve al de por defecto** (todos menos enemigos, respecto al nuevo dueño: `Acceso::default()`, en `conquistar_plaza`); el nuevo dueño lo cambia luego con `FijarAcceso`. Sus pueblos y avanzadas lo heredan, así que la salida de quienes ya no podrían entrar (`vaciar_tras_conquista`, `acceso_deja_pasar`) se evalúa con ese acceso reiniciado: salen los enemigos del conquistador; el neutral que el dueño viejo habría echado se queda. Cierra la `// DUDA` de `conquistas.rs`.
> - **Durante un asedio, un saqueo, un ataque a una avanzada, un intento de ocupación o un levantamiento (el mismo candado de batalla sobre la plaza, el pueblo o la atalaya), quien está dentro y no se ha unido a la defensa solo puede salir**: `SalirDeAsentamiento`, `SalirDePueblo`, `SalirDeAvanzada` (y `SalirAlMundo` del residente) se admiten pese al candado de batalla (`Comando::es_salida_de_lugar`, `rechazo_por_batalla`); cualquier otra orden sigue con `batalla.bloqueado` hasta que acaba. Al salir queda fuera, en el mapa, con todo lo suyo; si es neutral o enemigo del dueño puede unirse al ataque desde fuera ([`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md) §7.1). Quien se unió a la defensa combate y sigue bloqueado. `SalirAlMundo` cuenta como salida (decisión del autor, quinta ronda, 2026-10-22). Detalle en [`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md) §5.1.
`estaEnAsentamiento(heroes, id, plaza, …)` = `(registrada ?? deducida)` es `asentamiento` de esa plaza.

### 2.1 El diagrama de transiciones

| De → a | Comando | Qué ocurre con la columna |
|---|---|---|
| (nada) → `mercenarios` | `crearHeroe` | No tiene columna: nace dentro, como residente. |
| `asentamiento` (su residencia) → `columna` | `salirAlMundo` (o `movilizarEjercito`) | Nace una columna con lo que elige. |
| `columna` → `asentamiento` (su residencia) | `entrarEnAsentamiento` | La columna **se deshace** dentro: la tropa al campamento, los víveres al héroe; el **carro se queda con él** (`vaciarCarro` lo pasa al almacén personal). |
| `columna` → `asentamiento` (otra) | `entrarEnAsentamiento` | Entra **con todo** (tropa, carro, víveres, caravanas): la columna queda **dentro**, fuera del mapa, si la puerta le abre. |
| `asentamiento` (otra) → `columna` | `salirDeAsentamiento` | Sale con todo lo que entró: la columna vuelve al mapa. |
| `columna` → `mercenarios` | `entrarEnCampamento` | En el propio, se deshace (el carro con él); en otro, la columna entra entera. |
| `mercenarios` → `columna` | `salirDelCampamento` | Residente: elige tropa y carga y se lleva el carro; visitante: sale con todo lo que entró. |
| `columna` (ejército) → `asentamiento` | `guarnecer` | El ejército se desarma en la puerta y cada héroe entra. |
| `columna` → `asentamiento` | `fundar` | La columna entra en la plaza que funda (desde el 2026-11-11, decisión del autor del 2026-11-02): los fundadores, en su residencia, como con `entrarEnAsentamiento` (un ejército se desarma antes, como al `guarnecer`). |
| cualquiera → `desconectado` / de vuelta | `desconectarse` + tick, o `cerrarSesion` en el acto / `conectarse` | Ver §7. |

No hay una salida de la residencia que no sea `salirAlMundo` (o `movilizarEjercito`, o `salirDelCampamento`): ahí se tiene el roster entero y el almacén, y hay algo que elegir.

## 3. Salir de la residencia (`salirAlMundo`)

Comando `{ asentamientoId, heroeId, escuadronIds, carga }`. Elegir tropa, validar Liderazgo y cargar el carro es la función de `Movimiento_Ejercitos.md` §3.2. Lo que añade el comando:

1. Crea la columna con id `ejercito-{ids.siguiente()}` y la añade; la plaza queda con la tropa fuera y la carga descontada.
2. **Llena los víveres** del héroe (`conViveresLlenos`), **después** de elegir la carga y con la tropa ya fuera (Movimiento §6.1).
3. **Toma la foto del interior** que deja atrás (`conFotoTomadaPor`): del asentamiento **ya sin** la tropa ni la carga que se lleva, guarda `{ vistoEn, almacen, cola (edificios no activos), guarnición }`. Lo `activo` no entra: viaja vivo con el héroe dentro (desde fuera, de una plaza ajena solo `mercado_activo` y `tiene_muralla`, 2026-11-07, y `armeria_activa`, 2026-11-12). Es lo que verá de esa plaza al volver a mirar de lejos.
4. `ubicacion = columna`. Evento `jugador.sale_al_mundo { ejercitoId, asentamientoId, heroeId, escuadronIds, liderazgoUsado, cargaTotal }` a la plaza.

Está envuelto en `sinConvocatoria` (§9): quien está en un ejército en preparación no sale por su cuenta.

## 4. Entrar y salir de una plaza

### 4.1 `entrarEnAsentamiento { asentamientoId, heroeId }` (`cruzarLaPuerta`)

Exige tener columna (`jugador.sin_columna`). Cuatro condiciones, en este orden (`MovilizacionInvalidaError`):

1. **La columna es personal**: «Vas en un ejército: hay que separarse antes de entrar en una plaza». (Un ejército entra por `guarnecer`, §4.3.)
2. **En la puerta**: `distancia(columna, plaza) ≤ radio de la plaza + MOVIMIENTO.radioPuerta`, es decir, a `radioPuerta` (**1**) o menos de su **borde**, por cualquier lado del contorno, con el radio de `TAMANOS_MAPA` (por nivel y muralla). Desde el 2026-11-23 (Tamaños y distancias del mapa, bloque C, [`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md) §11.1); antes se medía desde el centro, con 2 (10 en el bloque TypeScript). Entrar es un acto, no un roce.
3. **Con permiso**: `puedeEntrarEn(plaza, héroe, columna.faccionId, relaciones)`: un residente entra siempre; la propia Facción nunca se bloquea; el resto, según lo que el dueño haya fijado para su relación (aliados y vasallos, neutrales, enemigos; por defecto todos menos los enemigos, `fijarAcceso`); el veto individual y los grupos (`fijarPuerta`) son del sistema político. Detalle en [`Diplomacia_Facciones.md`](Diplomacia_Facciones.md) (`PUERTA.cerradaAPorDefecto`).
4. **Residencia o no**:
   - **Su residencia**: la columna **se deshace** (`absorberColumna`): las escuadras vuelven al campamento (`contenedor: campamento`), los víveres al héroe y el **carro se queda con él** (decidido el 2026-10-22: antes se volcaba entero en el almacén de la plaza, y lo que no cabía se perdía); la columna desaparece salvo que lleve caravanas adjuntas.
   - **Cualquier otra**: entra **con todo**: la columna queda **dentro**, fuera del mapa, intacta (tropa, carro, víveres y caravanas).

Una plaza **tomada** por los rebeldes se entra y se sale con las mismas reglas ([`Orden_Publico.md`](Orden_Publico.md) §10.4); un pueblo, una aldea o una atalaya **ocupados** no se entran (`orden.estructura_ocupada`, [`Orden_Publico.md`](Orden_Publico.md) §8.1).

Después `ubicacion = asentamiento`. Evento `jugador.entra_en_asentamiento`. De la segunda rama sale gratis un caso: si conquistan la plaza (o la arruinan) mientras estás dentro, sales al mapa con tu columna y sin perder nada.

### 4.2 `salirDeAsentamiento { asentamientoId, heroeId }`

Sale de una plaza **ajena** con todo lo que entró (su columna vuelve al mapa), sin pantalla de equipamiento. Rechaza **a propósito** desde la propia residencia (manda a `salirAlMundo`). Exige tener columna. Pone `ubicacion = columna` y emite `jugador.sale_de_asentamiento`. No comprueba la geometría ni que el héroe estuviera dentro de *esa* plaza: lo único que mira de la plaza es si reside en ella. Envuelto en `sinConvocatoria`.

### 4.3 `guarnecer { asentamientoId, heroeId }` (un ejército vuelve a una plaza propia)

1. `exigirPuedeGuarnecer`: es un **ejército** (`tipo = ejercito`) a `≤ radioPuerta` de una plaza que le abre su puerta (a cada uno de sus héroes: la misma Facción siempre, el resto según el acceso); si no, error. (Antes solo guarnecía su propia Facción.)
2. `caravanasAlEntrar`: entra con **todas** sus caravanas adjuntas, sean de donde sean; **no se aparcan** (decidido el 2026-10-22): se quedan con la columna del Líder (Movimiento §11). (Antes solo entraba si todas eran de esa plaza y pasaban a `aparcada`.)
3. `desarmarAlEntrar`: **solo su Líder** hace entrar al ejército; se deshacen las formaciones: cada héroe queda en una columna personal (el Líder con el resto del carro, los demás con su parte a prorrata).
4. Cada héroe de la columna **entra como lo haría solo** (§4.1): el residente deja su tropa y su carro; el que no reside entra de visita con su columna a la puerta.
5. Eventos: uno `jugador.entra_en_asentamiento` por héroe y `ejercito.guarnece { asentamientoId, ejercitoId, escuadrones, caravanas }`.

### 4.4 `volverABase { heroeId }` (volver a la base, 2026-12-11)

Decisión del autor (11-12-2026): una acción del héroe, **gratis**, que lo pone **al instante dentro de su residencia** (su plaza o su campamento de mercenarios) con su columna personal, sin ir a la puerta. Orden `volver_a_base` (206/20, proto 246), solo la cuenta del héroe. Comprobaciones, en este orden:

1. `heroe.sin_residencia`: no reside en ninguna plaza ni campamento.
2. `heroe.sin_columna`: no va en una columna en el mapa (dentro de un lugar o sin columna no hay nada que volver).
3. `columna.es_un_ejercito`: solo vale con su **columna personal**; en un ejército hay que separarse antes. `columna.en_formacion` si va en una formación sin cerrar.
4. `columna.en_batalla`: no en batalla.
5. `heroe.volver_base_perseguido`: ninguna columna lo persigue.
6. `orden.plaza_tomada`: su residencia es una plaza tomada por los rebeldes ([`Orden_Publico.md`](Orden_Publico.md) §10.4).
7. `orden.levantamiento_convocado`: su residencia tiene un levantamiento convocado ([`Orden_Publico.md`](Orden_Publico.md) §9.1). Ninguno de los dos rechazos gasta el enfriamiento.
8. `heroe.volver_base_enfriamiento`: no han pasado `MOVIMIENTO.volverABaseHoras` (24 h) desde la última vez (`HeroeNucleo::volver_a_base_en`, en la foto `BAN78`); el mensaje dice cuándo.

Efecto: entra como lo haría desde la puerta de su residencia (`entrar_en_plaza` o `entrar_en_campamento`: la tropa a la guarnición o al campamento, el carro con lo que lleve, los víveres al héroe, la columna desaparece) **sin mirar la puerta**: ni el acceso de la plaza, ni la puerta cerrada, ni que la plaza esté **bajo ataque** lo bloquean. Una columna personal no lleva caravana adjunta, así que no hay caravanas que decidir. Anota `volver_a_base_en = ahora` y emite el hecho `heroe.vuelta_a_base { heroe, asentamiento | campamento }` (solo para él). Lo que ve el cliente: `Heroe.volver_a_base_desde_ms` (52, solo en `HEROE` y `ADMIN`), el instante desde el que puede volver a usarla (ausente = ya puede). Pruebas: `crates/nucleo/tests/entrar.rs` (`volver_a_la_base_*`).

## 5. Entrar y salir de un campamento de mercenarios

### 5.1 `entrarEnCampamento { campamentoId, heroeId }`

Exige columna. Si la columna es **personal con un solo participante**, entra él solo (`entrarEnCampamento` del motor); si no —un ejército, o una personal con compañía— entra el ejército entero, ordenado por su Líder:

- **Solo (motor)**: error si no es el Líder de una columna de un participante; error si no está a `≤ radioPuerta` (1) del borde del campamento. `ubicacion = mercenarios`.
  - **No residente** (visitante): entra **con todo**; su columna queda dentro, fuera del mapa, intacta, sin tocar nada.
  - **Residente**: las escuadras vuelven al campamento (`alCampamento`) y el **carro se queda con él**: ya no se vuelca solo en el almacén personal (decidido el 2026-10-22; lo hace `vaciarCarro`, hasta `ALMACEN_PERSONAL.capacidad`, y lo que no cabe se queda en el carro).
- **Ejército**: debe estar a la puerta; `desarmarAlEntrar` (como `guarnecer`: solo el Líder, cada héroe en su columna personal, con **todas** las caravanas, que se quedan con la columna del Líder) y cada héroe entra como lo haría solo. Evento `ejercito.entra_en_campamento`.
Evento por héroe: `jugador.entra_en_campamento`.

### 5.2 `salirDelCampamento`

Ver [`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md) §3.3 (el residente elige tropa y carga del almacén personal y recibe la ración gratis; el visitante retoma su columna). El comando ajusta la ubicación, el almacén personal, `racionEn` y los víveres del héroe y emite `jugador.sale_de_campamento`. Envuelto en `sinConvocatoria`.

## 6. Marchar (`marcharA`)

Fija o rectifica el destino de la columna **del que va en ella**, tantas veces como quiera:

- Un **ejército** lo dirige solo su Líder.
- Una formación (ejército aún por formar) no se mueve.
- El héroe debe tener `ubicacion = columna` (dentro de una plaza hay que salir antes).
- Destino `ObjetivoEjercito` (un asentamiento o un punto) → `calcularRuta` (los ríos, solo por los vados); sin ruta por tierra, error. El agua no se cruza.
- Efecto: `estado = marchando`, `objetivo`, un **plan nuevo calculado desde la posición real en ese instante** ([`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md) §4.2: vértices con su instante de paso) y se **abandona la persecución** (marchar a un punto y perseguir a la vez no existe). El plan anterior queda invalidado (sube la generación).
- `rectifica = (la columna ya estaba marchando)`. Evento `jugador.marcha_fijada { ejercitoId, heroeId, objetivo, rectifica }`.

> **Implementado en Rust (2026-10-23, 4H T5).** `MarcharA` emite `jugador.marcha_fijada` con `heroe` (el Líder), `rectifica` y el destino como `objetivoX`/`objetivoY` (en Rust se marcha a un punto; a una plaza, a su posición). Lo oyen solo los participantes de la columna: el destino es lo que la niebla oculta a los demás (Niebla §5.4).

## 7. Conectarse y desconectarse

> **Implementado en Rust (2026-12-24, rediseño del 23-12).** La **última conexión** de un héroe es el instante en que salió del mundo (`Presencia.fuera_desde`; mientras está dentro, ahora: `Nucleo::ultima_conexion`), y con ella se cuentan el relevo de cargos, el abandono de la ciudad y las ciudades activas de cada Era. Cada entrada o salida real del mundo pasa por `Nucleo::cambia_presencia`, que arranca o para el temporizador de la medalla y revisa relevos y abandono. Las sesiones de bot cuentan como las de un jugador, también al reemplazarse una por otra, y al arrancar el servidor todo héroe que quedara dentro del mundo se desconecta.

- **`desconectarse { heroeId }`**: si ya está `fuera` o ya tiene `desconectaEn`, no hace nada. Si no: `desconectaEn = ahora + PRESENCIA.retardoDesconexionMs` (150 000 ms = 2 min 30 s) y **se programa el evento de salida a ese instante**. Evento `jugador.se_desconecta`. El héroe sigue en el mundo esos dos minutos y medio, moviéndose como iba (su plan sigue).
- **`conectarse { heroeId }`**:
  - Si **no estaba `fuera`**: si tenía `desconectaEn`, lo **cancela** (sin eventos); si no, nada.
  - Si estaba `fuera`: `volverAlMundo`. Dentro de una plaza o un campamento solo recupera el control. Si salió con su columna, **reaparece en su punto** con una columna personal nueva (`ejercito-{ids.siguiente()}`): `tipo personal`, `estacionado`, `politicaDeUnion rechazar`, `liderId` él, `suministro` = su carro de `fuera`, `escuadronIds` = sus escuadras `contenedor: fuera` (que vuelven a `ejercito`), `faccionId` la de su ciudadanía (o `''`), `origenAsentamientoId` su residencia (o `''`). Evento `jugador.vuelve_al_mundo` atribuido a su residencia.
- **`cerrarSesion { heroeId }`** (decisión del autor del 2026-11-02): la salida **voluntaria**, la que manda el cliente cuando el jugador cierra sesión. Sale del mundo **en el acto**, sin los 2:30 de `desconectarse` y **aunque le persigan** (no hay aplazamiento). Lo que se lleva, quién manda después y dónde reaparece es lo mismo que en la salida de `desconectarse` (en una plaza o un campamento solo pierde el control; con su columna en el mapa se separa con lo suyo y reaparece en su punto). Si combate, la salida queda anotada en el instante de la orden y sale **en cuanto acaba la batalla**. Si tenía una caída pendiente, la sustituye. Ya fuera, se rechaza (`heroe.fuera_del_mundo`). Los 2:30 y el aplazamiento quedan para la **caída** (el socket que se cierra sin esta orden, Proyecciones_Y_Autorizacion §7.1).
- **En un campamento de cerco** desconectarse es como en el mapa: sale del mundo con su columna y su Séquito, y al volver está otra vez dentro si el campamento sigue en pie y le admite; si no, aparece en ese punto del mapa ([`Cerco.md`](Cerco.md) §3.3; decisión del autor, 2026-12-23).
- **Al desconectado no se le echa al mapa** (decisión del autor, 2026-12-23): si la plaza, el pueblo o la avanzada donde estaba se arruina, cambia de dueño, se destruye, la ocupan los rebeldes o le cierra la puerta, sale del mundo con lo que habría sacado al mapa (`si_esta_fuera_sale_del_mundo`) y al volver aparece a la puerta. Pruebas: `si_la_puerta_se_cierra_con_el_visitante_desconectado_no_sale_al_mapa_y_al_volver_aparece_fuera_con_lo_suyo`, `al_caer_la_ciudad_quien_estaba_dentro_desconectado_no_sale_al_mapa_hasta_que_vuelve` y `al_arruinarse_la_plaza_el_visitante_sale_al_mapa_con_su_columna_y_su_carga_sin_perder_nada`.
- **Los mercenarios de su séquito que van en su columna salen con él** y vuelven con él al mismo punto, a la misma columna. Si en la columna solo iban él y los suyos, conserva su política de unión. Los que tiene prestados a otro se quedan. Si a uno le acaba el contrato o la cesión estando fuera, vuelve al mundo en ese momento.
- **Lo que pasó sin él le espera** (2026-12-25): desde que un jugador (no un bot) se desconecta o cierra sesión, el núcleo le guarda los hechos que habría oído dentro: los que le nombran, los de su Facción y los de la plaza donde está. De cada código, los `avisosPorCodigo` (10) últimos. Al volver le llegan en la `Foto` de su ámbito `HEROE` (`eventos`), por orden, y se quedan hasta que vuelve a salir del mundo. Lo público que no le toca queda solo en la Crónica (`quien_vuelve_recibe_lo_que_habria_oido_fuera_y_solo_los_ultimos_de_cada_codigo`).
- **En plena batalla de Unity** los dos comandos **no llevan el candado** de batalla: `desconectarse` se anota (`desconectaEn`) pero el evento de salida no se aplica mientras el héroe combate —sale en cuanto acaba la batalla—, y `conectarse` la anula ([`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md) §5.1).
- **Fuera del mundo no se da ninguna orden**: la autorización rechaza todo menos `conectarse` con el motivo `fuera_del_mundo`.
- **Salir del mundo saca del grupo** (2026-12-16; [`Grupos_Y_Chat.md`](Grupos_Y_Chat.md) §3.6): al aplicarse la salida (el hecho `heroe.sale_del_mundo`: a los 2:30 de la caída, al momento con `cerrarSesion`, o al acabar la batalla si combate) el héroe sale de su grupo con motivo `fuera_del_mundo` (`grupo.sale`, y el mando pasa o el grupo se deshace como siempre) y se borran sus invitaciones (las enviadas y las recibidas) y las solicitudes de entrada que había hecho. Un corte breve de red (volver antes de los 2:30) no saca a nadie; apagar el servidor no desconecta a nadie, así que el grupo sobrevive a un despliegue. Al volver al mundo no vuelve al grupo.
- Quién lo aplica y cuándo: el evento programado ([`Reloj_Y_Eventos.md`](Reloj_Y_Eventos.md) §7). La caída la pide el servidor al cerrarse el socket del jugador (Proyecciones_Y_Autorizacion §7.1); el cliente que cierra sesión manda `cerrarSesion`; un bot, sus propias órdenes.

> **Implementado en Rust (2026-11-02), cerrar sesión.** `Comando::CerrarSesion { heroe }` (207; orden del contrato `cerrar_sesion`, 180, contrato 0.7.0), con la regla pura `militar::presencia::Presencia::cerrar_sesion`: fuera de batalla devuelve `Salida::Sale` y el núcleo aplica `sale_del_mundo` en el instante de la orden (hecho `heroe.sale_del_mundo`); combatiendo (`Nucleo::combate_al_salir`: su columna en batalla o él dentro de una plaza asediada), anota `desconectaEn = ahora`, programa la salida en ese instante (que espera) y emite `heroe.se_desconecta` con `saleEn = ahora`: el fin de la batalla la reintenta como siempre y sale. Al acabar una batalla nadie persigue a la columna (entrar en batalla suelta a sus perseguidores), así que no se aplaza. Una caída pendiente que sustituye deja de valer (sube la generación del héroe). No lleva el candado de batalla. Pruebas en `crates/militar/src/presencia.rs`, `crates/nucleo/tests/encuentros.rs` (`cerrar_sesion_saca_del_mundo_ya_aunque_le_persigan_y_en_batalla_al_acabarla`) y `crates/nucleo/tests/heroes.rs`.

## 8. Fijar la puerta y vetar

- **`fijarPuerta { asentamientoId, heroeId, cerradaA[] }`**: quien puede es el **Gobernador residente** de la plaza o el **Rey** de su Facción (no hace falta que esté presente); es **un único estado** (el último manda). Guarda `puertaCerradaA = grupos únicos`. No expira. Evento `asentamiento.puerta_fijada`.
- **`vetarJugador { asentamientoId, heroeId, vetadoId, vetar }`**: solo el **Gobernador residente**. Añade o quita a `vetadosIds` (ordenado). **A un residente no se le veta** (`PuertaInvalidaError`): eso es el exilio. Evento `asentamiento.veto`.
- La regla que decide quién entra (residente > veto > grupo > propia Facción) está en [`Diplomacia_Facciones.md`](Diplomacia_Facciones.md).
- **Decisión Q1 del autor (2026-10-24):** esta es la puerta del sistema político (por grupos con `aedas`, vetos, por defecto cerrada a neutrales y enemigos) y **cerrar o vetar expulsa** a quien ya no puede entrar, como `FijarAcceso` hoy. *Implementado en Rust (5A, reglas puras):* `politica::puerta`; las órdenes `FijarPuerta` y `VetarJugador` sustituyen a `FijarAcceso` en 5E.

> **Implementado en Rust (2026-10-25, 5E):** `FijarPuerta` (159) y `VetarJugador` (160) en el núcleo, con la autoridad de esta sección (ver [`Diplomacia_Facciones.md`](Diplomacia_Facciones.md) §4.3). La
> puerta de una plaza nueva está **cerrada a neutrales y enemigos** (las notas de «entrar con todo» de arriba hablan del acceso provisional de antes: por defecto, todos menos los enemigos) y la de una
> plaza conquistada vuelve a esa. `FijarAcceso` (117) fue el alias en el núcleo de la puerta por relación de entonces; se retiró en 5H (2026-10-25, 5E-12).

## 9. La convocatoria (ejército en preparación)

Un héroe **dentro** de una plaza o un campamento convoca un ejército; otros de su Facción **que están dentro del mismo lugar** se le unen, cada uno con la tropa y la carga con las que saldría. **Nadie ha salido todavía**: las escuadras siguen en su campamento y el almacén intacto, así que cancelar o separarse no devuelve nada. Espera **sin caducidad**.

### 9.1 Modelo (`estado.convocatorias?`, ausente = `[]`)

```
Convocatoria {
  id: "convocatoria-{n}",  faccionId,  lugar: { tipo: asentamiento|campamento, id },
  liderId,  politicaDeUnion: aceptar | preguntar,                          (nunca «rechazar»)
  integrantes: [ { heroeId, unidoEn, escuadronIds[], carga{} } ],          (el Líder primero)
  peticiones?: [ { heroeId, pedidoEn, expiraEn, escuadronIds[], carga{} } ],
  creadaEn
}
```

`lugarDe(héroe)`: `asentamiento` si `ubicacion = asentamiento`, `campamento` si `mercenarios`, nada en una columna. `integrantesDentro(c, héroes)` = los integrantes que **siguen en el mismo lugar**: quien se fue o se desconectó no sale con los demás. Un héroe va como mucho en una convocatoria (`convocatoriaDe`).

### 9.2 La comprobación de «saldría con eso»

Convocar, unirse, aceptar una petición y cambiar la selección **simulan la salida real** del héroe sobre un estado que se descarta (`exigirQuePuedeSalir` → `salirDelLugar`), por el mismo camino que usará al partir:

| Lugar | Reside en él | No reside |
|---|---|---|
| Plaza | `salirAlMundo` con su selección | `salirDeAsentamiento` (su selección **se ignora**: sale con todo lo que entró, su columna) |
| Campamento | `salirDelCampamento` con su selección | `salirDelCampamento` (sale con su columna; la selección se ignora) |

Si no puede, falla con el motivo concreto: «{héroe} no puede salir con lo elegido: …». Reutilizar la salida garantiza que tropa, Liderazgo, carga y víveres se validen igual que al salir solo.

### 9.3 Los comandos

- **`convocarEjercito { heroeId, escuadronIds, carga, politicaDeUnion }`**: debe estar dentro de un lugar (si no, «se convoca desde dentro de una plaza o de un campamento»), tener Facción, no estar ya en una convocatoria y poder salir con lo elegido. Crea la convocatoria con él de Líder e integrante único. Evento `convocatoria.convocada`.
- **`unirseAConvocatoria { heroeId, convocatoriaId, … }`**: la convocatoria existe; el héroe está en el **mismo lugar** y es de la **misma Facción** (no vacía); no está ya en otra; y puede salir con lo elegido.
  - Política `aceptar`: se une ya (`convocatoria.unido`; quita su petición pendiente si la había). Devuelve `{ unido: true }`.
  - Política `preguntar`: deja una **petición** al Líder que vive `MOVIMIENTO.vidaPeticionUnionSegundos` (10 s); al anotar una nueva se barren las caducadas y la propia anterior. Evento `convocatoria.union_pedida { expiraEn }`; `{ unido: false }`.
- **`responderPeticionDeConvocatoria { heroeId, convocatoriaId, solicitanteId, aceptar }`**: solo el **Líder**; la petición debe existir y **no haber caducado** («el silencio cuenta como un no»). Rechazar la quita y avisa (`convocatoria.union_rechazada`). Aceptar **revalida todo** con la selección de la petición (sigue dentro, misma Facción, puede salir) y lo une (`convocatoria.unido`).
- **`cambiarSeleccionDeConvocatoria { heroeId, escuadronIds, carga }`**: cualquier integrante, también el Líder, cambia **solo la suya**; se valida como al unirse. El orden de `escuadronIds` es el orden con el que su columna sale y combate. Evento `convocatoria.seleccion_cambiada`.
- **`separarseDeConvocatoria`**: un integrante se va; sigue dentro del lugar. El **Líder no se separa: cancela**. Evento `convocatoria.separado`.
- **`cancelarConvocatoria`**: solo el Líder; la convocatoria desaparece y todos siguen dentro con todo en su sitio. Avisa también a quienes tenían una petición. Evento `convocatoria.cancelada`.
- **`partirConvocatoria`**: ver §9.4.

Todos exigen estar en una convocatoria (salvo convocar y unirse). Los eventos llevan `heroesIds` (Líder, protagonista, todos los integrantes y los avisados extra) para que lleguen al canal `heroe/<id>` de cada uno; se atribuyen a la plaza si el lugar es una plaza, a ninguna si es un campamento.

### 9.4 Partir (`partirConvocatoria`)

Solo el **Líder**. `dentro = integrantesDentro`; el **Líder debe ser el primero** de los que siguen dentro («El Líder ya no está dentro del lugar» si no).

```
para cada integrante de `dentro`, en orden:
    salirDelLugar(estado, …, su selección)        ← la salida REAL; si falla, falla TODO (ver abajo)
    anota (heroeId, ejercitoId de su columna)
base = la columna del Líder  →  se convierte en el ejército:
        tipo = ejercito, politicaDeUnion = la de la convocatoria,
        (sin origen: un ejército no vuelve solo a ningún sitio)
para cada otra columna:  unirseEnCampo(ejército, columna con la posición del ejército)   ← todas salen por la misma puerta
        se quita su columna; el héroe pasa a ubicacion = columna del ejército
la convocatoria se elimina
```

**Todo o nada**: si alguien ya no puede salir con lo que eligió, el comando entero se aborta (transacción) y nadie sale; el mensaje dice quién y por qué. Resultado `{ ejercitoId }`, evento `convocatoria.partio { ejercitoId }` más los eventos de cada salida. El ejército nace **quieto en la puerta** y lo dirige su Líder con `marcharA`. Los integrantes que ya no estaban dentro **quedan fuera** y no salen.

**Las caravanas comerciales** (`caravanas`) salen enganchadas en la misma orden, cada una con su carga. Valen las condiciones de `adjuntarCaravana` (comercial, `disponible` o `aparcada` en la plaza del lugar, de la Facción, sin mercenarios dentro; un Líder mercenario necesita la orden de guardarla) y las de `cargarCaravana` (lo que cabe y lo que queda en el almacén tras la carga y los víveres de quienes parten). Si algo se rechaza, no sale nadie. En un campamento no hay ninguna que enganchar (`caravana.fuera_de_la_puerta`).

La convocatoria lleva `capacidad_carga` (los carros de sus integrantes) y, de cada selección, los soldados de cada escuadra (`cantidades`); el ejército propio lleva la tropa de todos sus integrantes (`tropas`).

### 9.5 Quién no puede salir por su cuenta

`sinConvocatoria` envuelve `salirAlMundo`, `salirDeAsentamiento`, `salirDelCampamento`, `movilizarEjercito` y `unirseAEjercito`: si el héroe va en una convocatoria, rechazan con «Estás en un ejército en preparación: sepárate o cancélalo antes de salir por tu cuenta» (`movilizacion.invalida`). `partirConvocatoria` usa los manejadores **sin** envolver. Los demás comandos (`entrarEn*`, `desconectarse`, `fundar`, `guarnecer`) no se envuelven.

### 9.6 Lo que ve cada uno (proyección)

> **Implementado en Rust (2026-10-23, 4H T5).** Los hechos de la convocatoria (`convocatoria.convocada`, `.unido`, `.union_pedida`, `.union_rechazada`, `.seleccion_cambiada`, `.separado`, `.cancelada`, `.peticion_caducada`) los oye **la Facción de la convocatoria** entera y quien está dentro de su plaza, también si se convoca en un campamento (entonces llevan `campamento` en los datos): «a su lugar y su Facción». **La convocatoria como entidad viaja en el ámbito `FACCION`, a la Facción entera, y no en `HEROE`** (solo puede unirse quien es de la Facción; decisión del autor, 2026-10-23). `convocatoria.partio` lo oyen los de la columna que sale y la plaza del lugar.

`convocatoriasDelLugar`: las convocatorias **de la propia Facción del héroe en el mismo lugar**, más la suya aunque ya no esté. Cada una trae sus integrantes dentro (con tropa nombrada, nivel, moral y cantidad, **en el orden elegido**) y las **peticiones vivas** solo para el Líder y para quien las hizo. `soyLider`, `soyIntegrante` y `miConvocatoriaId` se derivan por héroe. Nada sale del lugar.

## 10. Autorización

Todos son `rolesPermitidos: ['jugador']` y exigen `heroeId === actor` (nadie actúa a nombre de otro), salvo `crearHeroe` (el único de un actor sin héroe) y estos:

| Comando | Condición añadida |
|---|---|
| `salirAlMundo` | reside en la plaza y las escuadras elegidas son suyas |
| `fijarPuerta` | Gobernador residente de la plaza **o** Rey de su Facción |
| `vetarJugador` | Gobernador residente de la plaza |
| los de convocatoria | `heroeId === actor` (el resto lo valida el motor) |

Un héroe `fuera` del mundo: solo `conectarse` (§7).

## 11. Parámetros

<!-- parametros:PRESENCIA -->
```json
{
  "retardoDesconexionMs": 150000,
  "topeAplazamientoMs": 300000,
  "avisosPorCodigo": 10
}
```
<!-- /parametros -->

(`MOVIMIENTO.radioPuerta` y `vidaPeticionUnionSegundos` están en el bloque `MOVIMIENTO` de [`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md) §14 (con su valor calibrado); `PUERTA` en [`Diplomacia_Facciones.md`](Diplomacia_Facciones.md).)

## 12. Invariantes

| Invariante | Test que lo vigila |
|---|---|
| `salirAlMundo`: saca con las tropas y la carga que elige, sin tropas también, rechaza carga que no cabe (tope sobre el total), no deja a la plaza sin la comida de su guarnición, no se sale dos veces | `session/__tests__/comandosPresencia.test.ts` |
| `entrarEnAsentamiento`: volver a la residencia deshace la columna (el carro se queda con el héroe); en otra entra con todo; no desde lejos; no en un ejército; quien no está en el mundo no tiene puerta | `comandosPresencia.test.ts`; en Rust, `columnas.rs` y `entrar.rs` |
| Entrar en un pueblo o una avanzada (119-122: rechazos, columna dentro fuera del mapa, víveres, ejército por su Líder, salir con todo), cerrar la puerta que expulsa de la plaza, el pueblo y la avanzada, destruir/ruina/conquista que vacían el lugar, foto `BAN18` y determinismo normal/acelerado/a trozos | `crates/nucleo/tests/{entrar,pueblos,avanzadas}.rs` |
| Entrar con todo (Rust): el visitante entra con su columna entera y come de sus víveres; las caravanas de otro origen entran y salen con el ejército; el residente no vacía el carro al entrar y `vaciarCarro` deja lo que no cabe; el acceso por relación y su herencia a pueblos y avanzadas; defensa de los de dentro (aliado sí, neutral y enemigo no, aliado a la puerta no); salida sin pérdidas al caer el lugar; foto y determinismo | `crates/nucleo/tests/{entrar,combate,batallas,pueblos,avanzadas,heroes}.rs` |
| `salirDeAsentamiento`: devuelve a su columna con lo que llevaba; se rechaza desde la propia residencia | `comandosPresencia.test.ts` |
| `guarnecer` vuelca la tropa, consume el ejército y deja al jugador dentro (con sus caravanas); una columna personal no guarnece | `comandosPresencia.test.ts` |
| `marcharA`: pone en marcha, se rectifica, lo dirige el Líder, sin destino sale quieto, no desde dentro de una plaza, no por mar | `comandosPresencia.test.ts` |
| La puerta la controlan Gobernador y Rey; por defecto deja entrar a los suyos; el veto pesa más que el grupo y se levanta con el mismo comando; un residente entra aunque esté cerrada y no se le veta | `comandosPresencia.test.ts`, `engine/__tests__/puerta.test.ts` |
| Campamentos: sale con tropa y carga, al volver se deshace (el carro se queda con el héroe y `vaciarCarro` lo pasa al almacén); otro campamento: entra con todo; lejos no se entra | `session/__tests__/entrarSalirCampamento.test.ts` |
| Desconectarse: dentro de la plaza no se mueve nada; en campo se lleva tropa y carro; se aplaza si le persiguen hasta el tope; el Líder cede el mando al conectado más antiguo; volver antes de 2:30 cancela | `session/__tests__/presenciaEnElMundo.test.ts` |
| Convocatoria en plaza: convocar no saca a nadie; parten como un ejército quieto; el Líder lo dirige; cancelar no mueve nada; separarse; política `preguntar`; no se sale por su cuenta ni se une a dos; no se convoca con carga que no podría salir; quien salió queda fuera al partir | `session/__tests__/convocatoria.test.ts` |
| Convocatoria en campamento; cambiar la selección (cada uno la suya, el orden es el de salida); la proyección; los avisos nombran a todos | `convocatoria.test.ts` |
| Ubicación: la grabada de exploración personal solo a quien está en columna sin bandera | `engine/__tests__/ubicacion.test.ts` |

**Sin test propio:** `ubicacionDeducida` y `estaEnAsentamiento` fuera de las pruebas de presencia, la caducidad de una petición de convocatoria, el reintento de `partirConvocatoria` cuando un integrante se queda sin Liderazgo, y la foto del interior al salir.

## 13. Casos límite y decisiones que parecen raras

- **Una convocatoria no caduca ni se limpia sola**: si su Líder se desconecta, desaparece de la plaza o es expulsado, sigue ahí hasta que él la cancele. Cancelar no mira el lugar: el Líder puede hacerlo desde donde esté, siempre que no esté `fuera` del mundo (entonces nadie puede, y la convocatoria espera a que vuelva).
- **Partir exige que el Líder siga dentro**; los demás pueden haberse ido (se quedan fuera) pero el Líder no.
- **Contrato 05, decisiones del autor del 2026-10-23** (se quedan como estaban): `movilizar_ejercito` (`CrearEjercito` de jugador) **rechaza** un `objetivo` (`objetivo.no_soportado`): el ejército sale sin destino y luego se le da `marchar_a`; `unirse_a_ejercito` no trae carga: el héroe se une sin sacarla de su plaza; `cancelar_obra` sobre la obra de un **pueblo** se rechaza (`objetivo.no_soportado`): esa obra se cancela con `destruir_pueblo`.
- **La selección de un visitante se ignora al partir**: un no residente sale con su columna, la que trajo, elija lo que elija; si no trajo ninguna y elige tropa o carga, `salida.solo_de_tu_residencia` (en Rust; ya no hay `columna.no_aparcada`).
- ~~Entrar a tu residencia con carga que no cabe pierde lo que desborda la capacidad del almacén de la plaza~~ (TypeScript): **corregido el 2026-10-22**, el carro entra con el héroe y no se vuelca solo; no se pierde nada al entrar.
- **El almacén personal se llena en orden de recurso del carro** (`vaciarCarro`), no por prioridad: el último que no cabe es el que se queda en el carro.
- **`salirDeAsentamiento` no comprueba el lugar**: basta tener columna y no residir en esa plaza; es inocuo (la ubicación pasa a su columna) pero no valida que estuviera dentro.
- **El ejército entra por `guarnecer` a toda plaza que le abra la puerta** (antes solo a plazas propias); se desarma y cada héroe entra como lo haría solo. Una personal entra por `entrarEnAsentamiento`.
- **Desconectado no es ausente**: dentro de una plaza se queda donde está, defiende la guarnición y no él en persona (Combate §3.2); en el mapa o en un campamento de cerco, sale con su columna y no se le puede cazar.
- **`vetarJugador` solo lo hace el Gobernador, `fijarPuerta` también el Rey**: el Rey puede cerrar grupos pero no vetar a un jugador concreto.

## 14. Divergencias

Ninguna abierta.

## Decisiones del autor del 2026-10-27 (paridad con TypeScript)

Confirmadas por el autor al repasar las dudas de la paridad (plan «Paridad con TypeScript: plan de tandas», D1-D16): describen lo que ya hace el motor y pasan a ser la regla.

- **D10:** quien está dentro de la propia plaza cuando esta es conquistada **sale siempre**; la regla de «solo salen los que ya no podrían entrar» es para sus pueblos y avanzadas.
- **D13:** un residente que sale con tropa de su loadout durante un asedio deja el asedio sin ella y **no vuelve a entrar hasta que acabe** (la plaza asediada rechaza `EntrarEnAsentamiento`); la guarnición con dueño, reservada por la batalla, no se puede llevar. **Excepción (2026-12-22):** mientras dura la convocatoria del asalto de un cerco sí se puede entrar en la plaza y en el campamento ([`Cerco.md`](Cerco.md)).
- **D16:** un residente que entra con caravanas adjuntas conserva su columna dentro (quieta, sin tropa) y sus participantes comen de sus víveres a ritmo de acampada, como un visitante, hasta que sale o suelta las caravanas.
- Descartado como recorte (el autor, 2026-10-27): `salirDeAsentamiento` exige estar dentro de esa plaza (`heroe.no_esta_en_la_plaza`), más estricto que el TypeScript, que solo miraba la residencia; y partir con una convocatoria falla entero si la columna de un visitante no puede fundirse con la del Líder (otra Facción, formación o un ejército con caravanas).
- Descartado como recorte (el autor, 2026-10-27): `reclutarTropa` pide estar dentro de la plaza, como en el TypeScript; un ciudadano que no reside allí solo repone. Desde el 2026-11-10 (decisión del autor) un ciudadano que no reside recluta también escuadras nuevas, que se van a la columna con la que entró, salvo que la plaza lo cierre a los ciudadanos (Heroe_Y_Tropa §11.1).
- Descartado como recorte (el autor, 2026-10-27): en un pueblo extractor o una avanzada se entra siempre de visita (nadie reside allí), el ejército por su Líder, con la regla de relación y el acceso de la plaza madre.
- Descartado como recorte (el autor, 2026-10-27): la guarnición de serie de una avanzada la elige el Gobernador entre las tropas que la madre puede reclutar en ese momento (no se revisa si después pierde alguna) y el núcleo guarda una elección por escalón; la guarnición de jugadores es solo de residentes de la madre, desde su columna a la puerta, con el cupo por héroe y por avanzada del canon.

## Catálogo de eventos

Los códigos de los hechos de dominio de este documento (4H T5, 2026-10-23; contrato 05 §8). La prueba `crates/nucleo/tests/catalogo.rs` lee el bloque de cada documento de `Docs/Mechanics` y exige que todo código que emite el núcleo esté en alguno, y que los que el núcleo aún no emite figuren como paridad pendiente en `Docs/Mecanicas a desarrollar.md`. El núcleo los emite todos.

<!-- eventos -->
```json
[
  "asentamiento.puerta_fijada", "convocatoria.cancelada", "convocatoria.convocada", "convocatoria.partio", "convocatoria.peticion_caducada", "convocatoria.seleccion_cambiada",
  "convocatoria.separado", "convocatoria.unido", "convocatoria.union_pedida", "convocatoria.union_rechazada", "ejercito.entra_en_avanzada", "ejercito.entra_en_campamento",
  "ejercito.entra_en_pueblo", "ejercito.guarnece", "heroe.desalojado", "heroe.expulsado", "heroe.vacia_el_carro", "heroe.vuelta_a_base", "jugador.entra_en_asentamiento",
  "jugador.entra_en_avanzada", "jugador.entra_en_campamento", "jugador.entra_en_pueblo", "jugador.marcha_fijada", "jugador.sale_al_mundo", "jugador.sale_de_asentamiento",
  "jugador.sale_de_avanzada", "jugador.sale_de_campamento", "jugador.sale_de_pueblo"
]
```
<!-- /eventos -->

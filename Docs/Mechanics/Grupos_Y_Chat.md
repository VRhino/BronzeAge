# Grupos, amigos y chat

> **Implementado en Rust (2026-12-16).** Diseño cerrado con el autor el 2026-12-16 (tres rondas de preguntas en el hilo «Diseñar grupos y chat por canales»; entrada 93 de [`Mecanicas a desarrollar.md`](../Mecanicas%20a%20desarrollar.md), que solo conserva lo que queda fuera del motor). El grupo está en `crates/nucleo/src/grupos.rs` (estado y foto) y `crates/nucleo/src/nucleo/grupos.rs` (órdenes y reglas); los amigos y bloqueados, en `crates/nucleo/src/social.rs` y `crates/nucleo/src/nucleo/social.rs`; lo que ve cada uno, en `crates/nucleo/src/proyeccion/propios.rs`; el padrón del chat, en `crates/nucleo/src/sesiones/ambitos.rs`; y la centralita del chat, en `crates/servidor/src/centralita.rs`. Contrato 0.76.0, foto `BAN90` (partida nueva, sin migraciones), `nucleo` 0.118.0, `servidor` 0.11.0 y `servicio` 0.15.0. Ampliado el mismo día (decisión del autor): el canal `PLAZA` también dentro de un campamento, un pueblo o una avanzada, y los mercenarios de cada miembro en la ficha del grupo; contrato 0.77.0, `nucleo` 0.119.0 y `servidor` 0.12.0, sin partida nueva.
>
> Lo que el grupo cambia en otros sistemas está en su documento: la visión en [`Niebla_De_Guerra.md`](Niebla_De_Guerra.md) §5.2, los bandos en [`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md) §7.1, el ataque y la experiencia en [`Combate.md`](Combate.md) §4.3 y §5, y salir del mundo en [`Presencia_Y_Convocatoria.md`](Presencia_Y_Convocatoria.md).

## 1. Qué es

Tres piezas sociales, de naturaleza distinta:

| Pieza | Dónde vive | Por qué |
|---|---|---|
| **Grupo** | núcleo: estado, órdenes, hechos y la entidad `Grupo` | cambia la partida: batallas, visión y experiencia |
| **Amigos y bloqueados** | núcleo, con el héroe | se guardan entre sesiones y viajan en la foto |
| **Chat** | servidor, en una **centralita** aparte del núcleo | no es estado del mundo: no se guarda, ni va al registro, ni a las réplicas, ni a la foto |

Solo los **héroes de jugador** tienen todo esto, tengan Facción o no. Un bot (`CLIENTE_BOT`, o un héroe cuyo controlador no es humano), el héroe sintético de la administración y un mercenario del motor no pueden ser invitados, ni amigos, ni bloqueados, ni hablar (`es_de_jugador`, `crates/nucleo/src/sesiones/ambitos.rs` y `nucleo/grupos.rs`). Es una regla **del diseño** (decisión del autor) que los bots queden fuera de todo esto.

**«Conectado»** para el grupo es estar **en el mundo** (`!presencia.fuera`); para el chat, los privados y la lista de amigos es **tener una sesión de héroe abierta**, y lo sabe la centralita (decisión de implantación: los dos significados coinciden casi siempre, pero no son el mismo dato).

## 2. Parámetros

Las cifras del núcleo viven en tres bloques de este documento, que el código lee con `include_str!` (`crates/nucleo/src/grupos.rs` y `social.rs`): `GRUPO` (el máximo de miembros, lo que viven una invitación y una solicitud, y el bono de experiencia fijo por estar en un grupo, en milésimas), la lista de los hechos del grupo y `SOCIAL` (los topes de amigos, bloqueados y solicitudes). Los límites del chat **no** están en un bloque: son del servidor y los pone el servicio al arrancar (§6.4).

<!-- parametros:GRUPO -->
```json
{
  "maximo": 5,
  "invitacionSegundos": 60,
  "bonoExperiencia": 100
}
```
<!-- /parametros -->

<!-- eventos -->
```json
["grupo.creado", "grupo.invitado", "grupo.solicitado", "grupo.entra", "grupo.sale", "grupo.mando", "grupo.deshecho"]
```
<!-- /eventos -->

<!-- parametros:SOCIAL -->
```json
{
  "maxAmigos": 100,
  "maxBloqueados": 100,
  "maxSolicitudes": 100
}
```
<!-- /parametros -->

## 3. El grupo

### 3.1 Qué es

- De **2 a 5 héroes** (`GRUPO.maximo`). Un héroe está como mucho en un grupo. Un grupo de uno no existe: se deshace.
- **No mira Facciones**: pueden juntarse héroes sin Facción, de Facciones distintas y de Facciones en guerra.
- Tiene un **jefe**. Solo él invita (cuando ya hay grupo), contesta las solicitudes, expulsa y pasa el mando. Los miembros van **en orden de entrada**; el orden decide quién hereda el mando.
- Su id es `grupo-N` (`Nucleo::nuevo_id`, como los demás ids del núcleo).

Todas las órdenes del grupo las da **el héroe de la cuenta** (`CuentaDelHeroe`): ha de estar en el mundo (`heroe.fuera_del_mundo`) y, como el resto de las órdenes del héroe, lleva el candado de batalla (`batalla.bloqueado`): **quien combate no da órdenes de grupo**. Un bot que las diera se rechaza con `grupo.es_bot`.

### 3.2 Invitar

`invitar_a_grupo { nombre }`. Comprobaciones, en este orden:

1. Si quien invita ya tiene grupo, ha de ser el **jefe** (`grupo.no_eres_jefe`) y el grupo no puede estar lleno (`grupo.lleno`). **Si no tiene grupo, puede invitar cualquiera**: el grupo no existe todavía y nace cuando el invitado acepta (§3.5).
2. El invitado se busca **por nombre**, sin distinguir mayúsculas (`militar.heroe_por_nombre`). Si no existe, `grupo.no_conectado`; si es un bot o no es de un jugador, `grupo.es_bot`; si no está en el mundo, `grupo.no_conectado`; y si hay un **bloqueo** entre los dos en cualquier sentido (`Nucleo::bloquea`), también `grupo.no_conectado`. Es **el mismo código y el mismo texto** («ese héroe no está conectado») en los tres casos, para que nadie sepa quién bloqueó a quién ni si el otro existe; `grupo.es_bot` lleva el suyo («los bots no entran en grupos»).
3. Invitarse a uno mismo, o a quien ya está en un grupo, es `grupo.ya_en_grupo`.

La invitación vive `GRUPO.invitacionSegundos` (60 s). Si ya había una viva del mismo invitador al mismo invitado, la sustituye. Sin grupo propio, la invitación **reserva el id** `grupo-N` que tendrá el grupo, y todas sus otras invitaciones vivas llevan el mismo, de modo que aceptar cualquiera crea el mismo grupo. Al invitado le llega en `Heroe.invitaciones_grupo` (§7) y al invitador y al invitado, el hecho `grupo.invitado`.

### 3.3 Responder una invitación y pedir entrar

`responder_invitacion_grupo { grupo_id, si }`. La invitación ha de existir y no haber vencido: si no, `grupo.invitacion_caducada`. Rechazarla la borra. Aceptarla exige, en este orden: no estar ya en un grupo (`grupo.ya_en_grupo`), que el grupo no esté lleno (`grupo.lleno`) y, si el grupo aún no existe, que quien invitó **siga sin grupo** (si entró en otro mientras tanto, `grupo.invitacion_caducada`). Y que entrar no deje frente a frente a dos del grupo resultante en una batalla viva (`grupo.companero_enfrente`, §4.1). Al aceptar, si el grupo no existía nace con quien invitó de jefe (`grupo.creado`) y entra el invitado (`grupo.entra`); todo lo que el entrante tuviera pendiente (invitaciones recibidas, solicitudes enviadas) deja de valer.

`pedir_entrar_en_grupo { nombre }`. Un héroe **sin grupo** pide entrar en el de otro **por el nombre de cualquier miembro** (no hace falta saber quién es el jefe). Rechazos: `grupo.ya_en_grupo` si ya tiene grupo; los de la búsqueda por nombre de §3.2; `grupo.no_en_grupo` si ese héroe no está en un grupo; `grupo.lleno`; y `grupo.no_conectado` si **el jefe** y él están bloqueados, porque es el jefe quien contesta. La solicitud vive también 60 s y sustituye a la anterior del mismo héroe al mismo grupo (`grupo.solicitado`, que oyen el solicitante y el jefe).

`responder_solicitud_grupo { heroe_id, si }`. Solo el jefe (`grupo.no_eres_jefe`; sin grupo, `grupo.no_en_grupo`). La solicitud ha de existir y vivir (`grupo.invitacion_caducada`). Aceptar exige que el solicitante siga sin grupo (`grupo.ya_en_grupo`), que haya sitio (`grupo.lleno`) y que no haya enfrentados (§4.1).

### 3.4 Salir, expulsar y pasar el mando

- `salir_del_grupo`: cuando quiera (`grupo.no_en_grupo` si no está en uno).
- `expulsar_del_grupo { heroe_id }` y `pasar_mando_del_grupo { heroe_id }`: solo el jefe, y a **otro miembro** de su grupo (`grupo.no_eres_jefe`, y `grupo.no_en_grupo` si no es otro miembro suyo). Pasar el mando al que ya lo tiene no es posible por la misma razón.
- **Si el jefe sale**, por su pie, expulsado o al salir del mundo, el mando pasa **al primero de los miembros que quedan** (el que más tiempo lleva en el grupo): `grupo.mando`.
- **Con menos de dos miembros el grupo se deshace** (`grupo.deshecho`, que oye el que queda): se borran el grupo, sus invitaciones y sus solicitudes.
- Quien sale, sea cual sea el motivo, **retira sus invitaciones enviadas**: dejan de valer aunque no hayan vencido.

### 3.5 Caducidad perezosa

Una invitación o una solicitud **no tienen evento programado**: valen mientras `vence > t`, y quien las contesta o las proyecta mira `vence`. Las vencidas se quedan en el estado hasta que la **siguiente orden de grupo aceptada** las poda (y toca a quien las veía, para que la proyección las quite); una orden **rechazada no puede mutar el estado**, así que no poda. La proyección oculta siempre las vencidas, y contestarlas es `grupo.invitacion_caducada`. Es el mismo criterio perezoso que el resto de caducidades sin coste ([`Reloj_Y_Eventos.md`](Reloj_Y_Eventos.md)).

### 3.6 Salir del mundo es salir del grupo

El hecho `heroe.sale_del_mundo` (a los 2:30 de la caída, o al momento con «Cerrar sesión»; si combate, al acabar la batalla: [`Presencia_Y_Convocatoria.md`](Presencia_Y_Convocatoria.md)) saca al héroe del grupo con motivo `fuera_del_mundo`, retira sus invitaciones (las enviadas y las recibidas) y borra las solicitudes de entrada que había hecho. Un corte breve de red no saca a nadie, y apagar el servidor no desconecta a nadie: el grupo, con sus invitaciones y solicitudes, **viaja en la foto** y sobrevive a un despliegue.

### 3.7 Órdenes

| Orden del contrato | Comando | Código | Orden | Parámetros |
|---|---|---|---|---|
| `invitar_a_grupo` | `InvitarAGrupo` | 206/66 | 258 | `nombre` |
| `responder_invitacion_grupo` | `ResponderInvitacionGrupo` | 206/67 | 259 | `grupo_id`, `si` |
| `pedir_entrar_en_grupo` | `PedirEntrarEnGrupo` | 206/68 | 260 | `nombre` (de un miembro) |
| `responder_solicitud_grupo` | `ResponderSolicitudGrupo` | 206/69 | 261 | `heroe_id`, `si` |
| `salir_del_grupo` | `SalirDelGrupo` | 206/70 | 262 | — |
| `expulsar_del_grupo` | `ExpulsarDelGrupo` | 206/71 | 263 | `heroe_id` |
| `pasar_mando_del_grupo` | `PasarMandoDelGrupo` | 206/72 | 264 | `heroe_id` |

Todas por el código extendido 206 (el byte de código se acabó, [`Comandos_Parametros.md`](Comandos_Parametros.md)). Quién las da, en [`Proyecciones_Y_Autorizacion.md`](Proyecciones_Y_Autorizacion.md) §5.1.

### 3.8 Rechazos y hechos del grupo

Los rechazos, con su constante y su texto, están en [`07_Catalogo_de_Rechazos.md`](../Coordinacion/07_Catalogo_de_Rechazos.md): `grupo.lleno`, `grupo.ya_en_grupo`, `grupo.no_eres_jefe`, `grupo.no_conectado`, `grupo.es_bot`, `grupo.invitacion_caducada`, `grupo.no_en_grupo`, `grupo.companero` y `grupo.companero_enfrente`.

**Hechos** (el bloque de arriba; en `datos` van los ids como en el resto del núcleo): `grupo.creado` (lo oye quien invitó), `grupo.invitado` (invitador e invitado), `grupo.solicitado` (solicitante y jefe), `grupo.entra`, `grupo.sale` y `grupo.mando` (los miembros), `grupo.deshecho` (los que quedaban). Datos: `grupo` y `heroe` en todos menos `grupo.deshecho` (solo `grupo`); `de` y `vence` en `grupo.invitado`, `vence` en `grupo.solicitado`; `grupo.sale` lleva además el valor `motivo`: `propio`, `expulsado` o `fuera_del_mundo`. Un `grupo.sale` lo oyen también los miembros que se quedan y el que sale.

## 4. Lo que da el grupo en el juego

### 4.1 Batallas

Cada uno entra en las batallas con **las reglas de siempre** de su Facción ([`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md) §7.1): el grupo no abre bandos nuevos. Lo que cambia:

- **No se atacan entre ellos** (`grupo.companero`). No se abre un ataque contra una columna donde va un compañero del grupo (cualquier héroe en `participantes`, aunque esté herido), ni contra una caravana cuya escolta o cuyos mercenarios a bordo son de un compañero. Se comprueba antes de `comprobar_agresion`. Quedan fuera el asedio, el pueblo, la avanzada y el campamento: **un asedio a una plaza donde hay dentro un compañero sí se abre** (él no combate hasta que se une) (con batallas en Unity; **con números** el compañero que está dentro, residente o visitante de la Facción o aliado, defiende de oficio y el grupo no lo impide: `defensa_de_plaza`).
- **Nunca en bandos contrarios** (`grupo.companero_enfrente`, «tu compañero de grupo está en el otro bando»). Unirse a una batalla, con el lado ya resuelto y la elegibilidad comprobada, se rechaza si un compañero ya está en ella en el bando contrario (quien salió no cuenta). Y aceptar una invitación o una solicitud se rechaza si el grupo resultante tendría a dos enfrentados en una batalla viva; en la práctica solo se alcanza por la solicitud, porque quien combate no puede dar órdenes de grupo.

### 4.2 Experiencia

Estar en un grupo da **+10 % de experiencia de combate, fijo**, sean dos o cinco y peleen juntos o no (`GRUPO.bonoExperiencia`, 100 milésimas; decisión del autor del 2026-12-16, que no quiso un +40 % con los cinco), al héroe y a **sus escuadras**. Cuenta el grupo **del momento de aplicar el resultado**. Vale con Unity (`aplicar_resultado`) y con números (`experiencia_de_bando`, también contra rebeldes, levantamiento y bandidos). Se aplica **antes** del bono de Ejército permanente y los dos **se multiplican** ([`Combate.md`](Combate.md) §4.3). Una escolta cedida o una guarnición sin héroe, sin bono.

### 4.3 Visión

Las columnas donde **va dentro** un compañero se suman a tus ojos para lo **visible ahora** ([`Niebla_De_Guerra.md`](Niebla_De_Guerra.md) §5.2). Solo columnas, ni plazas ni lo de su Facción; la columna del compañero se ve como cualquier columna ajena. Esos ojos **no exploran, no dejan fichas ni informes y no olvidan**. El ámbito sigue siendo `VISTA:f-N` o `VISTA:heroe-N`: entrar o salir del grupo manda `Revocado` y una `Foto` nueva de ese ámbito.

### 4.4 Lo que no cambia

**Misiones**: sin cambios, hoy ya cuenta la batalla para cada héroe que combatió en ella ([`Misiones.md`](Misiones.md)). **Marchar**: cada uno decide si va con su columna o junto a otro en un ejército, con las reglas actuales.

## 5. Amigos y bloqueados

Con el héroe, en el núcleo (`Nucleo.estado.social`, héroe → `Relaciones`): amigos, solicitudes recibidas, solicitudes enviadas y bloqueados. Viajan en la foto. El héroe sin ninguna relación no ocupa sitio. Cinco órdenes del héroe de la cuenta, **aunque esté fuera del mundo** y **sin candado de batalla** (`CuentaDelHeroeAunqueFuera`).

| Orden del contrato | Comando | Código | Orden | Parámetros |
|---|---|---|---|---|
| `pedir_amistad` | `PedirAmistad` | 206/73 | 265 | `nombre` |
| `responder_amistad` | `ResponderAmistad` | 206/74 | 266 | `heroe_id`, `si` |
| `quitar_amistad` | `QuitarAmistad` | 206/75 | 267 | `heroe_id` |
| `bloquear` | `Bloquear` | 206/76 | 268 | `nombre` |
| `desbloquear` | `Desbloquear` | 206/77 | 269 | `heroe_id` |

- **Amistad mutua**: se pide por nombre y el otro acepta; cualquiera de los dos la rompe. Tope de `SOCIAL.maxAmigos` amigos, que se mira **en los dos** al hacerse amigos (`social.tope_amigos`). Si los dos se piden, queda hecha sin más.
- **Solicitudes**: hasta `SOCIAL.maxSolicitudes` **enviadas** (con rechazo, `social.tope_solicitudes`); las **recibidas** tienen el mismo tope pero, si la bandeja del otro está llena, la solicitud no le llega y **no se avisa**. `quitar_amistad` deshace la amistad y **retira también tu solicitud enviada**; sin nada que quitar, no cambia nada.
- **Bloquear** (tope `SOCIAL.maxBloqueados`, `social.tope_bloqueados`) corta **solo lo social y el grupo**: no ves nada suyo en ningún canal del chat, no te manda privados, no te pide amistad, no te invita ni pide entrar en tu grupo. **Rompe la amistad y quita las solicitudes en los dos sentidos.** **No toca el juego**: os seguís viendo en el mapa y podéis cruzaros en una batalla. Bloquear a quien ya bloqueaste no cambia nada; desbloquear a quien no lo estaba, tampoco. El bloqueo vale **en los dos sentidos** para el grupo (`Nucleo::bloquea`) y para el chat (la centralita lo mira en las fichas del padrón, `bloqueados`).
- **Quien te bloqueó no lo notas**: pedirle amistad se acepta como cualquier solicitud, queda **solo en tus enviadas** y a él no le llega. Quien pide amistad a un bloqueado **por él mismo** recibe `social.bloqueado` («desbloquéalo antes»).
- Rechazos de forma: `social.heroe_desconocido`, `social.es_bot` (un bot, un héroe sintético o del motor, a quien da la orden o a quien va dirigida; también bloquear a un bot), `social.uno_mismo`, `social.ya_amigos`, `social.sin_solicitud`. Ver el catálogo.
- **Sin hechos**: lo que cambia llega por el `Heroe` propio de cada uno (se toca el héroe).

## 6. El chat

### 6.1 Canales

| Canal (`CanalChat`) | Quién lo oye y escribe | Cuándo lo tienes |
|---|---|---|
| `REGION` | los héroes en la misma región del mapa (las 16 del mundo, capa `region`) | en el mapa, fuera de plaza y de batalla; al cambiar de región cambias de canal solo |
| `PLAZA` | los héroes **dentro** de ese sitio: una plaza, un campamento de mercenarios, un pueblo o una avanzada (cada uno el suyo) | dentro de uno de ellos, en vez de región (decisión del autor 2026-12-16: antes solo la plaza) |
| `FACCION` | los ciudadanos de tu Facción | siempre, si tienes Facción |
| `GRUPO` | los miembros de tu grupo | siempre, si estás en un grupo |
| `PRIVADO` | un héroe por su nombre (su id) | siempre; si no tiene sesión abierta o hay un bloqueo, `chat.no_conectado` y no se manda nada |
| `BATALLA` | los combatientes de los dos bandos | mientras combates, en vez de región y plaza |
| `BANDO` | los combatientes de tu bando | mientras combates |

No hay espectadores dentro de una batalla, así que batalla y bando son solo de quien combate. **El que habla oye su propio mensaje** (en un privado, con `destino_heroe_id` para el eco). Cada mensaje llega a quien comparte el canal **salvo si hay un bloqueo entre los dos en cualquier sentido**.

### 6.2 La centralita

Una tarea tokio propia del crate `servidor` (`centralita.rs`), **al lado de las sesiones y aparte del motor**: nunca espera al núcleo ni el núcleo a ella. `Centralita` es clonable; `Config.centralita: Option<Centralita>` (sin ella, `Hablar` y `PedirFicha` se ignoran). La crea el `servicio` y la pasa también al actor del núcleo (`lanzar_con_red`, quinto parámetro). **Nada se guarda**: el texto se reparte por los sockets en el acto y se suelta; no va a disco, ni a trazas (el desglose del tráfico cuenta cuatro tipos de mensaje nuevos, sin texto), ni a la foto. Entrega con `try_send` por un `WeakSender`: si el canal de una sesión está lleno, **ese mensaje se pierde** para ella.

Solo hablan y oyen las sesiones `CLIENTE_UNITY` con ficha en el padrón. Un bot o una sesión de administración que hable recibe `chat.sin_canal` y no recibe nada.

### 6.3 El padrón

La centralita reparte con un **padrón**: la `FichaDeChat` de cada sesión de héroe (héroe, nombre, nivel, Facción, lugar, grupo, amigos y bloqueados; **sin texto**). La compone el núcleo (`ficha_de_chat`, `sesiones/ambitos.rs`) y el repartidor la manda al conectar y **tras cada tanda** de `distribuir`, solo si cambia; `None` al irse. El **lugar** es, por este orden: `Batalla { batalla, lado }` si combate (aunque esté dentro de una plaza; lado 0 atacante, 1 defensor); `Dentro(Sitio)` si está dentro de una plaza, un campamento de mercenarios, un pueblo o una avanzada (`Sitio::Plaza`, `Campamento`, `Pueblo` o `Avanzada`, con su id: el canal `PLAZA` es de cada sitio); si no, `Region` de la casilla de su posición. Sin mundo, región 255 (atajo). La región de una columna en marcha llega con la tanda, **hasta 500 ms tarde**.

### 6.4 Límites y rechazos

Los valores del juego los pone `servicio` en `LimitesChat` (`Centralita::arrancar`), no un bloque de este documento (decisión de implantación):

- **200 caracteres** (caracteres, no bytes), texto llano **en una línea**, con los espacios de los extremos recortados.
- **Un mensaje cada 2 s con ráfaga de 5** por héroe (0,5 por segundo); la **región, aparte: uno cada 5 s, ráfaga de 1**. Los cubos son **por héroe y sobreviven a reconectar**. Los mensajes llegan al instante: el límite es solo cuántos manda uno.
- **Antes de la centralita**, cada sesión deja pasar como mucho **20 de golpe y 10 por segundo** entre `Hablar` y `PedirFicha` (constantes de `servidor::sesion`); lo que pase de ahí **se tira sin contestar**. No es una regla del chat (va muy por encima de la de arriba): solo impide que alguien llene la cola de la centralita.

Rechazos (no son de órdenes ni gastan su tope: van por su propio mensaje, `ChatRechazado`), en el orden en que se comprueban: `chat.sin_canal` (no estás en ese canal ahora, o no eres un héroe de Unity con ficha), `chat.texto_invalido` (vacío o con varias líneas), `chat.demasiado_largo`, `chat.no_conectado` (privado o ficha a quien no tiene sesión abierta o te bloqueó o bloqueaste, con el mismo texto) y `chat.demasiado_rapido`. **Un rechazo por canal, texto o destino no gasta ficha del cubo.**

### 6.5 El contrato de sesión

No son órdenes ni cuentan en el tope de órdenes pendientes ni en el ritmo de órdenes ([`05_Contrato_de_Sesion.md`](../Coordinacion/05_Contrato_de_Sesion.md)): `MensajeDeCliente` 7 `Hablar { canal, destino_heroe_id, texto }` y 8 `PedirFicha { heroe_id }`; `MensajeDeServidor` 13 `Dicho { canal, autor_heroe_id, autor_nombre, texto, hora_ms, destino_heroe_id }` (`hora_ms` es la hora de pared del servidor), 14 `ChatRechazado { codigo, mensaje }`, 15 `FichaDeHeroe { heroe_id, nombre, nivel, faccion_nombre, clase }` (`faccion_nombre`, vacío si no tiene Facción; `clase`, la de su arma, solo si es amigo de quien la pide y si no vacía, 2026-12-24) y 16 `AmigosConectados { conectados, desconectados }`.

**Amigos conectados**: la manda la centralita, no el núcleo, a quien tiene a ese héroe entre sus amigos (`ficha.amigos`). Al entrar llega la lista entera en `conectados`; después, solo los cambios. Varias sesiones del mismo héroe cuentan como una.

## 7. Qué ve cada uno

**No hay ámbito `GRUPO`** (decisión de implantación sobre el diseño, que lo pedía): el grupo es una entidad `Grupo` (`TipoEntidad` `GRUPO` = **37**: el 35 está reservado) que viaja en el ámbito `HEROE` de cada miembro, con el mecanismo de pertenencias de siempre (`CambioVersion.pertenencias`, `proyeccion::audiencia`). Cada miembro la recibe, y deja de recibirla al salir.

- `Heroe.grupo_id` (55) e `invitaciones_grupo` (56, `InvitacionGrupo { grupo_id, de_heroe_id, de_nombre, vence_en_ms }`; las vencidas no salen), **solo en el héroe propio** y en `ADMIN`.
- `Grupo { id, version, jefe_id, miembros, solicitudes }`: los miembros **en orden de entrada**, cada uno con `heroe_id`, `nombre`, `nivel`, `faccion_id` y `faccion_nombre` (ausentes sin Facción), `plaza_id` si está dentro de una plaza y `batalla_id` si combate (sin ninguno de los dos, está en el mapa; la región no se manda: atajo), `clase` (2026-12-24, la de su arma) y `mercenarios` (2026-12-16): los que manda, su Séquito en su orden de prioridad, cada uno con `heroe_id`, `nombre`, `nivel` y `rango` (1 a 5; 0 sin ficha), para la tira del grupo. Un cambio de uno de ellos vuelve a mandar el grupo (`tocar_comandantes` toca al comandante y `tocar_grupos` a su grupo). Las `solicitudes` (`heroe_id`, `nombre`, `nivel`, `vence_en_ms`) **solo las ve el jefe**.
- El grupo se toca **cada vez que se toca el héroe de un miembro** (`tocar_grupos`; atajo: busca el grupo recorriendo los grupos).
- `Heroe.amigos` (57), `solicitudes_amistad_recibidas` (58), `solicitudes_amistad_enviadas` (59) y `bloqueados` (60): ids `heroe-N`, con el nombre en `nombres_heroes`, **solo en el héroe propio** y en `ADMIN`, nunca en el público.
- El chat **no es un ámbito**: viaja por la centralita (§6), fuera de las versiones y de la reanudación. La administración ve los grupos en `ADMIN`; el chat, no.

## 8. Casos límite y decisiones que parecen raras

- **El grupo nace al aceptar** (decisión del autor): quien invita sin grupo no es jefe de nada hasta que alguien acepta, y por eso la invitación reserva el id. Si al aceptar quien invitó está ya en otro grupo, la invitación se da por caducada.
- **Bloqueo y «no conectado» dicen lo mismo** (decisión del autor): nadie sabe si el otro le bloqueó, no existe o está fuera. También en el chat privado y en la ficha.
- **Pedir amistad a quien te bloqueó se acepta y no llega** (decisión del autor: él no sabe que le han bloqueado). Quien tiene la bandeja llena tampoco la recibe, sin aviso.
- **El nombre «Héroe N» no se encuentra** (atajo): se busca el nombre que el jugador eligió al crearse, y el héroe sin nombre elegido no se puede invitar ni añadir; se mejora con un índice por nombre si pesa.
- **`grupo.companero_enfrente` casi solo sale de la solicitud**: quien combate no da órdenes de grupo, así que aceptar una invitación mientras se combate no pasa. Se comprueba igual por coherencia.
- **Una Mirada por héroe con grupo** (atajo): el grupo deja de compartir la Mirada de la Facción; se mejora si pesa.
- **Cada mensaje recorre todas las sesiones** (atajo de la centralita): indexar por canal y acotar la cola de entrada pasados unos 10.000.
- **El lector de nombres del servidor** (`servidor/src/nombres.rs`) leía `heroe-N0` cuando a un id le seguía un byte de dígito (la marca `0x30` de un `bool`); se corrigió al añadir los campos nuevos.
- **Solo los héroes** (decisión del autor): los bots quedan fuera de todo, y `BotsBrain` solo necesita regenerar el contrato.

## 9. Pruebas que lo fijan

- **Grupo** (`crates/nucleo/tests/grupos.rs`): `invitar_y_aceptar_crea_el_grupo_y_rechazar_o_aceptar_dos_veces_no`, `el_sexto_se_rechaza_solo_el_jefe_invita_y_un_heroe_esta_en_un_solo_grupo`, `la_solicitud_la_acepta_el_jefe_y_solo_el_jefe_la_ve`, `la_invitacion_y_la_solicitud_caducan_a_los_60_segundos`, `el_mando_pasa_al_mas_antiguo_y_con_uno_solo_el_grupo_se_deshace`, `salir_del_mundo_saca_del_grupo_a_los_dos_y_medio_y_al_cerrar_sesion`, `la_entidad_grupo_llega_al_heroe_de_los_miembros_y_se_quita_al_salir`, `la_foto_guarda_y_recupera_los_grupos_con_sus_invitaciones`, `invitar_a_quien_te_bloquea_y_pedir_entrar_donde_te_bloquea_el_jefe_dicen_lo_mismo_que_no_conectado`.
- **Batallas, experiencia y visión** (`grupos.rs`, `crates/nucleo/src/nucleo/progresion.rs`, `crates/nucleo/tests/ambitos.rs`): `no_se_abre_un_ataque_contra_la_columna_de_un_companero_y_sin_grupo_si`, `unirse_a_una_batalla_en_el_bando_contrario_a_un_companero_se_rechaza_y_en_el_mismo_no`, `aceptar_una_invitacion_o_una_solicitud_con_companeros_enfrentados_se_rechaza`, `estar_en_un_grupo_suma_un_10_por_ciento_fijo_de_experiencia_al_cerrar_una_batalla_de_unity`, `estar_en_un_grupo_suma_un_10_por_ciento_fijo_al_heroe_y_a_sus_escuadras`, `el_grupo_ve_por_la_columna_del_companero_y_al_salir_deja_de_verla`, `con_grupo_la_vista_de_la_faccion_trae_la_columna_del_companero_de_otra_faccion_bajo_el_mismo_ambito`.
- **Cifras y foto** (`crates/nucleo/src/grupos.rs` y `social.rs`): `las_cifras_del_documento_y_la_foto_de_ida_y_vuelta` y `las_cifras_del_bloque_y_la_foto_dan_la_vuelta`.
- **Amigos y bloqueados** (`crates/nucleo/tests/social.rs`): `pedir_y_aceptar_hace_amigos_a_los_dos`, `se_pide_amistad_a_quien_no_esta_en_el_mundo`, `rechazar_borra_la_solicitud_sin_hacer_amigos_y_se_puede_volver_a_pedir`, `si_los_dos_se_piden_queda_hecha`, `cualquiera_de_los_dos_rompe_la_amistad_y_quitar_retira_tu_solicitud`, `los_topes_de_amigos_solicitudes_y_bloqueados_son_100`, `bloquear_rompe_la_amistad_y_quita_las_solicitudes_en_los_dos_sentidos`, `quien_te_bloquea_no_recibe_tu_solicitud_y_no_lo_notas`, `hacerse_amigos_quita_las_solicitudes_en_los_dos_sentidos`, `bloquea_vale_en_los_dos_sentidos`, `los_bots_uno_mismo_el_desconocido_y_el_ajeno_se_rechazan`, `la_foto_guarda_amigos_solicitudes_y_bloqueados`, `la_proyeccion_lleva_las_cuatro_listas_en_el_heroe_propio_y_ninguna_en_el_publico`, `por_el_contrato_cada_uno_recibe_lo_suyo_con_los_nombres_y_nadie_mas_se_entera`.
- **Centralita** (`crates/servidor/tests/chat.rs`): `region_llega_a_la_region`, `plaza_solo_dentro_de_la_plaza`, `el_canal_de_dentro_es_de_cada_sitio_tambien_campamento_pueblo_y_avanzada`, `region_y_plaza_se_excluyen_y_batalla_quita_region_y_plaza`, `faccion_y_grupo`, `batalla_y_bando`, `privado_a_quien_toca_y_eco_al_que_habla`, `bloqueados_en_los_dos_sentidos_y_privado_con_el_mismo_rechazo`, `largo_y_una_sola_linea`, `ritmo_con_la_region_aparte`, `bots_y_administracion_no_hablan_ni_oyen`, `amigos_conectados_al_entrar_y_al_salir`, `ficha_de_un_heroe_conectado`, `sin_ficha_o_de_baja_no_se_esta`, `canal_lleno_pierde_el_mensaje`, `el_chat_por_el_servidor`, `la_sesion_tira_el_chat_que_pasa_de_su_tope_antes_de_la_centralita`.
- **El padrón, de extremo a extremo** (`crates/nucleo/tests/padron.rs`): `dos_en_la_misma_region_se_oyen_y_uno_de_otra_no_y_dentro_de_una_plaza_se_oye_la_plaza`, `dentro_de_un_campamento_se_oye_el_campamento_y_no_la_region`, `la_region_de_una_columna_que_anda_se_pone_al_dia_sin_tocar_al_heroe`, `la_faccion_y_el_grupo_oyen_donde_esten_y_el_bloqueado_no_llega`, `los_amigos_conectados_llegan_al_entrar_y_al_hacerse_amigos`, `quien_combate_oye_la_batalla_y_su_bando_y_deja_de_tener_region_y_plaza`.
- **El contrato** (`crates/nucleo/src/sesiones/ordenes/pruebas.rs`): las doce órdenes entran en `ordenes_traducidas` y en las pruebas de cuentas y de la matriz (`la_matriz_de_autorizacion_del_documento_es_la_del_codigo`); los rechazos y hechos, en `crates/nucleo/tests/catalogo.rs`.

- **Verificado contra:** el código del 2026-12-16 (rama integrada hasta `52267c1`).

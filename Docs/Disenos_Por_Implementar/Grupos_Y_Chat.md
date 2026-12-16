# Grupos, amigos y chat por canales

- **Estado:** diseño cerrado con el autor el 2026-12-16 (tres rondas de preguntas en el hilo «Diseñar grupos y chat por canales»), **sin implementar**. Entrada 93 de [`Mecanicas a desarrollar.md`](../Mecanicas%20a%20desarrollar.md).
- **Qué cubre:** el grupo de hasta 5 héroes (*party*), la lista de amigos y bloqueados, y el chat por canales sin guardar nada en el servidor.
- **Fuera:** la moderación (denuncias, silenciar cuentas desde la administración) es una capa aparte que queda pendiente (§6). Los bots no entran en nada de esto.

## 1. Idea

Tres piezas sociales, de naturaleza distinta:

| Pieza | Dónde vive | Por qué |
|---|---|---|
| **Grupo** | núcleo (estado, órdenes, hechos, ámbito `GRUPO`) | cambia la partida: batallas, visión y experiencia |
| **Amigos y bloqueados** | núcleo, con el héroe | se guardan entre sesiones |
| **Chat** | servidor, en una **centralita** aparte del núcleo | no es estado del mundo: no se guarda, no va al registro, ni a las réplicas, ni a la foto |

Solo los **héroes** tienen todo esto, tengan Facción o no. La sesión de un bot (`CLIENTE_BOT`) no recibe chat, no puede ser invitada a un grupo ni añadida como amiga.

## 2. El grupo

### 2.1 Qué es

- De **2 a 5 héroes** (`GRUPO.maximo` = 5). Un héroe está como mucho en un grupo.
- **No mira Facciones**: pueden juntarse héroes sin Facción, de Facciones distintas y de Facciones en guerra.
- Tiene un **jefe**. Solo él invita, acepta solicitudes, expulsa y pasa el mando.

### 2.2 Ciclo

1. **Invitar.** El jefe (o, si aún no hay grupo, cualquier héroe) invita a otro héroe **por su nombre**, que tiene que estar en el mundo. Si no hay grupo, invitar lo crea con quien invita de jefe en cuanto el invitado acepta. La invitación caduca a los **60 s** (`GRUPO.invitacionSegundos`).
2. **Pedir entrar.** Un héroe que no está en un grupo pide entrar en el de otro; solo el jefe la acepta o la rechaza. Caduca igual a los 60 s.
3. **Salir** cuando quiera. **Expulsar**: el jefe a otro miembro. **Pasar el mando**: el jefe a otro miembro.
4. **Si el jefe sale** (por su pie o al salir del mundo), el mando pasa al miembro que **más tiempo lleva** en el grupo.
5. **Con un solo miembro, el grupo se deshace.**
6. **Salir del mundo es salir del grupo**: con el hecho `heroe.sale_del_mundo` de siempre, a los 2:30 de la caída o al momento con «Cerrar sesión» ([`Presencia_Y_Convocatoria.md`](../Mechanics/Presencia_Y_Convocatoria.md); si combate, al acabar la batalla). Un corte breve de red no saca a nadie. Apagar el servidor no desconecta a nadie, así que el grupo sobrevive a un despliegue (va en la foto).
7. Un **bloqueado** (§3) no puede invitarte ni pedir entrar en tu grupo.

### 2.3 Lo que da en el juego

- **Batallas.** Cada uno entra con **las reglas de siempre** de su Facción ([`Batalla_Unity_Ciclo.md`](../Mechanics/Batalla_Unity_Ciclo.md) §7.1): el grupo no abre bandos nuevos. Lo que cambia:
  - **No se atacan entre ellos.** No se puede abrir un ataque contra una columna o una caravana donde va un compañero de grupo (`grupo.companero`).
  - **Nunca en bandos contrarios.** Unirse a una batalla en el bando contrario al de un compañero que ya está en ella se rechaza (`grupo.companero_enfrente`, «tu compañero de grupo está en el otro bando»). Un asedio a una plaza donde está dentro un compañero sí se abre (él no combate hasta que se une), pero él no podrá unirse a los defensores si el que ataca es del grupo, ni al revés.
  - Aceptar una invitación o una solicitud se rechaza si en ese momento hay dos del grupo resultante en bandos contrarios de una batalla viva (`grupo.companero_enfrente`).
- **Visión.** Las columnas donde **va dentro** un compañero se suman a tus ojos para lo **visible ahora**, igual que la visión compartida de una alianza ([`Niebla_De_Guerra.md`](../Mechanics/Niebla_De_Guerra.md) §5.2). Solo columnas: ni sus plazas ni lo de su Facción. La columna del compañero se ve como cualquier columna de otra Facción (dónde está, no qué lleva).
- **Experiencia.** Pelear juntos da **+10 % de experiencia por cada compañero en el mismo bando** de la misma batalla (`GRUPO.bonoExperienciaPorCompanero` = 0,10; con los 5, +40 %), al héroe y a sus escuadras.
- **Misiones.** Sin cambios: hoy ya cuenta la batalla para cada héroe que combatió en ella ([`Misiones.md`](../Mechanics/Misiones.md), `batallas` y `victorias`).
- **Marchar.** Sin cambios: cada uno decide si va con su columna o junto a otro en un ejército, con las reglas actuales.

### 2.4 Estado, órdenes y ámbito

- **Estado:** `grupos`: id, jefe, miembros en orden de entrada, invitaciones y solicitudes vivas con su caducidad (evento programado). `HeroeNucleo::grupo` es su copia.
- **Órdenes:** `invitar_a_grupo { nombre }`, `responder_invitacion_grupo { grupo, si }`, `pedir_entrar_en_grupo { nombre }` (el de un miembro), `responder_solicitud_grupo { heroe, si }`, `salir_del_grupo`, `expulsar_del_grupo { heroe }`, `pasar_mando_del_grupo { heroe }`.
- **Rechazos nuevos:** `grupo.lleno`, `grupo.ya_en_grupo`, `grupo.no_eres_jefe`, `grupo.no_conectado`, `grupo.bloqueado` (sin decir quién bloqueó a quién: el texto es el mismo que «no está conectado»), `grupo.invitacion_caducada`, `grupo.companero`, `grupo.companero_enfrente`, `grupo.es_bot`.
- **Hechos:** `grupo.creado`, `grupo.invitado`, `grupo.solicitado`, `grupo.entra`, `grupo.sale` (con motivo: propio, expulsado, fuera del mundo), `grupo.mando`, `grupo.deshecho`.
- **Ámbito `GRUPO:<grupo>`** para sus miembros: cada miembro con nombre, nivel, Facción (nombre), dónde está (región, o la plaza si está dentro, o «en batalla»), si es el jefe; y las solicitudes pendientes (solo las ve el jefe). Las invitaciones que te llegan van en tu `HEROE`.

## 3. Amigos y bloqueados

- **Amistad mutua:** se pide por nombre y el otro acepta; cualquiera de los dos la rompe. Tope de **100 amigos** (`SOCIAL.maxAmigos`).
- **La lista dice quién está conectado** (en el mundo), sin avisos al conectarse.
- **Bloquear** (tope **100**, `SOCIAL.maxBloqueados`) corta **solo lo social y el grupo**: no ves nada suyo en ningún canal del chat, no te manda privados, no te pide amistad, no te invita ni pide entrar en tu grupo. Bloquear rompe la amistad. **No toca el juego**: os seguís viendo en el mapa, podéis cruzaros en una batalla y todo lo demás sigue igual. Él no sabe que le has bloqueado: lo que te mande se pierde sin aviso.
- **Estado:** con el héroe, en el núcleo; viaja en su `HEROE`. Órdenes `pedir_amistad { nombre }`, `responder_amistad { heroe, si }`, `quitar_amistad { heroe }`, `bloquear { nombre }`, `desbloquear { heroe }`.

## 4. El chat

### 4.1 Canales

| Canal | Quién lo oye y escribe | Cuándo lo tienes |
|---|---|---|
| **Región** | los héroes en la misma región del mapa (las 16 del mundo, capa `region`) | en el mapa, fuera de plaza y de batalla. La región es la de la casilla de tu columna; al cambiar de región cambias de canal solo |
| **Plaza** | los héroes que están **dentro** de esa plaza | dentro de una plaza, en vez de región |
| **Facción** | los ciudadanos de tu Facción | siempre, si tienes Facción |
| **Grupo** | los miembros de tu grupo | siempre, si estás en un grupo |
| **Privado** | un héroe por su nombre | siempre; si no está en el mundo, te avisa y no se manda nada |
| **Batalla** | los combatientes de los dos bandos | mientras combates, en vez de región y plaza |
| **Bando** | los combatientes de tu bando | mientras combates |

No hay espectadores dentro de una batalla, así que batalla y bando son solo de quien combate.

### 4.2 Nada se guarda

La **centralita** recibe cada mensaje, mira a quién le toca y lo reenvía por los sockets en el acto. No escribe en disco, no apunta el texto en registros ni en trazas y no lo guarda en memoria después de repartirlo. El núcleo no se entera.

### 4.3 Límites

- **200 caracteres**, texto llano en una línea (`CHAT.largoMaximo`).
- **Un mensaje cada 2 s con ráfaga de 5** por héroe (`CHAT.intervaloMs`, `CHAT.rafaga`); en **región, uno cada 5 s** (`CHAT.intervaloRegionMs`). Los mensajes llegan al instante: el límite es solo cuántos manda uno.
- Rechazos (no son de órdenes, van por su propio mensaje): `chat.demasiado_rapido`, `chat.demasiado_largo`, `chat.sin_canal` (no estás en ese canal ahora), `chat.no_conectado` (privado a quien no está; también si te ha bloqueado).

### 4.4 Cómo va por dentro

- La centralita es una tarea en **su propio hilo** del servidor, al lado de las sesiones y aparte del motor: nunca espera al núcleo ni el núcleo a ella. Si el escalado lo pide (paso 3, pasarelas), puede salir a un proceso propio.
- Para repartir lleva un **padrón** por sesión de héroe: héroe, nombre, nivel, Facción (id y nombre), región, plaza donde está dentro, batalla y bando, grupo y bloqueados. Se lo pasan los repartidores cuando cambia algo de eso (lo saben ya por los ámbitos y la vista); no lleva texto.
- **Contrato de sesión** (no son órdenes ni gastan el tope de órdenes): subida `Hablar { canal, destino?, texto }` y `PedirFicha { heroe }`; bajada `Dicho { canal, autor (id y nombre), texto, hora }`, `ChatRechazado { codigo }` y `Ficha { nombre, faccion, nivel }`. Sube la versión del contrato.

### 4.5 En el cliente

- Un panel de chat con una pestaña por canal y los privados, con estilo de juego (bronce), no de formulario.
- Cada mensaje muestra **solo el nombre** del héroe. **Clic** en el nombre: mandar privado, invitar al grupo (si eres jefe o no tienes grupo), pedir entrar en su grupo, pedir amistad, bloquear. **Mayús+clic**: una tarjeta con nombre, nombre de su Facción («Sin Facción» si no tiene) y nivel, sin blasón.
- Guarda los últimos **100 mensajes por canal** en el `localStorage` del navegador, para que una recarga no los pierda; se borran al cerrar sesión y al entrar con otra cuenta.
- Paneles de grupo (miembros, jefe, invitar, solicitudes) y de amigos y bloqueados (con quién está conectado).

## 5. Lo que piden los otros clientes

- **Conquest:** el mismo chat, grupo y lista de amigos, cuando toque.
- **AdminClient:** ver grupos en `ADMIN`; el chat no (no se guarda).
- **BotsBrain:** nada; sus héroes quedan fuera.

## 6. Pendiente

- **Moderación** (capa extra, por decidir): denunciar (solo podría llevar lo que tiene en pantalla quien denuncia, porque nada se guarda), silenciar o expulsar una cuenta desde la administración, filtro de palabras.

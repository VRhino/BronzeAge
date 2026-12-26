# Mercenarios por contrato

> **Implementado en Rust el 2026-11-01 (entrada 48).** Reglas puras en el crate `crates/mercenarios` (`tipos.rs`, `datos.rs`, `contrato.rs`, `orden.rs`, `progresion.rs`); la marca de
> ciudadanía en `crates/politica`; el mundo en `crates/nucleo/src/nucleo/contratos/`; lo que ve cada uno en `crates/nucleo/src/proyeccion/mercenarios.rs` y `audiencia.rs`. El canon está en
> [`Docs/Game/7_Bots_Mercenarios.md`](../Game/7_Bots_Mercenarios.md). Todas las cifras son borradores que se calibran con bots (fase 7).
>
> **Implementado en Rust el 2026-12-02 (entrada 82): el Séquito.** El servicio personal de un héroe jugador (§3.4), su renovación y sus avisos (§3.5), el equipo y el loadout que elige el comandante
> (§3.7), la cesión de un permanente (§6.7), el Mando (§8.4) y la lealtad (§8.5). Reglas puras en `crates/mercenarios` (`mando.rs`, `lealtad.rs`). El orden de entrada en batalla está en
> [`Combate.md`](Combate.md) §3.1, el comandante en el ticket en [`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md) §4 y el máximo de miembros y el tope de permanentes en
> [`Diplomacia_Facciones.md`](Diplomacia_Facciones.md) §3.5.
>
> **Implementado en Rust el 2026-12-03 (entrada 85): los mercenarios son del motor.** Decisión del autor del 2026-12-03 («mercenarios al motor»): **ningún jugador ni cuenta se ofrece, ni lleva a un
> mercenario**. Los crea y los mueve el motor (§3.1, §6.8), sin cuenta y sin bucle que los piense: los despiertan los avisos de la puerta y unas citas de la cola. Con ello cambian cinco cosas. (1) La
> frontera: `nucleo/contratos/` (el contrato, la tarifa, la firma y el fin) y, encima, `nucleo/sequito/` (el Séquito del héroe), cada uno con una sola puerta (`puerta.rs`) y una prueba de guarda
> (`tests/frontera_mercenarios.rs`). (2) Los contratos son **de plaza o personales**: ya no hay contrato de Facción entera (§2, §5). (3) El mercenario **no tiene economía propia**: repone la tropa gratis,
> su paga desaparece, no tiene almacén ni mochila y lo que le pone un jugador es un préstamo (§3.6, §3.7). (4) **Aparición**: nacen del motor, con un mínimo y un máximo por campamento (§3.1). (5) Lo que
> decide quien lo manda: la pieza de 1 entre 3, los premios de tropa, los puntos de atributo, la retención y el juramento (§3.5, §3.7, §8.3, §8.6). Fuera de este documento, y de lo que describe, quedó todo lo
> que solo servía a un mercenario llevado por una cuenta: las órdenes `ofrecerse_como_mercenario`, `retirar_oferta`, `entregar_al_mercenario` y `reclamar_premio_de_rango` y el proceso de bots mercenarios.

> **Implementado en Rust el 2026-12-12 (Víctor): mercenarios sin orden.** Quedan **tres trabajos** (`temporal`, `permanente` y `servicio_personal`, §4) y al contratar **no se elige objetivo**: el de plaza (temporal o permanente) **entra sin orden**, queda
> **disponible** y vuelve solo a su plaza si está fuera (§6.8); las órdenes que se le dan después son `guardar`, `unirse` y `atacar` (solo bandidos), y una orden nueva, `terminar_orden_mercenario`, las acaba (§6.3). Desaparecen `ir_a`, `defender`, `escoltar`, `atacar` y `acompanar` como trabajos, `guardar_objetivo`,
> `atacar_en_radio`, `radioDefensa` y la medalla Asaltante. Todo para partida nueva (foto `BAN80`, sin migraciones).

## 1. Qué es

Un **mercenario** es un héroe que reside en un campamento de mercenarios y se **ofrece** en el tablón de ese campamento. No lo lleva nadie: lo crea el motor (sin cuenta y sin jugador detrás, §3.1) y
lo mueve el motor (§6.8). Lo contrata un jugador, en dos formas:

- **De plaza**: un cargo de una Facción **humana** lo contrata como **ciudadano con marca** de esa Facción, por un plazo (**temporal**) o para formar parte de su ejército
  (**permanente**). El contrato cuelga de una plaza (§2, §5).
- **Personal** (el **Séquito**): un héroe jugador, con Facción o sin ella, lo contrata para sí (§3.4).

El motor guarda el contrato, cobra la tarifa, aplica las guardas, da permisos con las órdenes, lleva la progresión y **hace lo que la orden manda** (§6.8); no juzga si lo hace bien (para eso están la
valoración y el historial, §8.2).

Fuera de esto, y decidido por el autor: alquilar escuadras sin héroe, que un humano se ofrezca, que una cuenta lleve a un mercenario, el mercenario como héroe personal de otro salvo el Séquito (§3.4)
y los contratos de Facción entera. **Las Facciones de bots no contratan**, y el contrato es la única vía por la que un mercenario entra en una Facción humana (`SolicitarIngreso` se lo rechaza,
`Diplomacia_Facciones.md` §3.2). El motor sabe si un héroe es un mercenario suyo (`HeroeNucleo::del_motor`) y si una Facción es de bots (su Rey lo es).

- **Verificado contra:** el código del 2026-12-03 (los mercenarios al motor).
- **Pruebas:** `crates/nucleo/tests/mercenarios_{firma,guardas,mando,fin,tropa,renombre,vistas,foto,plaza,aparicion,conducta,contigo,equipo_propio,decide,juramento,retencion,premios,sin_economia}.rs`,
  `crates/nucleo/tests/sequito_{contrato,mando,batalla,maximos,cesion,lealtad,equipo,detalle}.rs`, `crates/nucleo/tests/frontera_mercenarios.rs` y las internas de cada crate.

## 2. Cómo pertenece a la Facción

Todo mercenario contratado por una Facción es **ciudadano** de ella con una marca, `temporal` o `permanente` (`politica::Marca`, en `Faccion::marcas`); el servicio personal (§3.4) lleva la marca
`sequito`, que no es ciudadanía (`Diplomacia_Facciones.md`). Así su Facción (`HeroeNucleo::faccion`) es la de quien le paga para todo lo que ya depende de ella: encuentros, bando en batalla, puertas,
convocatorias, visión y misiones. La marca solo añade guardas (`Diplomacia_Facciones.md`):

- nunca es Rey: la sucesión y el caso «Facción sin nadie» lo saltan;
- no tiene cargos: ni Embajador ni ninguno local, y nadie le cede el liderazgo de un ejército (`mercenario.marcado`);
- no deja la Facción ni cambia de residencia por su cuenta, ni se le puede echar de ella: no tiene cuenta. Sale cuando acaba el contrato (§7); al temporal lo aloja su campamento y al permanente lo muda el Rey o el Embajador (`mudar`);
- el directorio de Facciones cuenta solo a los ciudadanos **sin** marca (`sin_marca`), y una Facción cuyos ciudadanos sin marca se van todos pierde todos sus contratos (§7).

**El contrato cuelga de una plaza.** Desde el 2026-12-03 un contrato es **de plaza** o **personal**; no hay contrato de la Facción entera. Lo que firma un cargo local cuelga de **su plaza**; lo que
firman el **Rey** o el **Embajador** cuelga de **la plaza donde residen** (si no residen en una plaza de su Facción, `mercenarios.sin_plaza`); el permanente, de la plaza donde reside él. El contrato
sigue siendo de la Facción en lo demás (la marca, el tope de permanentes por Facción, la espera de recontrato, la valoración), pero **se ve en la plaza** (`Asentamiento.contratos`, §10), ya no en la Facción.

El permanente **cedido** a un Séquito (§6.7) conserva la marca `permanente`: sigue siendo ciudadano marcado de la Facción y cuenta una vez en su tope de permanentes.

El temporal **sigue residiendo en su campamento** y conserva lo que tiene allí (el del Séquito, no: reside donde su comandante, §3.4); el permanente reside en la plaza que elige quien firma (§5).

## 3. Quién se ofrece y quién contrata

### 3.1 Aparición: los mercenarios los crea el motor

Un mercenario **nace** del motor (`nucleo/contratos/aparicion.rs`, reglas puras en `mercenarios::conducta`): nivel 1, rango `a_sueldo`, sin cuenta ni Facción, residente en un campamento y **ofrecido** en su
tablón desde el primer instante. Recibe su ficha y su **leva propia** (§8.3). Su nombre (de la lista `aparicion.nombres`, con «nombre 2», «nombre 3»… si ya lo lleva alguien) y su clase salen de la
semilla del núcleo y su id: la misma partida da los mismos. Nadie los piensa: los despiertan los avisos de la puerta (arranca la partida, entra un jugador humano), el tablón (se contrata o se retira a
uno) y las citas de la cola (`SucesoContrato::Volver`).

- **Mínimo.** Cada campamento tiene como mínimo `minimoPorCampamento` (3) ofrecidos: al arrancar la partida, y siempre que uno deje el tablón (lo contratan, o lo retira el máximo), nace otro hasta volver al mínimo.
- **Por humano.** Por cada jugador **humano** que entra al mundo por primera vez nacen además `porJugadorHumano` (1) en el campamento donde nace él (el más cercano a su nacimiento). Los bots no cuentan.
- **Máximo.** Con más de `maximoPorCampamento` (100) ofrecidos en un tablón se retira el **menos apto**: el de menor nivel, luego el de menos tropa (soldados), luego el de menos renombre y, a lo demás igual, el
  más antiguo (el de id menor). El retirado **desaparece del mundo** con su ficha, su renombre, sus medallas, su tropa y todo lo que el estado guarda de él.
- **Volver.** Sin contrato, un mercenario está en su campamento base (donde reside), ofrecido. Al **acabar su contrato**, sea cual sea el fin, vuelve a su campamento base: si ya está dentro, repone su
  tropa (gratis, §3.6) y se ofrece al momento; si no, sale de donde esté (una plaza, un pueblo, una avanzada, otro campamento, un ejército), viaja en columna a la puerta de su campamento, entra, repone y se
  ofrece. Si el viaje se frustra (sin ruta, en batalla, interceptado), reintenta con una cita cada `reintentoVueltaMinutos` (30); la cita de la llegada comprueba además que llegó.

Mientras está ofrecido sale en el tablón (§10) y no tiene Facción. Sale del tablón al ser contratado, al retirarlo el máximo o al mudarse de residencia. Hechos `mercenarios.nacido`, `mercenarios.de_vuelta` y `mercenarios.ofrecido` (al propio mercenario, cuando nace, llega a su campamento o entra en el tablón) `mercenarios.oferta_retirada` (al mercenario, cuando sale del tablón al mudarse de residencia) y `mercenarios.retirado` (a nadie); §13.

### 3.2 Quién firma qué

El firmante no elige con qué cargo firma: el motor toma el de más rango de los suyos que pueda firmar ese trabajo (Rey > Embajador > General = Gobernador > Maestro de Caravanas; a igual rango, el General antes que el Gobernador, desde el 2026-12-21). Un cargo local cuenta solo
si el héroe reside en su plaza y es su titular. **Al contratar no se elige objetivo** (2026-12-12): el contrato es de la Facción (temporal y permanente) o del héroe que lo contrata (servicio personal).

| Trabajo | Rey, Embajador | Gobernador | General | Maestro de Caravanas |
|---|---|---|---|---|
| Temporal | sí | su plaza | su plaza | su plaza |
| Permanente | sí | no | no | no |

El Tesorero no contrata. **De qué plaza cuelga el contrato** lo dice §2: la del cargo local o, si firma el Rey o el Embajador, la de su residencia.

### 3.3 Condiciones, en orden

1. El firmante tiene Facción (`mercenario.sin_alcance`) y no es de bots (`mercenario.faccion_de_bots`).
2. El mercenario está en un tablón (`mercenario.no_ofrecido`) y no tiene Facción (`faccion.ya_pertenece`).
3. **En persona**: el firmante está en ese campamento, dentro o con su columna a `radioPuerta` (`campamento.fuera_de_la_puerta`), y tiene allí con qué pagar (§5.1): el almacén
   personal solo en el campamento donde reside (`almacen_personal.fuera_de_tu_residencia`) y el carro, el que lleva allí (`heroe.sin_columna` si no trae ninguno). No hace falta estar
   dentro de ninguna plaza. **O desde la taberna de una plaza** (siguiente nota).

> **Implementado en Rust (2026-11-08, tanda 69):** si el firmante no está en el campamento, puede contratar desde **dentro de una plaza de su Facción con Taberna activa** (`Nucleo::bolsa_de_firma`, `nucleo/contratos/firma.rs`), sin ir al campamento, siempre que el campamento del mercenario caiga en la **región del relieve de la plaza** (`Nucleo::campamentos_de_la_region`; si no, `mercenario.fuera_de_la_region`). Fuera del campamento y sin esa plaza, sigue siendo `campamento.fuera_de_la_puerta`. Desde la plaza solo se paga con el **almacén de la plaza** (`pagar_con` = `almacenPlaza`, y es lo que se toma si no lleva `pagar_con`), con el **fondo de la plaza** (`fondoPlaza`, 2026-11-12; §5.1) o con **monedas**; con `almacenPersonal` o `carro`, `campamento.fuera_de_la_puerta`. Con el almacén o el fondo de la plaza firma solo el Rey, el Embajador o el Gobernador (la misma condición que la intel de la taberna; otro cargo, `no_autorizado`); con monedas firma el cargo que alcance el trabajo, como siempre (§3.2). El resto de condiciones (de 4 a 7) son las de siempre. Prorrogar sigue siendo en persona (el contrato personal también a distancia, §3.5): `almacenPlaza` o `fondoPlaza` en `prorrogar_contrato` es `orden.forma_invalida`. Ver el tablón de la región es gratis (§10).
4. No hay espera de recontrato de esa Facción con él (`mercenario.recontrato_en_espera`, `esperaRecontratoHoras` tras un despido).
5. El plazo es uno de la tabla en el temporal y ninguno en el permanente (`mercenario.plazo_invalido`); el permanente lleva una plaza de residencia de la Facción y el temporal ninguna
   (`mercenario.objetivo_invalido`); el tope de permanentes de la Facción no está alcanzado (`mercenario.tope_permanentes`).
6. Algún cargo del firmante puede firmar ese trabajo (`mercenario.sin_alcance`, §3.2).
7. Si firma el Rey o el Embajador, reside en una plaza de su Facción (`mercenarios.sin_plaza`, §2).
8. Lo que paga (el carro, el almacén personal o las monedas **del firmante**) tiene la tarifa (`mercenarios.sin_oro`; con monedas, `heroe.sin_monedas`).

### 3.4 Servicio personal (el Séquito)

Un **héroe jugador** (no bot), con Facción o sin ella y con cargo o sin él, contrata un mercenario del tablón **para sí**: trabajo `servicio_personal`, objetivo `Heroe(él)` (el comando no lleva objetivo), plazo de 1, 3 o 7 días (nunca permanente; `mercenario.plazo_invalido`). El contratante es el héroe (`Contratante::Heroe`); su contrato es **personal**: no cuelga de ninguna plaza. Sus condiciones son las de §3.3 salvo la 1, la 6, la 7 y la espera, que es **por contratante** (`esperas` y `terminados`). Paga él mismo (§5.1): monedas, carro o almacén personal; desde la taberna de la plaza de su Facción solo con monedas (`almacenPlaza` o `fondoPlaza`, `orden.forma_invalida`). La tarifa del tablón es la de siempre, menos el descuento por lealtad de esa pareja (§8.5).

El mercenario entra en su **Séquito**, que tiene las plazas que abre su Mando (§8.4; `Nucleo::plazas_de_sequito`; `Nucleo::sequito_de(heroe)` da sus mercenarios): con el Séquito lleno, `mercenario.sequito_lleno`; un bot no contrata así (`mercenario.solo_jugadores`). Si el comandante tiene Facción, el mercenario recibe en ella la marca `sequito`: no es miembro, no tiene cargos, no alimenta la memoria de mapa de la Facción ni usa los almacenes de plaza (`mercenario.prohibido` al reclutar, cargar, dejar o repostar en ellos). Sin Facción no hay marca; lo público (`Heroe.contratado`) dice `sequito` por el contrato, con o sin ella. Tampoco usa los almacenes de la Facción en pueblos y avanzadas ni en sus caravanas: `cargar_de_pueblo`, `dejar_en_pueblo`, `repostar_en_avanzada`, `depositar_en_avanzada` y `cargar_caravana` son `mercenario.prohibido`, como los de la plaza; comerciar en un mercado y entregar materiales a una obra no se vetan (es comercio y aportación, con lo suyo). No cuenta en las misiones colectivas de la Facción ni de la plaza, ni gana Participación, y no recibe la `FACCION` de su comandante. Si el comandante cambia de Facción, el mercenario le sigue y sus `guardar` caducan; si la deja, pierde la marca.

**Residencia** (petición del playtest 2026-12-07, §2; implementado en Rust). El mercenario del Séquito **reside donde reside su comandante**, plaza o campamento: al firmar pasa a residir ahí, sin enfriamiento, y cada cambio de residencia del comandante (`cambiar_residencia`, `residir_en_campamento`, `dejar_residencia`, `fijar_residencia`, la mudanza por conquista o por ruina) lo muda en el mismo instante, por el único punto del motor por el que pasan todas (`Nucleo::mudar_de_residencia`, que tras mudar al héroe muda a su Séquito personal). Su tropa de campamento va con él, como la del héroe, y entrar con el comandante en su residencia es entrar en la suya (la tropa al campamento); la reposición pagada (§3.6) cuenta también esa tropa. Su campamento base no cambia: al acabar el contrato, sea cual sea el fin, vuelve a él (§7). Los **cedidos** no se mudan: siguen en la plaza de su contrato. Residir en la plaza **no** lo hace residente a efectos de cargos (`Vista::residente`, designar y vetar), misiones de la plaza, guarnición (`escuadras_de_guarnicion`, guarnecer y recoger, avanzadas), comida de la guarnición, nobleza (`residentes_en_el_paso`) ni la lista de casas de la plaza (`casas_compradas`): `Nucleo::reside_como_miembro`. Sí cuenta donde la residencia es de su tropa: salir, defender la plaza con su loadout y ceder la escolta de una caravana. Una partida en marcha se corrige en la siguiente mudanza del comandante.

**Fundar, cambiar de Facción y salir del mundo.** A un mercenario que va en la columna que funda no se le pregunta si se muda, nadie espera por él y no pasa a residir en la plaza nueva; el del Séquito se muda si se muda su comandante. Cuando el comandante cambia de Facción y en su columna solo van él y los suyos, la columna cambia de Facción con él. Los de su Séquito que van en su columna salen del mundo y vuelven con él ([`Presencia_Y_Convocatoria.md`](Presencia_Y_Convocatoria.md) §4).

Un permanente de la Facción puede además llegar al Séquito **cedido** (§6.7); las plazas son las mismas.

Solo el comandante ordena y despide (ningún cargo de la Facción ni la plaza): `unirse` a su columna («Contigo», abajo) y `guardar` de la plaza, pueblo, avanzada o caravana de su Facción; `atacar` es `mercenario.orden_fuera_de_contrato`. `terminar_orden_mercenario` lo deja con su inicial, «Contigo» (§6.3). Sin `puesto`, sin rango y sin `puesto_firma`. Despedir deja la espera de recontrato de 72 h con ese contratante; valorar es del comandante durante 72 h. El contrato no acaba por el fin del mundo ni por disolverse la Facción. Prorroga el comandante (§3.5). Si el comandante deja de ser jugador (`FijarControlador` a `Bot`, el único modo en que deja de serlo: un héroe no se borra), el contrato acaba en ese instante por `plazo`, sin espera ni penalización.

**«Contigo»** (decisión del autor del 2026-12-03). La orden inicial del Séquito es `unirse` a su comandante, y **el motor la cumple** (`nucleo/sequito/contigo.rs`; los pasos, con las mismas órdenes que daría un jugador):

1. **Entra y sale con su comandante.** Si el comandante sale de un sitio (plaza, pueblo, avanzada, campamento) y su «Contigo» sigue dentro, sale a la calle y se suma a la columna del comandante
   (`Columna::unir_sequito`, que no mira política, tipo ni distancia), que pasa a ser un ejército si era personal; sale con la tropa que cabe en su Liderazgo o con la de su loadout fijado
   (`mercenarios::conducta::que_lleva`). También si el comandante sale solo. Si el comandante entra en un sitio, el que no entró con él va a su puerta y entra, si la puerta lo deja pasar.
2. **Separados.** Si no están en el mismo sitio ni en la misma columna, el mercenario sale a la calle, va hacia donde está su comandante (su columna, o la puerta de su sitio) y, al llegar, se suma o
   entra. Va al punto donde está ahora, no a interceptarlo.
3. **Preparación del ejército.** Con el comandante en una convocatoria y el mercenario dentro de su lugar, entra en ella con la tropa que cabe; si el comandante se va de la convocatoria, él también.
4. **Asalto de un cerco** ([`Cerco.md`](Cerco.md) §3.5). Los «Contigo» que están en el campamento de cerco entran en el asalto con su comandante: al cerrarse la convocatoria llenan los huecos libres de `BATALLA.capacidad.asedio` en el orden de `combate::seleccion::seleccionar`, sin quitar plaza a un humano. Si el comandante se une más tarde, entran con él mientras quepan; si no se une, no entran (`batallas.rs::sumar_sequitos_al_asalto`). No cuentan para «presentado» ni para «jugado de verdad».

Si no puede ahora (una batalla, una puerta cerrada, sin ruta), reintenta con una cita `SucesoContrato::Seguir` cada `contigo.reintentoMinutos` (10); la única cita vigente de cada uno es la que guarda su
`Contigo::cita` (una con otro instante es vieja y se ignora). Lo despierta, al cerrar cada versión, cualquier cambio que toque al mercenario, a su comandante, a la columna del comandante o a su convocatoria.

**Preparar el ejército** (`anadir_al_ejercito` y `quitar_del_ejercito`, comandos 161 y 162). El comandante, que prepara un ejército (va en una convocatoria), **añade** a un miembro de su Séquito presente
dentro del lugar de la convocatoria (`mercenario.sin_contrato` si no es de su Séquito, `sequito.sin_ejercito` si no prepara ninguno, `sequito.no_esta_presente` si no está dentro): aunque su orden no
sea «Contigo», pasa a tenerla (el motor recuerda la que tenía) y entra con la tropa que cabe. **Quitarlo** (`sequito.no_va_en_el_ejercito` si no lo añadió él) lo saca de la convocatoria y le devuelve la orden
de antes (o ninguna, si ya era «Contigo» por contrato). Los «Contigo» presentes entran solos, sin esta orden. Hechos `sequito.sigue`, `sequito.anadido_al_ejercito` y `sequito.quitado_del_ejercito`
(§13). La vista del comandante dice en qué ejército va cada uno (`Contrato.convocatoria_id`) y si se le puede añadir (`disponible_para_ejercito`, §10).

**Viajar y combatir.** Comandante y mercenario van en una columna normal: los víveres y el carro son comunes y la velocidad la del más lento. Sin Facción, las columnas no se juntan, salvo esta: quien se
une ha de ser del Séquito de un participante de la columna a la que se une (`columna.otra_faccion` si no). Lo que puede hacer la columna es lo de cualquier ejército (un ejército de dos héroes ataca
columnas, caravanas, bandidos, pueblos, avanzadas y plazas; el mínimo de tres es solo el de una formación en campo): una sin Facción no conquista (`combate.sin_faccion`). El mercenario no ataca por su cuenta.

**Orden de prioridad.** El comandante fija el orden de su Séquito con `priorizar_sequito` (`PriorizarSequito`, comando 239): la lista de sus mercenarios, de la primera prioridad a la última, **entera y sin repetidos** (si no, `mercenario.lista_invalida`; un bot, `mercenario.solo_jugadores`; la orden es de la cuenta del héroe, otra cuenta, `no_autorizado`). Repetir el orden vigente no cambia nada. Vale desde ya y no toca una batalla ya abierta, por eso no lleva el candado de batalla. Lo que no nombra (los que entren después) va detrás, por id, y sin fijar nada el orden es el de id. Sale en `Heroe.sequito` en ese orden y en `Nucleo::sequito_de`; vive en `EstadoContratos.prioridad_sequito` (por comandante) y viaja en la foto. No da hecho: el comandante lo ve en su héroe. Decide quién entra antes en una batalla con más héroes que plazas (`Combate.md` §3.1).

### 3.5 Renovar, retener y juramentar el contrato personal

**A distancia.** El comandante renueva su contrato personal con `prorrogar_contrato` (§6.2) en persona o desde donde esté: a distancia, solo con sus monedas (`pagar_con` `monedas`, que es lo que se toma si no lleva `pagar_con`; con otra forma de pago, `campamento.fuera_de_la_puerta`). Renovar antes de tiempo añade el plazo al vencimiento que ya había. El contrato de plaza se prorroga solo en persona, como siempre. Al renovar, el mercenario **llega con su tropa completa** (§3.6).

**Renovación automática** (`configurar_renovacion`, comando 245). Opcional y apagada de serie, por mercenario: el comandante la activa con un plazo de la tabla (`mercenario.plazo_invalido` si no es uno) o la apaga sin plazo; solo sobre su contrato personal vigente (`mercenario.sin_contrato`); repetir el estado vigente no cambia nada. Al vencer el plazo, si el comandante tiene en monedas la tarifa de ese plazo (con el descuento de lealtad de hoy) el contrato se renueva solo, como una prórroga pagada con sus monedas; si no le alcanzan, vence sin más. Un contrato con el fin aplazado por una batalla no se renueva. La renovación automática acaba con el contrato y sale en `Contrato.renovacion_automatica_dias`.

**Avisos.** Al comandante, `avisosHoras` (§17: 24 h y 1 h) antes del vencimiento del contrato personal, con el hecho `mercenarios.aviso_vencimiento`. Se programan en la cola con `SucesoContrato::Aviso` al firmar y al renovar; un aviso cuyo instante ya pasó al programarlo no se da, y el que quedó viejo porque el vencimiento se movió con una renovación se reconoce porque ya no falta lo que dice y no hace nada: cada vencimiento avisa una vez por cada hora.

**Retención** (decisión del autor del 2026-12-03). Al vencer el plazo de un contrato **personal** sin renovación automática (o sin fondos para ella), el mercenario **no se va al momento**: se queda en el Séquito, obedeciendo y ocupando su plaza, `retenido_hasta` = el vencimiento + una espera que va en lineal de `retencionHoras.minima` (6 h, con la lealtad a 0) a `retencionHoras.maxima` (48 h, con la lealtad al tope), según la lealtad de la pareja (§8.5). Mientras tanto el comandante aún puede renovarlo (`prorrogar_contrato`: deja de estar retenido y el plazo nuevo cuenta desde hoy, no desde el vencimiento que pasó); si pasa el tiempo, el contrato acaba por `plazo` (§7). Quien ya tiene un fin aplazado por una batalla no se retiene: acaba como siempre. Hecho `mercenarios.retenido`, a los dos; la vista lo dice en `Contrato.retenido_hasta_ms` (§10). El contrato de plaza no se retiene.

**Juramentar** (`juramentar_mercenario`, comando 244; decisión del autor del 2026-12-03). El comandante juramenta a un mercenario de su contrato **personal** (no a un cedido, que sigue siendo un permanente de su Facción: `mercenario.tipo_de_contrato`) con la lealtad de la pareja en el tope (`mercenario.sin_lealtad` si no) y pagando **una sola vez** la tarifa de `juramento.dias` (30) días (`juramento.tarifaPct` de la tarifa de plazo; §17), con el descuento de lealtad y como una prórroga: en persona o a distancia con monedas (`pagar_con`, §3.5). Desde entonces el contrato **no vence nunca** (sin `vence`, sin avisos, sin renovación automática y sin retención), ocupa su plaza del Séquito para siempre y **solo acaba por despido** (o por lo que le pasa al mundo, §7, o por dejar de ser jugador el comandante); la lealtad puede bajar después sin romper el juramento. Llega con su tropa completa. Repetirlo sobre quien ya lo está no cambia nada. Hecho `mercenarios.juramentado`, a los dos; la vista lo dice en `Contrato.juramentado`.

### 3.6 Sin economía propia

Decisión del autor del 2026-12-03: el mercenario no tiene economía propia.

- **Repone gratis.** Su tropa propia se deja **completa, gratis**, cuando firma o renueva su contrato (también el juramento) y cuando vuelve a su campamento base
  (`reponer_tropa`). Al firmar o renovar llega completo. No gasta oro ni reclutas del campamento. La escuadra que está en una batalla se queda como está (sumarle soldados los perdería: `escuadra.en_batalla`).
- **Reposición pagada** (decisión del autor del 2026-12-03). Además de esos puntos gratis, el comandante puede pagar con sus monedas (`Heroe.monedas`) para dejar completas las escuadras propias de un
  mercenario de su Séquito (personal o cedido; vigente, retenido o juramentado): `reponer_mercenario` (§13), con `escuadra_id` una, sin ella todas las reponibles por la suma de sus precios. Instantánea.
  Pide que comandante y mercenario estén **los dos dentro de la residencia del comandante** (su plaza o su campamento; no el campamento base del mercenario). Se repone la escuadra propia (no la prestada), que
  no está en una batalla, que está con el mercenario allí (en su columna; no en una guarnición ni de escolta) y a la que le faltan soldados (`unidades − cantidad`; a 0 también). Precio por escuadra: los
  soldados que faltan × `reposicion.monedasPorSoldado` del escalón de su tropa (§17: 3, 7, 12, 20 y 30 monedas), sin pasar por oro, sin descuento de lealtad, sin tope ni espera; lo pagado desaparece.
  Si las monedas no llegan no repone nada (`heroe.sin_monedas`). El comandante ve en su `Heroe.sequito` el precio de cada escuadra y el de todas mientras se pueden reponer (§10).
- **No recluta.** No usa el mercado del campamento; no tiene a quién pagar.
- **Su paga desaparece.** Lo que se paga por contratarlo o renovarlo (oro o monedas del firmante) **no llega a él**: sale del firmante y no entra en ningún sitio. Un mercenario no tiene monedas, ni almacén
  personal, ni **mochila**: solo los huecos de armadura, armas y montura. El botín de objetos y las recompensas en bienes que le tocarían no le llegan. Ya no existe la orden «Entregar recursos»
  (`entregar_al_mercenario`) ni el campo `mochila` del contrato.
- **La tarifa lo cuenta entero.** Se calcula con las escuadras **completas** (la tropa se le repone al firmar) más el **precio de catálogo** de su equipo propio (§5.1).
- **Solo no consume víveres.** Un mercenario sin contrato (ofrecido o libre, también en columna camino de su campamento) no gasta víveres; con contrato come como cualquiera.
- **Lo que le pone un jugador es un préstamo** (§3.7).
- Se retiraron las tablas de objetos de los rangos 4 y 5 (`BOTIN_OBJETOS.rangoMercenario`, entrada 68): no hay mochila donde recibirlas.

> **Implementado en Rust (2026-12-03, entrada 86): la reposición pagada.** Las reglas puras en `mercenarios::contrato::precio_reponer` y el parámetro en `Datos::reposicion_por_soldado`; qué se puede reponer ahora y
> a qué precio, en `Nucleo::reponibles` (`nucleo/sequito/reposicion.rs`), que usan la orden y la vista (`Nucleo::precios_de_reponer` en la puerta del Séquito); la orden, en el mismo fichero.

### 3.7 Equipo del mercenario: propio, prestado y la pieza a elegir

**Equipo propio por trabajo** (decisión del autor del 2026-12-03). Empieza en **tier I**. Recibe una pieza forjada para su **peor hueco** (solo si es mejor que la que lleva) en dos momentos:

- **Al subir de nivel**, una por cada nivel que sube.
- **Al completar un contrato** (el plazo vence; el despido y lo que lo acaba desde el mundo no cuentan; un contrato de 1 día vale como uno de 7), la **pieza de 1 entre 3**: se le ofrecen hasta
  `equipoPropio.eleccionPiezas` (3) piezas, de **huecos distintos**, del hueco que va peor al que va mejor (solo las que mejoran lo que lleva); **quien lo manda** elige una con
  `elegir_pieza_de_mercenario` (comando 164: mercenario, hueco; `mercenario.sin_eleccion` si no hay pieza pendiente para él o ya no tiene cargo sobre la plaza; `mercenario.pieza_invalida` si el hueco no
  es el de ninguna) en `equipoPropio.eleccionHoras` (72 h) y las otras se descartan. Si pasa el plazo, o el mercenario es contratado de nuevo antes, se pone la del peor hueco (la primera). Si no hay quien mande, se
  pone sola. La elección sobrevive al contrato, que ya acabó; si el mercenario se retira del mundo (§3.1), se descarta. Hechos `mercenarios.eleccion_pieza` y `mercenarios.pieza_elegida`; la vista de
  quien decide es `Heroe.elecciones_pieza` (§10).

El **tier** de la pieza forjada es el **mínimo** entre el tope por nivel (I por debajo del 10; II del 10 al 19; III del 20 al 29; IV del 30 al 39; V desde el 40: `equipoPropio.nivelesDeTier`) y el tope por
**Era** (la mayor que ha alcanzado alguna Facción, como al forjar). Sin nada que forjar (el tier I no tiene recetas) no pasa nada. La **montura** mejora como cualquier objeto, pero no se forja. Las reglas de
forja son del crate `objetos` (`mejora`); aquí está lo que mira el mundo. Lo que la pieza sustituye se descarta: no hay mochila donde guardarlo. Lo **prestado** no cuenta como suyo.

**Quien manda** a un mercenario es su comandante (en el contrato personal y en el cedido) o, en un contrato de plaza, **quien lo firmó mientras siga teniendo cargo sobre esa plaza**
(`Nucleo::quien_decide`). Es quien elige la pieza (aquí), gasta los premios de tropa (§8.3) y reparte sus puntos de atributo (§8.6).

**Equipo prestado: el comandante** (`Contrato::comandante()`: el contratante del personal o a quien está cedido el permanente) elige lo que lleva cada mercenario de su Séquito y lo **fija**: el mercenario no
lo cambia hasta que el comandante lo suelta o acaba el contrato. Lo que no está fijado lo elige el mercenario como siempre. Las cuatro órdenes son de la cuenta del héroe, llevan el candado de batalla (el comandante y el mercenario no han de estar en una) y fuera del Séquito del héroe dan `mercenario.sin_contrato`.

- **Prestar** (`equipar_a_mercenario`, `EquiparAMercenario`, comando 250: mercenario, casilla). Han de estar **juntos** en una plaza, un pueblo o un campamento (`mercenario.no_juntos`) y cumplir las condiciones de equiparse un héroe (`equipo.*`, `heroe.en_batalla`): la pieza ha de caber en el hueco, su clase, su categoría y su requisito de fuerza o nivel valen igual. **Toda pieza viene de la mochila del comandante, que se la presta** (el mercenario no tiene mochila: ya no hay piezas «suyas» que ponerle desde ella). Vale para los siete huecos: arma, casco, torso, guantes, pantalones, botas y montura. El hueco queda **fijado**. La pieza propia que el mercenario llevaba ahí **se aparta** (`Fijado.prestadas`: guarda la propia de cada hueco prestado) y vuelve a su sitio al acabar el préstamo; si ya había una prestada en ese hueco, la prestada vuelve al comandante. Si el cambio movería otro hueco fijado (poner un arma de otra clase retira lo que no le sirve), `mercenario.fijado` hasta soltarlo; un arma cuya clase sacaría armaduras del mercenario se rechaza (`equipo.incompatible`): no hay mochila donde ponerlas.
- **Loadout** (`fijar_loadout_de_mercenario`, `FijarLoadoutDeMercenario`, 251: mercenario, escuadras). Con las mismas condiciones de lugar que equipar (juntos, `mercenario.no_juntos`; `equipo.*` y `heroe.en_batalla`), el comandante elige entre las escuadras que el mercenario **ya tiene** (no se prestan) un loadout con las reglas de `guardar_loadout` (sin repetidas ni ajenas y dentro del Liderazgo del mercenario) y queda como su loadout activo, llamado «Séquito». Repetir el vigente no cambia nada. Es el que usa al salir con su comandante (§3.4).
- **Soltar** (`soltar_equipo_de_mercenario`, 252: mercenario, hueco; `soltar_loadout_de_mercenario`, 253: mercenario). Quitan la fijación y el mercenario vuelve a elegir. Soltar no pide sitio. Soltar una pieza prestada la devuelve (abajo) y el mercenario se pone de nuevo la suya; si por la clase del arma eso moviera otro hueco fijado, `mercenario.fijado`. Soltar lo que no está fijado no cambia nada.

**Candado.** Con un hueco fijado, `equipar_objeto` y `desequipar_objeto` del mercenario que lo cambien o lo vacíen (también como efecto de equipar otro hueco) son `mercenario.fijado`; con el loadout fijado lo son `guardar_loadout` y `borrar_loadout` sobre ese loadout. Lo demás lo sigue eligiendo. Una pieza prestada no se vende, se tira, se forja ni se pasa: lleva puesta y fijada.

**Devolución y consigna.** Las piezas prestadas salen del mercenario y vuelven a la **mochila del comandante** cuando él las suelta, las sustituye por otra, acaba el contrato personal (despido, plazo, o el comandante deja de ser jugador) o el cedido vuelve al pool (§6.7); el mercenario se pone de nuevo la pieza que llevaba. **Si no caben en la mochila van a su consigna** (`Heroe.consigna`): nunca se pierde nada. Se recogen de la consigna con `recoger_de_la_consigna` (`RecogerDeLaConsigna`, comando 254: casilla; `consigna.sin_pieza` si no hay nada en esa casilla, `mochila.llena` si la mochila no tiene sitio). El hecho `mercenarios.prestamo_devuelto` dice el hueco y el destino (`mochila` o `consigna`). Al acabar no se rechaza nada: primero vuelve todo lo prestado y luego su arma al mercenario (lo que su clase no admita se descarta). Las fijaciones dejan de valer. Un fin aplazado por una batalla (§7) aplaza también la devolución.

**Estado.** `EstadoContratos.fijado` (por mercenario, sin entrada si no hay nada fijado): por hueco, la pieza propia apartada, y el loadout fijado. Viaja en la foto. Hechos: `mercenarios.fijado` (el mercenario, el comandante, `que` = el hueco o `loadout` y si queda fijado) y `mercenarios.prestamo_devuelto`, que oyen el mercenario y su comandante; el cambio de equipo da además `heroe.equipo_cambiado`.

## 4. Los trabajos

Tabla de datos que el motor lee (`TRABAJOS_MERCENARIOS`, §17): cada trabajo con la clase de objetivo que lleva su contrato, su orden inicial y las órdenes que admite después (§6.4). Un id que no es un `Trabajo` del motor
hace fallar la carga. Quién firma qué va en código, porque depende del cargo (§3.2). Desde el 2026-12-12 no hay trabajos por objetivo (`defender`, `escoltar`, `atacar`, `acompanar`): el qué hacer lo dicen las órdenes (§6).

| Trabajo | Tipo | Objetivo del contrato | Orden inicial |
|---|---|---|---|
| `temporal` | temporal (1, 3 o 7 días) | la Facción | ninguna |
| `permanente` | permanente | la Facción | ninguna |
| `servicio_personal` | temporal (1, 3 o 7 días) | el héroe que lo contrata (§3.4) | `unirse` a su comandante |

## 5. Temporal y permanente

| | Temporal | Permanente |
|---|---|---|
| Pago | por adelantado al firmar; no se devuelve nunca; **no llega al mercenario** | pago único al firmar (`permanentePct`, caro a propósito); no se devuelve |
| Residencia | sigue en su campamento (el Séquito, donde reside su comandante, §3.4) | la plaza que elige quien firma, desde la firma y sin cooldown; después solo cambia con `mudar` (§6.2) |
| Duración | uno de los plazos de la tabla, prorrogable | hasta el despido |
| Órdenes | las que admite su trabajo (§6.4) | las mismas |
| Reclutar | no recluta (§3.6) | no recluta (§3.6) |
| Quién lo firma | Rey, Embajador o el cargo de la plaza (§3.2) | Rey o Embajador |

**El contrato es de la plaza** de la que cuelga (§2) y la **Facción** lo paga: si quien firmó pierde el cargo o se va, lo manda quien ocupe ahora ese cargo. Ordenan a un contrato de plaza los cargos de esa
plaza y el Rey y el Embajador; despiden y prorrogan solo esos (§6.5). Si la plaza **cae**, los temporales acaban y los permanentes pasan a la capital (§7).

### 5.1 La tarifa y el pago

Valor del mercenario = `oroPorNivelHeroe` × su nivel real (también por encima del 255, desde el 2026-12-21) + lo que costaría hoy reclutar en su campamento cada escuadra suya **con la escuadra completa** (precio de
`Campamentos_Mercenarios.md` §5.2, sin recargo de reputación ni descuento) + el **precio de catálogo** de su equipo propio (lo que lleva puesto y es suyo, y lo suyo que apartó un préstamo; no lo
prestado). **Tarifa** = ⌈valor × `tarifaPct` del plazo (o `permanentePct`) × `tarifaPct` del rango × `factorOroPct`⌉, en oro
entero. La calcula el motor (`Nucleo::tarifa_de`); nadie fija precio. El tablón la muestra para cada plazo y para el permanente con el valor de ese momento.

> **Implementado en Rust (2026-11-08, tanda 69, T2):** la tarifa baja a un cuarto (`MERCENARIOS_CONTRATO.factorOroPct`, 25: se multiplica por 25/100 antes de redondear hacia arriba a oro entero; `mercenarios::contrato::tarifa`) y se puede pagar en **monedas del héroe**: `tarifa_en_monedas` = el oro ya reducido × `monedasPorOro` (100) monedas, y el tablón (`TarifaMercenario`) lleva las dos, `oro` y `monedas`, de cada plazo y del permanente. Cifras provisionales, a calibrar con el batch.

**De dónde sale el pago** (orden con `pagar_con` = `almacenPersonal` | `carro` | `monedas` | `almacenPlaza` | `fondoPlaza` | `vale`, opcional; desde el 2026-11-03 también desde dentro del campamento donde reside, como en su mercado). Siempre paga **quien firma**, nunca el mercenario:

- Sin `pagar_con`: el carro de la columna que lleva si va en una (a la puerta, o dentro de un campamento de visita) y, si no (dentro del campamento donde reside), su almacén personal.
- `almacenPersonal`: el almacén personal **del firmante**, solo en el campamento donde reside, dentro o con su columna a la puerta (`almacen_personal.fuera_de_tu_residencia` en otro).
- `carro`: el que lleva allí: el de su columna a la puerta o dentro; en el campamento donde reside sin columna, el que trajo al entrar (y si no trajo oro, `mercenarios.sin_oro`).
- `almacenPlaza` (2026-11-08, tanda 69, §8): el oro del **almacén de la plaza** desde cuya taberna se contrata (§3.3), a la tarifa en oro; no se puede en el campamento ni al prorrogar (`orden.forma_invalida`). Si el almacén de la plaza no llega, `mercenarios.sin_oro`.
- `fondoPlaza` (2026-11-12, diseño del autor del mismo día): el **fondo de monedas de la plaza** desde cuya taberna se contrata, donde entra el impuesto de su forja (`Asentamiento.forja.fondo`). Se paga como `almacenPlaza`: desde dentro de la Taberna activa de una plaza de su Facción, con el campamento en su región (§3.3), y firma el Rey, el Embajador o el Gobernador, dentro (el Tesorero, que fija la forja, no firma: otro cargo, `no_autorizado`); en el campamento y al prorrogar, `orden.forma_invalida`. Paga la **tarifa en monedas**, como `monedas`, pero del fondo; si no llega, `mercenarios.sin_fondo`. El hecho `mercenarios.contratado` las lleva en `monedas` (`oro` 0). Una plaza sin Taberna acumula el fondo, pero no lo gasta hasta tenerla.
- `vale` (2026-12-03): un **vale de contrato de 7 días** de la mochila de quien firma paga la firma entera, sin tarifa (los hechos `mercenarios.contratado` llevan `oro` y `monedas` a 0). Solo vale con plazo de 7 días (otro plazo, o sin vale en la mochila, `mercenario.sin_vale`), en cualquier sitio donde se pueda firmar como con `monedas`, tanto en un temporal como en un Séquito; no al prorrogar ni al juramentar (`orden.forma_invalida`). Todo héroe humano nace con uno y la misión H19 da otro, así que el primer contrato de la cuenta sale gratis (Objetos_Del_Heroe §3.5).
- `monedas` (2026-11-08, tanda 69): las monedas del héroe que firma (`Heroe.monedas`), a la tarifa en monedas, **en cualquier sitio** donde pueda firmar o prorrogar (no pide carro ni almacén personal). Si no le alcanzan, `heroe.sin_monedas`. Vale al contratar y al prorrogar; los hechos `mercenarios.contratado` y `mercenarios.prorrogado` llevan `oro` y `monedas` (uno de los dos es 0).

**Lo pagado, oro o monedas, desaparece** (2026-12-03): no entra en el almacén personal del mercenario (no lo tiene), ni en sus monedas, ni en ningún otro sitio. Nunca se devuelve.
*(Antes de esa fecha el oro entraba en el almacén personal del mercenario y el temporal lo gastaba como residente de su campamento; las monedas pasaban a las suyas. Ya no.)*

### 5.2 Lo que deja la firma

El mercenario sale del tablón, recibe la ciudadanía con su marca (la `sequito` en el personal, que solo la tiene si su comandante tiene Facción) y, si es permanente, pasa a **residir en la plaza elegida**,
sin cooldown. **Llega con su tropa completa** (§3.6). El contrato de plaza nace **sin orden** (disponible, §6.8) y el personal con su inicial, `unirse` a su comandante (§6.4), con su renombre de plazo ya apuntado en el contrato
(§8.2) y sus citas en la cola. Su ficha suma un contrato firmado. Hecho `mercenarios.contratado` a la Facción y al mercenario (con el oro y el campamento; en el Séquito, al comandante y al mercenario).
Con el tablón por debajo del mínimo, nace otro mercenario (§3.1).

## 6. Las órdenes de mando

Una orden le dice al mercenario qué hacer y le da permiso en el motor para lo que sin ella se le rechaza. **El motor la cumple** (§6.8): da los pasos con las mismas órdenes que daría un jugador
(salir, marchar, entrar, guarnecer, atacar, unirse…) y por el despacho de siempre, así que valen las guardas (§6.6).

### 6.1 Las tres órdenes y el permiso que dan

| Orden | Objetivo | Qué le deja hacer | Plazo |
|---|---|---|---|
| `guardar` | plaza, pueblo, avanzada o caravana de su Facción | guarnecer esa avanzada **sin residir en su madre**; adjuntarse a esa caravana o cederle escuadras de escolta; entrar en una batalla en el bando que defiende ese objetivo | no |
| `atacar` | **solo** un campamento de bandidos (`mercenario.objetivo_invalido` con otro: los mercenarios no atacan plazas, ejércitos, caravanas, pueblos ni avanzadas) | `Atacar` ese campamento (exterior, fundacional o de descontento, [`Orden_Publico.md`](Orden_Publico.md) §6); entrar en una batalla en el bando que lo ataca | `plazoOrdenHoras` |
| `unirse` | convocatoria o ejército de su Facción; el héroe comandante (Séquito: «Contigo», §3.4) | unirse a ese y a ningún otro | no |

Sin una orden que le dé permiso, **solo se defiende**: «en defensiva» no es un estado, basta con que el motor rechace `Atacar` y unirse sin ella
(`mercenario.sin_orden`), porque nunca abre combates solo.

### 6.2 Acciones de mando

Se aplican al momento y no quedan como orden.

**Mudar a un permanente** (`mudar_mercenario`). El Rey o el Embajador (`mercenario.sin_alcance`) cambian a un **permanente** (`mercenario.tipo_de_contrato`) a otra plaza de la Facción (`mercenario.objetivo_invalido`), a
distancia y sin cooldown: es un **traspaso** del contrato entre plazas (su contrato pasa a colgar de la nueva). Si guardaba la plaza vieja, su `guardar` pasa a la nueva. Hecho `mercenarios.mudado`, al mercenario y a quien lo mudó.

**Despedir** (`despedir_mercenario`): acaba el contrato (§7). Lo hacen el Rey, el Embajador y los cargos de la plaza de la que cuelga el contrato (`gestiona`; otro, `mercenario.sin_alcance`), a distancia;
en el personal, solo su comandante.

**Mudar a un cedido** (§6.7) es `mercenario.cedido`.

**Prorrogar** (`prorrogar_contrato`). Alarga un **temporal** (`mercenario.tipo_de_contrato`) vigente y sin fin aplazado (`mercenario.sin_contrato`) otro plazo de la tabla, sin cortes. Lo hacen los mismos que pueden despedirlo
(el Rey, el Embajador y los cargos de su plaza), **en persona** (el contrato personal, también a distancia con monedas: §3.5): en el campamento base del mercenario o con su columna a `radioPuerta` de la de él (`campamento.fuera_de_la_puerta`), pagando la tarifa de ese plazo
con el rango de hoy. En el campamento base paga como al contratar (§5.1, `pagar_con`); junto a la columna del mercenario, con el carro de la suya, que solo usa su Líder (`columna.solo_el_lider`, desde el 2026-11-29, como en el campamento) (`heroe.sin_columna` si no va en
una; `almacen_personal.fuera_de_tu_residencia` si pide el almacén personal). El renombre de ese plazo se suma al del contrato, y el mercenario llega con su tropa completa. Hecho `mercenarios.prorrogado` a la Facción y al mercenario.

### 6.3 El ciclo de una orden

Cada contrato tiene como mucho una orden vigente. Acaba de cuatro modos, y en todos vuelve la **inicial** del contrato: para el de plaza **ninguna** (queda disponible, §6.8) y para el del Séquito `unirse` a su comandante:

- **Cumplida**: un `atacar` es **un solo ataque**. Se cumple al resolverse la primera batalla en la que él ataca ese campamento de bandidos, gane o pierda (`tras_batalla`, llamada en los nueve
  caminos que resuelven una batalla). Queda sin orden y, si es de plaza, vuelve solo a su plaza.
- **Caducada** (`mercenarios.orden_caducada` con su motivo): `plazo` (vence `atacar` sin haber atacado), `objetivo` (desapareció o un `guardar`/`unirse` dejó de ser de la
  Facción), `salida` (estuvo dentro del ejército o la convocatoria que acompañaba y ya no lo está: se deshace el ejército o se cancela la convocatoria) o `cesion` (§6.7). Se mira al
  cerrar cada versión, solo para las órdenes cuyo objetivo o Facción tocó la transición (`vigilar_ordenes`). Quitarlo de una escolta (`quitar_mercenario_de_caravana`) también acaba su `guardar` de esa caravana.
- **Terminada** (`terminar_orden_mercenario`, 2026-12-12): ver abajo.
- **Sustituida** por otra válida.

**Terminar** (`terminar_orden_mercenario`, comando `TerminarOrdenMercenario`, 206 con subcódigo 60; proto `OrdenTerminarOrdenMercenario`, 252). La da quien podría dar la orden vigente: el mismo alcance (§6.5) y la misma regla de rango
(`mercenario.orden_de_mas_rango`). Lleva **de 1 a 16 mercenarios** sin repetir (`mercenario.lista_invalida`), cada uno con contrato con su Facción (`mercenario.sin_contrato`), a su alcance (`mercenario.sin_alcance`) y con una orden que terminar
(`mercenario.sin_orden`; la inicial del Séquito, «Contigo», no es una orden que se termine). **Todo o nada**, y el rechazo nombra al mercenario. Al terminar, el de plaza queda sin orden y vuelve solo a su plaza; el del Séquito, con «Contigo». Si
guardaba una caravana, sale de ella como con `quitar_mercenario_de_caravana`; si iba con un ejército o una convocatoria, sale de ellos. Hecho `mercenarios.orden_terminada` (con `terminada_por`), al mercenario y a quien dio la orden.

Una convocatoria que **parte** convierte en ejército lo que se acompañaba: las órdenes `unirse` a ella pasan al ejército nuevo, con su `unido`. Lo mismo con un ejército que se une a otro: las órdenes `unirse` a él pasan al que lo absorbe. Solo
caducan si la convocatoria se cancela. Hechos `mercenarios.orden_cumplida` y `mercenarios.orden_caducada`, al mercenario y a quien la dio.

### 6.4 Qué admite cada trabajo

La tabla `TRABAJOS_MERCENARIOS` (§17) da a cada trabajo su orden inicial y las órdenes que admite después (`mercenario.orden_fuera_de_contrato` si no): el temporal y el permanente, `guardar`, `unirse` y `atacar` (bandidos); el
servicio personal, `guardar` y `unirse`. La orden inicial es `unirse` a su comandante en el servicio personal y en el cedido (§6.7), y **ninguna** en el contrato de plaza.

### 6.5 Quién ordena qué y el rango

Un contrato de plaza lo ordenan **los cargos de esa plaza, el Rey y el Embajador**; el personal, solo su comandante.

| Cargo | A quién alcanza | Qué órdenes |
|---|---|---|
| Rey, Embajador | a todos los mercenarios de la Facción | todas |
| General de P | contratos de P (también los permanentes que residen en P) | `guardar` de lo que cuelga de P, `atacar` bandidos, `unirse` solo a lo que encabeza él |
| Gobernador de P | contratos de P | `guardar` de lo que cuelga de P, `atacar` bandidos |
| Maestro de Caravanas de P | contratos de P | `guardar` de caravanas de P |

Fuera de su alcance, `mercenario.sin_alcance`. Una orden la sustituye quien tiene **igual o más rango** que el cargo con el que se dio (`mercenario.orden_de_mas_rango`); General y
Gobernador tienen el mismo rango para sustituir una orden vigente, así que manda la última. Para elegir con qué cargo se firma o se ordena (2026-12-21), con igual rango va primero el General y, si no, el primero de la lista, sea cual sea el orden de entrada. Quien no tiene orden (el de plaza, disponible) no tiene rango que respetar: lo manda cualquier cargo que lo alcance. La inicial del Séquito no lleva rango: la sustituye el comandante. La orden de quien deja el
cargo sigue vigente con el cargo con el que se dio hasta que acaba. Despedir y prorrogar, como se dijo en §6.2: el Rey, el Embajador y los cargos de la plaza del contrato.

En el servicio personal (§3.4) ordena **solo el comandante**, sin cargo y sin rango (la orden la sustituye él siempre); ningún cargo de la Facción alcanza al mercenario de otro (`mercenario.sin_alcance`). Para `unirse` a su columna, el mercenario puede entrar en el ejército o la convocatoria donde va su comandante.

**Ordenar** (`ordenar_mercenario`). Una orden lleva **de 1 a 16 mercenarios** sin repetir (`mercenario.lista_invalida`) y es la misma para todos; se da a distancia. Antes de tocar nada se comprueba cada uno: contrato
vigente con la Facción de quien ordena (`mercenario.sin_contrato`), objetivo que existe y vale para la orden (`mercenario.objetivo_invalido`; `atacar` solo vale contra bandidos), alcance, trabajo que la admite y rango.
Si uno falla no entra ninguna y el rechazo lo nombra. Quien ya tiene esa misma orden (tipo y objetivo) se queda como está; si la tienen todos, no cambia nada. Un hecho
`mercenarios.ordenado` por mercenario, que oyen él y quien la dio. **Dar una orden despierta al mercenario**: el motor lo mueve para cumplirla (§6.8).

**Plaza tomada por los rebeldes** ([`Orden_Publico.md`](Orden_Publico.md) §10): con `orden.plaza_tomada` se rechaza firmar en su taberna (la firma desde la taberna de una plaza, §3.3, se pague con lo que se pague), comprar miradas, informes o rumores en ella (`CompraIntel`) y dar órdenes a los mercenarios de contrato de **su** plaza; tampoco se manda `guardar` a su plaza, a sus pueblos, avanzadas ni caravanas. Los mercenarios del pool de la plaza se quedan en ella y la defienden sin recibir órdenes.

En un **cedido** (§6.7) ordena solo su comandante, sin cargo ni rango; ni el Rey ni el Embajador ni ningún otro cargo lo alcanzan (`mercenario.sin_alcance`), y `atacar` es `mercenario.orden_fuera_de_contrato` aunque su trabajo, el permanente, lo admita. `terminar_orden_mercenario` sigue las mismas reglas de alcance.

### 6.6 Lo que un marcado no hace

El motor da los pasos del mercenario por el despacho de siempre, así que valen las guardas: viven en una sola función antes del despacho (`rechazo_por_contrato`), con un `match` exhaustivo sobre `Comando`:
toda orden nueva obliga a decidir. La administración no pasa por ellas. Un mercenario con contrato nunca hace nada de esto por su cuenta, y lo que hace con permiso lo hace solo con la orden que se lo da:

| Orden | Para un marcado |
|---|---|
| `DeclararGuerra`, `Atacar` con `declara_guerra` | nunca (`mercenario.prohibido`): solo ataca con la guerra ya declarada |
| Encargos del tablón ([`Participacion.md`](Participacion.md) §5) | no los cuelga, retira, premia (`encargo.sin_cargo`), acepta (`encargo.no_elegible`) ni cobra (`encargo.nada_que_cobrar`) |
| `Atacar` | con `atacar` de ese campamento de bandidos (`mercenario.sin_orden`) |
| `UnirseAEjercito`, `UnirseEnCampo`, `UnirseAConvocatoria` | con `unirse` de ese ejército o esa convocatoria |
| `UnirseABatalla` | con `guardar` del objetivo, en el bando que lo defiende; con `atacar`, en el que lo ataca; sin orden y dentro de su plaza (disponible), en el que la defiende |
| `AdjuntarCaravana`, `PartirConvocatoria` con caravanas, `AsignarEscolta`, `EntrarEnCaravana`, `GuarnecerAvanzada` | con `guardar` de esa caravana o esa avanzada (`EntrarEnCaravana` solo la da el motor) |
| `CederLiderazgo` a un marcado | nunca (`mercenario.marcado`) |
| `ReclutarTropa` en una plaza con el almacén cerrado a ciudadanos | nunca (`almacen.cerrado`) |

Lo demás lo hace como cualquier ciudadano de su Facción: moverse, entrar en sus plazas, guarnecer pueblos, comerciar, usar el almacén de la plaza (el personal, no: §3.4). **Líder de ejército**: la sucesión automática (`sucesor_automatico`) prefiere a un conectado sin marca, luego a cualquiera sin marca, luego a un conectado y por último a cualquiera,
así que un marcado solo manda si en la columna no queda nadie sin marca. **Desde el 2026-12-11 (Víctor), tampoco se queda de Líder:** cuando a un ejército que encabeza un marcado se le une un héroe sin marca (en la puerta, en campo, por petición o al partir con una convocatoria), el mando pasa al primero sin marca de la columna por antigüedad, con el hecho `columna.liderazgo_cedido` de siempre; si se une otro marcado, nada cambia. *Rust: `Nucleo::mando_fuera_de_mercenarios` (`nucleo/uniones.rs`), llamada desde `fusionar_columnas` y la rama de unirse de `aplicar_salida`; prueba en `nucleo/tests/mercenarios_fin.rs`.*

### 6.7 La cesión

Un **permanente** de la Facción se cede al Séquito de un ciudadano. Los permanentes sin ceder son el **pool**: no es un lugar, siguen a las órdenes de los cargos (§6.5).

**Proponer** (`proponer_cesion`). El Rey o el Embajador (`mercenario.sin_alcance`) proponen ceder un permanente vigente de su Facción y sin fin aplazado (`mercenario.sin_contrato`; el temporal, `mercenario.tipo_de_contrato`) a un ciudadano jugador de la misma Facción, que puede ser quien propone (un bot, `mercenario.solo_jugadores`; otro, `mercenario.objetivo_invalido`). Un mercenario tiene como mucho una propuesta abierta y no se propone a uno ya cedido (`mercenario.cedido`). La propuesta dura `plazoCesionHoras` (48): al vencer caduca y el mercenario sigue en el pool. No reserva plaza ni mueve al mercenario, que sigue trabajando.

**Responder** (`responder_cesion`). Solo contesta a quien se propuso (`mercenario.sin_cesion` si no hay propuesta sin contestar suya). Rechazar borra la propuesta. Aceptar es gratis y pide una plaza libre en su Séquito (`mercenario.sequito_lleno`; las plazas que reservan otras cesiones aceptadas cuentan): el mercenario queda cedido, sus órdenes se cancelan y empieza con `unirse` a su comandante («Contigo», §3.4). Con el mercenario en batalla (él o su tropa) la plaza se **reserva** y la cesión se hace al acabar; si entonces su comandante ya no es ciudadano de la Facción, caduca.

**Mientras está cedido**: lo ordena solo su comandante (§6.5); nadie lo muda (`mercenario.cedido`); cuenta una sola vez en el tope de permanentes de la Facción (§11); el contrato sigue siendo de la Facción (y de su plaza), que no pierde la ciudadanía del mercenario, y los miembros ven quién tiene cedido a quién (§10). **Sigue las reglas de los personales** (decisión del autor del 2026-12-03): obedece a su comandante, entra en su ejército, se equipa con lo que él le presta (§3.7) y gana lealtad con él (§8.5); los almacenes de plaza los usa como el permanente que es. La cesión la hace el Rey o el Embajador; **no se puede juramentar** a un cedido (§3.5).

**Acabar** (`acabar_cesion`). Lo hacen el Rey, el Embajador (la revocan) o su comandante (la devuelve); a cualquier otro, `mercenario.sin_alcance`, y si no está cedido, `mercenario.sin_cesion`. Vuelve al pool al momento, **sin despido ni espera de recontrato**, con la orden inicial de su contrato. En batalla se aplaza hasta que acaba (`devolucion_aplazada`; repetirlo no cambia nada). También vuelve al pool, sin más, si su comandante deja la Facción o deja de ser ciudadano de ella, o deja de ser jugador (`FijarControlador` a `Bot`). Un cambio de Rey no la toca.

Si acaba el contrato permanente (§7), sale del Séquito y de la Facción como cualquier permanente y su comandante se entera (`mercenarios.terminado`); la propuesta abierta de un permanente que acaba se borra.

Hechos: `mercenarios.cesion_propuesta` (el mercenario, quien propuso y a quien: `propone`, `vence`), `cesion_respondida` (`acepta`, `reservada`; los mismos tres), `cesion_caducada` (los mismos tres), `cedido` y `cesion_acabada` (el mercenario, su comandante y la Facción entera, con la clave `faccion`). Todos llevan `mercenario` y `comandante`.

### 6.8 Lo que hace el motor con la orden

Decisión del autor del 2026-12-03 («mercenarios al motor»). El mercenario **no piensa**: obedece la orden y vuelve a su campamento. Todo en `nucleo/contratos/conducta.rs` (el paso, puro, en
`mercenarios::conducta::paso`); «Contigo» es del Séquito (§3.4).

- **Sin contrato**: no caza ni se mueve; espera ofrecido en su campamento (§3.1).
- **Con contrato, según la orden**:
  - `unirse` a su comandante («Contigo»): entra y sale con él, se une a su columna y entra en el ejército en preparación (§3.4).
  - `guardar` un sitio: marcha hasta él, entra en la plaza o el pueblo, **deja su tropa en la guarnición** de un pueblo o una avanzada o **escolta** una caravana (entra en ella con su columna entera: §6.9); si se abre una batalla donde puede defender lo que guarda, se une antes que nada.
  - `atacar` unos bandidos (solo contratos de plaza): marcha hasta su campamento y lo ataca **una vez**; nunca declara la guerra. Al cumplirse queda sin orden.
  - **Sin orden y de plaza (disponible)**: el que está fuera de su plaza **vuelve solo a ella** y, dentro, se queda. Dentro de su plaza la defiende si la atacan y cuenta la medalla Muralla (§9) como si la guardara; solo se defiende (§6.1). Disponible es el contrato de plaza sin orden, sin ceder y sin fin aplazado.
- **Si no puede**, reintenta con una cita `SucesoContrato::Conducta` cada `reintentoConductaMinutos` (10; también para un objetivo que se mueve).
- **Al terminar el contrato** vuelve al campamento base, repone y se ofrece de nuevo (§3.1).
- **Lo despiertan** los avisos de la puerta (llega su columna, acaba una batalla suya, se abre una donde puede defender lo que guarda), una cita al nacer o cambiar su orden (la firma,
  `ordenar_mercenario`, el cierre de una orden, la vuelta de la inicial, `terminar_orden_mercenario`) y el reintento. No hay bucle que los recorra: una cita que queda vieja no encuentra contrato ni orden y no hace nada.
- Al salir de su campamento lleva las escuadras con soldados, sin candado y fuera de la guarnición que caben en su Liderazgo, o las de su loadout fijado si su comandante le fijó uno (`mercenarios::conducta::que_lleva`). Salir y entrar cambian dónde está, así que tras ellos vuelve a mirar.

### 6.9 Los mercenarios en la escolta de una caravana: un solo ente

Decisión del autor del 2026-12-07 (Peticiones del playtest, §7). Un mercenario puede ir **dentro** de una caravana comercial o de acarreo con su columna entera (tropa, carro y víveres). Sustituye a la antigua cesión de escuadras del mercenario (`Paso::Escoltar` ya no cede tropa): esa cesión sigue existiendo solo para los héroes que no son mercenarios (`AsignarEscolta`).

- **Estado.** `Caravana.escolta_mercenarios` lista a quienes van dentro y su ubicación es `Ubicacion::Caravana(id)`. Al entrar, su columna sale del mapa con su tropa, su carro y sus víveres (como al entrar de visita en una plaza, `quedar_dentro_de_visita`): sin posición ni plan propios, fuera de la rejilla de encuentros y de la vista. Su posición es la de la caravana. Al salir, la columna reaparece donde ella esté.
- **Velocidad.** La caravana viaja a la velocidad del más lento de los suyos (el carro más lento o la columna de su mercenario más lento) y su plan se reescala al entrar o salir uno.
- **Camino 1: armando la caravana.** Con la caravana parada en su origen (`Disponible` o `Esperando` con encargo), `anadir_mercenario_a_caravana` mete a un mercenario **presente en la plaza**: del pool de la plaza que quien la da puede mandar, o de su Séquito. Le da la orden `guardar` de esa caravana (con las reglas de siempre: rango, trabajo, alcance) y entra; un residente saca antes su columna con su tropa como al salir al mundo. Lo comprueba todo antes de tocar nada. `quitar_mercenario_de_caravana` lo saca quien lo puso (su comandante, quien firmó su contrato o quien le dio la orden): dentro del origen queda en la plaza; en ruta, en el mapa donde esté la caravana.
- **Camino 2: con la caravana en marcha.** La orden `guardar` de una caravana hace que el mercenario salga, la alcance (se vuelve a apuntar en cada reintento) y **entre al llegar a `radioEncuentro`** (`entrar_en_caravana`, 167: solo la da el motor). Si la caravana está parada en su origen y él está presente, entra directamente.
- **Cuándo salen.** Con un encargo se quedan vuelta tras vuelta; en un viaje suelto salen dentro de la plaza al volver (`Llegada::Casa`); al terminar el encargo o cancelarse la preparación, también en la plaza. Si su contrato acaba en ruta sale en el mapa; si se pierde la caravana, salen en el mapa donde estaba.
- **Comida.** Comen de los víveres de su propia columna.
- **Conquista.** Si la plaza del origen cambia de dueño, los mercenarios de sus caravanas salen al mapa donde estén (sin su orden de escoltarla) y no pasan al conquistador; y al salir «en la plaza» solo entran en ella si su puerta les deja pasar, si no salen al mapa.
- **Sin enganchar.** Una caravana con mercenarios dentro no se engancha a un ejército (`caravana.con_mercenarios`).
- **Combate.** La escolta de tropa y los mercenarios defienden juntos, en el mismo combate numérico y en la misma batalla de Unity (el ticket lleva sus héroes con su tropa y sus columnas en el bloqueo). Una caravana con mercenarios cuenta como escoltada por héroe para el saqueo de bandidos (con la orden de guardarla, su tropa es la escolta que se mide con el campamento: [`Orden_Publico.md`](Orden_Publico.md) §7.3). La medalla Buen camino y la Campaña cuentan como siempre (quien tiene `guardar` de ella al llegar).
- **Rechazos nuevos.** `caravana.con_mercenarios`, `mercenario.no_esta_presente`, `mercenario.ya_va_en_caravana`, `mercenario.no_va_en_la_caravana`.
- **Hechos.** `mercenarios.entra_en_caravana` y `mercenarios.sale_de_caravana` (`enLaPlaza`).

> **Implementado en Rust (2026-12-07).** `nucleo/escolta_mercenaria.rs` (mecanismo), `nucleo/contratos/escolta.rs` (las órdenes), `contratos/conducta.rs` + `mercenarios::conducta::paso` (el camino 2). La foto lleva `escolta_mercenarios` tras `escolta` de cada caravana y la ubicación con la etiqueta 6, sin cambiar la magia. En el contrato, `Caravana.escolta_mercenarios`, `UbicacionHeroe.caravana_id` y las órdenes 237/238. **Atajos:** la velocidad del mercenario se mide al entrar o salir uno (si su tropa cambia en ruta el plan no se rehace hasta el siguiente cambio); una caravana cuyo plan no ha empezado no se reescala.

## 7. El ciclo del contrato

Acaba por **plazo** (cita `Vence`), por **despido** o por lo que le pasa al mundo, que se mira al cerrar cada versión solo si la transición tocó alguna Facción, plaza o batalla
(`vigilar_fines`). De más grave a menos:

| Motivo | Cuándo |
|---|---|
| `faccion_perdida` | ya no es ciudadano marcado de la Facción del contrato (la administración, una anexión, una fusión) o ella ya no existe |
| `plaza_perdida` | **la plaza de la que cuelga cae o cambia de dueño y es un temporal**, o es un permanente y la Facción se queda sin plazas (sin capital a la que ir) |
| `sin_ciudadanos` | en la Facción no queda ningún ciudadano sin marca |
| `plazo` | vence el temporal (también el personal retenido que se queda sin tiempo, §3.5) |
| `despido` | `despedir_mercenario`: el Rey, el Embajador o los cargos de la plaza del contrato, a distancia; en el personal, su comandante (`mercenario.sin_contrato`, `mercenario.sin_alcance`) |

**Plaza caída** (decisión del autor del 2026-12-03): los **temporales** de esa plaza acaban (`plaza_perdida`); los **permanentes** pasan a residir en la **capital** de la Facción y su contrato pasa a
colgar de ella (sin perder nada), y solo terminan si era la última plaza. Los personales no cuelgan de ninguna plaza y no los toca.

**En mitad de una batalla**, el fin se **aplaza** hasta que la batalla acaba; el primero que llega es el que se cumple. Desde el 2026-11-29 (decisión del autor) también si quien combate es su tropa y no él (la guarnición de una avanzada atacada, la escolta de una caravana en batalla): al acabar el contrato se mudaría con ella y la sacaría de la batalla. Despedir a quien ya tiene un fin aplazado no cambia nada.

Al acabar: se separa de su convocatoria (si la lidera, se cancela) y de su ejército donde esté, cediendo antes el mando si es su Líder; sale de la Facción en el mismo instante y deja
lo que la ciudadanía le daba (sus guarniciones de pueblo y, desde el 2026-12-01, la de avanzada y la escolta cedida a sus caravanas, que vuelven intactas a su campamento: el temporal que guardaba una avanzada la seguía guarneciendo sin Facción); el **permanente** vuelve a residir en su **campamento base**, sin cooldown, y el temporal sigue en el suyo; quien está
dentro de un lugar que ya no le admite sale al mapa con su carro. **Nunca se devuelve nada.** Si el fin es un despido, empieza la espera de recontrato en esa Facción (o con ese comandante). Se apunta en su
ficha (terminado o despido) y lo que toque de renombre (§8.2), y queda un `Terminado` que se puede valorar durante `valoracionHoras`. Si acaba por su **plazo**, se le ofrece la pieza a elegir (§3.7); los puntos de atributo
que quien manda no repartió se reparten solos (§8.6); lo prestado vuelve (§3.7). Después **vuelve a su campamento base y se ofrece de nuevo** (§3.1). Hecho `mercenarios.terminado` con su motivo, a la
Facción y al mercenario.

Un **permanente sin plaza de su Facción donde residir** (la perdió y la Facción no tiene otra, o la administración lo mudó) vuelve a su campamento base **sin perder el contrato**, una sola vez: ya allí no se le vuelve a mudar (2026-11-29: se le mudaba en cada versión y se le vaciaba la guarnición de avanzada). Si
la Facción tiene otras plazas, la reubicación de siempre ya lo dejó en una.

## 8. Progresión

### 8.1 Por qué

Cada campamento tiene un solo edificio militar y solo ofrece las tropas cuya tecnología ha llegado a él (`Campamentos_Mercenarios.md` §5.1). Para que un mercenario sea útil desde el primer contrato y crezca, tiene una progresión propia: renombre (§8.2), rangos con leva propia y premios de tropa (§8.3), medallas (§9)
y equipo propio por trabajo (§3.7).

### 8.2 Renombre y valoración

El renombre es la experiencia propia del mercenario, aparte del nivel del héroe y de la experiencia de cada escuadra. Solo se gana bajo contrato:

| Qué hace | Renombre |
|---|---|
| Termina un temporal sin despido | el del plazo (`plazos[].renombre`), sumado por cada plazo firmado o prorrogado |
| Su bando gana una batalla contra bandidos en la que está su tropa (asalto a un campamento, o su asalto a una caravana o a una columna) | `renombre.victoria.bandidosPorNivel` por nivel del campamento |
| Su bando gana cualquier otra batalla en la que está su tropa | `renombre.victoria.otras` |
| Cada grado nuevo de una medalla | `renombre.gradoMedalla` |

La victoria cuenta con cualquier orden o sin ella, también «Contigo», con números y jugada en Unity (ahí, solo quien participó), y una sola vez por batalla. Un empate no da nada, ni
escoltar, defender o acompañar sin batalla. Con números no gana el que entra herido; en una batalla jugada gana todo el que participó, también si cae en ella. Con números cuenta todo el que va sano en el bando que gana, también si el tope de héroes lo deja fuera.

**Por guarnición.** Si gana el defensor (sin empate), cobra también el mercenario bajo contrato con alguna escuadra de guarnición con soldados al empezar la batalla, aunque no esté allí y aunque esté herido: una vez por batalla,
tenga las escuadras que tenga, y no otra más si ya cuenta por estar presente. Vale en el asedio de una plaza, el ataque a un pueblo o una avanzada, el intento de ocupación y el levantamiento, con números y jugada. Es **solo renombre**:
ni medallas, ni Mando, herida, monedas, experiencia de héroe, prestigio o conducta. La tropa de serie y la de quien no es mercenario no dan nada.

**Cuándo se apunta.** El renombre de las batallas y el de las medallas se apuntan en la ficha **en el momento** y no se pierden con el despido. El del plazo de un **temporal** se guarda en
el contrato y se apunta **al acabar**, salvo con despido, que lo pierde. El renombre nunca baja de 0, el rango alcanzado no baja y los premios ganados
se quedan.

**Valoración** (`valorar_mercenario`). Mientras dura `valoracionHoras` tras el fin, quien firmó el contrato o el Rey de esa Facción (`mercenario.sin_alcance`; en el personal, su comandante) lo valora una vez (`mercenario.sin_valoracion` si no hay
contrato acabado de ese mercenario con su Facción, ya se valoró o pasó el plazo):

- **Buena**: suma lo apuntado de ese contrato × (`buenaPct` − 100) / 100, cuenta una valoración buena en el historial y la medalla Bien valorado.
- **Mala**: quita lo apuntado × (100 − `malaPct`) / 100 (con `malaPct` 0, todo lo apuntado), cuenta una mala y, si ese contrato contó Palabra cumplida, se la descuenta del contador
  (el grado ganado no baja).
- **Sin valorar**: queda como se apuntó.

Un despido y un permanente no apuntan nada al acabar, así que su valoración solo cuenta para el historial y la medalla. Hecho `mercenarios.valorado` a la Facción y al mercenario, con
quién valoró, si fue buena y el renombre que de verdad sumó o quitó (una mala no quita más del que tiene la ficha).

### 8.3 Rangos, leva propia y premios de tropa

| Rango | id | Renombre | Al llegar | Tropa que se puede elegir con un premio | Tarifa |
|---|---|---|---|---|---|
| 1 | `a_sueldo` | 0 | la leva propia | — | ×1 |
| 2 | `lanza` | 100 | un premio de tropa | escalón ≤ 2 | ×1,2 |
| 3 | `capitan` | 300 | un premio de tropa | escalón ≤ 3 | ×1,5 |
| 4 | `veterano` | 700 | un premio de tropa | escalón ≤ 4 | ×1,8 |
| 5 | `senor_de_la_guerra` | 1500 | un premio de tropa | escalón ≤ 5 | ×2,2 |

Si un renombre salta varios rangos de golpe, da un premio y un hecho `mercenarios.rango_subido` por cada uno, en orden. **El Liderazgo no cambia con el rango** (decisión del autor):
es igual para todos los héroes.

- **Leva propia.** Al nacer (§3.1) recibe gratis, una sola vez, una escuadra completa y **suya** de cada tropa de `levaPropia`, en su campamento; si ya tenía una de esas
  tropas, se la completan (una escuadra por tropa en toda la partida). Gana experiencia y no se pierde al mudarse. La **repone gratis** (§3.6). Hecho `mercenarios.leva_recibida`. Encarece su tarifa, porque es tropa suya.
- **Premio de tropa** (decisión del autor del 2026-12-03). Se gana **uno por cada rango alcanzado** (del 2 al 5) y **uno por cada grado nuevo de una medalla** (§9); son acumulables (`FichaMercenario.premios`). Lo gasta
  **solo quien manda al mercenario** (§3.7: el comandante, o el firmante de un contrato de plaza), con `elegir_premio_de_tropa` (`ElegirPremioDeTropa`, comando 243: mercenario, tropa), eligiendo entre las **tropas que se
  entrenan hoy en su plaza** (la de residencia del comandante, o aquella de la que cuelga el contrato de plaza: un edificio suyo activo y del nivel que pide la tropa, con su tecnología adoptada por la Facción, mire
  la infraestructura y no las existencias: el premio no cuesta nada) **hasta el escalón del rango del mercenario** (columna de arriba). La lista que se le ofrece (`tropas_de_premio`) deja fuera las tropas de las que ya tiene escuadra. Rechazos: quien no manda, `mercenario.sin_alcance`; **sin contrato los premios no
  se gastan** (se acumulan: `mercenario.sin_contrato`); sin premio, `mercenario.sin_premio`; sin plaza donde entrenarla, `mercenarios.sin_plaza`; tropa que no se entrena o pasa del escalón, `mercenario.fuera_de_licencia`;
  la escuadra en batalla, `escuadra.en_batalla` (el resultado la dejaría con los supervivientes de los que entraron y se perderían el premio y los soldados); si ya tiene escuadra de esa tropa, aunque vaya a medias, el premio no se gasta (`mercenarios.al_tope`).
  Cambia el premio por una escuadra completa y suya de esa tropa, que nace en su campamento (la orden devuelve la escuadra nueva). Hecho
  `mercenarios.premio_reclamado`, al mercenario y a quien manda. La vista de quien manda lleva los premios que quedan y las tropas que puede elegir hoy (`Contrato.premios`, `Contrato.tropas_de_premio`, §10).
- Ya no hay **licencia de reclutar** (el mercenario no recluta, §3.6) ni **objetos de los rangos 4 y 5** (§3.6).

### 8.4 Mando del comandante

El **Mando** es la carrera del héroe jugador que lleva un Séquito (§3.4), de 1 a 50, aparte del nivel del héroe, de su Liderazgo y del renombre de sus mercenarios. **Solo abre plazas del Séquito** y nunca baja. Se guarda como su XP de Mando (`EstadoContratos::mando`) y el nivel y las plazas se calculan de ella (`mercenarios::datos::ReglasMando`, bloque `MANDO_SEQUITO`, §17): pasar del nivel n al siguiente cuesta `costeBase + costePorNivel × (n − 1)`, y llegar al nivel n, `10 × (n − 1) × (n + 8)` con las cifras de hoy (el 10 → 1.620, el 25 → 7.920, el 50 → 28.420). Plazas: 1 en el nivel 1, 2 en el 10, 3 en el 25 y 4 en el 50.

| Actividad | XP |
|---|---:|
| Batalla contra otra Facción | `batalla` (+ `victoriaBatalla` si gana su bando) |
| Asedio (la batalla es contra una plaza) | `asedio` (+ `victoriaAsedio`); no suma la de batalla |
| Batalla contra bandidos (un campamento, o su emboscada o su saqueo a una caravana) | `bandidos` (+ `victoriaBandidos`) |
| Defensa efectiva: defender con `guardar` lo atacado (o, disponible, su plaza) y no perder | `defensa`, además de la de la batalla |
| Escolta que llega a destino con `guardar` de su caravana | `escolta` |
| Entrenar, moverse, dar órdenes, contratar o estar desconectado | 0 |

Condiciones: el comandante (el de `Contrato::comandante()`) y al menos un mercenario de su Séquito han de estar entre los héroes de su bando que participaron en la batalla; no se multiplica por el número de mercenarios; la derrota conserva la XP base. La batalla se cuenta una vez, al resolverse (`tras_batalla`), y la escolta, al llegar a destino la caravana que guarda (`escolta_llega`; no pide que el comandante esté en ella), y la defensa, al ganar la batalla en que guardaba. Un comandante desconectado (`presencia.fuera` o con la salida del mundo pedida) no gana nada. Hechos `mercenarios.mando_xp` (la XP ganada, el total, el nivel y los mercenarios del Séquito que participaron) y, si cruza un nivel, `mercenarios.mando_nivel` (el nivel y las plazas), que oye solo el comandante.

### 8.5 Lealtad

Cada pareja de comandante y mercenario tiene su lealtad, de 0 a `tope` (100), en `EstadoContratos::lealtad`. Empieza en 0, se conserva al acabar el contrato, no baja por inactividad y vale también para los cedidos (se cuenta siempre por `Contrato::comandante()`). No cambia atributos, Liderazgo ni reclutamiento, y la medalla «Leal» (§9) es otra cosa. Cifras en `LEALTAD_SEQUITO` (§17; `mercenarios::lealtad`, `ReglasLealtad`). **Da dos cosas más** (decisión del autor del 2026-12-03): la **retención** al vencer un contrato personal (§3.5) y el **juramento** al llegar al tope (§3.5).

| Qué pasa | Lealtad |
|---|---:|
| Día de servicio activo: un día en que la pareja ganó XP de Mando (§8.4), una vez al día | `diaDeServicio` (+1) |
| Victoria conjunta: la batalla que gana el bando en que están el comandante y el mercenario (y por tanto da XP de Mando), hasta `victoriasPorDia` (3) al día | `victoria` (+2) |
| Renovación del contrato personal, a mano o automática (§3.5), hasta `renovacionesPorDia` (1) al día | `renovacion` (+2) |
| Despido de un contrato personal, cuando se cumple (con una batalla en marcha, al acabar ella) | −`despidoAnticipado` (10), sin bajar de 0 |
| Derrota, inactividad, devolución al pool, vencimiento | 0 |

«Día» es el día del mundo (de 00:00 a 00:00). Como la XP de Mando, la lealtad solo se gana con el comandante conectado.

| Lealtad | Descuento en el contrato personal |
|---|---:|
| 0 a 24 | 0 % |
| 25 a 49 | 5 % |
| 50 a 74 | 10 % |
| 75 a 99 | 15 % |
| 100 | 20 % |

El descuento rebaja la tarifa en oro del contrato personal y de su renovación (y del juramento) entre esa pareja (a oro entero, hacia arriba; las monedas salen de ese oro) y nunca la de una plaza. El comandante ve su lealtad con cada mercenario de su Séquito y el descuento que da en `Heroe.lealtades`, y el mercenario la suya con su comandante en `Heroe.lealtad_con_comandante`; el tablón sigue enseñando la tarifa sin descuento.

### 8.6 Puntos de atributo

Los **puntos de atributo** que gana un mercenario al subir de nivel dependen de si tiene contrato (decisión del autor del 2026-12-03):

- **Con contrato**, esperan en su héroe a que **quien lo manda** (§3.7) los reparta con `repartir_puntos_de_mercenario` (`RepartirPuntosDeMercenario`, comando 165: mercenario, fuerza, destreza, armadura,
  vitalidad), con las mismas reglas que `repartir_puntos` (`heroe.puntos_negativos`, `heroe.puntos_insuficientes`…; sin contrato o sin alcance, `mercenario.sin_contrato`). Los que faltan por repartir
  los lleva `Contrato.puntos_por_repartir` (§10).
- **Sin contrato**, y los que queden al terminar el contrato (sea cual sea el fin), se reparten **solos según su clase** (`repartoAtributos`, §17): de uno en uno, al atributo al que más le toca y, si ese
  ya está en el tope, al siguiente. Lo que no quepa en ninguno se queda. El reparto solo, al acabar o sin contrato, no da hecho; el de quien manda da `mercenarios.puntos_repartidos`, a quien reparte.

## 9. Medallas

Logros con tres grados (bronce, plata, oro) que no se pierden; el grado nunca baja y cada grado nuevo da su renombre la primera vez **y un premio de tropa** (§8.3). Tabla `MEDALLAS_MERCENARIOS` (§17). Hecho
`mercenarios.medalla` con su id y grado.

| Medalla | Cuenta uno cuando |
|---|---|
| Palabra cumplida | acaba por **plazo** un temporal (una mala valoración de ese contrato lo descuenta) |
| Cazador de bandidos | gana un ataque contra un campamento de bandidos, con o sin orden de atacarlo |
| Muralla | defiende el objetivo de su `guardar`, o su propia plaza si está disponible dentro de ella, en una batalla que el atacante no gana |
| Buen camino | llega a destino una caravana que guardaba, yendo en su escolta cedida (la adjunta a una columna no viaja sola y no «llega») |
| Campaña | se deshace el ejército de su orden `unirse` (se desarma a la puerta de un lugar o se queda sin nadie) o se cancela esa convocatoria, estando él dentro hasta el final |
| Bien valorado | recibe una valoración buena |
| Leal | sus días seguidos como permanente de la misma Facción, contados a los 7, 30 y 90 días de la firma (citas `Leal`); el contador guarda la racha más larga |

## 10. Qué ve cada uno

**El mercenario no tiene el ámbito `FACCION`**: lo suyo le llega por su `HEROE` (y, como no tiene cuenta, solo lo leen quien lo manda y la administración).

| Dónde | Qué lleva |
|---|---|
| Su `HEROE` | su contrato (`Heroe.contrato`, con la orden vigente), su ficha entera (con el renombre del siguiente rango, la cuenta de cada medalla y el umbral del grado siguiente, el historial y los premios), la Facción que le paga en su forma pública (nombre y sigilo, sin miembros, contratos, relaciones, propuestas ni tecnología) y lo **de esa Facción** a lo que apuntan su contrato o su orden: la plaza, el pueblo, la avanzada, la caravana, el ejército o la convocatoria. Le llega en cuanto firma o recibe la orden, y sale de su `HEROE` al acabar |
| `Asentamiento.contratos` | los contratos vigentes **de esa plaza**, en su interior, en la plaza propia de la `FACCION` y en `ADMIN` (un marcado no la recibe); sin los Séquitos personales, que no cuelgan de ninguna plaza, y con los cedidos, que sí (quién tiene cedido a quién). **Ya no hay `Faccion.contratos`** (2026-12-03). La marca de cada miembro sigue en `MiembroFaccion.marca` |
| El héroe público (`VISTA`) | la marca (`Heroe.contratado`) y la ficha reducida: rango, renombre y grado de cada medalla, nunca el historial ni el contrato. Desde el 2026-12-14, solo a los de su Facción; los de otra los ven en el informe de inspección de su columna (`InspeccionColumna.heroes`), con la marca y la ficha de cuando se inspeccionó (2026-12-21, foto `BAN93`): si el contrato acaba dentro de los 10 minutos del informe, este lo sigue enseñando como estaba. |
| Cesión | el contrato de un cedido va en `Asentamiento.contratos` con `comandante_id` (lo ven los miembros) y, mientras la cesión espera su aplazamiento, `devolucion_aplazada`; el cedido lo lleva también en `Heroe.sequito` de su comandante y la propuesta pendiente (`PropuestaCesion`: mercenario, comandante, quién la hizo, cuándo vence, si ya se aceptó) en `Heroe.cesiones` de a quien se propuso y, en `Contrato.cesion`, en el contrato del mercenario |
| Séquito | el comandante ve sus contratos de Séquito en `Heroe.sequito`, en su orden de prioridad, y en cada uno lo que lleva el mercenario (`Contrato.equipamiento`; **no hay mochila**: `Contrato.mochila` está retirado, reservado el 24), sus escuadras con su tropa, soldados, nivel, el Liderazgo que gastan y si van en su loadout activo (`escuadras`), su Liderazgo (`liderazgo`), su nivel (`nivel`) y su ficha entera con el rango, el renombre y las medallas (`ficha`, 2026-12-26: la del héroe público solo llega con él a la vista) y dónde está (`ubicacion`), solo ahí: ni en `Asentamiento.contratos` ni en el `Heroe.contrato` del mercenario (salvo `ubicacion`, que desde el 2026-12-12 va también en `Asentamiento.contratos` para escoltar y guarnecer con los del pool que están en la plaza), y el `HEROE` del comandante se vuelve a mandar con cualquier cambio del mercenario (2026-12-02); qué huecos están fijados (`equipo_fijado`, sin el campo `prestada`: toda pieza fijada es suya y en préstamo) y el loadout fijado (`loadout_fijado_id`); en qué ejército en preparación va (`convocatoria_id`) y si se le puede añadir (`disponible_para_ejercito`); los premios y las tropas que puede elegir hoy (`premios`, `tropas_de_premio`); los puntos por repartir (`puntos_por_repartir`); la retención (`retenido_hasta_ms`) y el juramento (`juramentado`); el mercenario ve en su contrato qué tiene fijado (`equipo_fijado`, `loadout_fijado_id`); el mercenario ve a su comandante en `Contrato.comandante_id` (con `faccion_id` y `puesto_firma` vacíos); la marca `sequito` va en `Heroe.contratado`; los hechos personales los oyen los dos y no la Facción (clave `comandante` en lugar de `faccion`); su Mando (`Heroe.mando`: XP, nivel y plazas) va solo en su `HEROE` (y en `ADMIN`); su lealtad con cada integrante (`Heroe.lealtades`), la del mercenario con su comandante (`Heroe.lealtad_con_comandante`) y si la renovación automática está activa (`Contrato.renovacion_automatica_dias`) van también solo en esos `HEROE`; desde el 2026-12-03, en cada contrato personal sin juramentar del `Heroe.sequito`, lo que cuesta hoy renovarlo por cada plazo de la tabla y juramentarlo (`Contrato.tarifas`, en oro y en monedas, con el descuento de lealtad), para que el comandante vea el precio antes de pagar; y, desde el mismo día, los soldados de cada escuadra completa (`EscuadraDelSequito.unidades`), lo que cuesta reponerla (`EscuadraDelSequito.precio_reponer`) y reponer todas (`Contrato.precio_reponer_todo`), en monedas y solo mientras se puede reponer ahora (§3.6): aparecen y desaparecen cuando el comandante o el mercenario entran o salen o cambian sus escuadras |
| Quien manda (`HEROE`) | `Heroe.elecciones_pieza`: las piezas que ha de elegir tras completar un contrato, con sus cifras y su plazo (§3.7); `Contrato.premios`, `tropas_de_premio` y `puntos_por_repartir` en el contrato que ve (el de plaza, en `Asentamiento.contratos`); `Heroe.consigna`: las piezas prestadas que no cupieron en su mochila (solo el héroe propio y `ADMIN`) |
| `CAMPAMENTO` (desde dentro) | el tablón: cada ofrecido con su ficha entera, su nivel (`OfertaMercenario.nivel`, campo 9, desde el 2026-12-14: su héroe de la `VISTA` ya no lo lleva para quien no es de su Facción; al subir de nivel se reenvía), su tropa (la suya, no la prestada), si está herido, lo que lleva puesto (`OfertaMercenario.equipamiento`, campo 8, desde el 2026-12-03: los siete huecos, lo mismo que es público en su héroe de la `VISTA`, sin mochila ni atributos; equipar o quitar una pieza, o la pieza propia que gana al subir de nivel, vuelve a mandar el tablón) y la tarifa de cada plazo y del permanente |
| `ASENTAMIENTO` (el interior de una plaza con Taberna activa) | `Asentamiento.mercenarios_region`: el tablón de **todos** los campamentos de la región de la plaza juntos, **gratis** y con la forma del anterior; cada oferta lleva el `campamento_id` donde se ofrece (`OfertaMercenario.campamento_id`, campo 7, que también va en el tablón del campamento). Sin Taberna activa el campo va vacío (`proyeccion/interior.rs`, `proyeccion/mercenarios.rs::tablon_de`) |
| Nunca | quién le valoró ni para quién trabajó: el historial da cifras, no nombres |

Lo **enemigo** que ataca le llega solo por sus ojos (su `VISTA`): no ve el interior de la plaza, el carro ni la composición del rival por tener la orden.

**Memoria de mapa.** Su `VISTA` es la personal. Sus ojos alimentan la memoria de la Facción mientras dura el contrato, pero su memoria personal no se transfiere ni se borra al
firmar y sigue creciendo con sus ojos, y al irse no se lleva la de la Facción (excepción a `Niebla_De_Guerra.md` §4.3).

## 11. Otras reglas

- **Encargos y Participación**: no cuelga ni acepta encargos del tablón, no puntúa en el tablón del cerco y **no gana Participación** ([`Participacion.md`](Participacion.md), `un_mercenario_con_marca_no_acepta_encargos`). Sus misiones personales siguen como siempre.
- **Conquistas**: una plaza que toma es de su Facción; como no puede ser Gobernador, queda sin Gobernador hasta que el Rey nombre uno.
- **Guarniciones**: como ciudadano guarnece pueblos y entra en las plazas de su Facción; las avanzadas, con `guardar` de esa avanzada.
- **Almacén de la plaza**: el permanente lo usa como cualquier ciudadano; cerrarlo a los ciudadanos también le corta el reclutamiento en ella.
- **Vetos**: la plaza puede vetar a un permanente que reside en ella; vetarlo le quita esa residencia y vuelve a su campamento base **sin perder el contrato**.
- **Herido**: se le puede contratar herido (el tablón lo muestra) y el plazo corre igual.
- **Levas**: el héroe del jugador nace con las tres del escalón 1 (`Heroe_Y_Tropa.md` §3); un mercenario no las necesita (repone gratis, §3.6).
- **Muchos permanentes** (decisión del autor): cuentan como residentes para la nobleza; lo que frena es el precio (`permanentePct`) y el **tope de permanentes de la Facción** según su nivel (`Diplomacia_Facciones.md` §3.5, `TOPE_PERMANENTES`: de 15 a 50): firmar otro con el tope alcanzado o superado es `mercenario.tope_permanentes` (no cuentan los temporales; una Facción por encima no despide a nadie). El tope es **por Facción**, aunque el contrato cuelgue de una plaza.

## 12. El modelo en el motor

`Estado::contratos` (`EstadoContratos`, todo en `BTreeMap`; nadie de fuera de `contratos/` y `sequito/` lo lee: `tests/frontera_mercenarios.rs`):

| Campo | Qué guarda |
|---|---|
| `ofertas` | por héroe: el campamento de su tablón y desde cuándo |
| `contratos` | por héroe (un contrato por mercenario, sin id propio): el contrato vigente |
| `fichas` | por héroe: la ficha de progresión; nace con su aparición y no se borra (salvo si lo retira el máximo, §3.1) |
| `esperas` | por (mercenario, contratante): hasta cuándo no se le puede recontratar tras un despido |
| `terminados` | por (mercenario, contratante): el último contrato acabado mientras se puede valorar |
| `cesiones` | por mercenario: la propuesta de cesión abierta (`Cesion`: a quién, quién la hizo, hasta cuándo y si ya se aceptó con la plaza reservada) |
| `mando` | por comandante: su XP de Mando (§8.4); nace con la primera que gana y no baja |
| `prioridad_sequito` | por comandante: el orden en que fijó su Séquito (§3.4) |
| `lealtad` | por (comandante, mercenario): su lealtad (§8.5) y lo ganado hoy para los topes diarios (`Lealtad`); nace con la primera que se gana y se conserva al acabar el contrato |
| `renovacion_auto` | por mercenario con contrato personal: los días del plazo con que se renueva solo (§3.5); sin entrada, apagada; acaba con el contrato |
| `fijado` | por mercenario: el equipo prestado y el loadout que su comandante le fijó (§3.7); sin entrada si no hay nada |
| `contigo` | por mercenario del Séquito con la orden «Contigo»: si su comandante lo añadió al ejército y con qué orden estaba antes, y su cita de seguimiento (§3.4) |
| `elecciones` | por mercenario: la pieza que quien manda está eligiendo tras completar un contrato (§3.7) |

**Contrato**: mercenario, contratante (`Contratante::Faccion(id)` o `Heroe(id)`; `Contrato::faccion()`, `comandante()` y `lo_paga()`), ámbito (`Ambito::Plaza(id)`, la plaza de la que cuelga, o `Personal`), trabajo, objetivo, plazo en días
(ninguno en el permanente ni en el juramentado), quién lo firmó y con qué cargo (`puesto_firma`, ninguno en el servicio personal), cuándo, cuándo vence, campamento base (el de la firma), la orden vigente, el fin aplazado si lo hay, el renombre que lleva acumulado (§8.2), a quién está cedido (`cedido_a`; `comandante()` lo da), si su devolución está aplazada por una batalla, hasta cuándo está retenido (`retenido_hasta`) y si está juramentado (`juramentado`). En un contrato de plaza, `comandante()` es ninguno (o el cedido). Ya no lleva mochila ni paga.

**Objetivo**: `Plaza`, `Pueblo`, `Avanzada`, `Caravana` (una sola clase para caravana, carro de acarreo, encargo y ruta: en el motor todo eso es una caravana), `Bandidos`,
`Ejercito`, `Convocatoria`, `Faccion` o `Heroe`.

**Orden**: tipo (`guardar`, `atacar`, `unirse`), objetivo, quién la dio, con qué cargo (`puesto`; ninguno en la inicial del Séquito), cuándo, cuándo vence (`atacar`) y si el mercenario ya estuvo
dentro de lo que acompaña (`unido`, en `unirse`). El contrato de plaza no tiene orden mientras está disponible. En la vista, `Contrato.trabajo` es `temporal`, `permanente` o `servicio_personal`.

**Ficha**: renombre, rango (1 a 5), premios de tropa sin gastar, contador y grado de cada medalla, historial (firmados, terminados, despidos, valoraciones buenas y malas) y si
ya recibió su leva propia.

**Terminado**: quién firmó, el renombre que se apuntó al acabar, hasta cuándo se puede valorar, si ya se valoró y si ese contrato contó Palabra cumplida.

Los plazos van en la cola (`Carga::Contrato`): el vencimiento del contrato (`Vence`), el de la orden (`VenceOrden`), las citas de la medalla Leal (`Leal`), el vencimiento de una propuesta de cesión (`VenceCesion`), los avisos de vencimiento del contrato personal (`Aviso`), el vencimiento de la pieza a elegir (`VenceEleccion`), la conducta del mercenario (`Conducta`), seguir al comandante (`Seguir`) y la vuelta al campamento (`Volver`). Una cita que quedó vieja
(contrato prorrogado, orden sustituida, contrato acabado) se reconoce porque su instante ya no es el guardado y no hace nada.

**La frontera.** Los dos bloques, `contratos/` y `sequito/` (encima: usa a `contratos`, nunca al revés), tienen **una sola puerta** cada uno (`contratos/puerta.rs`, `sequito/puerta.rs`): el resto del núcleo solo entra por
sus funciones de aviso (`tras_batalla`, `rechazo_por_contrato`, `arranca_la_partida`, `entra_un_jugador_humano`, `columna_para`, `batalla_abierta`…). La conducta pura (decidir qué hace) va en el crate `mercenarios`,
sin estado del núcleo. `tests/frontera_mercenarios.rs` falla si un fichero de fuera lee el estado de contratos o llama a algo que no sea la puerta.

## 13. Órdenes, rechazos y hechos

| Orden (contrato 05) | Comando | Quién |
|---|---|---|
| 173 `contratar_mercenario` | 200 `ContratarMercenario` (mercenario, trabajo, plazo, residencia); 210 si lleva `pagar_con` (`almacenPersonal`, `carro`, `monedas` o, desde la taberna de una plaza, `almacenPlaza` o `fondoPlaza`) | el cargo que firma |
| 174 `prorrogar_contrato` | 201 `ProrrogarContrato` (mercenario, plazo); 211 si lleva `pagar_con` | el Rey, el Embajador y los cargos de la plaza del contrato; el comandante |
| 175 `ordenar_mercenario` | 202 `OrdenarMercenario` (mercenarios, tipo, objetivo) | el cargo que alcanza |
| 252 `terminar_orden_mercenario` | 206 (extendido, subcódigo 60) `TerminarOrdenMercenario` (mercenarios) | quien podría dar la orden vigente (§6.3) |
| 176 `mudar_mercenario` | 203 `MudarMercenario` (mercenario, plaza) | Rey o Embajador |
| 177 `despedir_mercenario` | 204 `DespedirMercenario` (mercenario) | el Rey, el Embajador y los cargos de la plaza del contrato; el comandante |
| 178 `valorar_mercenario` | 205 `ValorarMercenario` (mercenario, buena) | quien firmó o el Rey |
| 204 `priorizar_sequito` | 239 `PriorizarSequito` (mercenarios) | el comandante (§3.4) |
| 205 `proponer_cesion` | 240 `ProponerCesion` (mercenario, a) | Rey o Embajador |
| 206 `responder_cesion` | 241 `ResponderCesion` (mercenario, acepta) | a quien se propuso |
| 207 `acabar_cesion` | 242 `AcabarCesion` (mercenario) | Rey, Embajador o el comandante |
| 230 `elegir_premio_de_tropa` | 243 `ElegirPremioDeTropa` (mercenario, tropa) | quien manda (§8.3) |
| 231 `juramentar_mercenario` | 244 `Juramentar` (mercenario, pagar_con?) | el comandante (§3.5) |
| 208 `configurar_renovacion` | 245 `ConfigurarRenovacion` (mercenario, plazo?) | el comandante (§3.5) |
| 213 `equipar_a_mercenario` | 250 `EquiparAMercenario` (mercenario, casilla) | el comandante (§3.7) |
| 214 `fijar_loadout_de_mercenario` | 251 `FijarLoadoutDeMercenario` (mercenario, escuadras) | el comandante (§3.7) |
| 215 `soltar_equipo_de_mercenario` | 252 `SoltarEquipoDeMercenario` (mercenario, hueco) | el comandante (§3.7) |
| 216 `soltar_loadout_de_mercenario` | 253 `SoltarLoadoutDeMercenario` (mercenario) | el comandante (§3.7) |
| 220 `recoger_de_la_consigna` | 254 `RecogerDeLaConsigna` (casilla) | el héroe (§3.7) |
| 221 `anadir_al_ejercito` | 161 `AnadirAlEjercito` (mercenario) | el comandante (§3.4) |
| 222 `quitar_del_ejercito` | 162 `QuitarDelEjercito` (mercenario) | el comandante (§3.4) |
| 237 `anadir_mercenario_a_caravana` | 163 `AnadirMercenarioACaravana` (caravana, mercenario) | quien lo manda (§6.9): `caravana.no_disponible`, `mercenario.no_esta_presente`, `mercenario.ya_va_en_caravana`, `mercenario.sin_contrato`, `mercenario.sin_orden` |
| 239 `entrar_en_caravana` | 167 `EntrarEnCaravana` (caravana) | el motor, con la autoridad del mercenario que la guarda (§6.9) |
| 238 `quitar_mercenario_de_caravana` | 166 `QuitarMercenarioDeCaravana` (caravana, mercenario) | quien lo puso (§6.9): `mercenario.no_va_en_la_caravana`, `mercenario.sin_alcance` |
| 225 `elegir_pieza_de_mercenario` | 164 `ElegirPiezaDeMercenario` (mercenario, hueco) | quien manda (§3.7) |
| 226 `repartir_puntos_de_mercenario` | 165 `RepartirPuntosDeMercenario` (mercenario, fuerza, destreza, armadura, vitalidad) | quien manda (§8.6) |
| 232 `reponer_mercenario` | 247 `ReponerMercenario` (mercenario, escuadra?) | el comandante (§3.6): `mercenario.sin_contrato`, `sequito.no_estan_juntos`, `sequito.nada_que_reponer`, `heroe.sin_monedas` |

**Retiradas** (2026-12-03; sus números quedan reservados en el proto y no se reutilizan): 171 `ofrecerse_como_mercenario` (comando 198) y 172 `retirar_oferta` (199), porque ninguna cuenta se ofrece;
179 `reclamar_premio_de_rango` (206), sustituida por `elegir_premio_de_tropa`; y 209 `entregar_al_mercenario` (246), porque el mercenario no tiene almacén personal.

Todas son de la cuenta del héroe. Ordenar, despedir, valorar, las tres de la cesión, configurar la renovación, juramentar, priorizar, elegir pieza y premio y repartir puntos **no llevan el candado de batalla** (despedir a quien combate se acepta y el fin se aplaza). Los rechazos `mercenario.*` están en el catálogo 07.

**Quién oye cada hecho**: `ofrecido`, `rango_subido`, `medalla`, `premio_reclamado` (y quien manda), `leva_recibida`, `nacido` y `de_vuelta`, el mercenario; `retirado`, nadie (solo queda en el registro: el mercenario deja de existir); `puntos_repartidos`, quien reparte; `ordenado`, `orden_cumplida`,
`orden_caducada`, `orden_terminada` y `mudado`, el mercenario y quien dio la orden; los de la cesión (§6.7), el mercenario, su comandante y quien la propuso o, en `cedido` y `cesion_acabada`, la Facción; `contratado`, `prorrogado`, `terminado` y `valorado`, la Facción y el mercenario (en el servicio personal, el comandante y el mercenario); `aviso_vencimiento`, `retenido` y `juramentado`, el comandante (y el mercenario en los dos últimos); `sequito.repuesto` (§3.6: `comandante`, `mercenario`, las `monedas` pagadas y `escuadras`, una lista de `[escuadra, soldados sumados]`), el comandante y el mercenario; `eleccion_pieza` y `pieza_elegida`, quien decide; `sigue`, `anadido_al_ejercito` y `quitado_del_ejercito`, el comandante y el mercenario; `fijado` y `prestamo_devuelto`, los dos. Nada público salvo la ficha y la
marca.

## 14. Fuera del motor y pendiente

- **Cerebro de bots**: BotsBrain **pierde** el perfil mercenario (`mercenario.rs`) y el proceso «mercs»: el mercenario es del motor y no necesita cliente. Los bots libres siguen fuera, y los Facciones de bots no contratan.
- **Clientes**: la pestaña «Mercenarios» de la Facción desaparece del cliente de jugador; el botón «Mercenarios» pasa al riel de la plaza (solo si la plaza tiene contratos, que se ven en `Asentamiento.contratos`), contratar desde el tablón, ordenar, prorrogar, despedir y valorar; y el Séquito con las elecciones (pieza, premio, puntos), juramentar, retención, consigna y «Tu Séquito» en la preparación del ejército. El panel de administración pierde su sección de mercenarios. Nada de esto está hecho (pasos 9 y 10 del diseño).
- **Calibración con bots**: tarifas y multiplicadores, renombre, umbrales de rangos y medallas, plazos de orden, de recontrato y de valoración, topes por nivel del equipo propio y reparto de atributos por clase, mínimo y máximo por campamento.
- **Pendiente**: el mercenario no ve más del objetivo enemigo que lo que alcanzan sus ojos.

## 15. Casos límite y decisiones que parecen raras

- **El motor no comprueba que el temporal cumpla**: la valoración y el historial son su reputación.
- **Un ataque, una vez**: la orden `atacar` se cumple aunque pierda; el renombre pide ganar, con orden o sin ella. Cumplida o caducada, el de plaza queda sin orden (disponible) y vuelve a su plaza.
- **Sin orden no es «sin hacer nada»**: el disponible defiende su plaza y vuelve a ella si está fuera (§6.8); lo único que no hace nunca es atacar solo.
- **La orden de un cargo que deja de serlo** sigue vigente hasta que se cumple, caduca o la sustituye alguien con rango.
- **Un campamento no tiene puerta ni vetos**: contratar no depende de relaciones.
- **El pago desaparece** (decisión del autor del 2026-12-03): el mercenario no tiene almacén ni mochila donde recibirlo.
- **Un contrato de 1 día completa como uno de 7** para ganarse la pieza a elegir (§3.7): lo que cuenta es completarlo, no cuánto dura.
- **Un contrato de plaza nunca es «de la Facción»**: aunque lo firme el Rey, cuelga de la plaza donde reside él (§2). Si el Rey no reside en una plaza, no firma (`mercenarios.sin_plaza`).
- **El fin de un contrato de la administración**: quitarle la ciudadanía a un marcado (`FijarFaccionDeHeroe`) acaba su contrato con `faccion_perdida`. El borrado de cuenta no existe en
  el motor.

## 16. Invariantes

- Un mercenario tiene como mucho un contrato, y quien tiene contrato es ciudadano marcado de la Facción del contrato (o su fin está aplazado y se cumple al acabar su batalla).
- Un mercenario es siempre del motor: no tiene cuenta, no se ofrece ni se retira por su orden, y no tiene almacén, mochila ni monedas.
- Un cedido es de un permanente vigente de su Facción y su comandante es ciudadano de ella (o su devolución está aplazada por una batalla); un mercenario tiene como mucho una propuesta de cesión y no la tiene si ya está cedido.
- Un marcado nunca es Rey, Embajador ni titular de un cargo local, y no está en un tablón.
- Un contrato de plaza cuelga de una plaza de su Facción (o su plaza cayó y se resuelve al cerrar la versión); un personal no cuelga de ninguna.
- La orden vigente es de una clase que admite el trabajo del contrato; la inicial no lleva cargo.
- El renombre y los contadores de medalla nunca bajan de 0; el rango, los grados y los premios ganados nunca bajan.
- Un tablón nunca pasa de `maximoPorCampamento` ofrecidos y, tras cada cambio, no baja de `minimoPorCampamento`.
- Ningún recorrido de los contratos ocurre sin que la transición haya tocado lo que puede cambiarlos (`vigilar_ordenes`, `vigilar_fines`); la audiencia de una entidad mira solo los
  marcados de la Facción dueña.
- Pruebas: `crates/nucleo/tests/mercenarios_*.rs` y `sequito_*.rs` (sobre el artefacto de mundo real; el Mando, en `sequito_mando.rs`), `frontera_mercenarios.rs` y las internas de `crates/mercenarios`.

## 17. Parámetros

Las tarifas son porcentajes enteros del valor del mercenario (20 de oro por nivel del héroe más lo que costaría hoy reclutar su tropa completa en su campamento, más el precio de catálogo de su equipo propio); `permanentePct` es caro a propósito
(decisión del autor del 2026-11-01). Los plazos, en horas de mundo. El rango `escalon` es el de la tropa que se puede elegir con un premio de tropa (0: ninguna).

<!-- parametros:MERCENARIOS_CONTRATO -->
```json
{
  "plazos": [
    { "dias": 1, "tarifaPct": 15, "renombre": 10 },
    { "dias": 3, "tarifaPct": 35, "renombre": 25 },
    { "dias": 7, "tarifaPct": 70, "renombre": 50 }
  ],
  "permanentePct": 500,
  "juramento": { "dias": 30, "tarifaPct": 200 },
  "reposicion": { "monedasPorSoldado": [3, 7, 12, 20, 30] },
  "factorOroPct": 25,
  "monedasPorOro": 100,
  "oroPorNivelHeroe": 20,
  "plazoOrdenHoras": 24,
  "reintentoConductaMinutos": 10,
  "esperaRecontratoHoras": 72,
  "valoracionHoras": 72,
  "plazoCesionHoras": 48,
  "renombre": {
    "victoria": { "bandidosPorNivel": 5, "otras": 10 },
    "gradoMedalla": [10, 30, 80]
  },
  "valoracion": { "buenaPct": 150, "malaPct": 0 },
  "rangos": [
    { "id": "a_sueldo", "renombre": 0, "escalon": 0, "tarifaPct": 100 },
    { "id": "lanza", "renombre": 100, "escalon": 2, "tarifaPct": 120 },
    { "id": "capitan", "renombre": 300, "escalon": 3, "tarifaPct": 150 },
    { "id": "veterano", "renombre": 700, "escalon": 4, "tarifaPct": 180 },
    { "id": "senor_de_la_guerra", "renombre": 1500, "escalon": 5, "tarifaPct": 220 }
  ],
  "levaPropia": ["milicia_lanceros", "granjeros", "mineros", "lenadores"],
  "equipoPropio": { "nivelesDeTier": [10, 20, 30, 40], "eleccionHoras": 72, "eleccionPiezas": 3 },
  "repartoAtributos": {
    "lanza_escudo_redondo": { "fuerza": 2, "destreza": 1, "armadura": 3, "vitalidad": 2 },
    "espada_escudo_mediano": { "fuerza": 3, "destreza": 2, "armadura": 2, "vitalidad": 2 },
    "arco_lanza": { "fuerza": 1, "destreza": 4, "armadura": 1, "vitalidad": 2 },
    "hacha_dos_manos": { "fuerza": 4, "destreza": 1, "armadura": 1, "vitalidad": 3 },
    "dagas": { "fuerza": 3, "destreza": 4, "armadura": 0, "vitalidad": 2 }
  },
  "aparicion": {
    "minimoPorCampamento": 3,
    "maximoPorCampamento": 100,
    "porJugadorHumano": 1,
    "reintentoVueltaMinutos": 30,
    "nombres": ["Arkan", "Brenn", "Cador", "Dessa", "Eryx", "Faulk", "Gorm", "Hesta", "Ilar", "Jorvik", "Kaelen", "Lysa", "Marek", "Nera", "Orin", "Perta", "Quill", "Rhona", "Soren", "Talia", "Ulric", "Vessa", "Wulf", "Yara"]
  },
  "contigo": { "reintentoMinutos": 10 }
}
```
<!-- /parametros -->

Las claves del bloque que no son de la firma: `juramento` (`dias` y `tarifaPct` de la tarifa del juramento, §3.5), `reposicion.monedasPorSoldado` (las monedas por soldado de la reposición pagada, por escalón de la tropa del 1 al 5, §3.6; provisional, a calibrar con el batch), `equipoPropio` (`nivelesDeTier`: el nivel desde el que su equipo propio puede ser de los tiers II a V; `eleccionHoras` y `eleccionPiezas`: la pieza a elegir, §3.7), `repartoAtributos` (los pesos por clase del reparto solo de los puntos de atributo, §8.6), `aparicion` (`minimoPorCampamento`, `maximoPorCampamento`, `porJugadorHumano`, `reintentoVueltaMinutos` y la lista de `nombres`, §3.1), `reintentoConductaMinutos` (§6.8) y `contigo.reintentoMinutos` (§3.4). `levaPropia` son las tropas de la leva de su rango 1 (§8.3).

Cada trabajo con la clase de objetivo de su contrato, su orden inicial (ninguna en el de plaza) y las órdenes que admite después.

<!-- parametros:TRABAJOS_MERCENARIOS -->
```json
[
  { "id": "temporal", "objetivos": ["faccion"], "admite": ["guardar", "unirse", "atacar"] },
  { "id": "permanente", "objetivos": ["faccion"], "admite": ["guardar", "unirse", "atacar"] },
  { "id": "servicio_personal", "objetivos": ["heroe"], "inicial": "unirse", "admite": ["guardar", "unirse"] }
]
```
<!-- /parametros -->

Las medallas, con los umbrales de bronce, plata y oro de su contador (cada medalla cuenta uno solo, el de su id).

<!-- parametros:MEDALLAS_MERCENARIOS -->
```json
[
  { "id": "palabra_cumplida", "umbrales": [1, 10, 30] },
  { "id": "cazador_de_bandidos", "umbrales": [3, 10, 25] },
  { "id": "muralla", "umbrales": [3, 10, 25] },
  { "id": "buen_camino", "umbrales": [5, 20, 50] },
  { "id": "campana", "umbrales": [1, 5, 15] },
  { "id": "bien_valorado", "umbrales": [5, 20, 50] },
  { "id": "leal", "umbrales": [7, 30, 90] }
]
```
<!-- /parametros -->

El Mando del comandante (§8.4): `plazas` da las plazas del Séquito desde cada nivel (el último nivel es el tope), `costeBase` y `costePorNivel` la curva y `xp` lo que da cada actividad.

<!-- parametros:MANDO_SEQUITO -->
```json
{
  "plazas": [
    { "nivel": 1, "plazas": 1 },
    { "nivel": 10, "plazas": 2 },
    { "nivel": 25, "plazas": 3 },
    { "nivel": 50, "plazas": 4 }
  ],
  "costeBase": 100,
  "costePorNivel": 20,
  "xp": {
    "batalla": 100,
    "victoriaBatalla": 50,
    "asedio": 200,
    "victoriaAsedio": 100,
    "defensa": 100,
    "escolta": 75,
    "bandidos": 25,
    "victoriaBandidos": 10
  }
}
```
<!-- /parametros -->

La lealtad (§8.5): `avisosHoras` son las horas antes del vencimiento del contrato personal en que se avisa (§3.5), de más a menos; `tope` la lealtad máxima; `diaDeServicio`, `victoria` y `renovacion` lo que suma cada cosa, con `victoriasPorDia` y `renovacionesPorDia` como tope diario; `despidoAnticipado` lo que resta un despido; `retencionHoras` lo que dura la retención al vencer un contrato personal, de `minima` con la lealtad a 0 a `maxima` con la lealtad al tope, en lineal (§3.5); `tramos` el descuento en % desde cada lealtad (el primero, desde 0).

<!-- parametros:LEALTAD_SEQUITO -->
```json
{
  "avisosHoras": [24, 1],
  "tope": 100,
  "diaDeServicio": 1,
  "victoria": 2,
  "victoriasPorDia": 3,
  "renovacion": 2,
  "renovacionesPorDia": 1,
  "despidoAnticipado": 10,
  "retencionHoras": { "minima": 6, "maxima": 48 },
  "tramos": [
    { "desde": 0, "descuentoPct": 0 },
    { "desde": 25, "descuentoPct": 5 },
    { "desde": 50, "descuentoPct": 10 },
    { "desde": 75, "descuentoPct": 15 },
    { "desde": 100, "descuentoPct": 20 }
  ]
}
```
<!-- /parametros -->

## 18. Catálogo de hechos

<!-- eventos -->
```json
["mercenarios.ofrecido", "mercenarios.oferta_retirada", "mercenarios.contratado", "mercenarios.prorrogado", "mercenarios.ordenado", "mercenarios.orden_cumplida",
 "mercenarios.orden_caducada", "mercenarios.orden_terminada", "mercenarios.mudado", "mercenarios.terminado", "mercenarios.valorado", "mercenarios.rango_subido", "mercenarios.medalla",
 "mercenarios.premio_reclamado", "mercenarios.leva_recibida", "mercenarios.cesion_propuesta", "mercenarios.cesion_respondida", "mercenarios.cesion_caducada",
 "mercenarios.cedido", "mercenarios.cesion_acabada", "mercenarios.mando_xp", "mercenarios.mando_nivel", "mercenarios.aviso_vencimiento",
 "mercenarios.fijado", "mercenarios.prestamo_devuelto", "mercenarios.nacido", "mercenarios.retirado", "mercenarios.de_vuelta", "mercenarios.retenido", "mercenarios.juramentado",
 "sequito.sigue", "sequito.anadido_al_ejercito", "sequito.quitado_del_ejercito", "sequito.repuesto",
 "mercenarios.eleccion_pieza", "mercenarios.pieza_elegida", "mercenarios.puntos_repartidos",
 "mercenarios.entra_en_caravana", "mercenarios.sale_de_caravana"]
```
<!-- /eventos -->

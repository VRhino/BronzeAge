# Mercenarios por contrato

> **Implementado en Rust el 2026-11-01 (entrada 48).** Reglas puras en el crate `crates/mercenarios` (`tipos.rs`, `datos.rs`, `contrato.rs`, `orden.rs`, `progresion.rs`); la marca de
> ciudadanía en `crates/politica`; el mundo en `crates/nucleo/src/nucleo/contratos/` (`firma`, `mando`, `fin`, `guardas`, `tropa`, `renombre`); lo que ve cada uno en
> `crates/nucleo/src/proyeccion/mercenarios.rs` y `audiencia.rs`. Foto **BAN54** (hoy BAN73; solo se lee el formato vigente). El canon está en [`Docs/Game/7_Bots_Mercenarios.md`](../Game/7_Bots_Mercenarios.md).
> Todas las cifras son borradores que se calibran con bots (fase 7).
>
> **Implementado en Rust el 2026-12-02 (entrada 82): el Séquito.** El servicio personal de un héroe jugador (§3.4), su renovación y sus avisos (§3.5), la entrega de recursos (§3.6), el equipo y
> el loadout que elige el comandante (§3.7), la cesión de un permanente (§6.7), el Mando (§8.4) y la lealtad (§8.5). Reglas puras en `crates/mercenarios` (`mando.rs`, `lealtad.rs`) y el mundo en
> `crates/nucleo/src/nucleo/contratos/` (`cesion`, `xp_mando`, `lealtad`, `renovacion`, `entrega`, `equipo`). El orden de entrada en batalla está en [`Combate.md`](Combate.md) §3.1, el comandante
> en el ticket en [`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md) §4 y el máximo de miembros y el tope de permanentes en [`Diplomacia_Facciones.md`](Diplomacia_Facciones.md) §3.5. Foto **BAN73**.

## 1. Qué es

Un héroe **bot** que reside en un campamento de mercenarios se ofrece en el tablón de ese campamento, y un cargo de una Facción **humana** lo contrata como **ciudadano con marca** de
esa Facción: para un trabajo concreto (**temporal**) o para formar parte de su ejército (**permanente**). El bot sigue fuera del motor y juega por el contrato 05 como cualquier
jugador: el motor guarda el contrato, cobra la tarifa, aplica las guardas, da permisos con las órdenes y lleva la progresión, pero no comprueba si el bot cumple bien (para eso
están la valoración y el historial, §8.2).

Fuera de esto, y decidido por el autor: alquilar escuadras sin héroe, que un humano se ofrezca, el mercenario como héroe personal de otro salvo el Séquito (§3.4). **Las Facciones de bots no contratan**, y el
contrato es la única vía por la que un bot entra en una Facción humana (`SolicitarIngreso` se lo rechaza, `Diplomacia_Facciones.md` §3.2). La distinción entre bots libres y bots
mercenarios es del cerebro de bots, no del motor: el motor solo sabe si un héroe es bot (`Controlador::Bot`) y si una Facción es de bots (su Rey lo es).

- **Verificado contra:** la rama del hilo de mercenarios, 2026-11-01.
- **Pruebas:** `crates/nucleo/tests/mercenarios_{firma,guardas,mando,fin,tropa,renombre,vistas,foto}.rs`, `crates/nucleo/tests/sequito_{contrato,mando,batalla,maximos,cesion,lealtad,recursos,equipo}.rs` y las internas de cada crate.

## 2. Cómo pertenece a la Facción

Todo mercenario contratado es **ciudadano** de la Facción con una marca, `temporal` o `permanente` (`politica::Marca`, en `Faccion::marcas`); el servicio personal (§3.4) lleva la marca `sequito`, que no es ciudadanía (`Diplomacia_Facciones.md`). Así su Facción
(`HeroeNucleo::faccion`) es la de quien le paga para todo lo que ya depende de ella: encuentros, bando en batalla, puertas, convocatorias, visión y misiones. La marca solo añade
guardas (`Diplomacia_Facciones.md`):

- nunca es Rey: la sucesión y el caso «Facción sin nadie» lo saltan;
- no tiene cargos: ni Embajador ni ninguno local (`mercenario.marcado`);
- no deja la Facción por su cuenta (`DejarFaccion`: `mercenario.marcado`); sale cuando acaba el contrato (§7);
- no cambia de residencia por su cuenta (`CambiarResidencia`, `ResidirEnCampamento` y `DejarResidencia`: `mercenario.prohibido`, desde el 2026-11-29): al temporal lo aloja su campamento y al permanente lo muda el Rey o el Embajador (`mudar`);
- el directorio de Facciones cuenta solo a los ciudadanos **sin** marca (`sin_marca`), y una Facción cuyos ciudadanos sin marca se van todos pierde todos sus contratos (§7).

El permanente **cedido** a un Séquito (§6.7) conserva la marca `permanente`: sigue siendo ciudadano marcado de la Facción y cuenta una vez en su tope de permanentes.

El temporal **sigue residiendo en su campamento** y conserva lo que tiene allí; el permanente reside en la plaza que elige quien firma (§5).

## 3. Quién se ofrece y quién contrata

### 3.1 Ofrecerse (`ofrecerse_como_mercenario`, `retirar_oferta`)

Se ofrece un héroe **bot** (`mercenario.solo_bots`), **sin Facción** (`faccion.ya_pertenece`), que **reside en un campamento** (`mercenarios.no_resides`) y está **dentro** de él
(`campamento.fuera_de_la_puerta`). Entra en el tablón de ese campamento; si ya estaba, no cambia nada. La primera vez nace su ficha y recibe su **leva propia** (§8.3). Mientras está
ofrecido no crea Facción, no pide ingreso y no funda (`faccion.mercenario_ofrecido`). Sale del tablón al retirarse, al ser contratado o al mudarse de residencia. Hechos
`mercenarios.ofrecido` y `mercenarios.oferta_retirada`, al propio héroe.
### 3.2 Quién firma qué

El firmante no elige con qué cargo firma: el motor toma el de más rango de los suyos que pueda firmar ese trabajo sobre ese objetivo (Rey > Embajador > General y Gobernador >
Maestro de Caravanas). «Su plaza» es aquella de la que cuelga el objetivo: la plaza misma, la madre del pueblo o de la avanzada, el origen de la caravana. «Su zona» de bandidos es la
zona de influencia de su plaza (`Nucleo::en_zona`). Un cargo local cuenta solo si el héroe reside en esa plaza y es su titular.

| Trabajo | Rey, Embajador | Gobernador | General | Maestro de Caravanas |
|---|---|---|---|---|
| Defender plaza, pueblo o avanzada | todas | su plaza | su plaza | no |
| Atacar un objetivo | todos | bandidos de su zona | bandidos de su zona y cualquier objetivo de una Facción en guerra con la suya | no |
| Escoltar | todas | su plaza | no | su plaza |
| Acompañar | cualquiera | no | la convocatoria o el ejército que encabeza él | no |
| Permanente | sí | no | no | no |

El Tesorero no contrata. El objetivo ha de ser de una clase que admite el trabajo (`TRABAJOS_MERCENARIOS`) y, además, de la propia Facción (defender, escoltar, acompañar, permanente:
su Facción) o bandidos u objetivo de una Facción en guerra (atacar).

### 3.3 Condiciones, en orden

1. El firmante tiene Facción (`mercenario.sin_alcance`) y no es de bots (`mercenario.faccion_de_bots`).
2. El mercenario está en un tablón (`mercenario.no_ofrecido`) y no tiene Facción (`faccion.ya_pertenece`).
3. **En persona**: el firmante está en ese campamento, dentro o con su columna a `radioPuerta` (`campamento.fuera_de_la_puerta`), y tiene allí con qué pagar (§5.1): el almacén
   personal solo en el campamento donde reside (`almacen_personal.fuera_de_tu_residencia`) y el carro, el que lleva allí (`heroe.sin_columna` si no trae ninguno). No hace falta estar
   dentro de ninguna plaza. **O desde la taberna de una plaza** (siguiente nota).

> **Implementado en Rust (2026-11-08, tanda 69):** si el firmante no está en el campamento, puede contratar desde **dentro de una plaza de su Facción con Taberna activa** (`Nucleo::bolsa_de_firma`, `nucleo/contratos/firma.rs`), sin ir al campamento, siempre que el campamento del mercenario caiga en la **región del relieve de la plaza** (`Nucleo::campamentos_de_la_region`; si no, `mercenario.fuera_de_la_region`). Fuera del campamento y sin esa plaza, sigue siendo `campamento.fuera_de_la_puerta`. Desde la plaza solo se paga con el **almacén de la plaza** (`pagar_con` = `almacenPlaza`, y es lo que se toma si no lleva `pagar_con`), con el **fondo de la plaza** (`fondoPlaza`, 2026-11-12; §5.1) o con **monedas**; con `almacenPersonal` o `carro`, `campamento.fuera_de_la_puerta`. Con el almacén o el fondo de la plaza firma solo el Rey, el Embajador o el Gobernador (la misma condición que la intel de la taberna; otro cargo, `no_autorizado`); con monedas firma el cargo que alcance el trabajo, como siempre (§3.2). El resto de condiciones (de 4 a 7) son las de siempre. Prorrogar sigue siendo en persona (el contrato personal también a distancia, §3.5): `almacenPlaza` o `fondoPlaza` en `prorrogar_contrato` es `orden.forma_invalida`. Ver el tablón de la región es gratis (§10).
4. No hay espera de recontrato de esa Facción con él (`mercenario.recontrato_en_espera`, `esperaRecontratoHoras` tras un despido).
5. El plazo es uno de la tabla en el temporal y ninguno en el permanente (`mercenario.plazo_invalido`); el permanente lleva una plaza de residencia de la Facción y el temporal ninguna
   (`mercenario.objetivo_invalido`).
6. El objetivo existe y vale para el trabajo (`mercenario.objetivo_invalido`), y algún cargo del firmante alcanza (`mercenario.sin_alcance`).
7. Lo que paga (el carro o el almacén personal, o las monedas del héroe) tiene la tarifa (`mercenarios.sin_oro`; con monedas, `heroe.sin_monedas`).

### 3.4 Servicio personal (el Séquito)

Un **héroe jugador** (no bot), con Facción o sin ella y con cargo o sin él, contrata un mercenario del tablón **para sí**: trabajo `servicio_personal`, objetivo `Heroe(él)` (otro objetivo, `mercenario.objetivo_invalido`), plazo de 1, 3 o 7 días (nunca permanente; `mercenario.plazo_invalido`). El contratante es el héroe (`Contratante::Heroe`); sus condiciones son las de §3.3 salvo la 1, la 6 y la espera, que es **por contratante** (`esperas` y `terminados`). Paga él mismo (§5.1): monedas, carro o almacén personal; desde la taberna de la plaza de su Facción solo con monedas (`almacenPlaza` o `fondoPlaza`, `orden.forma_invalida`). La tarifa del tablón es la de siempre, menos el descuento por lealtad de esa pareja (§8.5).

El mercenario entra en su **Séquito**, que tiene las plazas que abre su Mando (§8.4; `Nucleo::plazas_de_sequito`; `Nucleo::sequito_de(heroe)` da sus mercenarios): con el Séquito lleno, `mercenario.sequito_lleno`; un bot no contrata así (`mercenario.solo_jugadores`). Si el comandante tiene Facción, el mercenario recibe en ella la marca `sequito`: no es miembro, no tiene cargos, no alimenta la memoria de mapa de la Facción ni usa los almacenes de plaza (`mercenario.prohibido` al reclutar, cargar, dejar o repostar en ellos). Sin Facción no hay marca; lo público (`Heroe.contratado`) dice `sequito` por el contrato, con o sin ella. Tampoco usa los almacenes de la Facción en pueblos y avanzadas ni en sus caravanas: `cargar_de_pueblo`, `dejar_en_pueblo`, `repostar_en_avanzada`, `depositar_en_avanzada` y `cargar_caravana` son `mercenario.prohibido`, como los de la plaza; comerciar en un mercado y entregar materiales a una obra no se vetan (es comercio y aportación, con lo suyo). No cuenta en las misiones colectivas de la Facción ni de la plaza, ni gana Participación, y no recibe la `FACCION` de su comandante. Si el comandante cambia de Facción, el mercenario le sigue y sus `guardar` caducan; si la deja, pierde la marca.

Un permanente de la Facción puede además llegar al Séquito **cedido** (§6.7); las plazas son las mismas.

Solo el comandante ordena y despide (ningún cargo de la Facción ni la plaza): `unirse` a su columna (el contrato no caduca por ello), `guardar` de la plaza, pueblo, avanzada o caravana de su Facción y `ir_a`; `atacar` es `mercenario.orden_fuera_de_contrato`. Sin `puesto`, sin rango y sin `puesto_firma`. Despedir deja la espera de recontrato de 72 h con ese contratante; valorar es del comandante durante 72 h. El contrato no acaba por el fin del mundo ni por disolverse la Facción. Prorroga el comandante (§3.5). Si el comandante deja de ser jugador (`FijarControlador` a `Bot`, el único modo en que deja de serlo: un héroe no se borra), el contrato acaba en ese instante por `plazo`, sin espera ni penalización.

**Viajar y combatir.** Comandante y mercenario van en una columna normal: el mercenario entra con `unirse_en_campo` a la columna del comandante (ejército), y los víveres y el carro son comunes y la velocidad la del más lento. Sin Facción, las columnas no se juntan, salvo esta: quien se une ha de ser del Séquito de un participante de la columna a la que se une (`columna.otra_faccion` si no). Lo que puede hacer la columna es lo de cualquier ejército (un ejército de dos héroes ataca columnas, caravanas, bandidos, pueblos, avanzadas y plazas; el mínimo de tres es solo el de una formación en campo): una sin Facción no conquista (`combate.sin_faccion`). El mercenario no ataca por su cuenta.

**Orden de prioridad.** El comandante fija el orden de su Séquito con `priorizar_sequito` (`PriorizarSequito`, comando 239): la lista de sus mercenarios, de la primera prioridad a la última, **entera y sin repetidos** (si no, `mercenario.lista_invalida`; un bot, `mercenario.solo_jugadores`; la orden es de la cuenta del héroe, otra cuenta, `no_autorizado`). Repetir el orden vigente no cambia nada. Vale desde ya y no toca una batalla ya abierta, por eso no lleva el candado de batalla. Lo que no nombra (los que entren después) va detrás, por id, y sin fijar nada el orden es el de id. Sale en `Heroe.sequito` en ese orden y en `Nucleo::sequito_de`; vive en `EstadoContratos.prioridad_sequito` (por comandante) y viaja en la foto. No da hecho: el comandante lo ve en su héroe. Decide quién entra antes en una batalla con más héroes que plazas (`Combate.md` §3.1).

### 3.5 Renovar el contrato personal

**A distancia.** El comandante renueva su contrato personal con `prorrogar_contrato` (§6.2) en persona o desde donde esté: a distancia, solo con sus monedas (`pagar_con` `monedas`, que es lo que se toma si no lleva `pagar_con`; con otra forma de pago, `campamento.fuera_de_la_puerta`). Renovar antes de tiempo añade el plazo al vencimiento que ya había. El contrato de una Facción se prorroga solo en persona, como siempre.

**Renovación automática** (`configurar_renovacion`, comando 245). Opcional y apagada de serie, por mercenario: el comandante la activa con un plazo de la tabla (`mercenario.plazo_invalido` si no es uno) o la apaga sin plazo; solo sobre su contrato personal vigente (`mercenario.sin_contrato`); repetir el estado vigente no cambia nada. Al vencer el plazo, si el comandante tiene en monedas la tarifa de ese plazo (con el descuento de lealtad de hoy) el contrato se renueva solo, como una prórroga pagada con sus monedas; si no le alcanzan, vence sin más. Un contrato con el fin aplazado por una batalla no se renueva. La renovación automática acaba con el contrato y sale en `Contrato.renovacion_automatica_dias`.

**Avisos.** Al comandante, `avisosHoras` (§17: 24 h y 1 h) antes del vencimiento del contrato personal, con el hecho `mercenarios.aviso_vencimiento`. Se programan en la cola con `SucesoContrato::Aviso` al firmar y al renovar; un aviso cuyo instante ya pasó al programarlo no se da, y el que quedó viejo porque el vencimiento se movió con una renovación se reconoce porque ya no falta lo que dice y no hace nada: cada vencimiento avisa una vez por cada hora.

### 3.6 Entregar recursos al Séquito

`entregar_al_mercenario` (comando 246): el comandante pasa `cantidad` de un `recurso` de su carro al **almacén personal** del mercenario, el mismo donde entra el oro del contrato. Solo a un mercenario de su Séquito, personal o cedido (`mercenario.sin_contrato` si no lo es, también el permanente de la Facción que nadie ha cedido), y **estando juntos**: en la misma columna, con las columnas a la puerta una de otra (`radioPuerta`) o los dos dentro del mismo lugar (plaza, campamento, pueblo o avanzada); si no, `campamento.fuera_de_la_puerta`. Sale del carro que el comandante lleva (el de su columna, y entonces entrega su Líder, `columna.solo_el_lider`; dentro de su residencia, el que conserva o el que trajo). La cantidad es de unidades enteras y positiva (`cantidad.no_positiva`) y se entrega **entera o nada**: si el carro no lleva tanto, `carro.no_lleva`; si no cabe en el almacén personal (`capacidadAlmacenPersonal`), `almacen_personal.lleno`, y no se pierde nada. Lleva el candado de batalla: nada se entrega mientras el comandante o el mercenario combaten. Hecho `mercenarios.recursos_entregados` `{ comandante, mercenario, recurso, cantidad }`, a los dos.

### 3.7 Equipo y loadout del mercenario del Séquito

El comandante (`Contrato::comandante()`: el contratante del personal o a quien está cedido el permanente) elige lo que lleva cada mercenario de su Séquito y lo **fija**: el mercenario no lo cambia hasta que el comandante lo suelta o acaba el contrato. Lo que no está fijado lo elige el mercenario como siempre. Las cuatro órdenes son de la cuenta del héroe, llevan el candado de batalla (el comandante y el mercenario no han de estar en una) y fuera del Séquito del héroe dan `mercenario.sin_contrato`.

- **Equipar** (`equipar_a_mercenario`, `EquiparAMercenario`, comando 250: mercenario, casilla, `prestada`). Han de estar **juntos** en una plaza, un pueblo o un campamento (`mercenario.no_juntos`) y cumplir las condiciones de equiparse un héroe (`equipo.*`, `heroe.en_batalla`): la pieza ha de caber en el hueco, su clase, su categoría y su requisito de fuerza o nivel valen igual. Con `prestada` falso la pieza sale de la mochila del mercenario (la casilla es la suya); con `prestada` verdadero, de la **mochila del comandante**, que se la presta. Vale para los siete huecos: arma, casco, torso, guantes, pantalones, botas y montura. El hueco queda **fijado**. Lo que el comandante sustituye va a la mochila del mercenario, salvo una pieza prestada, que vuelve al almacén de objetos del comandante. Si el cambio movería otro hueco fijado (poner un arma de otra clase retira lo que no le sirve), `mercenario.fijado` hasta soltarlo. **El arma también se presta**: la del mercenario no va a su mochila, se guarda aparte (`Fijado.arma_propia`, así que no la vende ni la pasa) y vuelve a su mano cuando acaba el préstamo. Prestada sobre prestada, la primera vuelve al comandante y la del mercenario sigue aparte; una suya sobre una prestada, la prestada vuelve al comandante y la guardada va a la mochila del mercenario (si no cupiera, se rechaza). La clase del arma sigue las reglas de equiparse: lo que la clase nueva no admite va a la mochila.
- **Loadout** (`fijar_loadout_de_mercenario`, `FijarLoadoutDeMercenario`, 251: mercenario, escuadras). Con las mismas condiciones de lugar que equipar (juntos, `mercenario.no_juntos`; `equipo.*` y `heroe.en_batalla`), el comandante elige entre las escuadras que el mercenario **ya tiene** (no se prestan) un loadout con las reglas de `guardar_loadout` (sin repetidas ni ajenas y dentro del Liderazgo del mercenario) y queda como su loadout activo, llamado «Séquito». Repetir el vigente no cambia nada.
- **Soltar** (`soltar_equipo_de_mercenario`, 252: mercenario, hueco; `soltar_loadout_de_mercenario`, 253: mercenario). Quitan la fijación y el mercenario vuelve a elegir. Soltar no pide sitio. Soltar una pieza prestada la devuelve (abajo) y deja el hueco vacío; soltar el arma prestada devuelve la prestada y vuelve la del mercenario, y si por la clase eso moviera otro hueco fijado, `mercenario.fijado`; una pieza suya se queda puesta. Soltar lo que no está fijado no cambia nada.

**Candado.** Con un hueco fijado, `equipar_objeto` y `desequipar_objeto` del mercenario que lo cambien o lo vacíen (también como efecto de equipar otro hueco) son `mercenario.fijado`; con el loadout fijado lo son `guardar_loadout` y `borrar_loadout` sobre ese loadout. Lo demás lo sigue eligiendo. Una pieza prestada no se vende, se tira, se forja ni se pasa: lleva puesta y fijada, y por eso no está en su mochila.

**Devolución.** Las piezas prestadas salen del mercenario y vuelven al almacén de objetos del comandante cuando acaba el contrato personal (despido, plazo, o el comandante deja de ser jugador) o cuando el cedido vuelve al pool (§6.7). Si el almacén está lleno van a su mochila y, si tampoco cabe, se pierden (el criterio de `objetos::entregar`); el hecho `mercenarios.prestamo_devuelto` dice el hueco y el destino (`almacen`, `mochila` o `perdido`). Al acabar no se rechaza nada: primero vuelve todo lo prestado y luego su arma al mercenario (lo que su clase no admita va a su mochila). Las fijaciones dejan de valer. Un fin aplazado por una batalla (§7) aplaza también la devolución.

**Estado.** `EstadoContratos.fijado` (por mercenario, sin entrada si no hay nada fijado): por hueco, si la pieza es suya o prestada, el loadout fijado y el arma del mercenario guardada aparte mientras lleva una prestada. Viaja en la foto. Hechos: `mercenarios.fijado` (el mercenario, el comandante, `que` = el hueco o `loadout`, si queda fijado y si la pieza es prestada) y `mercenarios.prestamo_devuelto`, que oyen el mercenario y su comandante; el cambio de equipo da además `heroe.equipo_cambiado`.

## 4. Los trabajos

Tabla de datos que el motor lee (`TRABAJOS_MERCENARIOS`, §17): cada trabajo con las clases de objetivo que admite, su orden inicial y las órdenes que admite después (§6.4). Un
id que no es un `Trabajo` del motor hace fallar la carga; quién firma qué va en código, porque depende del cargo (§3.2).

| Trabajo | Tipo | Objetivo |
|---|---|---|
| `defender` | temporal | una plaza, un pueblo o una avanzada de la Facción |
| `escoltar` | temporal | una caravana de la Facción (caravana, carro de acarreo, encargo o ruta) |
| `atacar` | temporal | un campamento de bandidos, o un ejército, una caravana, una plaza, un pueblo o una avanzada de una Facción en guerra con la suya |
| `acompanar` | temporal | una convocatoria o un ejército de la Facción |
| `permanente` | permanente | la Facción |
| `servicio_personal` | temporal (1, 3 o 7 días) | el héroe que lo contrata (§3.4) |

## 5. Temporal y permanente

| | Temporal | Permanente |
|---|---|---|
| Pago | por adelantado al firmar; no se devuelve nunca | pago único al firmar (`permanentePct`, caro a propósito); no se devuelve |
| Residencia | sigue en su campamento | la plaza que elige quien firma, desde la firma y sin cooldown; después solo cambia con `mudar` (§6.2) |
| Duración | uno de los plazos de la tabla, prorrogable | hasta el despido |
| Órdenes | las que admite su trabajo (§6.4) | todas |
| Reclutar | en su campamento, como residente | en su plaza, como cualquier residente |
| Quién lo firma | Rey, Embajador o el cargo de la plaza (§3.2) | Rey o Embajador |

**El contrato es de la Facción**, o de la plaza si lo firmó un cargo local: si quien firmó pierde el cargo o se va, lo manda quien ocupe ahora ese cargo.

### 5.1 La tarifa y el pago

Valor del mercenario = `oroPorNivelHeroe` × su nivel + lo que costaría hoy reclutar en su campamento cada escuadra suya **no prestada** con los soldados que tiene (precio de
`Campamentos_Mercenarios.md` §5.2, sin recargo de reputación ni descuento). **Tarifa** = ⌈valor × `tarifaPct` del plazo (o `permanentePct`) × `tarifaPct` del rango × `factorOroPct`⌉, en oro
entero. La calcula el motor; el bot no fija precio. El tablón la muestra para cada plazo y para el permanente con el valor de ese momento.

> **Implementado en Rust (2026-11-08, tanda 69, T2):** la tarifa baja a un cuarto (`MERCENARIOS_CONTRATO.factorOroPct`, 25: se multiplica por 25/100 antes de redondear hacia arriba a oro entero; `mercenarios::contrato::tarifa`) y se puede pagar en **monedas del héroe**: `tarifa_en_monedas` = el oro ya reducido × `monedasPorOro` (100) monedas, y el tablón (`TarifaMercenario`) lleva las dos, `oro` y `monedas`, de cada plazo y del permanente. Cifras provisionales, a calibrar con el batch.

**De dónde sale el pago** (orden con `pagar_con` = `almacenPersonal` | `carro` | `monedas` | `almacenPlaza` | `fondoPlaza`, opcional; desde el 2026-11-03 también desde dentro del campamento donde reside, como en su mercado):

- Sin `pagar_con`: el carro de la columna que lleva si va en una (a la puerta, o dentro de un campamento de visita) y, si no (dentro del campamento donde reside), su almacén personal.
- `almacenPersonal`: solo en el campamento donde reside, dentro o con su columna a la puerta (`almacen_personal.fuera_de_tu_residencia` en otro).
- `carro`: el que lleva allí: el de su columna a la puerta o dentro; en el campamento donde reside sin columna, el que trajo al entrar (y si no trajo oro, `mercenarios.sin_oro`).
- `almacenPlaza` (2026-11-08, tanda 69, §8): el oro del **almacén de la plaza** desde cuya taberna se contrata (§3.3), a la tarifa en oro; no se puede en el campamento ni al prorrogar (`orden.forma_invalida`). El oro entra en el almacén personal del mercenario como el de cualquier otra bolsa; si el almacén de la plaza no llega, `mercenarios.sin_oro`.
- `fondoPlaza` (2026-11-12, diseño del autor del mismo día): el **fondo de monedas de la plaza** desde cuya taberna se contrata, donde entra el impuesto de su forja (`Asentamiento.forja.fondo`). Se paga como `almacenPlaza`: desde dentro de la Taberna activa de una plaza de su Facción, con el campamento en su región (§3.3), y firma el Rey, el Embajador o el Gobernador, dentro (el Tesorero, que fija la forja, no firma: otro cargo, `no_autorizado`); en el campamento y al prorrogar, `orden.forma_invalida`. Paga la **tarifa en monedas**, como `monedas`, pero del fondo; si no llega, `mercenarios.sin_fondo`. Las monedas pasan a las del mercenario, y el hecho `mercenarios.contratado` las lleva en `monedas` (`oro` 0). Una plaza sin Taberna acumula el fondo, pero no lo gasta hasta tenerla.
- `monedas` (2026-11-08, tanda 69): las monedas del héroe que firma (`Heroe.monedas`), a la tarifa en monedas, **en cualquier sitio** donde pueda firmar o prorrogar (no pide carro ni almacén personal). Si no le alcanzan, `heroe.sin_monedas`. Las monedas pagadas **pasan a las del mercenario** (no desaparecen, a diferencia del oro que no cabe). Vale al contratar y al prorrogar; los hechos `mercenarios.contratado` y `mercenarios.prorrogado` llevan `oro` y `monedas` (uno de los dos es 0).

El oro entra en el **almacén personal del mercenario** hasta llenarlo (`capacidadAlmacenPersonal`); lo que no cabe desaparece. Nunca bloquea una firma
y nunca se devuelve. El temporal lo gasta como residente de su campamento (reclutar y reponer, víveres, compras); el permanente, de visita con el carro de su columna o cuando vuelve a
un campamento.

### 5.2 Lo que deja la firma

El mercenario sale del tablón, recibe la ciudadanía con su marca y, si es permanente, pasa a **residir en la plaza elegida**, sin cooldown. El contrato nace con la **orden inicial**
de su trabajo (§6.4), dada por quien firmó y **sin cargo**, con su renombre de plazo ya apuntado en el contrato (§8.2) y sus citas en la cola. Su ficha suma un contrato firmado.
Hecho `mercenarios.contratado` a la Facción y al mercenario (con el oro y el campamento).

## 6. Las órdenes de mando

Una orden le dice al bot qué hacer (le llega por su `HEROE`) y le da permiso en el motor para lo que sin ella se le rechaza. El motor no vigila cómo se mueve ni si cumple; moverse es
libre siempre.

### 6.1 Las cuatro órdenes y el permiso que dan

| Orden | Objetivo | Qué le deja hacer | Plazo |
|---|---|---|---|
| `guardar` | plaza, pueblo, avanzada o caravana de su Facción | guarnecer esa avanzada **sin residir en su madre**; adjuntarse a esa caravana o cederle escuadras de escolta; entrar en una batalla en el bando que defiende ese objetivo | no |
| `ir_a` | un punto | nada nuevo | `plazoOrdenHoras` |
| `atacar` | bandidos, o ejército, caravana, plaza, pueblo o avanzada de una Facción en guerra con la suya | `Atacar` y `Perseguir` ese objetivo; entrar en una batalla en el bando que lo ataca; convocar un ejército (§6.6) | `plazoOrdenHoras` |
| `unirse` | convocatoria o ejército de su Facción | unirse a ese y a ningún otro | no |

Sin una orden que le dé permiso, **solo se defiende**: «en defensiva» no es un estado, basta con que el motor rechace `Atacar`, `Perseguir` y unirse sin ella
(`mercenario.sin_orden`), porque nunca abre combates solo.

### 6.2 Acciones de mando

Se aplican al momento y no quedan como orden.

**Mudar a un permanente** (`mudar_mercenario`). El Rey o el Embajador (`mercenario.sin_alcance`) cambian a un **permanente** (`mercenario.tipo_de_contrato`) a otra plaza de la Facción (`mercenario.objetivo_invalido`), a
distancia y sin cooldown. Si guardaba la plaza vieja, su `guardar` pasa a la nueva. Hecho `mercenarios.mudado`, al mercenario y a quien lo mudó.

**Despedir** (`despedir_mercenario`): acaba el contrato (§7). Lo hace quien podría firmarlo hoy, a distancia.

**Mudar a un cedido** (§6.7) es `mercenario.cedido`.

**Prorrogar** (`prorrogar_contrato`). Alarga un **temporal** (`mercenario.tipo_de_contrato`) vigente de la Facción y sin fin aplazado (`mercenario.sin_contrato`) otro plazo de la tabla, sin cortes. Lo hace quien podría
firmarlo hoy, **en persona** (el contrato personal, también a distancia con monedas: §3.5): en el campamento base del mercenario o con su columna a `radioPuerta` de la de él (`campamento.fuera_de_la_puerta`), pagando la tarifa de ese plazo
con el rango de hoy. En el campamento base paga como al contratar (§5.1, `pagar_con`); junto a la columna del mercenario, con el carro de la suya, que solo usa su Líder (`columna.solo_el_lider`, desde el 2026-11-29, como en el campamento) (`heroe.sin_columna` si no va en
una; `almacen_personal.fuera_de_tu_residencia` si pide el almacén personal). El renombre de ese plazo se suma al del contrato. Hecho `mercenarios.prorrogado` a la Facción y al mercenario.

### 6.3 El ciclo de una orden

Cada contrato tiene como mucho una orden vigente. Acaba de tres modos, y en los tres vuelve la **inicial** del contrato si aún vale:

- **Cumplida**: un `atacar` es **un solo ataque**. Se cumple al resolverse la primera batalla en la que él ataca ese objetivo, gane o pierda (`tras_batalla`, llamada en los nueve
  caminos que resuelven una batalla, con el acoso de bandidos a una caravana). Si la inicial es esa misma orden (el trabajo «Atacar un objetivo»), no vuelve: el mercenario queda sin orden hasta que le den otra.
- **Caducada** (`mercenarios.orden_caducada` con su motivo): `plazo` (vence `ir_a` o `atacar` sin haber atacado), `objetivo` (desapareció o un `guardar`/`unirse` dejó de ser de la
  Facción), `paz` (la Facción ya no está en guerra con la que tenía el objetivo cuando se dio el `atacar`) o `salida` (estuvo dentro de lo que acompañaba y ya no lo está). Se mira al
  cerrar cada versión, solo para las órdenes cuyo objetivo o Facción tocó la transición (`vigilar_ordenes`).
- **Sustituida** por otra válida.

Una convocatoria que **parte** convierte en ejército lo que se acompañaba: los contratos de acompañarla y las órdenes `unirse` a ella pasan al ejército nuevo, con su `unido`. Solo
caducan si la convocatoria se cancela. Hechos `mercenarios.orden_cumplida` y `mercenarios.orden_caducada`, al mercenario y a quien la dio.

### 6.4 Qué admite cada trabajo

La tabla `TRABAJOS_MERCENARIOS` (§17) da a cada trabajo sus clases de objetivo, su orden inicial y las órdenes que admite después (`mercenario.orden_fuera_de_contrato` si no):
`guardar_objetivo` es `guardar` del objetivo del contrato y `atacar_en_radio`, `atacar` de algo que esté a ≤ `radioDefensa` del objetivo del contrato (si el objetivo es una plaza, **desde el borde de su zona**, decisión del autor del 2026-11-23: con la zona de 24 a 90 u, medido desde el centro no alcanzaba nunca a unos bandidos, que no se levantan dentro de una zona; de otro objetivo, desde su punto). La orden inicial es la de su
fila sobre el objetivo del contrato, salvo en el permanente, que es `guardar` de la plaza donde reside.

### 6.5 Quién ordena qué y el rango

| Cargo | A quién alcanza | Qué órdenes |
|---|---|---|
| Rey, Embajador | a todos los mercenarios de la Facción | todas |
| General de P | contratos de P y permanentes que residen en P | `guardar` de lo que cuelga de P, `atacar`, `unirse` solo a lo que encabeza él, `ir_a` |
| Gobernador de P | contratos de P y permanentes que residen en P | `guardar` de lo que cuelga de P, `atacar` solo bandidos, `ir_a` |
| Maestro de Caravanas de P | escoltas firmados en P | `guardar` de caravanas de P, `ir_a` |

Fuera de su alcance, `mercenario.sin_alcance`. Una orden la sustituye quien tiene **igual o más rango** que el cargo con el que se dio (`mercenario.orden_de_mas_rango`); General y
Gobernador tienen el mismo rango, así que manda la última. La orden inicial **no tiene rango**: la sustituye cualquier cargo que alcance al mercenario. La orden de quien deja el
cargo sigue vigente con el cargo con el que se dio hasta que acaba.

En el servicio personal (§3.4) ordena **solo el comandante**, sin cargo y sin rango (la orden la sustituye él siempre); ningún cargo de la Facción alcanza al mercenario de otro (`mercenario.sin_alcance`). Para `unirse` a su columna, el mercenario puede entrar en el ejército o la convocatoria donde va su comandante.

**Ordenar** (`ordenar_mercenario`). Una orden lleva **de 1 a 16 mercenarios** sin repetir (`mercenario.lista_invalida`) y es la misma para todos; se da a distancia. Antes de tocar nada se comprueba cada uno: contrato
vigente con la Facción de quien ordena (`mercenario.sin_contrato`), objetivo que existe y vale para la orden (`mercenario.objetivo_invalido`), alcance, trabajo que la admite y rango.
Si uno falla no entra ninguna y el rechazo lo nombra. Quien ya tiene esa misma orden (tipo y objetivo) se queda como está; si la tienen todos, no cambia nada. Un hecho
`mercenarios.ordenado` por mercenario, que oyen él y quien la dio.

En un **cedido** (§6.7) ordena solo su comandante, sin cargo ni rango; ni el Rey ni el Embajador ni ningún otro cargo lo alcanzan (`mercenario.sin_alcance`), y `atacar` es `mercenario.orden_fuera_de_contrato` aunque su trabajo, el permanente, lo admita.

### 6.6 Lo que un marcado no hace

Las guardas viven en una sola función antes del despacho (`rechazo_por_contrato`), con un `match` exhaustivo sobre `Comando`: toda orden nueva obliga a decidir. La administración
no pasa por ellas.

| Orden | Para un marcado |
|---|---|
| `CrearFaccion`, `SolicitarIngreso`, `Fundar` | rechazadas también al **ofrecido** (`faccion.mercenario_ofrecido`) |
| `DeclararGuerra`, `Atacar` con `declara_guerra` | nunca (`mercenario.prohibido`): solo ataca con la guerra ya declarada |
| `AceptarMision` del tablón de la Facción o de una plaza | nunca (`mercenario.prohibido`) |
| `Atacar`, `Perseguir` | con `atacar` de ese objetivo (`mercenario.sin_orden`) |
| `UnirseAEjercito`, `UnirseEnCampo`, `UnirseAConvocatoria` | con `unirse` de ese ejército o esa convocatoria |
| `UnirseABatalla` | con `guardar` del objetivo, en el bando que lo defiende; con `atacar`, en el que lo ataca |
| `ConvocarEjercito` | con una orden `atacar` vigente (`mercenario.sin_orden`) |
| `AdjuntarCaravana`, `AsignarEscolta`, `GuarnecerAvanzada` | con `guardar` de esa caravana o esa avanzada |
| `CederLiderazgo` a un marcado | nunca (`mercenario.marcado`) |
| `ReclutarTropa` en una plaza con el almacén cerrado a ciudadanos | nunca (`almacen.cerrado`) |

**La convocatoria de un mercenario** (decisión del 2026-11-01): un marcado con orden `atacar` puede convocar su ejército, pero a esa convocatoria solo se unen mercenarios de su
Facción con la orden `unirse` a ella; un ciudadano sin marca recibe `mercenario.convocatoria_de_mercenarios`. Si su contrato acaba mientras la lidera, la convocatoria se cancela.

Lo demás lo hace como cualquier ciudadano de su Facción: moverse, entrar en sus plazas, guarnecer pueblos, comerciar, reclutar en su residencia, usar el almacén de la plaza.
**Líder de ejército**: la sucesión automática (`sucesor_automatico`) prefiere a un conectado sin marca, luego a cualquiera sin marca, luego a un conectado y por último a cualquiera,
así que un marcado solo manda si en la columna no queda nadie sin marca.

### 6.7 La cesión

Un **permanente** de la Facción se cede al Séquito de un ciudadano. Los permanentes sin ceder son el **pool**: no es un lugar, siguen a las órdenes de los cargos (§6.5).

**Proponer** (`proponer_cesion`). El Rey o el Embajador (`mercenario.sin_alcance`) proponen ceder un permanente vigente de su Facción y sin fin aplazado (`mercenario.sin_contrato`; el temporal, `mercenario.tipo_de_contrato`) a un ciudadano jugador de la misma Facción, que puede ser quien propone (un bot, `mercenario.solo_jugadores`; otro, `mercenario.objetivo_invalido`). Un mercenario tiene como mucho una propuesta abierta y no se propone a uno ya cedido (`mercenario.cedido`). La propuesta dura `plazoCesionHoras` (48): al vencer caduca y el mercenario sigue en el pool. No reserva plaza ni mueve al mercenario, que sigue trabajando.

**Responder** (`responder_cesion`). Solo contesta a quien se propuso (`mercenario.sin_cesion` si no hay propuesta sin contestar suya). Rechazar borra la propuesta. Aceptar es gratis y pide una plaza libre en su Séquito (`mercenario.sequito_lleno`; las plazas que reservan otras cesiones aceptadas cuentan): el mercenario queda cedido, sus órdenes se cancelan y empieza con `unirse` a su comandante. Con el mercenario en batalla (él o su tropa) la plaza se **reserva** y la cesión se hace al acabar; si entonces su comandante ya no es ciudadano de la Facción, caduca.

**Mientras está cedido**: lo ordena solo su comandante (§6.5); nadie lo muda (`mercenario.cedido`); cuenta una sola vez en el tope de permanentes de la Facción (§11); el contrato sigue siendo de la Facción, que no pierde la ciudadanía del mercenario, y los miembros ven quién tiene cedido a quién (§10). Los almacenes de plaza los usa como el permanente que es.

**Acabar** (`acabar_cesion`). Lo hacen el Rey, el Embajador (la revocan) o su comandante (la devuelve); a cualquier otro, `mercenario.sin_alcance`, y si no está cedido, `mercenario.sin_cesion`. Vuelve al pool al momento, **sin despido ni espera de recontrato**, con la orden inicial de su contrato. En batalla se aplaza hasta que acaba (`devolucion_aplazada`; repetirlo no cambia nada). También vuelve al pool, sin más, si su comandante deja la Facción o deja de ser ciudadano de ella, o deja de ser jugador (`FijarControlador` a `Bot`). Un cambio de Rey no la toca.

Si acaba el contrato permanente (§7), sale del Séquito y de la Facción como cualquier permanente y su comandante se entera (`mercenarios.terminado`); la propuesta abierta de un permanente que acaba se borra.

Hechos: `mercenarios.cesion_propuesta` (el mercenario, quien propuso y a quien: `propone`, `vence`), `cesion_respondida` (`acepta`, `reservada`; los mismos tres), `cesion_caducada` (los mismos tres), `cedido` y `cesion_acabada` (el mercenario, su comandante y la Facción entera, con la clave `faccion`). Todos llevan `mercenario` y `comandante`.

## 7. El ciclo del contrato

Acaba por **plazo** (cita `Vence`), por **despido** o por lo que le pasa al mundo, que se mira al cerrar cada versión solo si la transición tocó alguna Facción, plaza o batalla
(`vigilar_fines`). De más grave a menos:

| Motivo | Cuándo |
|---|---|
| `faccion_perdida` | ya no es ciudadano marcado de la Facción del contrato (la administración, una anexión, una fusión) o ella ya no existe |
| `plaza_perdida` | el contrato es de una plaza y la plaza cae o cambia de dueño |
| `sin_ciudadanos` | en la Facción no queda ningún ciudadano sin marca |
| `plazo` | vence el temporal |
| `despido` | `despedir_mercenario`: quien podría firmar hoy ese contrato, a distancia (`mercenario.sin_contrato`, `mercenario.sin_alcance`) |

**En mitad de una batalla**, el fin se **aplaza** hasta que la batalla acaba; el primero que llega es el que se cumple. Desde el 2026-11-29 (decisión del autor) también si quien combate es su tropa y no él (la guarnición de una avanzada atacada, la escolta de una caravana en batalla): al acabar el contrato se mudaría con ella y la sacaría de la batalla. Despedir a quien ya tiene un fin aplazado no cambia nada.

Al acabar: se separa de su convocatoria (si la lidera, se cancela) y de su ejército donde esté, cediendo antes el mando si es su Líder; sale de la Facción en el mismo instante y deja
lo que la ciudadanía le daba (sus guarniciones de pueblo y, desde el 2026-12-01, la de avanzada y la escolta cedida a sus caravanas, que vuelven intactas a su campamento: el temporal que guardaba una avanzada la seguía guarneciendo sin Facción); el **permanente** vuelve a residir en su **campamento base**, sin cooldown, y el temporal sigue en el suyo; quien está
dentro de un lugar que ya no le admite sale al mapa con su carro. **Nunca se devuelve nada.** Si el fin es un despido, empieza la espera de recontrato en esa Facción. Se apunta en su
ficha (terminado o despido) y lo que toque de renombre (§8.2), y queda un `Terminado` que se puede valorar durante `valoracionHoras`. Hecho `mercenarios.terminado` con su motivo, a la
Facción y al mercenario.

Un **permanente sin plaza de su Facción donde residir** (la perdió y la Facción no tiene otra, o la administración lo mudó) vuelve a su campamento base **sin perder el contrato**, una sola vez: ya allí no se le vuelve a mudar (2026-11-29: se le mudaba en cada versión y se le vaciaba la guarnición de avanzada). Si
la Facción tiene otras plazas, la reubicación de siempre ya lo dejó en una.

## 8. Progresión

### 8.1 Por qué

Cada campamento tiene un solo edificio militar y solo ofrece las tropas cuya tecnología ha llegado a él (`Campamentos_Mercenarios.md` §5.1); la leva prestada no gana experiencia y se
pierde al dejar de residir. Para que un mercenario sea útil desde el primer contrato y crezca, tiene una progresión propia: renombre (§8.2), rangos con leva propia, premios y
licencia de reclutar (§8.3) y medallas (§9).

### 8.2 Renombre y valoración

El renombre es la experiencia propia del mercenario, aparte del nivel del héroe y de la experiencia de cada escuadra. Solo se gana bajo contrato:

| Qué hace | Renombre |
|---|---|
| Termina un temporal sin despido | el del plazo (`plazos[].renombre`), sumado por cada plazo firmado o prorrogado |
| Gana el ataque de su orden `atacar` | `renombre.atacar` según el objetivo (bandidos, por nivel del campamento) |
| Defiende el objetivo de su `guardar` en una batalla que el atacante no gana (también el acoso de bandidos a la caravana que guarda). Desde el 2026-11-29 (decisión del autor), en campo abierto la caravana adjunta al ejército en que va cuenta como atacada con él, y la escolta cedida que defiende su caravana da este renombre a su dueño también con Unity, como con números | `renombre.defensaGanada` |
| Llega a destino una caravana que guardaba yendo en su escolta cedida (entrega, acarreo o la parada de destino de un encargo; volver a casa no cuenta) | `renombre.escoltaLlegada` |
| Cada grado nuevo de una medalla | `renombre.gradoMedalla` |

**Cuándo se apunta.** En el **temporal**, lo que gana se guarda en el contrato y se apunta en la ficha **al acabar**, salvo con despido, que lo pierde. En el **permanente**, que solo
acaba por despido, se apunta en el momento. El renombre de las medallas se apunta siempre en el momento. El renombre nunca baja de 0, el rango alcanzado no baja y los premios ganados
se quedan.

**Valoración** (`valorar_mercenario`). Mientras dura `valoracionHoras` tras el fin, quien firmó el contrato o el Rey de esa Facción (`mercenario.sin_alcance`) lo valora una vez (`mercenario.sin_valoracion` si no hay
contrato acabado de ese mercenario con su Facción, ya se valoró o pasó el plazo):

- **Buena**: suma lo apuntado de ese contrato × (`buenaPct` − 100) / 100, cuenta una valoración buena en el historial y la medalla Bien valorado.
- **Mala**: quita lo apuntado × (100 − `malaPct`) / 100 (con `malaPct` 0, todo lo apuntado), cuenta una mala y, si ese contrato contó Palabra cumplida, se la descuenta del contador
  (el grado ganado no baja).
- **Sin valorar**: queda como se apuntó.

Un despido y un permanente no apuntan nada al acabar, así que su valoración solo cuenta para el historial y la medalla. Hecho `mercenarios.valorado` a la Facción y al mercenario, con
quién valoró, si fue buena y el renombre que de verdad sumó o quitó (una mala no quita más del que tiene la ficha).

### 8.3 Rangos, leva propia, premio y licencia

| Rango | id | Renombre | Al llegar | Licencia de reclutar | Tarifa |
|---|---|---|---|---|---|
| 1 | `a_sueldo` | 0 | la leva propia | — | ×1 |
| 2 | `lanza` | 100 | una escuadra de premio | escalón ≤ 2 | ×1,2 |
| 3 | `capitan` | 300 | una escuadra de premio | escalón ≤ 3 | ×1,5 |
| 4 | `veterano` | 700 | una escuadra de premio | escalón ≤ 4 | ×1,8 |
| 5 | `senor_de_la_guerra` | 1500 | una escuadra de premio | escalón ≤ 5 | ×2,2 |

Si un renombre salta varios rangos de golpe, da un premio y un hecho `mercenarios.rango_subido` por cada uno, en orden. **El Liderazgo no cambia con el rango** (decisión del autor):
es igual para todos los héroes.

- **Leva propia.** La primera vez que se ofrece recibe gratis, una sola vez, una escuadra completa y **suya** de cada tropa de `levaPropia`, en su campamento; si ya tenía una de esas
  tropas, se la completan (una escuadra por tropa en toda la partida). No es prestada: gana experiencia y no se pierde al mudarse. La **repone pagando** en su campamento aunque el
  campamento no tenga Centro Urbano (solo las tropas de la leva que ya tiene). Hecho `mercenarios.leva_recibida`. Encarece su tarifa, porque es tropa suya.
- **Escuadra de premio** (`reclamar_premio_de_rango`). En su **campamento base** (el de su contrato o, sin contrato, aquel donde reside: `mercenarios.no_resides` si ninguno), dentro o
  con la columna a la puerta (`campamento.fuera_de_la_puerta`), cambia un premio (`mercenario.sin_premio`) por una escuadra completa y suya de una tropa de su licencia
  (`mercenario.fuera_de_licencia`). Si ya tiene esa tropa se la reponen entera, donde esté, salvo si está en una batalla (`escuadra.en_batalla`, 2026-11-29: el resultado la dejaría con los supervivientes de los que entraron y se perderían el premio y los soldados; lo mismo con la tropa de una recompensa); si ya está completa, el premio no se gasta (`mercenarios.al_tope`); si no la tiene, nace en
  el campamento. La orden devuelve la escuadra nueva. Hecho `mercenarios.premio_reclamado`.
- **Licencia de reclutar.** En su campamento recluta, además de lo que el campamento ofrece a todos, las tropas **de su edificio militar** hasta el escalón de su rango **en cuanto
  alguien en el mundo ha descubierto su tecnología** (de arranque o con `campamento_libre_en`), sin esperar las 72 h ni a la mitad de las Facciones. No salta Eras y no cambia de
  edificio. No se guarda nada: se mira al reclutar.
- **Objetos** de los rangos 4 y 5 (entrada 68, 2026-11-12): al alcanzar el rango 4 o el 5 (en el mismo momento que su escuadra de premio y su `rango_subido`; si salta varios,
  cada uno el suyo), el mercenario recibe además la tabla de su rango de `BOTIN_OBJETOS.rangoMercenario` ([`Objetos_Del_Heroe.md`](Objetos_Del_Heroe.md) §3.7): un plano de tier IV
  (o V en el rango 5), una medalla grande del héroe y un cofre de monturas. Va a su mochila y, si no cabe, a su almacén de objetos; si tampoco, se pierde (D17 y D22), y lo cuenta
  el hecho `heroe.botin` (origen `mercenario`), que oye solo él. Los rangos 2 y 3 no tienen tabla.

### 8.4 Mando del comandante

El **Mando** es la carrera del héroe jugador que lleva un Séquito (§3.4), de 1 a 50, aparte del nivel del héroe, de su Liderazgo y del renombre de sus mercenarios. **Solo abre plazas del Séquito** y nunca baja. Se guarda como su XP de Mando (`EstadoContratos::mando`) y el nivel y las plazas se calculan de ella (`mercenarios::datos::ReglasMando`, bloque `MANDO_SEQUITO`, §17): pasar del nivel n al siguiente cuesta `costeBase + costePorNivel × (n − 1)`, y llegar al nivel n, `10 × (n − 1) × (n + 8)` con las cifras de hoy (el 10 → 1.620, el 25 → 7.920, el 50 → 28.420). Plazas: 1 en el nivel 1, 2 en el 10, 3 en el 25 y 4 en el 50.

| Actividad | XP |
|---|---:|
| Batalla contra otra Facción | `batalla` (+ `victoriaBatalla` si gana su bando) |
| Asedio (la batalla es contra una plaza) | `asedio` (+ `victoriaAsedio`); no suma la de batalla |
| Batalla contra bandidos (un campamento, o su emboscada o su acoso a una caravana) | `bandidos` (+ `victoriaBandidos`) |
| Defensa efectiva: defender con `guardar` lo atacado y no perder | `defensa`, además de la de la batalla |
| Escolta que llega a destino con `guardar` de su caravana | `escolta` |
| Entrenar, moverse, dar órdenes, contratar o estar desconectado | 0 |

Condiciones: el comandante (el de `Contrato::comandante()`) y al menos un mercenario de su Séquito han de estar entre los héroes de su bando que participaron en la batalla; no se multiplica por el número de mercenarios; la derrota conserva la XP base. La batalla se cuenta una vez, al resolverse (`tras_batalla`), y la escolta y la defensa en los mismos momentos que dan renombre (`escolta_llega`, `defensaGanada`; la escolta no pide que el comandante esté en ella). Un comandante desconectado (`presencia.fuera` o con la salida del mundo pedida) no gana nada. Hechos `mercenarios.mando_xp` (la XP ganada, el total, el nivel y los mercenarios del Séquito que participaron) y, si cruza un nivel, `mercenarios.mando_nivel` (el nivel y las plazas), que oye solo el comandante.

### 8.5 Lealtad

Cada pareja de comandante y mercenario tiene su lealtad, de 0 a `tope` (100), en `EstadoContratos::lealtad`. Empieza en 0, se conserva al acabar el contrato, no baja por inactividad y vale también para los cedidos (se cuenta siempre por `Contrato::comandante()`). No cambia atributos, Liderazgo ni reclutamiento, y la medalla «Leal» (§9) es otra cosa. Cifras en `LEALTAD_SEQUITO` (§17; `mercenarios::lealtad`, `ReglasLealtad`).

| Qué pasa | Lealtad |
|---|---:|
| Día de servicio activo: un día en que la pareja ganó XP de Mando (§8.4), una vez al día | `diaDeServicio` (+1) |
| Victoria conjunta: la batalla que gana el bando en que están el comandante y el mercenario (y por tanto da XP de Mando), hasta `victoriasPorDia` (3) al día | `victoria` (+2) |
| Renovación del contrato personal, a mano o automática (§3.5), hasta `renovacionesPorDia` (1) al día | `renovacion` (+2) |
| Despido de un contrato personal, cuando se cumple (con una batalla en marcha, al acabar ella) | −`despidoAnticipado` (10), sin bajar de 0 |
| Derrota, inactividad, devolución al pool, vencimiento | 0 |

«Día» es el día del mundo de las misiones recurrentes (`recurrentes::DIA`, de 00:00 a 00:00). Como la XP de Mando, la lealtad solo se gana con el comandante conectado.

| Lealtad | Descuento en el contrato personal |
|---|---:|
| 0 a 24 | 0 % |
| 25 a 49 | 5 % |
| 50 a 74 | 10 % |
| 75 a 99 | 15 % |
| 100 | 20 % |

El descuento rebaja la tarifa en oro del contrato personal y de su renovación entre esa pareja (a oro entero, hacia arriba; las monedas salen de ese oro) y nunca la de una Facción. El comandante ve su lealtad con cada mercenario de su Séquito y el descuento que da en `Heroe.lealtades`, y el mercenario la suya con su comandante en `Heroe.lealtad_con_comandante`; el tablón sigue enseñando la tarifa sin descuento.

## 9. Medallas

Logros con tres grados (bronce, plata, oro) que no se pierden; el grado nunca baja y cada grado nuevo da su renombre la primera vez. Tabla `MEDALLAS_MERCENARIOS` (§17). Hecho
`mercenarios.medalla` con su id y grado.

| Medalla | Cuenta uno cuando |
|---|---|
| Palabra cumplida | acaba por **plazo** un temporal (una mala valoración de ese contrato lo descuenta) |
| Cazador de bandidos | gana un ataque contra un campamento de bandidos, con o sin orden de atacarlo |
| Muralla | defiende el objetivo de su `guardar` en una batalla que el atacante no gana |
| Buen camino | llega a destino una caravana que guardaba, yendo en su escolta cedida (la adjunta a una columna no viaja sola y no «llega») |
| Asaltante | gana el ataque de su orden `atacar` contra un pueblo, una avanzada o una plaza |
| Campaña | se deshace el ejército de su orden `unirse` (se desarma a la puerta de un lugar o se queda sin nadie) o se cancela esa convocatoria (también cuando la cancela el fin del contrato de su Líder mercenario), estando él dentro hasta el final |
| Bien valorado | recibe una valoración buena |
| Leal | sus días seguidos como permanente de la misma Facción, contados a los 7, 30 y 90 días de la firma (citas `Leal`); el contador guarda la racha más larga |

## 10. Qué ve cada uno

**El mercenario no tiene el ámbito `FACCION`**: lo suyo le llega por su `HEROE`.

| Dónde | Qué lleva |
|---|---|
| Su `HEROE` | su contrato (`Heroe.contrato`, con la orden vigente), su ficha entera (con el renombre del siguiente rango, la cuenta de cada medalla y el umbral del grado siguiente, el historial y los premios), la Facción que le paga en su forma pública (nombre y sigilo, sin miembros, contratos, relaciones, propuestas ni tecnología) y lo **de esa Facción** a lo que apuntan su contrato o su orden: la plaza, el pueblo, la avanzada, la caravana, el ejército o la convocatoria. Le llega en cuanto firma o recibe la orden, y sale de su `HEROE` al acabar |
| `FACCION` (los ciudadanos sin marca) | los contratos vigentes de la Facción (`Faccion.contratos`) y la marca de cada miembro; el cargo decide quién ordena, no quién ve |
| El héroe público (`VISTA`) | la marca (`Heroe.contratado`) y la ficha reducida: rango, renombre y grado de cada medalla, nunca el historial ni el contrato |
| Cesión | el contrato de un cedido va en `Faccion.contratos` con `comandante_id` (lo ven los miembros) y, mientras la cesión espera su aplazamiento, `devolucion_aplazada`; el cedido lo lleva también en `Heroe.sequito` de su comandante y la propuesta pendiente (`PropuestaCesion`: mercenario, comandante, quién la hizo, cuándo vence, si ya se aceptó) en `Heroe.cesiones` de a quien se propuso y, en `Contrato.cesion`, en el contrato del mercenario |
| Séquito | el comandante ve sus contratos de Séquito en `Heroe.sequito`, en su orden de prioridad, y en cada uno lo que lleva el mercenario (`Contrato.equipamiento`), su mochila con la casilla de cada pieza (`mochila`), sus escuadras con su tropa, soldados, nivel, si son prestadas por un campamento, el Liderazgo que gastan y si van en su loadout activo (`escuadras`), su Liderazgo (`liderazgo`) y dónde está (`ubicacion`), solo ahí: ni en `Faccion.contratos` ni en el `Heroe.contrato` del mercenario, y el `HEROE` del comandante se vuelve a mandar con cualquier cambio del mercenario (2026-12-02); qué huecos están fijados y cuáles son prestados (`equipo_fijado`) y el loadout fijado (`loadout_fijado_id`); el mercenario ve en su contrato qué tiene fijado (`equipo_fijado`, `loadout_fijado_id`); el mercenario ve a su comandante en `Contrato.comandante_id` (con `faccion_id` y `puesto_firma` vacíos); la marca `sequito` va en `Heroe.contratado`; los hechos personales los oyen los dos y no la Facción (clave `comandante` en lugar de `faccion`); `Faccion.contratos` no los lleva; su Mando (`Heroe.mando`: XP, nivel y plazas) va solo en su `HEROE` (y en `ADMIN`); su lealtad con cada integrante (`Heroe.lealtades`), la del mercenario con su comandante (`Heroe.lealtad_con_comandante`) y si la renovación automática está activa (`Contrato.renovacion_automatica_dias`) van también solo en esos `HEROE` |
| `CAMPAMENTO` (desde dentro) | el tablón: cada ofrecido con su ficha entera, su tropa (la suya, no la prestada), si está herido y la tarifa de cada plazo y del permanente |
| `ASENTAMIENTO` (el interior de una plaza con Taberna activa) | `Asentamiento.mercenarios_region`: el tablón de **todos** los campamentos de la región de la plaza juntos, **gratis** y con la forma del anterior; cada oferta lleva el `campamento_id` donde se ofrece (`OfertaMercenario.campamento_id`, campo 7, que también va en el tablón del campamento). Sin Taberna activa el campo va vacío (`proyeccion/interior.rs`, `proyeccion/mercenarios.rs::tablon_de`) |
| Nunca | quién le valoró ni para quién trabajó: el historial da cifras, no nombres |

Lo **enemigo** que ataca le llega solo por sus ojos (su `VISTA`): no ve el interior de la plaza, el carro ni la composición del rival por tener la orden.

**Memoria de mapa.** Su `VISTA` es la personal. Sus ojos alimentan la memoria de la Facción mientras dura el contrato, pero su memoria personal no se transfiere ni se borra al
firmar y sigue creciendo con sus ojos, y al irse no se lleva la de la Facción (excepción a `Niebla_De_Guerra.md` §4.3).

## 11. Otras reglas

- **Misiones y Participación**: (el del Séquito no cuenta en ellas, §3.4) lo que hace cuenta para las misiones colectivas de su Facción, de la plaza donde reside y de la plaza de su contrato (sin contar dos veces la misma);
  no avanza las individuales de esos tablones ni las acepta. **No gana Participación** y no cuenta en el reparto de una grupal: su parte es de los demás. Sus misiones personales siguen
  como siempre.
- **Conquistas**: una plaza que toma es de su Facción; como no puede ser Gobernador, queda sin Gobernador hasta que el Rey nombre uno.
- **Guarniciones**: como ciudadano guarnece pueblos y entra en las plazas de su Facción; las avanzadas, con `guardar` de esa avanzada.
- **Almacén de la plaza**: el permanente lo usa como cualquier ciudadano; cerrarlo a los ciudadanos también le corta el reclutamiento en ella.
- **Vetos**: la plaza puede vetar a un permanente que reside en ella; vetarlo le quita esa residencia y vuelve a su campamento base **sin perder el contrato**.
- **Herido**: se le puede contratar herido (el tablón lo muestra) y el plazo corre igual.
- **Leva prestada**: puede pedirla como cualquier residente; no cuenta para la tarifa ni para nada de lo anterior.
- **Muchos permanentes** (decisión del autor): cuentan como residentes para la nobleza; lo que frena es el precio (`permanentePct`) y el **tope de permanentes de la Facción** según su nivel (`Diplomacia_Facciones.md` §3.5, `TOPE_PERMANENTES`: de 15 a 50): firmar otro con el tope alcanzado o superado es `mercenario.tope_permanentes` (no cuentan los temporales; una Facción por encima no despide a nadie).

## 12. El modelo en el motor

`Estado::contratos` (`EstadoContratos`, todo en `BTreeMap`):

| Campo | Qué guarda |
|---|---|
| `ofertas` | por héroe: el campamento de su tablón y desde cuándo |
| `contratos` | por héroe (un contrato por mercenario, sin id propio): el contrato vigente |
| `fichas` | por héroe: la ficha de progresión; nace con su primer ofrecimiento y no se borra |
| `esperas` | por (mercenario, contratante): hasta cuándo no se le puede recontratar tras un despido |
| `terminados` | por (mercenario, contratante): el último contrato acabado mientras se puede valorar |
| `cesiones` | por mercenario: la propuesta de cesión abierta (`Cesion`: a quién, quién la hizo, hasta cuándo y si ya se aceptó con la plaza reservada) |
| `mando` | por comandante: su XP de Mando (§8.4); nace con la primera que gana y no baja |
| `lealtad` | por (comandante, mercenario): su lealtad (§8.5) y lo ganado hoy para los topes diarios (`Lealtad`); nace con la primera que se gana y se conserva al acabar el contrato |
| `renovacion_auto` | por mercenario con contrato personal: los días del plazo con que se renueva solo (§3.5); sin entrada, apagada; acaba con el contrato |
| `fijado` | por mercenario: el equipo y el loadout que su comandante le fijó (§3.7); sin entrada si no hay nada |

**Contrato**: mercenario, contratante (`Contratante::Faccion(id)` o `Heroe(id)`; `Contrato::faccion()`, `comandante()` y `lo_paga()`), ámbito (de la **Facción** si lo firmó el Rey o el Embajador; de la **plaza** si lo firmó un cargo local), trabajo, objetivo, plazo en días
(ninguno en el permanente), quién lo firmó y con qué cargo (`puesto_firma`, ninguno en el servicio personal), cuándo, cuándo vence, campamento base (el de la firma), la orden vigente, el fin aplazado si lo hay, el renombre que lleva acumulado (§8.2), a quién está cedido (`cedido_a`; `comandante()` lo da) y si su devolución está aplazada por una batalla. En un contrato de Facción, `comandante()` es ese héroe.

**Objetivo**: `Plaza`, `Pueblo`, `Avanzada`, `Caravana` (una sola clase para caravana, carro de acarreo, encargo y ruta: en el motor todo eso es una caravana), `Bandidos`,
`Ejercito`, `Convocatoria`, `Faccion`, `Heroe` o `Punto`.

**Orden**: tipo (`guardar`, `ir_a`, `atacar`, `unirse`), objetivo, quién la dio, con qué cargo (`puesto`; ninguno en la orden inicial), cuándo, cuándo vence (`ir_a` y `atacar`), la
Facción contra la que se dio un `atacar` (`contra`) y si el mercenario ya estuvo dentro de lo que acompaña (`unido`, en `unirse`).

**Ficha**: renombre, rango (1 a 5), escuadras de premio sin reclamar, contador y grado de cada medalla, historial (firmados, terminados, despidos, valoraciones buenas y malas) y si
ya recibió su leva propia.

**Terminado**: quién firmó, el renombre que se apuntó al acabar, hasta cuándo se puede valorar, si ya se valoró y si ese contrato contó Palabra cumplida.

Los plazos van en la cola (`Carga::Contrato`): el vencimiento del contrato (`Vence`), el de la orden (`VenceOrden`) y las citas de la medalla Leal (`Leal`) y el vencimiento de una propuesta de cesión (`VenceCesion`) y los avisos de vencimiento del contrato personal (`Aviso`). Una cita que quedó vieja
(contrato prorrogado, orden sustituida, contrato acabado) se reconoce porque su instante ya no es el guardado y no hace nada.

## 13. Órdenes, rechazos y hechos

| Orden (contrato 05) | Comando | Quién |
|---|---|---|
| 171 `ofrecerse_como_mercenario` | 198 `OfrecerseComoMercenario` | el bot |
| 172 `retirar_oferta` | 199 `RetirarOferta` | el bot |
| 173 `contratar_mercenario` | 200 `ContratarMercenario` (mercenario, trabajo, objetivo, plazo, residencia); 210 si lleva `pagar_con` (`almacenPersonal`, `carro`, `monedas` o, desde la taberna de una plaza, `almacenPlaza` o `fondoPlaza`) | el cargo que firma |
| 174 `prorrogar_contrato` | 201 `ProrrogarContrato` (mercenario, plazo); 211 si lleva `pagar_con` | quien podría firmarlo |
| 175 `ordenar_mercenario` | 202 `OrdenarMercenario` (mercenarios, tipo, objetivo) | el cargo que alcanza |
| 176 `mudar_mercenario` | 203 `MudarMercenario` (mercenario, plaza) | Rey o Embajador |
| 177 `despedir_mercenario` | 204 `DespedirMercenario` (mercenario) | quien podría firmarlo |
| 178 `valorar_mercenario` | 205 `ValorarMercenario` (mercenario, buena) | quien firmó o el Rey |
| 179 `reclamar_premio_de_rango` | 206 `ReclamarPremioDeRango` (tropa) | el mercenario |
| 205 `proponer_cesion` | 240 `ProponerCesion` (mercenario, a) | Rey o Embajador |
| 206 `responder_cesion` | 241 `ResponderCesion` (mercenario, acepta) | a quien se propuso |
| 207 `acabar_cesion` | 242 `AcabarCesion` (mercenario) | Rey, Embajador o el comandante |
| 208 `configurar_renovacion` | 245 `ConfigurarRenovacion` (mercenario, plazo?) | el comandante (§3.5) |
| 209 `entregar_al_mercenario` | 246 `EntregarAlMercenario` (mercenario, recurso, cantidad) | el comandante (§3.6) |
| 213 `equipar_a_mercenario` | 250 `EquiparAMercenario` (mercenario, casilla, prestada) | el comandante (§3.7) |
| 214 `fijar_loadout_de_mercenario` | 251 `FijarLoadoutDeMercenario` (mercenario, escuadras) | el comandante (§3.7) |
| 215 `soltar_equipo_de_mercenario` | 252 `SoltarEquipoDeMercenario` (mercenario, hueco) | el comandante (§3.7) |
| 216 `soltar_loadout_de_mercenario` | 253 `SoltarLoadoutDeMercenario` (mercenario) | el comandante (§3.7) |

Todas son de la cuenta del héroe. Ordenar, despedir, valorar, las tres de la cesión y configurar la renovación **no llevan el candado de batalla** (entregar sí) (despedir a quien combate se acepta y el fin se aplaza). Ofrecerse y reclamar el
premio devuelven las escuadras que crean. Los rechazos `mercenario.*` están en el catálogo 07.

**Quién oye cada hecho**: `ofrecido`, `oferta_retirada`, `rango_subido`, `medalla`, `premio_reclamado` y `leva_recibida`, solo el mercenario; `ordenado`, `orden_cumplida`,
`orden_caducada` y `mudado`, el mercenario y quien dio la orden; los de la cesión (§6.7), el mercenario, su comandante y quien la propuso o, en `cedido` y `cesion_acabada`, la Facción; `contratado`, `prorrogado`, `terminado` y `valorado`, la Facción y el mercenario (en el servicio personal, el comandante y el mercenario); `aviso_vencimiento`, solo el comandante; `recursos_entregados`, el comandante y el mercenario. Nada público salvo la ficha y la
marca.

## 14. Fuera del motor y pendiente

- **Cerebro de bots**: el perfil mercenario (no funda ni crea Facción, se ofrece en su campamento base, viaja al objetivo, cumple la orden vigente, reclama sus premios y vuelve a
  ofrecerse) y las conductas de grupo (compañías con capitán).
- **Clientes**: la pestaña «Mercenarios» de la Facción, contratar desde el tablón, ordenar, prorrogar, despedir y valorar.
- **Calibración con bots**: tarifas y multiplicadores, renombre, umbrales de rangos y medallas, radio de defensa, plazos de orden, de recontrato y de valoración.
- **Pendiente**: el bot no ve más del objetivo enemigo que lo que alcanzan sus ojos.

## 15. Casos límite y decisiones que parecen raras

- **El motor no comprueba que el temporal cumpla**: la valoración y el historial son su reputación.
- **Un ataque, una vez**: la orden `atacar` se cumple aunque pierda; solo el renombre pide ganar. En «Atacar un objetivo», la orden inicial que caduca por plazo sin haber atacado
  vuelve igual, con otro plazo: mientras dura el contrato siempre tiene esa orden hasta que ataca.
- **La orden de un cargo que deja de serlo** sigue vigente hasta que se cumple, caduca o la sustituye alguien con rango.
- **Un campamento no tiene puerta ni vetos**: contratar no depende de relaciones.
- **El pago puede perderse**: lo que no cabe en el almacén personal desaparece (decisión del autor: si en el futuro hay más en qué gastar, el tope no estorba).
- **El fin de un contrato de la administración**: quitarle la ciudadanía a un marcado (`FijarFaccionDeHeroe`) acaba su contrato con `faccion_perdida`. El borrado de cuenta no existe en
  el motor.

## 16. Invariantes

- Un mercenario tiene como mucho un contrato, y quien tiene contrato es ciudadano marcado de la Facción del contrato (o su fin está aplazado y se cumple al acabar su batalla).
- Un cedido es de un permanente vigente de su Facción y su comandante es ciudadano de ella (o su devolución está aplazada por una batalla); un mercenario tiene como mucho una propuesta de cesión y no la tiene si ya está cedido.
- Un marcado nunca es Rey, Embajador ni titular de un cargo local, y no está en un tablón.
- La orden vigente es de una clase que admite el trabajo del contrato; la inicial no lleva cargo.
- El renombre y los contadores de medalla nunca bajan de 0; el rango, los grados y los premios ganados nunca bajan.
- Ningún recorrido de los contratos ocurre sin que la transición haya tocado lo que puede cambiarlos (`vigilar_ordenes`, `vigilar_fines`); la audiencia de una entidad mira solo los
  marcados de la Facción dueña.
- Pruebas: `crates/nucleo/tests/mercenarios_*.rs` y `sequito_*.rs` (sobre el artefacto de mundo real; el Mando, en `sequito_mando.rs`) y las internas de `crates/mercenarios`.

## 17. Parámetros

Las tarifas son porcentajes enteros del valor del mercenario (20 de oro por nivel del héroe más lo que costaría hoy reclutar su tropa en su campamento); `permanentePct` es caro a propósito
(decisión del autor del 2026-11-01). El radio de defensa va en unidades de mapa; los plazos, en horas de mundo. El rango `escalon` 0 quiere decir sin licencia de reclutar.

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
  "factorOroPct": 25,
  "monedasPorOro": 100,
  "oroPorNivelHeroe": 20,
  "radioDefensa": 20,
  "plazoOrdenHoras": 24,
  "reintentoConductaMinutos": 10,
  "esperaRecontratoHoras": 72,
  "valoracionHoras": 72,
  "plazoCesionHoras": 48,
  "renombre": {
    "atacar": { "bandidosPorNivel": 5, "ejercito": 10, "caravana": 5, "pueblo": 15, "avanzada": 15, "plaza": 30 },
    "defensaGanada": 10,
    "escoltaLlegada": 5,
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

Cada trabajo con las clases de objetivo que admite, su orden inicial y las órdenes que admite después. `guardar_objetivo` es `guardar` del objetivo del contrato; `atacar_en_radio`,
`atacar` de lo que esté a ≤ `radioDefensa` de él. La orden inicial del permanente es `guardar` de su plaza de residencia, no de su objetivo.

<!-- parametros:TRABAJOS_MERCENARIOS -->
```json
[
  { "id": "defender", "objetivos": ["plaza", "pueblo", "avanzada"], "inicial": "guardar", "admite": ["guardar_objetivo", "ir_a", "atacar_en_radio"] },
  { "id": "escoltar", "objetivos": ["caravana"], "inicial": "guardar", "admite": ["guardar_objetivo", "ir_a"] },
  { "id": "atacar", "objetivos": ["bandidos", "ejercito", "caravana", "plaza", "pueblo", "avanzada"], "inicial": "atacar", "admite": ["atacar", "ir_a"] },
  { "id": "acompanar", "objetivos": ["convocatoria", "ejercito"], "inicial": "unirse", "admite": ["unirse", "atacar", "ir_a", "guardar"] },
  { "id": "permanente", "objetivos": ["faccion"], "inicial": "guardar", "admite": ["guardar", "ir_a", "atacar", "unirse"] },
  { "id": "servicio_personal", "objetivos": ["heroe"], "inicial": "unirse", "admite": ["guardar", "ir_a", "unirse"] }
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
  { "id": "asaltante", "umbrales": [1, 5, 15] },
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

La lealtad (§8.5): `avisosHoras` son las horas antes del vencimiento del contrato personal en que se avisa (§3.5), de más a menos; `tope` la lealtad máxima; `diaDeServicio`, `victoria` y `renovacion` lo que suma cada cosa, con `victoriasPorDia` y `renovacionesPorDia` como tope diario; `despidoAnticipado` lo que resta un despido; `tramos` el descuento en % desde cada lealtad (el primero, desde 0).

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
 "mercenarios.orden_caducada", "mercenarios.mudado", "mercenarios.terminado", "mercenarios.valorado", "mercenarios.rango_subido", "mercenarios.medalla",
 "mercenarios.premio_reclamado", "mercenarios.leva_recibida", "mercenarios.cesion_propuesta", "mercenarios.cesion_respondida", "mercenarios.cesion_caducada",
 "mercenarios.cedido", "mercenarios.cesion_acabada", "mercenarios.mando_xp", "mercenarios.mando_nivel", "mercenarios.aviso_vencimiento",
 "mercenarios.fijado", "mercenarios.prestamo_devuelto", "mercenarios.nacido", "mercenarios.retirado", "mercenarios.de_vuelta", "mercenarios.retenido", "mercenarios.juramentado",
 "sequito.sigue", "sequito.anadido_al_ejercito", "sequito.quitado_del_ejercito",
 "mercenarios.eleccion_pieza", "mercenarios.pieza_elegida", "mercenarios.puntos_repartidos"]
```
<!-- /eventos -->

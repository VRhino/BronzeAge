# El héroe y su tropa

> **Mercenarios por contrato (2026-11-01, en Rust; [`Mercenarios_Por_Contrato.md`](Mercenarios_Por_Contrato.md) §8.3).** El mercenario, que crea y mueve el motor, recibe al nacer una escuadra completa y **suya** de cada tropa de la leva (`levaPropia`), que gana experiencia, no se pierde al mudarse y se repone **gratis** al firmar o renovar el contrato y al volver a su campamento (2026-12-03); y, por cada rango nuevo y por cada grado nuevo de una medalla, un **premio de tropa** que gasta **quien lo manda** (su comandante o el firmante del contrato de plaza) con `elegir_premio_de_tropa`, eligiendo una tropa que se entrene hoy en su plaza hasta el escalón de su rango (una tropa que ya tiene, aunque vaya a medias, ni se le ofrece ni se le acepta). Una escuadra por tropa en toda la partida, como siempre. Un mercenario **no tiene mochila ni almacén de objetos ni monedas**: solo los huecos de armadura, armas y montura (su equipo propio sube con su trabajo y lo que le presta su comandante es un préstamo; [`Mercenarios_Por_Contrato.md`](Mercenarios_Por_Contrato.md) §3.6 y §3.7). **El Liderazgo no cambia con el rango.**

## 1. Alcance y fuentes

Cubre al **héroe como personaje** (cómo nace, qué puntos y qué monedas tiene, cómo se hiere), su **Liderazgo**, sus **loadouts**, su **guarnición** y el **orden** de sus escuadras, y la **tropa**: qué es una escuadra, dónde puede estar, cómo
se **recluta** en una plaza (la cadena de condiciones y el coste), cómo se construye el catálogo de tropas y la **chatarra** que dejan los caídos.

- **Equilibrio del arranque (2026-12-16, decisión del autor).** Cada tropa cae en una de cinco **bandas de reposición** y el oro de reclutar y el sueldo de la guarnición salen de la banda (§12.1); 14 recetas cambian, los hacheros ligeros bajan a tier 2 y los lanceros de mimbre y los espadachines de cobre piden el barracón de nivel 2 (§12.1); el héroe **nace con sus tres levas** (§3) y desaparece la **tropa prestada** por un campamento (órdenes `PedirPrestamo` y `ReponerPrestamo`, la marca `prestada` de la escuadra y la misión H2); `VERSION_CATALOGO_TROPAS` pasa a 3. Pide **partida nueva**.
- **Reescrito el 2026-10-13** para el mundo reactivo (el hambre de la guarnición es un ritmo, [`Reloj_Y_Eventos.md`](Reloj_Y_Eventos.md)) y con las reglas nuevas de tropa: **la tropa que va con su héroe se queda con él y la tropa prestada vuelve sin viaje al campamento** (Doc 5.15.2b), los **mineros** del Centro Urbano y el asedio de **15 contra 15**. El «cómo funcionaba» está en `typescript-final:Docs/Mechanics/Heroe_Y_Tropa.md`.
- **Verificado contra:** `da09799` (2026-10-12).
- **Corregido el 2026-10-24: economía entera** (decisión C3b del autor; Rust, foto `BAN27`). El **carro** de una columna o de un héroe y su **almacén personal** guardan solo unidades enteras: la carga que se pide al salir de un lugar se redondea hacia abajo por línea, y al separarse o desarmarse una columna la parte del carro de cada héroe se reparte **en unidades enteras** (`⌈total / participantes⌉` hasta un carro, a prorrata, y las unidades que deja el redondeo de una en una por los recursos en su orden: nada se pierde ni se suma). Los **víveres** van también **en unidades enteras con resto oculto** (EE-3, Movimiento §6.1): lo que comen en marcha, acampados o apartados por una batalla acumula resto, y una unidad sale cuando se completa su consumo; se acaban cuando lo exacto llega a 0, así que los plazos del hambre y de la deserción no cambian. Lo que entra en ellos desde un almacén o un carro y la parte de cada héroe al separarse van en unidades enteras hacia abajo. La ración de la guarnición se come de la plaza como un flujo por minuto con resto oculto (Economia_Construccion §4), y el coste de reclutar se cobra en unidades enteras hacia arriba.
- **Fuentes:** `engine/heroe.ts`, `engine/liderazgo.ts`, `engine/tropa.ts`, `engine/tropas.ts`, `engine/chatarra.ts`, `engine/asentamientoQuery.ts` (`cupoGuarnicion`, `poblacionDisponibleParaReclutar`), `engine/pertenencia.ts` (`puedeReclutarEn`),
  `engine/politicas.ts` (`factorCostoReclutamiento`), `session/comandos/{crearHeroe,heroe,militar}.ts`, `session/comandos/autorizacion.ts` (quién puede cada uno), `session/resultadoBatalla.ts` (`conLoQueTrajo`, lo que Unity añade al héroe y a sus escuadras).
- **Canon:** [`Docs/Game/5_Sistema_Militar_y_Combate.md`](../Game/5_Sistema_Militar_y_Combate.md) (5.4 hambre, 5.7–5.8 tropas y reclutamiento, 5.11 Liderazgo, 5.15.2–5.15.3 campamento y guarnición, 5.16 el Héroe), Doc 2.5 (residencia).
- **No está aquí** (está en su documento):
  - La ración y el hambre de una columna, los víveres y el almacén personal → [`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md) §3.1 y §6 (`avanzarRacion` es una sola función; la guarnición la usa con factor 1).
  - El poder de una escuadra en un combate, las bajas y la experiencia que deja → [`Combate.md`](Combate.md) §3–§4. Aquí solo se repite la fórmula de nivel.
  - Reclutar tropa en un campamento de mercenarios, y crear el héroe **dentro** de uno → [`Comercio_Caravanas.md`](Comercio_Caravanas.md) §9 y [`Generacion_Del_Mundo.md`](Generacion_Del_Mundo.md) §11.
  - Dónde está el héroe (conectarse, entrar y salir de una plaza, `ubicacion`) y sacar la tropa a campaña con `movilizarEjercito`, que **exige** el Liderazgo definido aquí → `Movimiento_Ejercitos.md`.
  - El ciclo de la batalla de Unity, que aplica la XP del motor y el botín al héroe (§4.3 resume lo que le hace).
  - El mantenimiento de la población que reclutar consume → [`Economia_Construccion.md`](Economia_Construccion.md) §9; las tecnologías que habilitan cada tropa → [`Tecnologia_Aedas.md`](Tecnologia_Aedas.md).

> **Implementado en Rust (2026-10-19, fase 4A-1: reglas puras).** Es el crate `crates/militar`, que no depende del núcleo (lo integra la fase 4B-1, más abajo): `catalogo` (§12: las 27 tropas de entonces, con los Mineros; 37 desde el 2026-11-12, y la clase de población que sale del escalón), `escuadra` (§2.3 y §10.2: nivel, experiencia, poder y la **moral como ritmo**), `liderazgo` (§5), `heroe` (§2.1-§4, §6, §8 y §9: progresión inicial, repartir puntos, loadouts, orden de escuadras y herido), `guarnicion` (§7: cupo, asignar, retirar, soltar), `reclutamiento` (§11) y `mercenarios` (reclutar en un campamento y, hasta el 2026-12-16, la tropa prestada, [`Campamentos_Mercenarios.md`](Campamentos_Mercenarios.md)). Las cifras son las de los bloques de este documento **sin correcciones en el código** (los bloques se reescribieron el 2026-10-19; la huella de las reglas de una foto cambia). Decisiones de la implementación:
> - Los ids son números (`HeroeId`, `EscuadraId`…) y la tropa es un `enum` con los ids de los datos (`"lanceros_mimbre"`); añadir una tropa (Eras IV-V) es añadir una variante y su fila del bloque.
> - **La plaza entra por un resumen**, no por el `Asentamiento` entero: el pool de reclutamiento por clase (de `asentamiento::produccion::disponibles_para_reclutar`), el factor de reclutamiento de la decisión de la ciudad, el trigo que come la población y los soldados del campamento. `reclutar` valida en el orden de §11.2 y **no cambia nada si rechaza** (ni gasta el id de la escuadra).
> - La **residencia** es mínima (una plaza o un campamento, `Residencia`); la ciudadanía, los cargos, las casas compradas y el cooldown son del sistema político (*reglas puras en Rust desde 5A, 2026-10-24:* `politica::residencia` —cooldown, `puede_mudarse`, y Q8: para la nobleza cuentan todos los residentes— y `politica::cargos` —Q4: solo se designa a quien reside—; el núcleo las usa desde 5B). El veto, la Facción y la tecnología adoptada llegan como datos del llamador.
>   *Implementado en Rust (2026-10-24, 5B):* la ciudadanía es de la Facción (`Estado::politica`; `HeroeNucleo::faccion` es su copia) y la residencia se cambia con `cambiarResidencia`, `residirEnCampamento` y `dejarResidencia`, con el cooldown de `CIUDADANIA.cooldownCambioResidenciaMinutos` (`HeroeNucleo::residencia_cambiada_en`); al mudarse se suelta la guarnición como siempre (`mudar_de_residencia`), y quien deja su casa estando dentro sale al mapa por su puerta con lo suyo. Los fundadores que se mudan (los de campamento y quien contesta que sí al aviso, 2026-12-11) pasan a residir en la plaza que fundan, y esa mudanza abre un cooldown nuevo (`Fundacion_Y_Refundacion.md` §5.6).
> - La escuadra guarda la **plaza donde se reclutó** (`plaza_origen`) para atribuirle los avisos de deserción: en TypeScript salía del id de texto.
> - El **cupo de guarnición** recibe el nivel del mejor recinto completo (siempre 0 hasta el 2026-10-22; desde la segunda tanda de Murallas es el real, [`Murallas.md`](Murallas.md) §9.2) y el factor de cupo de las decisiones de la ciudad.
> - El **XP** de una escuadra y el de un **héroe** se guardan acumulados en milésimas de punto (el 0,5 de una derrota no cabe en un entero), con el nivel al lado. El héroe sube de nivel desde el 2026-11-12 (§4.3).

> **Implementado en Rust (2026-10-20, fase 4B-1: héroes y tropa en el núcleo).** `crates/nucleo` integra `crates/militar`. Las columnas (salir al mundo, unir, separar, formar, convocar, desarmar) son la fase 4B-2 (nota de más abajo), la persecución es la 4C y el combate, la 4D.
> - **Estado** (`estado_militar.rs`, `codec_militar.rs`; foto **`BAN9`** en la 4B-1, hoy `BAN69`): `Estado.militar` guarda cada héroe (`militar::Heroe` con **todas** sus escuadras, loadouts y víveres, más su `cuenta`, su `faccion`, su almacén personal y su cupo diario de compra en el mercado de mercenarios), los reclutas de los campamentos que alguien ha tocado (valor e instante: el que falta está lleno) y las tecnologías que la administración da a cada Facción. Los ids de héroe, escuadra y loadout salen del contador común de la partida (crear un héroe gasta dos: el suyo y el de su loadout «Default»). Un índice plaza → residentes (derivado, se reconstruye al recuperar) hace que el paso de minuto de una plaza sin residentes cueste una consulta. La huella de las reglas incluye los bloques de `militar` (este documento, Movimiento_Ejercitos, Combate, Presencia_Y_Convocatoria, Campamentos_Mercenarios y Tecnologia_Aedas); los de `combate` entrarán con la fase 4D.
> - **Quién manda en un héroe:** su cuenta (`Peticion.actor`) o la administración (provisional, como en las demás órdenes). Un héroe fuera del mundo solo puede conectarse. Quién manda en una plaza: [`Proyecciones_Y_Autorizacion.md`](Proyecciones_Y_Autorizacion.md) §5.1.
> - **Reclutar en una plaza (§11).** `ReclutarTropa` resuelve las 11 condiciones con `militar::reclutamiento` contra la plaza real: el pool por clase (`Asentamiento::resumen_de_reclutamiento`: pesants y artesanos que no hacen falta para producir y toda la nobleza), el factor de «Leva Forzosa» de sus políticas, el trigo que come la población y los soldados del campamento de la plaza (las escuadras en `Contenedor::Campamento` de sus residentes). Paga del almacén y resta la población de su clase. Exige además estar **dentro** de la plaza (`heroe.no_esta_en_la_plaza`, la «presencia» de la autorización). Un ciudadano que no reside solo repone (`reclutamiento.solo_reponer`); un vetado no existe aún.
> - **La guarnición come (§7).** **Solo come la guarnición real (2026-12-02, decisión del autor).** Comer todo el campamento fue una simplificación del modo números mientras llegaba Conquest. Ahora comen de una plaza **solo las escuadras de su guarnición**: las de sus residentes que están en la guarnición (`contenedor: campamento` con `enGuarnicion`), las que dejan de visita los de su Facción (`Contenedor::Plaza`) y las que guarnecen sus pueblos, aldeas y avanzadas; las **paga la plaza guarnecida** (hasta entonces, las de visita y las de pueblos y avanzadas comían de la plaza donde reside su héroe). **La tropa en la base del héroe no come** ni pasa hambre (ni moral ni deserción). `come_de_la_plaza` y `Nucleo::comensales` (`nucleo/heroes.rs`); `Nucleo::soldados_de_guarnicion` sustituye a `soldados_del_campamento`. La ración de las escuadras de la guarnición de la plaza es un ritmo contra el almacén **dentro del paso de minuto de la plaza**, justo después de la población (la población come antes): toma su ración **dividida por la saciedad de su plaza** de los **básicos no pausados a partes iguales** (**Implementado en Rust, 2026-12-02, entrada 83**, [`Economia_Construccion.md`](Economia_Construccion.md) §9.2: trigo, pan, carne y queso con algo en el almacén; lo que uno no tiene lo ponen los demás; `Nucleo::alimentar_guarnicion`; todo entra en el consumo del minuto del almacén; prueba `la_guarnicion_come_su_racion_dividida_por_la_saciedad_de_la_plaza_de_los_basicos`, `tests/consumo.rs`). Antes (2026-11-11, tanda 69) comía la carne a su ración por soldado y el trigo el resto, con la lista `BIENES_DE_CONSUMO.guarnicion`, que ya no existe; con la ración entera la moral sube `regeneracionMoralPorMinuto`; con una parte `f` baja `degradacionMoralSinRacion × (1 − f)` (`Escuadra::paso_de_hambre`, la regla del TypeScript minuto a minuto); con la moral a 0 desertan `ceil(5 %)` por minuto (`tropas.desercion`, atribuido a la plaza donde se reclutó). **No hay ningún evento nuevo por plaza ni por héroe** y una plaza sin guarnición no hace nada. Lo que come (`Nucleo::comida_de_guarnicion`, por recurso) entra además en el `Exterior` de la economía (`comida_guarnicion`: reserva de la auto-construcción, §6.3 de Economia_Construccion; ya no hay `racion_guarnicion`). Los reclutas de un campamento de mercenarios y las escuadras de un héroe que reside en uno no comen de ninguna plaza.
> - **Cupo de guarnición:** `Nucleo::cupo_de_guarnicion(plaza)` = Barracón + Galería (el primero activo de cada tipo) + Caballerizas + recinto (el real desde la segunda tanda de Murallas, 2026-10-22) × el factor de las decisiones de la ciudad. `AsignarGuarnicion` y `RetirarGuarnicion` operan en la plaza donde reside el héroe y, desde el 2026-11-04, de visita en una plaza de su Facción con la tropa de su columna (`Contenedor::Plaza`, §7) y, desde el 2026-11-10, con la columna a la puerta de una plaza de su Facción (§7, «Guarnición desde la puerta»; `Nucleo::escuadras_de_guarnicion` junta las dos para la defensa, la inspección y la proyección).
> - **Escolta de caravanas (Comercio_Caravanas §5.5).** `AsignarEscolta` y `QuitarEscolta` ceden y retiran escuadras del campamento del héroe (que reside en el origen) a una caravana parada en su origen, dentro del cupo de Liderazgo de la caravana; la escuadra pasa a `Contenedor::Escolta(caravana)`. Vuelve al campamento al llegar la caravana a casa, al cancelarse su preparación, al perderse (ruina, pérdida de todos sus carros) o al retirarla su héroe. No come ración. También se cede en el mismo lanzamiento (`PrepararCaravana` con `escolta`), con las mismas condiciones.
> - **Reclutas de campamento** (`mercenarios.rs`, véase [`Campamentos_Mercenarios.md`](Campamentos_Mercenarios.md)). `FijarResidencia` (y la reubicación de una ruina) suelta la guarnición. Hasta el 2026-12-16 retiraba además la tropa prestada por un campamento donde ya no se residía; la tropa prestada ya no existe.
> - **Herido (§9):** `HerirHeroe` (administración, hasta el combate) pone `heridoHasta`; `Nucleo::heroe_herido` lo lee al mirar y no hay evento al curarse.
> - **Presencia:** `Desconectarse` y `Conectarse` (véase [`Presencia_Y_Convocatoria.md`](Presencia_Y_Convocatoria.md) §7).
> - **Ruina de la plaza donde se reside:** sus residentes pasan a la plaza de su Facción más cercana a la ruina (si queda alguna) y, si no, al campamento de mercenarios más cercano; los héroes que estaban dentro (residentes o de visita) salen al mapa con todo lo suyo: con la columna con la que entraron o, si no trajeron ninguna, con una nueva en el sitio de la plaza, con su carro y sus víveres (las ruinas no se habitan; `nucleo/heroes.rs`, `reubicar_residentes`); cada uno emite `heroe.reubicado`; sueltan la guarnición. Ocurre antes de la cascada de comercio (Reloj_Y_Eventos §3.2).
>
> | Código | Orden | Rechazos propios (además de `no_autorizado`, `heroe.desconocido` y `heroe.fuera_del_mundo`) |
> |---|---|---|
> | 49 | `CrearHeroe { cuenta, campamento, controlador }` | `heroe.ya_existe`, `heroe.campamento_desconocido`; `no_autorizado` si la cuenta es ajena o pide `bot` sin ser administración |
> | 50 | `ReclutarTropa { asentamiento, heroe, tropa }` | `reclutamiento.{no_puedes, sin_tecnologia, reservada, ya_la_tienes_fuera, solo_reponer, al_tope, sin_poblacion, sin_edificio, sin_recursos}` (`sin_reserva_de_trigo` desapareció el 2026-12-02), `heroe.no_esta_en_la_plaza` |
> | 51-53 | `ReclutarEnCampamento` (51); 52 y 53, `PedirPrestamo` y `ReponerPrestamo`, retirados el 2026-12-16 («comando retirado») | véase Campamentos_Mercenarios |
> | 54-55 | `GuardarLoadout { heroe, loadout, nombre, escuadras, activo }`, `BorrarLoadout` | `loadout.{sin_nombre, desconocido}`, `escuadra.{repetida, ajena}`, `liderazgo.superado` |
> | 56 | `RepartirPuntos { heroe, fuerza, destreza, armadura, vitalidad }` | `heroe.{puntos_negativos, ningun_punto, puntos_insuficientes, tope_de_atributo}` |
> | 57 | `OrdenarEscuadras { heroe, escuadras }` | `escuadra.{repetida, ajena}`; sin cambios si el orden ya es ese |
> | 221 | `ElegirFormacion { heroe, escuadra, formacion }` (2026-11-11, §10.4) | `escuadra.ajena`, `formacion.{desconocida, sin_tecnologia}`; sin cambios si ya es esa |
> | 58-59 | `AsignarGuarnicion`, `RetirarGuarnicion { heroe, escuadra }` | `guarnicion.{sin_residencia, no_en_campamento, ya_asignada, supera_el_cupo, no_asignada}`, `escuadra.{ajena, en_batalla}` |
> | 60 | `PasarAViveres { heroe, cantidad }` | `heroe.sin_columna`, `cantidad.no_positiva`; sin cambios si no cabe o no hay trigo |
> | 61-62 | `AsignarEscolta { caravana, heroe, escuadras }`, `QuitarEscolta { …, escuadras: Option }` | `caravana.{desconocida, escolta_invalida, cupo_de_escolta, no_disponible}` |
> | 63-64 | `Desconectarse`, `Conectarse { heroe }` | `heroe.fuera_del_mundo` si ya salió; desconectarse con la columna en el mapa: véase la nota de la 4B-2 |
> | 65-68 | `FijarTecnologias { faccion, tecnologias }`, `FijarFaccionDeHeroe`, `ColocarHeroe { heroe, ubicacion }`, `HerirHeroe` (**solo administración**, andamiaje) | `tecnologia.desconocida`, `heroe.ubicacion_invalida`, `heroe.ya_en_columna`, `heroe.en_columna`, `heroe.desconectandose` |
>
> Los códigos 41-44 cambian de clave: `ComprarEnCampamento`, `RepostarEnCampamento`, `FijarResidencia` y `DarAlmacenPersonal` toman `heroe` en vez de `ejercito` (el almacén personal, la residencia y el cupo diario son del héroe). `DarSuministro` (38) sigue siendo administración: el único modo de cargar un carro sin salir de un lugar, hasta que el botín (4D) lo cargue.
>
> **Hechos** (en `datos` van los ids, como en el resto del núcleo): `heroe.creado`, `heroe.puntos_repartidos`, `heroe.viveres`, `heroe.se_desconecta`, `heroe.sale_del_mundo`, `heroe.vuelve_al_mundo`, `heroe.herido`, `heroe.reubicado`, `tropas.reclutadas`, `tropas.desercion`, `comercio.caravana_escolta_cedida` y `_retirada`; los de campamento, en su documento. Guardar un loadout, ordenar las escuadras y la guarnición no emiten hechos (el TypeScript tampoco).
>
> **Decisiones y DUDAs de la implementación:**
> - **Andamiaje de administración** hasta que existan el sistema político (ciudadanía, cargos, residencia completa) y el de tecnología: `FijarTecnologias` (además de las de arranque, `leva_comunal` y `hostigamiento_tribal`, que tiene toda Facción; alimenta también los requisitos de edificios, recetas y pueblos del `Exterior` de la economía), `FijarFaccionDeHeroe` (la Facción de la que es ciudadano), `FijarResidencia`, `ColocarHeroe` (plaza, campamento o una columna, a la que se suma como participante: `Columna::admitir`) y `HerirHeroe`. Se anotan en «Paridad con TypeScript».
> - DUDA: una escuadra en escolta cuya caravana se destruye en una batalla vuelve «con 0 soldados» según §16; el hook `aplicar_perdida_de_carros` la devuelve intacta y será el combate (4D) quien aplique las bajas.
> - Resuelto el 2026-12-02 (decisión del autor): solo come la guarnición (`Nucleo::soldados_de_guarnicion`); la tropa fuera de ella, en la base del héroe, no come (§7).

> **Implementado en Rust (2026-10-20, fase 4B-2: la tropa en las columnas).** Detalle de las columnas en [`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md) y [`Presencia_Y_Convocatoria.md`](Presencia_Y_Convocatoria.md); formato de foto **`BAN10`** (rechaza `BAN9`). Lo que cambia para el héroe y su tropa:
> - **Una escuadra está en una columna** (`Contenedor::Ejercito(id)`) y la columna guarda los **ids** de sus escuadras, en el orden en que combatirán (el de cada héroe, uno tras otro): `ordenarEscuadras` reordena las de la columna del héroe y **reclutar** en un campamento con la columna a la puerta (o reponer el préstamo) **sí se une a la columna** (§11.4, `Campamentos_Mercenarios.md` §5.3) si cabe en el Liderazgo. Quitar la tropa prestada de una columna al mudarse el héroe la recompone.
> - **Un héroe lleva como mucho una columna, y una columna a varios héroes** (`Columna::participantes`). `HeroeNucleo` añade `columna` (la que va o con la que entró dentro de un lugar ajeno), `carro` (antes `carro_fuera`: lo suyo del carro mientras está fuera del mundo **o mientras está dentro de su residencia**, Entrar con todo 2026-10-22), `racion_en` (la última ración gratis de un campamento) y `sintetico` (el héroe de las columnas de la administración, que `heroe_de_cuenta` ignora). La foto guarda estos cuatro campos y las convocatorias.
> - **Los víveres son del héroe dentro de un lugar y de la columna fuera de él** (§6.1 de Movimiento): al salir pasan a la columna, y al entrar en su residencia, o al disolverse la columna, vuelven al héroe.
> - **Hambre de la columna:** la tropa de una columna sin víveres pierde moral y deserta como la de una guarnición (§7), pero por un evento por columna con hambre y no por el paso de minuto de una plaza (Movimiento §6.3).
> - **Desconectarse con la columna en el mapa** ya se admite (antes, `heroe.en_columna`). Al salir del mundo el héroe se lleva sus escuadras (`Contenedor::Fuera`), su parte del carro (`carro`) y su parte de los víveres; si era el Líder, el mando pasa al participante conectado más antiguo; si era el último, la columna se disuelve. Al conectarse nace una columna **personal** nueva en su punto con todo ello.
> - **`ColocarHeroe` (administración)** a una columna suma al héroe como participante (`Columna::admitir`, sin condiciones) y quien ya va en una columna no pasa a un lugar (`heroe.en_columna`) ni a otra columna (`heroe.ya_en_columna`, que sustituye a `heroe.columna_ocupada`); si había dejado la suya aparcada a una puerta, la retoma.
> - **Guarnición de una avanzada (2026-10-22, fase 4F; Doc 5.17).** `Contenedor::Avanzada(id)` es un contenedor más de la escuadra (foto `BAN15`, hoy `BAN69`): la de un héroe residente de la plaza madre (o de un mercenario contratado con la orden `guardar` de esa avanzada, que no necesita residir: `Mercenarios_Por_Contrato.md` §6.1) que la dejó con `GuarnecerAvanzada` (112) a la puerta de la avanzada o dentro de ella con la columna con la que entró (2026-11-07), **desde su columna** (no del campamento). Cupo **por héroe y por avanzada** (`AVANZADA.cupoGuarnicion`: 14 / 45 / 90 puntos de Liderazgo, también sin gastar el Liderazgo del héroe); `RetirarDeAvanzada` (113), también a la puerta o desde dentro, la devuelve a su columna dentro de su Liderazgo. Come del almacén de la madre en el paso de minuto de esta, como su guarnición (`soldados_de_guarnicion` y la ración las cuentan); defiende la avanzada (Combate §7.4), porque está dentro de ella ([`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md) §11.1). Vuelve sola al campamento de su héroe: **intacta** si él deja de residir en la madre (`FijarResidencia`) o deja la Facción de la madre (2026-12-01; el mercenario temporal que la guardaba sin residir la conservaba al acabar su contrato) o la madre cae en ruinas o se destruye la avanzada a mano (final normal), **a 0 soldados** si la avanzada cae en un ataque o la madre es conquistada (derrota, Doc 5.15.2b). Una escuadra reservada para una batalla no entra ni sale.

### 2.1 `Heroe` (`estado.heroes`)

Uno por jugador y partida. Es el **dueño** de todo lo que antes se atribuía al jugador: sus escuadras, su residencia y su ciudadanía cuelgan de él por id.

| Campo | Significado |
|---|---|
| `id`, `jugadorId` | `heroe-{n}` (siguiente id de la partida) y la identidad de la cuenta (`acceso/`). La acción de un jugador sin héroe aún usa su `jugadorId` como actor (solo `crearHeroe`). |
| `controlador` | `'humano'` por defecto; `'bot'` solo lo pone el servidor (no admite el esquema HTTP). Ya no decide si una batalla lleva Unity (con servidores toda batalla va a Unity, también bot contra bot, desde la cuarta ronda de Entrar con todo en Rust): solo si el héroe lleva token (los bots no se conectan). |
| `displayName`, `classDefinitionId`, `genero`, `avatar` | Identidad y aspecto. Desde el 2026-11-12 la clase no se guarda: es la `clase` del arma puesta ([`Objetos_Del_Heroe.md`](Objetos_Del_Heroe.md) §3.2) y la proyección la lee de ahí. El género, el avatar y el catálogo de cabezas, pelo, barba y cejas son de Conquest y el motor no los interpreta. |
| `liderazgoBase` | Puntos de Liderazgo (§5). Nace en `LIDERAZGO.base` (14) y con cada nivel pasa al de ese nivel, de 3 o 4 en 4, hasta `LIDERAZGO.tope` (100) en el `LIDERAZGO.nivelDelTope` (25; §4.3, desde el 2026-11-13). Es su propio campo para sumarle modificadores más adelante; hoy no hay ninguno (ni tecnología ni equipo). |
| `ubicacion` | `asentamiento` · `columna` · `mercenarios` · `desconectado`. Ver [`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md). |
| `escuadrones` | **Todas** sus escuadras, estén donde estén; `contenedor` dice dónde (§2.3). |
| `nivel`, `experiencia` | Nivel y XP **acumulada**, en milésimas (§4.3). Lo que le falta para el siguiente nivel se calcula al proyectar (`experienciaHaciaSiguienteNivel` del contrato). |
| `puntosDeAtributoSinGastar`, `puntosRepartidos` | Los puntos que da el nivel y los que ya repartió (§4; hasta el 2026-11-12, `atributosBase`). Sus atributos son los `atributosBase` de su clase más los repartidos (D16). Los perks se abren solos con el nivel y los define Conquest: el motor no los guarda (2026-11-12). |
| `loadouts` | Selecciones de escuadras guardadas (§6). |
| `inventario`, `almacenObjetos`, `equipamiento`, `monedas` | La mochila (`OBJETOS.casillasMochila`, 72 casillas), el almacén de objetos de su residencia (`OBJETOS.casillasAlmacen`, 144; D22), el equipo puesto y las monedas del héroe, **aparte** del oro-recurso de las plazas. Las reglas son del crate `objetos` ([`Objetos_Del_Heroe.md`](Objetos_Del_Heroe.md) §3.1 y §3.2). |

> **Implementado en Rust (2026-11-08, tanda 69):** las tres monedas del héroe (`bronce`/`plata`/`oro`) son ahora **un solo saldo**, `Heroe.monedas` (`crates/militar/src/heroe.rs`; el campo `monedas_heroe` del contrato queda reservado y `Heroe.monedas` es el 43 de `entities.proto`). Nace con `HEROE.monedasIniciales` (1.500). Se suma por destruir un campamento de bandidos ([`Combate.md`](Combate.md) §7.2), por combatir contra héroes de otra Facción ([`Combate.md`](Combate.md) §4.2) y por el botín de una batalla de Unity; se gasta en contratar mercenarios y prorrogar su contrato ([`Mercenarios_Por_Contrato.md`](Mercenarios_Por_Contrato.md) §5.1): **100 monedas valen 1 de oro** (`MERCENARIOS_CONTRATO.monedasPorOro`). El oro de las plazas y las monedas del héroe no se convierten entre sí fuera de ese precio. La proyección propia del héroe lleva `monedas`.
| `heridoHasta?` | Instante hasta el que está herido (§9). |
| `desconectaEn?`, `fuera?` | Desconexión (Doc 1.10.6); `fuera` ausente = conectado. |
| `viveres?`, `almacenPersonal?`, `exploracionPersonal?`, … | Ver sus documentos. |

`AtributosHeroe = { fuerza, destreza, armadura, vitalidad }`; `Equipamiento` = 7 huecos (`arma`, `casco`, `torso`, `guantes`, `pantalones`, `botas` y, desde el 2026-11-12, `montura`, el 7 del contrato), cada uno un `ItemInstancia` o `null`. El arma está siempre puesta.

> **Implementado en Rust (2026-11-12).** `militar::Heroe` (`crates/militar/src/heroe.rs`) guarda `puntos_repartidos`, `equipo` (`objetos::Equipo`), `mochila` y `almacen_objetos` (`objetos::Inventario`); `Heroe::clase` y `Heroe::atributos` leen la clase y la suma. Los atributos son `objetos::datos::Atributos` (el tipo propio de `militar` desaparece) y el catálogo vive en `militar::Reglas.objetos`, así que entra en el hash de las reglas. `militar` depende de `objetos`. La foto sigue en `BAN63`: el héroe guarda `puntos_repartidos · equipo · mochila · almacén` donde guardaba los atributos, con las cifras de las piezas forjadas.

### 2.2 `Loadout`

`{ id, displayName, squadIds[], activo }`. Una selección de escuadras guardada para salir (sin perks desde el 2026-11-12: los abre el nivel en Conquest). El **activo** es el que defiende una plaza en persona (Combate §3.2). El Liderazgo que suma **no se guarda**: se deriva (§5).

### 2.3 `Escuadron` (vive en su héroe)

| Campo | Significado |
|---|---|
| `id`, `nombre`, `heroeId`, `tropaId`, `origen` | `escuadron-{asentamiento.id}-{contador}` al reclutar; `nombre = "{tropa.nombre} de {heroeId}"`; la clase de población de la que salió (§11.2). |
| `cantidad` | Soldados. **Persiste a 0** (aniquilada) y se repone reclutando; nunca desaparece. |
| `nivel`, `experiencia` | Nivel (1‥`nivelMaximoEscuadra`) y XP **acumulada** (§10.2). |
| `moral` | 0–100. A 0 hay deserción continua (Movimiento §6.3). |
| `formacion` | La familia de formación que el héroe ha elegido para la escuadra (§10.4); nace en la de reposo. *Rust, 2026-11-11.* |
| `habilidadesDesbloqueadas`, `formacionesDesbloqueadas`, `formacionSeleccionada` | Campos del contrato **sin uso**: viajan vacíos. Las habilidades las saca Unity del nivel de la escuadra (§10.2): se abren en los niveles de `MILITAR.nivelesHabilidadEscuadra` (4, 7 y 10, desde el 2026-11-12), que el motor solo publica y la formación va en `formacion` (§10.4). |
| `contenedor` | `campamento` (en la plaza donde reside su héroe, o en ninguna si es huérfano) · `ejercito {ejercitoId}` · `escolta {caravanaId}` · `fuera` (con su héroe desconectado) · `plaza {asentamientoId}` (en la guarnición de una plaza de su Facción donde su héroe no reside, §7; Rust, 2026-11-04). |
| `enGuarnicion` | En la guarnición de la plaza donde reside su héroe (§7). Solo con `contenedor: campamento`. |
| `reservaBatalla?` | Candado `{battleId}` mientras está reservada para una batalla de Unity. |

### 2.4 Las vistas (`EjercitoConTropa`, `CaravanaConEscolta`)

Los ejércitos y las caravanas guardan solo los **ids** de sus escuadras (`escuadronIds`, `escoltaIds`). El motor militar trabaja sobre **vistas** que las llevan puestas, que monta al entrar en una operación y deshace al salir:

- `indiceTropa(heroes)`: `id → Escuadron`, de todas las escuadras de todos los héroes.
- `conTropa(ejercito, indice)`: añade `escuadrones` (las que existen, en el orden de `escuadronIds`).
- `sinTropa(vista)`: devuelve `{ ejercito (sin escuadrones, con escuadronIds), tropa }`; la tropa vuelve marcada `contenedor: ejercito` y `enGuarnicion: false`.
- `conEscolta` / `sinEscolta`: lo mismo para la escolta de una caravana (`contenedor: escolta`; sin escolta, `escoltaIds` desaparece).
- `conEscuadrones(heroes, actualizadas)`: devuelve a su héroe las escuadras que cambiaron (por id) y añade las nuevas. Una escuadra cuyo héroe no existe **lanza** (`Error`): es un estado corrupto, no algo que ignorar.
- `campamentoDe(plaza, heroes)`: las escuadras con `contenedor: campamento` de los **residentes** de la plaza (lo que come del almacén de la plaza). `guarnicionDe`: las de esas con `enGuarnicion`. `sinGuarnicion(heroes, heroeId)`: suelta la guarnición de un héroe (al dejar de residir, Diplomacia §5).

## 3. Crear el héroe (`crearHeroe`)

Lo primero que hace un jugador. Validaciones, en este orden (cada una rechaza con su código):

1. `displayName.trim()` vacío → `heroe.nombre_vacio`.
2. Ya existe un héroe con `jugadorId === actor` o `id === actor` → `heroe.ya_existe` (uno por jugador y partida).
3. El `campamentoId` no existe → `heroe.campamento_desconocido`.

4. Desde el 2026-11-12, `classDefinitionId` no es un id de `CLASES_HEROE` → `heroe.clase_desconocida` (no gasta id).

Efecto: `heroe-{ids.siguiente()}`, `controlador = params.controlador ?? 'humano'`, `liderazgoBase = LIDERAZGO.base`, `ubicacion = mercenarios {campamento}`, `escuadrones = []` (en Rust, desde el 2026-12-16, **las tres levas**: abajo) y la progresión inicial (§4.1), con el equipo inicial de la clase; el campamento añade al héroe a `residentesIds` y suma 1 a `eligieronComoInicial`. Evento `heroe.creado`. **No tiene columna en el mapa**: sale cuando quiera, como de su casa.
5. Desde el 2026-11-13, una pieza del `avatar` (`cabezaId`, `peloId`, `barbaId`, `cejasId`) que no tiene forma de id → `heroe.aspecto_invalido` (no gasta id). Sin catálogo de piezas de Conquest todavía, cada una vale vacía (la pieza por defecto) o con hasta 32 letras ASCII, cifras, `_` o `-` (`head_00`). Un `genero` que no sea `masculino`, `femenino` o vacío (= masculino) es una orden mal formada (`orden.forma_invalida`).

**Nace con sus levas (2026-12-16, decisión del autor).** `CrearHeroe` deja al héroe, dentro de su campamento, con una escuadra **completa, suya y gratis** de cada una de las tres levas de escalón 1 (leñadores, granjeros y mineros: 30 soldados cada una), con experiencia como cualquier escuadra suya. Entran las que **caben en su Liderazgo** (cada una gasta 7 de los 14 de base: salen dos; `Nucleo::sumar_soldados`). La milicia de lanceros sigue siendo la recompensa de la misión H1. Cuando las pierde las repone **reclutando en su campamento**, sin oro (solo reclutas; `Campamentos_Mercenarios.md` §6). Los héroes que crea `CrearEjercito` (andamiaje) no las llevan. En una plaza, estas levas solo cuestan población: ni oro ni, desde el 2026-12-26 (decisión del autor), madera los leñadores y piedra los mineros.

**El aspecto (2026-11-13, pedido del autor):** el género y las cuatro piezas se **guardan** (`EstadoMilitar::aspectos`, solo si no es el de por defecto; foto `BAN64`) y salen en `Heroe.femenino` y `Heroe.avatar` del héroe propio (`HEROE`), del héroe público de la `VISTA` y en `HeroSnapshot.femenino`/`avatar` del ticket de batalla. Sin elegir, masculino y piezas vacías. No cambia nada del juego. En Rust el comando `CrearHeroe` (49, o 180 con nombre) lleva la clase y el aspecto al final. El héroe que crea `CrearEjercito` (andamiaje) lleva la primera clase del catálogo por id (`arco_lanza`). Autorización: es el **único** comando de un actor sin héroe.

## 4. Progresión del héroe

### 4.1 Con qué nace (`progresionInicial`)

```
nivel = 1 ; experiencia = 0 ; puntosDeAtributoSinGastar = 0 ; liderazgoBase = LIDERAZGO.base
loadouts = [ { id: "{heroeId}-loadout-default", displayName: "Default", squadIds: [], activo: true } ]
puntosRepartidos = { fuerza: 0, destreza: 0, armadura: 0, vitalidad: 0 }
inventario = [] ; almacenObjetos = []
equipamiento = el equipo inicial de la clase: su arma de tier I, las cuatro piezas de tier I de su armaduraInicial (sin casco) y montura_tiro
monedas = HEROE.monedasIniciales
```

Como en Conquest (`HeroDataService.CreateNewHero`). Hasta el 2026-11-12 nacía sin equipo y con `atributosBase` a 0; ahora sus atributos son los `atributosBase` de su clase (`CLASES_HEROE`).

### 4.2 Repartir puntos (`repartirPuntos`)

`repartirAtributos(heroe, reparto)`: cada punto suma 1 a su atributo. Rechaza (`heroe.invalido`): alguna cantidad que no sea un entero ≥ 0; un reparto de **total 0**; un total mayor que `puntosDeAtributoSinGastar`; o dejar un atributo por encima de `HEROE.topeAtributo`
(desde el 2026-11-12 el tope se mira sobre la suma de la base de la clase y los puntos repartidos, D16; la comprobación es atributo a atributo y **tras** sumar, sin deshacer nada: el comando entero se aborta). Los perks no se gastan: se abren solos con el nivel (`PROGRESION_HEROE.perksEnNivel`) y los define Conquest.

### 4.3 Qué le suma el servidor

- **XP y nivel (2026-11-12, entrada 73; curva del 2026-11-13, decisión del autor: «los primeros niveles son demasiado complicados»):** la experiencia se acumula en milésimas y el nivel se guarda al lado, como en la escuadra. Pasar del 1 al 2 pide `PROGRESION_HEROE.experienciaBase` (3) y cada nivel siguiente pide lo del anterior más la `suma` del último tramo de `incrementos` que ha empezado: 3 más hasta llegar al 10 (3, 6, 9… 27), 10 más desde el 10 (37, 47… 127 para pasar al 20) y 20 más desde el 20 (147, 167… 727 para pasar al 50). Desde el `nivelDeTope` (50) cada nivel pide lo mismo (747). Acumulada: 135 en el 10, 955 en el 20, 3.325 en el 30 y 14.065 en el 50 (hasta el 2026-11-13: 100 + 20 × (n − 1) hasta el 30, 11.020 en total, y 680 desde ahí).

  ```
  pide(1) = experienciaBase ; pide(n) = pide(n − 1) + suma del último tramo con desdeNivel ≤ min(n, nivelDeTope)
  experienciaParaNivel(n) = Σ_{k=1..min(n,50)−1} pide(k)  +  max(0, n − 50) × pide(50)
  liderazgoParaNivel(n)   = LIDERAZGO.base + ⌊(tope − base) × (min(n, nivelDelTope) − 1) / (nivelDelTope − 1)⌋      ; 14, 17, 21, 24… 96 en el 24 y 100 en el 25
  conExperienciaHeroe(h, ganada):
      h.experiencia += ganada
      mientras h.experiencia ≥ experienciaParaNivel(h.nivel + 1):
          h.nivel++
          si h.nivel ≤ nivelDeTope:  h.puntosDeAtributoSinGastar += 1
          h.liderazgoBase = max(h.liderazgoBase, liderazgoParaNivel(h.nivel))
  ```

  Un punto de atributo por nivel hasta el 50 (49 en total). El Liderazgo llega a 100 en el 25 sumando 3 o 4 por nivel (decisión del autor del 2026-11-13; antes, 3 por nivel hasta el 30). Habilidades en los niveles 1, 4, 8 y 16 y perks en el 11 y el 20 (antes 1, 3, 5 y 10, y 7 y 12: lo que se abría del 1 al 30 estirado al 1-50). Desde el 51 el nivel sube pero no da nada. Al subir emite `heroe.nivel_subio { heroe, nivel }` (el nivel nuevo, una vez aunque cruce varios). `habilidadesEnNivel` y `perksEnNivel` solo se publican: las aplica Conquest.
- **De dónde sale la XP:** solo del combate, por un único punto de entrada del núcleo ([`Combate.md`](Combate.md) §4.4). El motor **no lee** la experiencia que manda Unity, y `cantidad = supervivientesAlCierre` en cada escuadra.
  - **Escuadras** (sin cambio): con números, 1 si su bando gana y 0,5 si pierde; en una batalla de Unity, `experienciaUnityPorVictoria` (4) o `experienciaUnityPorDerrota` (2).
  - **Héroe, por rival** (Implementado en Rust, 2026-12-24, rediseño del 23-12; bloque `MILITAR` de [`Combate.md`](Combate.md)): al ganar, `experienciaHeroeBandidos` según el nivel del campamento (3, 4, 6, 9 y 12), `experienciaHeroeJugadores` (12; también una caravana, un pueblo o una avanzada de otra Facción) o `experienciaHeroeRebeldes` (4); al perder, `experienciaHeroeDerrota` (1) contra todos. En las batallas con números se da la parte `1 / experienciaHeroeParteConNumeros` (la cuarta). Sobre ello van el bono de grupo y la medalla activa. Cada combate le dice a su héroe, y solo a él, `heroe.experiencia_de_batalla` (§4.4). Pruebas: `la_experiencia_del_heroe_va_por_rival_y_con_numeros_es_la_cuarta_parte`, `cada_combate_le_dice_a_su_heroe_y_solo_a_el_lo_que_gana_y_lo_que_puso_la_medalla`.
  - Las batallas contra los rebeldes (intento de ocupación, «Recuperar», levantamiento, retoma; [`Orden_Publico.md`](Orden_Publico.md) §8-§10) dan esta XP a héroes y escuadras y **solo ella**: ni monedas ni objetos, y quien pierde no queda herido.
> **Implementado en Rust (2026-11-12, entrada 73).** `militar::Heroe` guarda `experiencia` acumulada (milésimas) y `nivel`; `Heroe::con_experiencia` sube los niveles que cruce con sus puntos y su Liderazgo, y `Heroe::falta_para_subir` es lo que proyecta `experiencia_hacia_siguiente_nivel` (ahora «lo que le falta», en milésimas). Los datos son el bloque `PROGRESION_HEROE` (§12) y `LIDERAZGO.nivelDelTope`/`tope` (desde el 2026-11-13; `militar::heroe::experiencia_para_subir`, `experiencia_para_nivel` y `liderazgo_para_nivel`). El núcleo da la experiencia por `Nucleo::experiencia_de_heroe` y `Nucleo::experiencia_de_escuadra` (`crates/nucleo/src/nucleo/progresion.rs`), que usan el combate con números y la batalla de Unity. Salen `puntos_de_perk`, `perks_desbloqueados` y los perks del loadout (sus campos del contrato quedan `reserved`, y el rechazo `loadout.perk_no_desbloqueado` desaparece). La foto sigue en `BAN63`.
- **Botín de Unity:** lo pone el motor, no Unity (2026-11-12, D6 y D7): a cada héroe que participó, las monedas de `MONEDAS` como en el combate con números ([`Combate.md`](Combate.md) §4.2) y la tabla `unity` de `BOTIN_OBJETOS` ([`Objetos_Del_Heroe.md`](Objetos_Del_Heroe.md) §3.7), con lo de `soloSiGana` solo si gana su bando. Contra bandidos (su campamento o su emboscada) no hay tabla `unity`: la de bandidos de su nivel si caen, como con números (decisión del autor del 2026-11-12). El resultado de Unity ya no trae botín ([`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md) §8.5).
- **Equipar:** desde el 2026-11-12, por orden (§4.5).

### 4.4 Eventos del héroe

Sin plaza (globales del héroe):

| Evento | Comando | Payload |
|---|---|---|
| `heroe.puntos_repartidos` | `repartirPuntos` | `{ heroeId, atributos }` |
| `heroe.nivel_subio` | (el combate, §4.3) | `{ heroe, nivel }` (el nivel nuevo) |
| `heroe.experiencia_de_batalla` | (cada combate, §4.3) | `{ heroe, ganada, medalla }` en milésimas: el total, con grupo y medalla, y lo que puso la medalla; solo a la cuenta del héroe |
| `heroe.equipo_cambiado` | `equiparObjeto` / `desequiparObjeto` (§4.5) | `{ heroe }` (el equipo nuevo va en la proyección `HEROE`) |
| `heroe.objeto_comprado` | `comprarObjeto` (§4.6) | `{ heroe, plaza, precio, objeto }` (`objeto`, el id del catálogo, es un texto); en un campamento de mercenarios (2026-11-19), `campamento` en vez de `plaza` |
| `heroe.objeto_vendido` | `venderObjeto` (§4.6) | `{ heroe, plaza, cantidad, cobro, objeto }`; en un campamento, `campamento` en vez de `plaza` |
| `heroe.objeto_forjado` | `forjarObjeto` (§4.6) | `{ heroe, plaza, pieza (el N de obj-N), calidad (en %), impuesto (monedas), objeto }` |
| `heroe.objeto_usado` | `usarObjeto` (§4.6) | `{ heroe, objeto }`, con `escuadra` si es una medalla de tropa y `montura` y `destino` (`mochila` \| `almacen` \| `perdido`, textos) si es el cofre |
| `heroe.botin` | (el botín: Unity, bandidos, encargo, alijo, misión) | `{ heroe, origen, mochila, almacen, perdido }`, listas de `[objeto, cantidad]` ([`Objetos_Del_Heroe.md`](Objetos_Del_Heroe.md) §3.7) |
| `heroe.almacen_personal` | `guardarEnAlmacenPersonal` / `sacarDelAlmacenPersonal` | `{ heroeId, recurso, cantidad (lo movido), sentido: guarda \| saca }` |
| `heroe.viveres` | `pasarAViveres` | `{ heroeId, cantidad (lo movido) }` |

> **Implementado en Rust (2026-10-24, 5G-a).** `guardarEnAlmacenPersonal` (138) y `sacarDelAlmacenPersonal` (139) existen: dentro de su residencia (con el carro que trajo) o, como Líder, con su columna a su puerta, el héroe mueve unidades enteras entre el carro y el almacén personal (hasta `ALMACEN_PERSONAL.capacidad` en total, o hasta lo que cabe en el carro). El hecho lleva `{ heroe, recurso, cantidad, sentido }` (`sentido` es un texto: `guarda` o `saca`). La proyección del héroe propio (`HEROE` y `ADMIN`) lleva `capacidad_almacen_personal` (milésimas). Reglas, rechazos y pruebas en [`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md) §9. `DarAlmacenPersonal` (44) sigue como administración para montar escenarios.

### 4.5 Equipo, mochila y almacén de objetos (Rust, 2026-11-12)

Cuatro órdenes del héroe de la cuenta (`orders.proto` 192 a 195; comandos 222 a 225). Las reglas de cada pieza son del crate `objetos` ([`Objetos_Del_Heroe.md`](Objetos_Del_Heroe.md) §3.1 y §3.2) y, si rechazan, no cambia nada. El núcleo comprueba antes dónde está el héroe (`crates/nucleo/src/nucleo/equipo.rs`):

| Orden | Comando | Dónde | Qué hace |
|---|---|---|---|
| `equipar_objeto { casilla }` | `EquiparObjeto` (222) | D2 | Equipa la pieza de esa casilla de la mochila; lo que sustituye (y las armaduras que la clase nueva no admite) va a la mochila. |
| `desequipar_objeto { hueco }` | `DesequiparObjeto` (223) | D2 | Quita la pieza de ese hueco a la mochila. El arma no se quita. |
| `guardar_objeto { casilla, cantidad }` | `GuardarObjeto` (224) | D22 | Pasa `cantidad` de esa casilla de la mochila al almacén de objetos. |
| `sacar_objeto { casilla, cantidad }` | `SacarObjeto` (225) | D22 | Pasa `cantidad` de esa casilla del almacén de objetos a la mochila. |

- **D2 (equipar y quitar):** el héroe tiene que estar en una plaza, un pueblo o un campamento; en una columna, en una avanzada o desconectado → `equipo.fuera_de_lugar`. Con alguna escuadra suya reservada para una batalla → `equipo.en_batalla`.
- **D22 (guardar y sacar):** el almacén de objetos está en su residencia y solo se usa estando dentro de ella (la plaza donde reside, o el campamento si reside en uno). Sin residencia → `heroe.sin_residencia`; fuera de ella → `almacen_objetos.fuera_de_tu_residencia`. La administración no se salta esta regla.
- **Rechazos de las reglas:** `objeto.desconocido`, `equipo.no_equipable` (un material o un consumible), `equipo.incompatible` (la clase del arma no admite ese peso), `equipo.arma_fija`, `equipo.hueco_vacio`, `mochila.llena`, `almacen_objetos.lleno`, `inventario.casilla_vacia`, `inventario.poca_cantidad` e `inventario.cantidad_invalida`. El `hueco` desconocido es `orden.forma_invalida` en la sesión.
- **Hechos:** equipar y quitar emiten `heroe.equipo_cambiado { heroe }`; guardar y sacar no emiten nada (cambian solo lo que proyecta `HEROE`).
- **Proyección:** `HEROE` lleva la clase, la mochila (`inventario`), el almacén (`almacen_objetos`, el 44 de `Heroe`), el equipo (`equipamiento`) y los atributos sumados; cada pieza con su `tipo` y su `precio` de la ficha y, si es forjada, su `item_instance_id` (`obj-N`) y sus cifras en `estadisticas`. La ficha pública de otro héroe lleva la clase y el equipo, y nada de la mochila, el almacén ni los atributos.

### 4.6 La Armería y los consumibles (Rust, 2026-11-12)

Cuatro órdenes más del héroe de la cuenta (`orders.proto` 196 a 199; comandos 226 a 229) y una de la plaza (`configurar_forja`, 200; comando 230), en `crates/nucleo/src/nucleo/armeria.rs`. Las reglas son las del crate `objetos` ([`Objetos_Del_Heroe.md`](Objetos_Del_Heroe.md) §3.3 a §3.5), que no cambian nada si rechazan; el núcleo comprueba dónde está el héroe, pone las monedas, los materiales y el efecto, y emite el hecho.

| Orden | Comando | Dónde | Qué hace |
|---|---|---|---|
| `comprar_objeto { objeto }` | `ComprarObjeto` (226) | D1: dentro de una plaza con la Armería activa o, desde el 2026-11-19, de un campamento de mercenarios | Compra la pieza (id de `OBJETOS`) al 100 % con sus monedas; llega a la mochila. El metal lo abre la tecnología de la Facción **de la plaza**; el campamento, sin Facción, no abre ninguno: vende lo que no pide tecnología (el tier I y las monturas). |
| `vender_objeto { casilla, cantidad }` | `VenderObjeto` (227) | D1, igual (también en un campamento de mercenarios) | Vende `cantidad` de esa casilla de la mochila a `ventaPct` de la ficha (D18); cobra sus monedas. |
| `forjar_objeto { objeto }` | `ForjarObjeto` (228) | Dentro de cualquier plaza con la Armería activa, con su forja abierta a su grupo (2026-11-12, abajo) | Gasta un plano de su tier y sus crisoles de la mochila, los materiales de la receta (abajo) y el impuesto en monedas, que va al fondo de la plaza; tira la calidad (90 a 110 %) con el generador del estado. Los tiers III a V piden su Era del mundo. La pieza nace con id propio, `obj-N`, del contador de ids del estado (`siguiente_id`, que ya va en la foto), que solo se gasta si la forja se acepta. Todo o nada. |
| `usar_objeto { casilla, escuadron_id? }` | `UsarObjeto` (229) | D2, como equipar (§4.5) | Gasta uno del consumible de esa casilla y aplica su efecto (abajo). |
| `configurar_forja { asentamiento_id, grupo, abierta, recargo_pct }` | `ConfigurarForja` (230) | El Tesorero o el Gobernador de la plaza, residente y dentro | Abre o cierra la forja de la plaza a un grupo de fuera (`aliados`, `neutrales` o `enemigos`) y le fija el recargo, uno de `OBJETOS.forja.recargosPct` (`forja.recargo_invalido`); sin cambio, `sin_cambios`. Hecho `asentamiento.forja_configurada`. |

- **La Armería de los campamentos de mercenarios** (2026-11-19, pedido del autor): todo campamento tiene una de nivel 1, solo tienda. `forjar_objeto` dentro de un campamento se rechaza con `armeria.sin_armeria`.
- **Medalla de tropa:** sobre `escuadron_id`, una escuadra suya (`escuadra.ajena` si falta o no es suya) y por debajo de `nivelMaximoEscuadra` (`escuadra.nivel_maximo`); se mira antes de gastarla. La experiencia entra como la del combate (`Nucleo::sumar_experiencia_de_escuadra`: sube los niveles que cruce y cuenta `escuadras.veteranas`) pero **sin** el bonus de Ejército permanente, que solo pone el combate. Lo que sobra al llegar al máximo no da nada.
- **Medalla del héroe** (Implementado en Rust, 2026-12-24, rediseño del 23-12): ya no da un porcentaje del nivel. Deja activo en el héroe un `experienciaHeroePct` (10, 20, 35 o 50 según el tamaño) **sobre la experiencia de batalla del héroe**, durante `medallaMinutos` (120) de juego: el reloj solo corre con el jugador conectado (al irse se guarda lo que queda). Solo una a la vez: usar otra con una activa se rechaza con `objeto.medalla_activa` sin gastarla. No emite `heroe.nivel_subio` al usarse. `HEROE` lleva `medalla_experiencia_pct`, `medalla_queda_ms` y `medalla_vence_en_ms`. `escuadron_id` no se mira. Pruebas: `usar_una_medalla_del_heroe_la_deja_activa_sin_dar_experiencia_y_con_una_activa_no_se_gasta_otra`, `dos_horas_de_juego_repartidas_en_tres_dias_gastan_la_medalla_y_desconectado_no_baja`.
- **Cofre de monturas:** una montura de tier III, IV o V por sus probabilidades, con el generador del estado; llega como lo que llega sin pedirlo (D17 y D22): a la mochila (si el cofre era el último de su pila, su casilla sirve), si no cabe al almacén de objetos y si tampoco, se pierde. El hecho dice dónde fue.
- **La forja en cualquier plaza** (diseño del autor del 2026-11-12, entrada 77; antes, D1 solo dejaba forjar en la plaza donde se reside, con los materiales del almacén personal):
  - **Quién:** el grupo de la puerta (`politica::puerta::grupo_de_puerta`, con la Facción del héroe y la de la plaza). La misma Facción forja siempre y paga la base; los aliados (alianza o vasallaje en cualquier sentido), los neutrales (sin relación o sin Facción) y los enemigos (en guerra), si la plaza tiene su forja abierta a su grupo (`Asentamiento::forja`), con su recargo; cerrada, `forja.cerrada`. De partida, cerrada a los tres con +100 % (`Forja::de_partida`, al fundar). Para estar dentro hace falta además que la puerta lo deje entrar (`fijar_puerta`; de partida, cerrada a neutrales y enemigos). Un mercenario contratado es ciudadano con marca de la Facción que lo contrata ([`Mercenarios_Por_Contrato.md`](Mercenarios_Por_Contrato.md) §2), así que en las plazas de esa Facción forja como la misma Facción: siempre y a la base.
  - **La Era:** la del mundo (`Nucleo::orden_era`), que es la misma para todas las Facciones, tiene que llegar a la del tier de la pieza (`OBJETOS.forja.eraPorTier`; `forja.era_cerrada`). La tecnología del metal sigue siendo la de la Facción de la plaza.
  - **Los materiales:** en la plaza donde reside, primero de su almacén personal y lo que falte del carro (el de la columna que conserva o el que trajo sin columna); en cualquier otra, del carro de la columna con la que entró (`Nucleo::carro_dentro`). Sin carro allí, solo cuenta el almacén personal de su residencia (`forja.sin_materiales`).
  - **El impuesto:** `objetos::forja::impuesto` con el recargo de su grupo (la misma Facción, 0) sobre la base del tier; sin monedas para pagarlo, `heroe.sin_monedas`. Se le quita al aceptar y entra en `forja.fondo` de la plaza.
  - **El orden:** la Armería, el grupo, la receta (objeto, receta, metal, Era, plano, crisoles, mochila), los materiales y las monedas. Un rechazo no cambia nada: ni monedas, ni fondo, ni mochila, ni materiales, ni el id, ni el generador.
  - **La conquista** devuelve la apertura y los recargos a los de partida; el fondo se queda con la plaza ([`Combate.md`](Combate.md), conquista).
  - **Lo que se ve:** `Asentamiento.armeria_activa` en toda ficha, también la avistada desde fuera; dentro (el interior, la plaza ajena vista desde dentro en `VISTA`) y en `ADMIN`, `Asentamiento.forja` (la apertura y el recargo de los tres grupos y el fondo) y `metales_armeria`, los metales de `OBJETOS.metales` cuya tecnología tiene adoptada la Facción de la plaza (`inicio` incluido; vacío sin Armería activa). Con eso, `OBJETOS.forja` de `/v1/datos` y la Era del mundo, el cliente calcula qué puede forjar y cuánto pagaría. Una adopción de tecnología toca las plazas de la Facción con Armería activa para que sus metales lleguen también a quien está dentro sin ser de ella ([`Proyecciones_Y_Autorizacion.md`](Proyecciones_Y_Autorizacion.md)).
- **Rechazos:** `armeria.sin_armeria` (sin estar dentro de una plaza con la Armería activa), `forja.cerrada`, `forja.era_cerrada`, `forja.recargo_invalido` (`configurar_forja`), `armeria.no_se_vende`, `armeria.sin_tecnologia`, `heroe.sin_monedas`, `forja.sin_receta`, `forja.sin_plano`, `forja.sin_crisoles`, `forja.sin_materiales`, `objeto.no_se_usa`, los de la mochila (`objeto.desconocido`, `mochila.llena`, `inventario.casilla_vacia`, `inventario.poca_cantidad`, `inventario.cantidad_invalida`), los de D2 (`equipo.fuera_de_lugar`, `equipo.en_batalla`) y los de la medalla de tropa.
- **Hechos:** `heroe.objeto_comprado`, `heroe.objeto_vendido`, `heroe.objeto_forjado` (con la calidad y el impuesto) y `heroe.objeto_usado` (§4.4); `asentamiento.forja_configurada { plaza, grupo (texto: aliados \| neutrales \| enemigos), abierta (0 o 1), recargo (%) }`, atribuido a la plaza como los demás cambios de su configuración (`almacen.cierre_a_ciudadanos`, `logistica.reabastecer_aliados`).
- Una prueba del núcleo comprueba que todos los materiales de las recetas de `OBJETOS` son recursos del motor (`nucleo::armeria::pruebas::los_materiales_de_las_recetas_son_recursos_del_motor`).

## 5. Liderazgo

Un límite de **salida**, no de posesión: se puede poseer mucha más tropa de la que se saca de una vez.

```
costeLiderazgo(tropaId) = LIDERAZGO.costePorEscalon[escalón de la tropa]      ; 0 si el tropaId no existe en el catálogo
                          (no mira la cantidad: una escuadra mermada paga el precio completo)
liderazgoDe(héroe)       = héroe.liderazgoBase ?? LIDERAZGO.base
comprometido(escuadras)  = Σ costeLiderazgo(e.tropaId)
puedeLlevar(héroe, esc)  = comprometido(esc) ≤ liderazgoDe(héroe)
disponible(héroe, esc)   = max(0, liderazgoDe(héroe) − comprometido(esc))
```

El coste sigue al **escalón**, no al poder (`poderBase`): así el poder por punto de Liderazgo difiere entre tropas y elegir composición es una decisión. En un ejército de varios héroes, cada uno se valida contra **el suyo**; no hay tope agregado.
**Qué cuenta (Rust, 2026-11-18, Víctor).** El Liderazgo es cuánta tropa puede estar **bajo su mando en el momento de la batalla**; salir al mundo es un anticipo de eso, porque fuera no puede volver a elegir. Cuenta solo **lo que va con él**: las escuadras de su columna (`Contenedor::Ejercito`) más las que se suman en ese momento. Lo prestado a una guarnición (de su plaza, de visita, de una avanzada o de un pueblo) o a una escolta tiene su propio cupo y **no gasta su Liderazgo**, ni al salir ni al recoger otra tropa ni al reclutar directo a la columna. Al recoger una escuadra prestada a la columna cuenta lo que ya va en la columna más la que vuelve. Defendiendo su plaza elige entre toda su tropa y solo cuentan las elegidas. Tener tropa disponible no gasta: gasta llevarla. Antes, el motor sumaba todo lo que no estaba en el campamento (`liderazgo.superado` al salir con 14 de 21 teniendo tropa en guarniciones).

Con los números de hoy (7/14/22/32/45): un héroe de nivel 1 (14) lleva 2 de leva o 1 de línea; con el tope (100, nivel 25): 1 élite + 1 pesada + 1 veterana = 99; 2 pesadas + 1 veterana + 1 de línea = 100.

## 6. Loadouts (`guardarLoadout`, `borrarLoadout`)

`guardarLoadout(heroe, datos)` crea (sin `id`) o reescribe (con `id`) un loadout. Validaciones, en este orden (`heroe.invalido`):

1. `displayName.trim()` no vacío.
2. Con `id`, el loadout existe.
3. Sin escuadras repetidas.
4. Todas las `squadIds` son **suyas** (están en `heroe.escuadrones`).
5. `puedeLlevar`: las escuadras caben en su Liderazgo.

Resultado: `id = anterior.id` o `loadout-{ids.siguiente()}`; `activo = datos.activo ?? anterior.activo ?? false`. **Marcarlo activo desactiva los demás.** Uno nuevo se **añade al final**. El comando devuelve `{ loadoutId, liderazgoTotal }` (el Liderazgo que suma, derivado). No emite eventos.

Es una comodidad: **no hay tope de loadouts** y **la misma escuadra puede estar en varios** (solo uno está activo a la vez, así que no compiten); **no mira dónde están las escuadras** (pueden estar en un ejército o heridas…); eso se comprueba al salir con ellas. Una escuadra que deja de ser suya sale de sus loadouts (la prestada por un campamento, que se retiraba al dejar de residir, ya no existe desde el 2026-12-16); la `VISTA` (`Heroe.loadouts[].squad_ids`) sirve solo las que aún son suyas, también en una partida de antes de ese día, de modo que el loadout se puede volver a guardar tal como se ve. `borrarLoadout` quita el loadout (rechaza si no existe) y **no garantiza que quede uno activo**: sin loadout activo, el héroe defiende con ninguna escuadra de su loadout (Combate §3.2 usa `loadouts.find(activo)?.squadIds ?? []`).

## 7. Guarnición

La guarnición de una plaza son las escuadras que sus residentes han entregado a la IA: defienden siempre, aun con su dueño herido o desconectado, y viven en el campamento (`enGuarnicion`). **Lo que el héroe dejó antes de visita en esa plaza (`Contenedor::Plaza`) también ocupa su cupo** al asignar desde dentro, como desde la puerta (2026-11-29): mudarse no lo mueve, y antes se podía llenar el cupo dos veces.

**Cupo** (`cupoGuarnicion(plaza)`, **por héroe residente**, en puntos de Liderazgo):

```
edificios = Σ para Barracón y Galería de tiro (el PRIMERO activo de cada tipo):  GUARNICION.cupoPorNivelEdificio[nivelInterno − 1]
          + (Caballerizas, la primera activa) GUARNICION.cupoPorNivelCaballerizas[nivelInterno − 1]
si edificios = 0 → 0                                                         ; sin Barracón ni Galería no hay guarnición, aunque haya muralla
muralla   = el MAYOR nivel de entre los recintos con integridad ≥ 1  →  GUARNICION.recintoCompletoPorNivel[nivel − 1]    ; 0 si no hay
cupo      = (edificios + muralla) × factorCupoGuarnicion(plaza)                ; las decisiones de la ciudad (Economia_Construccion)
```

Un recinto en mejora **sigue sumando con su nivel de antes** (la mejora no baja su integridad; decidido el 2026-10-22, [`Murallas.md`](Murallas.md) §6 y §9.2) y lo mismo vale mientras se levanta una ampliación: solo cuenta el nuevo al cerrarse. Un recinto dañado por una conquista (integridad < 1) no suma hasta repararse. El bloque `GUARNICION` vive solo aquí (antes estaba repetido en `Murallas.md`).

**`asignarGuarnicion(heroe, residencia, squadId)`** — la `residencia` es el asentamiento donde el héroe es residente (`esResidente`); rechaza (`heroe.invalido`): sin residencia en un asentamiento; escuadra que no es suya; que esté **reservada para una batalla** (`reservaBatalla`); que no esté en `contenedor: campamento`; que ya esté en la guarnición;
o que `guarnicionOcupada(heroe) + costeLiderazgo(esa tropa) > cupo` (`guarnicionOcupada` = Liderazgo de sus escuadras con `enGuarnicion`). Marca `enGuarnicion = true`. **Si el cupo baja después, lo asignado se queda**: solo impide asignar más.
**`retirarGuarnicion`**: rechaza si esa escuadra no está en la guarnición o está reservada para una batalla; la deja `enGuarnicion = false`.

Mientras una escuadra está en la guarnición, el héroe **no puede sacarla** de la plaza (la salida a campaña lo rechaza: `El escuadrón … está en la guarnición`). Dejar de residir suelta la guarnición (`sinGuarnicion`).

**Guarnición de visita** (Rust, 2026-11-04, decisión del autor: «si la plaza pertenece a mi Facción y yo cargo tropas conmigo, estando de visita en esa plaza debo poder usarlas para la guarnición de esta plaza»). Un héroe **dentro** de una plaza **de su Facción** donde **no reside** usa las mismas órdenes con la tropa de la columna con la que entró:

- `asignarGuarnicion` deja una escuadra de esa columna en la guarnición de la plaza (`contenedor: plaza {asentamientoId}`; sale de la columna). Rechaza: la plaza no es de su Facción (`guarnicion.faccion_ajena`; la administración no lo necesita), no trajo columna (`heroe.sin_columna`), escuadra ajena, reservada para una batalla, que ya esté en esa guarnición (`guarnicion.ya_asignada`), que no vaya en su columna (`escuadra.fuera_de_tu_columna`), aniquilada (`escuadra.aniquilada`) o que pase del cupo (`guarnicion.supera_el_cupo`). **El cupo es el mismo por héroe que el de un residente** (`cupoGuarnicion(plaza)`), y cuenta solo lo que ese héroe ya dejó de visita en esa plaza.
- `retirarGuarnicion` de una escuadra dejada así se da **desde dentro de esa plaza** o con la columna a su puerta (abajo); si no, `guarnicion.no_estas_dentro`. Vuelve a la columna con la que entró sin pasar de su Liderazgo (`liderazgo.superado`; cuenta lo que ya va en la columna más la que vuelve, y nada de lo prestado: Rust 2026-11-18) o, si ahora reside en ella y está dentro, a su campamento.
- **Defiende la plaza como su guarnición** (asedio con números o de Unity, inspección, informe de taberna): va detrás de la de los residentes. **Come del almacén de la plaza que guarnece** (desde el 2026-12-02, decisión del autor; antes, como su campamento, de la plaza donde reside su héroe), como la de una avanzada o un pueblo, que come de su plaza madre.
- **Al salir de la plaza no se va con él**: su columna sale sin ella. Vuelve, intacta, al campamento de su héroe si él deja la Facción, si la plaza cambia de dueño (conquista) o si cae en ruinas.
**Guarnición desde la puerta** (Rust, 2026-11-10, pedido del autor: las acciones a la puerta de cada sitio). Con el héroe **a bordo de su columna a la puerta** de una plaza **de su Facción** (a `radio_puerta` o menos; si hay varias, la más cercana), sin entrar, las mismas dos órdenes valen con la tropa de esa columna (`Nucleo::plaza_propia_a_la_puerta`):

- `asignarGuarnicion` de una escuadra **de esa columna**: si el héroe **reside** en la plaza, sale de la columna a su campamento con `enGuarnicion` (la guarnición de siempre, con su cupo); si no reside, queda de visita (`contenedor: plaza`), como si entrara. Los rechazos son los de cada caso (reservada para una batalla, aniquilada, ya asignada, cupo). Una escuadra que no va en esa columna sigue el camino de siempre (la del campamento de su residencia, desde donde esté).
- `retirarGuarnicion` de una escuadra que guarnece esa plaza (de visita, o del campamento del residente con `enGuarnicion`) la **devuelve a la columna**, sin pasar de su Liderazgo (`liderazgo.superado`; lo que ya va en la columna más la que vuelve) ni sacar una reservada para una batalla; deja de estar en la guarnición.
- Lejos de la puerta o sin columna, todo sigue como arriba (`guarnicion.sin_residencia`, `guarnicion.no_estas_dentro`).

**Sueldo de la guarnición (2026-12-16, decisión del autor).** Cada soldado de la guarnición de una plaza (y de sus pueblos, aldeas y avanzadas: los comensales de la plaza) cobra al día `SUELDO_GUARNICION.fraccionDelPrecioPorDia` (**0,25**) del oro de reclutar de su banda, sin contar los caballos: 1, 2,5, 5, 10 y 20 por soldado y día en las bandas 1 a 5. Lo paga **la plaza**, del oro de su almacén, **repartido por minuto** sin estado propio (`reclutamiento::sueldo_del_minuto`: lo que toca hasta este minuto menos lo que tocó hasta el anterior, así que un soldado suelto tampoco cobra 0 por redondeo). Si el oro no alcanza paga lo que haya y no pasa nada más (nadie deserta por ello). Entran también las levas y la milicia, que no costaron oro al reclutarse: cuentan con el de su banda 1.

**La guarnición** (desde el 2026-12-02: las escuadras de los residentes en la guarnición, las de visita y las de sus pueblos, aldeas y avanzadas; antes, todo el campamento de los residentes) **come del almacén de la plaza**: la ración de la guarnición (un **ritmo** de consumo contra la despensa del almacén, con eventos de umbral; antes `avanzarMantenimientoTropas`, tick paso 5) llama a `avanzarRacion(campamento, trigo del almacén)` con factor 1 y 0 participantes ([`Reloj_Y_Eventos.md`](Reloj_Y_Eventos.md), [`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md) §6.3). **En Rust (2026-12-02, entrada 83) come como la población, con la saciedad de su plaza:** su ración (`racionPorSoldadoPorMinuto` por soldado, en trigo; **0,015** desde el 2026-12-05, ÷10, y la misma constante para las columnas) se **divide por la saciedad con la que comió la población en ese mismo paso** (la guarnición come después, Reloj_Y_Eventos §2) y se toma de los **básicos no pausados a partes iguales** (trigo, pan, carne y queso con algo en el almacén, con el relleno de los demás cuando uno no llega), sin acompañamiento: la guarnición no crece, así que los intermedios y el lujo no le sirven. Con la ración entera la moral sube y con menos baja en proporción a lo que faltó (`suministro = lo comido ÷ la ración dividida por la saciedad`). Un bien **pausado** en la plaza (`pausarConsumo`, [`Economia_Construccion.md`](Economia_Construccion.md) §9.2; el trigo también desde el 2026-12-02) no se toca; con todos los básicos pausados o vacíos la guarnición pasa hambre como la población, sin trigo de red. Antes (2026-11-11) comía la carne a su ración por soldado y el trigo el resto.

**Orden público** ([`Orden_Publico.md`](Orden_Publico.md) §2, §8.3 y §10). La guarnición **cuenta para el orden de la plaza**: el factor `guarnicion` sale de G, la suma del Liderazgo de cada escuadra de la guarnición de la plaza (la de los residentes y la de visita) por la parte de su tamaño completo que le queda viva (`valor_guarnicion`); no cuenta la de sus pueblos, aldeas ni avanzadas. Con la moral a 0 la guarnición deserta como siempre (`tropas.desercion`), así que G baja con las bajas y con los desertores.

- **Plaza tomada**: la guarnición y los héroes de dentro **se quedan dentro**; la guarnición sigue comiendo, desertando y defendiendo. Los **residentes** salen al mundo **sin carga ni víveres** del almacén (salir con lo propio vale); **volver a la base** a una plaza tomada se rechaza con `orden.plaza_tomada` y a una con un levantamiento convocado con `orden.levantamiento_convocado`. Al conquistarla se aplica lo de siempre (Combate §8 y §9).
- **Pueblo o atalaya ocupado** (los rebeldes ganan un intento de ocupación): las escuadras de **jugadores** de su guarnición vuelven al campamento de su héroe, con las bajas del intento y fuera de la guarnición, y los **héroes** de dentro salen a la puerta (`heroe.expulsado`, motivo 4). Mientras está ocupada no se guarnece ni se retira guarnición (`orden.estructura_ocupada`) y la de serie no se repone.

## 8. Orden de las escuadras (`ordenarEscuadras`)

`ordenarEscuadras(heroe, columna, ids)`: rechaza una escuadra repetida o ajena. Pone las de `ids` **primero, en ese orden**, y el resto detrás **como estaban**. Es el orden en que entran en combate: Unity las toma de `heroe.escuadrones`; el combate con números, de `columna.escuadronIds`.
Si el héroe va en una columna, **sus escuadras ocupan en `escuadronIds` los mismos huecos que ya tenían, en el orden nuevo**; las de otros héroes no se mueven.

## 9. Herido

`estaHerido(h, ahora) = h.heridoHasta !== undefined ∧ ahora < h.heridoHasta`: se comprueba **al leer**; nada se dispara al vencer. `herir(heroes, ids, ahora)` pone `heridoHasta = ahora + HEROE.heridoMinutos` (2 min de mundo) a cada héroe de `ids` que **no lo esté ya** (a un herido no se le alarga:
no ha podido volver a perder, porque un herido no entra en batallas). Un herido no persigue, no se le persigue, no entra en batallas y sus escuadras no combaten sin él (excepto la guarnición). `heridosEn(heroes, ahora)` devuelve el conjunto de ids heridos que reciben los resolutores de combate. Quién queda herido y cuándo: [`Combate.md`](Combate.md) §11.

## 10. Las escuadras

### 10.1 Una por tropa

Como mucho **una escuadra por (`heroeId`, `tropaId`)** en toda la partida: reclutar la misma tropa **repone** la que hay (§11). Tope de soldados por escuadra: `tropa.unidadesPorDefecto`.

### 10.2 Nivel y experiencia

```
nivelDeEscuadra(xp):  nivel = 1 ; resto = xp
    para pide en MILITAR.experienciaParaSubirEscuadra:
        si nivel ≥ nivelMaximoEscuadra  o  resto < pide:  parar
        resto −= pide ; nivel++
                          = { ...e, experiencia: e.experiencia + ganada, nivel: nivelDeEscuadra(experiencia) }
poderEscuadron(e) = tropa.poderBase × e.cantidad × (1 + e.nivel × MILITAR.bonusPoderPorNivelEscuadra)
```

Con la curva de hoy (la de 1.375: 10, 25, 50, 100, 150, 200, 250, 275 y 315, 2026-11-12), 1.375 de XP llevan al nivel 10. El nivel da **+3 % por nivel al mismo escuadrón** en el combate con números (el nivel 1 ya cuenta; +1 % hasta el 2026-11-11, decisión del autor para acercarse a Unity) sin cambiar nunca su `tropaId`: «mejorar» una tropa es reclutar **otra** distinta y mejor cuando el edificio suba de nivel interno.

### 10.3 Chatarra de los caídos (`chatarra.ts`)

El metal del equipo de los caídos se recoge como un recurso aparte (para que Armería y Gran Fundición no formen un bucle). Por soldado de una tropa:

```
para cada (equipo, piezas) de tropa.costoEquipo:
    para cada (lingote, porPieza) que gasta fabricar ese equipo:             ← las recetas de Armería y Carpintería de todos los niveles (si hay varias, gana la última)
        si el lingote tiene chatarra (lingoteCobre → chatarraCobre ; lingoteBronce → chatarraBronce ; lingoteHierro → chatarraHierro):
            chatarra[recurso] += piezas × porPieza × CHATARRA.fraccion
```

Sin equipo de metal (madera, cuero) no deja nada. `chatarraDeMuertos(tropaId, n)` = lo anterior × n (0 si n ≤ 0); `chatarraDeBajas(antes, despues)` suma los caídos de cada escuadra (cruzadas por `id`: `antes.cantidad − despues.cantidad`; una escuadra que no aparece en `despues` no pierde nada); `sumarChatarra` suma recursos. Quién la recoge y qué hace la Gran Fundición con ella: Combate y Economía.

### 10.4 Formación de la escuadra (Rust, 2026-11-11)

Decisión del autor del 2026-11-11, cambiada el 2026-12-26: **el motor dice qué formaciones tiene cada tropa** (antes lo decidía la batalla), cuáles permite la tecnología de la Facción y cuál ha elegido el héroe para cada escuadra. **Cómo es cada formación lo decide la batalla**: su forma, lo apretada que va y dónde va cada soldado.

| Tropas | Formaciones (la primera, la que toman si no se elige otra) |
|---|---|
| Granjeros, leñadores y mineros | en reposo |
| Milicia de lanceros | en reposo, línea |
| Infantería con escudo mediano o grande: lanceros de mimbre y pesados, espadachines de bronce, guerreros filisteos, shardana, hequetai, hoplitas, epilektoi, espartiatas, hipaspistas e inmortales | en reposo, línea, dispersa, muro de escudos |
| El resto de la infantería y las de tiro | en reposo, línea, dispersa |
| Falangitas | línea, dispersa, cuadro |
| Caballería y carros | compacta, dispersa, cuña |

- **Formación de reposo** (`reposo`, «En reposo»): la que adopta la tropa al seguir a su héroe o al pararse, según su disciplina (unos granjeros, dispersos y desordenados; unos hoplitas, juntos y en orden).
- **Con Disciplina de formación** (`disciplina_formacion`, Tecnologia_Aedas) se abre el **muro de escudos**. Las demás no piden tecnología.
- **La que vale** (`ReglasFormaciones::vigente`): la elegida, si es de esa tropa; si no, la primera de las suyas. La escuadra nace con la posición 0 guardada, así que una caballería recién reclutada va en compacta.

**Elegir la formación** (`elegirFormacion { escuadra, formacion }`, orden `elegir_formacion`; `ElegirFormacion` en el núcleo): la cuenta del héroe, esté donde esté, salvo mientras combate (`batalla.bloqueado`, el candado de Batalla_Unity_Ciclo §5: el ticket ya congeló la suya). Rechaza: una escuadra que no es suya (`escuadra.ajena`), una familia que no existe o que no es de esa tropa (`formacion.desconocida`) y una que la tecnología de su Facción no permite (`formacion.sin_tecnologia`; un héroe sin Facción solo tiene las que no piden tecnología). La misma que ya tiene: `sin_cambios`. No emite hechos (como `ordenarEscuadras`); la escuadra viaja con su `formacion` vigente en `HEROE`.

**En el ticket** (`SquadSnapshot.formacion` y `formaciones_permitidas`, Batalla_Unity_Ciclo §4): se congelan al abrir la batalla las formaciones de la tropa que permite **en ese instante** la Facción del dueño (una escuadra sin dueño, las que no piden tecnología) y la elegida, o la primera de la tropa si la elegida no está entre ellas.

## 11. Reclutar tropa en una plaza (`reclutarTropa`)

El origen de las escuadras del motor, junto con las tres levas con las que nace el héroe (§3) y el reclutar en un campamento de mercenarios. Comando `reclutarTropa { asentamientoId, heroeId, tropaId, origen? }` — `origen` ya no decide nada (la clase de población la pone el escalón) y solo se admite por compatibilidad.

### 11.1 Quién y dónde

`puedeReclutarEn(plaza, heroeId, facciónDelJugador)`:

- **`todo`** si el héroe **reside** en la plaza: escuadra nueva, reposición y cualquier tropa que el edificio permita.
- **`no`** si no reside y su Facción no es la de la plaza, **o** está vetado (`vetadosIds`).
- **`ciudadano`** (Rust, 2026-11-10, decisión del autor) si no reside, es ciudadano de la Facción de la plaza, no está vetado y la plaza **no ha cerrado el reclutamiento a los ciudadanos**: escuadra nueva, que se va a **la columna con la que entró**, y reposición de las que tiene aquí.
- **`solo_reponer`** si no reside, es ciudadano de la Facción de la plaza y no está vetado, pero la plaza **ha cerrado el reclutamiento a los ciudadanos**: solo repone una escuadra que ya tiene **aquí** (en su columna a la puerta); nunca una nueva. Hasta el 2026-11-10 era el permiso de todo ciudadano que no residía.

**Cerrar el reclutamiento a los ciudadanos** (Rust, 2026-11-10): `cerrarReclutamientoACiudadanos { asentamientoId, cerrado }` (orden `cerrar_reclutamiento_a_ciudadanos`), del **Gobernador o un General** de la plaza, residente y dentro (es del ámbito militar, decisión del autor). Guarda `Asentamiento.reclutamiento_cerrado_a_ciudadanos` (foto, hash y campo 53 del contrato: interior y `ADMIN`); sin cambio, `sin_cambios`; evento `reclutamiento.cierre_a_ciudadanos { plaza, cerrado }`. Nace abierto y la conquista lo vuelve a abrir. Los residentes no se ven afectados.

La autorización del comando exige además `heroeId === actor` y que `puedeReclutarEn ≠ 'no'` **y el héroe esté presente en la plaza**. Reclutar **no exige el cargo de General** (la residencia manda, Doc 2.5).

### 11.2 Condiciones, en el orden en que se comprueban

Todas lanzan `tropas.reclutamiento_invalido`:

1. Permiso `no`.
2. La tropa no está en el catálogo.
3. La **tecnología** que habilita la tropa no está adoptada por la **Facción de la plaza** (`tecnologiasDe(estado, plaza.faccionId).adoptadas`, Doc 6.1).
4. El héroe no existe.
5. `existente` = su escuadra de esa tropa. Si está **reservada para una batalla** (`reservaBatalla`): rechazo (no se repone hasta que acabe). Si existe y **no es reponible aquí**: rechazo. Reponible aquí = `contenedor: campamento` y el héroe reside en esta plaza; o `contenedor: ejercito` y esa columna está a `≤ MOVIMIENTO.radioPuerta` de la plaza. En escolta o fuera del mundo: nunca.
6. Permiso `solo_reponer` y no hay `existente` (`reclutamiento.solo_reponer`).
6b. (Rust, 2026-11-10) Permiso `ciudadano` y no hay `existente`: el héroe tiene que haber entrado **con una columna** (`heroe.sin_columna`) y la escuadra nueva tiene que **caber en su Liderazgo**: el Liderazgo comprometido de las escuadras que ya lleva en una columna (desde el 2026-11-18, lo prestado a guarniciones, avanzadas, pueblos o escoltas no cuenta), más el coste de la tropa, no pasa de su `liderazgoBase` (`liderazgo.superado`), como al recogerlas.
7. `cantidad = tropa.unidadesPorDefecto − (existente?.cantidad ?? 0)`; si `cantidad ≤ 0`, ya está al tope.
8. **Población**: `poblacionDisponibleParaReclutar(plaza, origen) ≥ cantidad`, con `origen = poblacionDeTropa(tropa)`: escalón 1–2 → `pesants`, 3 → `artesanos`, 4–5 → `nobleza`, salvo que la tropa traiga su propio `poblacion` en `TROPAS_RECLUTABLES` (desde el 2026-11-12 solo los `falangitas`, de escalón 4 y de `artesanos`; `militar::catalogo`).
   Disponible = nobleza → toda la nobleza; artesanos → `max(0, artesanos − trabajadoresRequeridosTransformacion)`; pesants → el excedente de mano de obra (`manoObraInfo.excedente`). No se recluta lo que ya hace falta para producir.
9. **Edificio**: el **primer** edificio `activo` de `tropa.edificio` tiene `nivelInterno ≥ tropa.nivelRequerido` (nivel interno 1 si no lo trae).
10. **Coste** (§11.3): el almacén lo cubre.
11. **Reserva de trigo** (**quitada en Rust el 2026-12-02**, decisión del autor: la tropa nueva va a la base del héroe, que no come de la plaza, así que reclutar ya no pide comida; `reclutamiento.sin_reserva_de_trigo` desaparece. Lo que sigue describe la regla de antes y la del TypeScript): `almacén.trigo ≥ reservaDeTrigo(plaza, consumo del campamento actual, cantidad × MILITAR.racionPorSoldadoPorMinuto)`, con
    `reservaDeTrigo = (consumoComidaPoblacion + consumoTropas + consumoExtra) × RESERVA_CONSTRUCCION.horizonteMinutosComida` y `consumoTropas = Σ soldados del campamento × racionPorSoldadoPorMinuto`. Es la misma vara con la que construyen y salen los ejércitos.
    **En Rust (2026-12-02, entrada 83)** la reserva es el **trigo que come la plaza** (`Nucleo::trigo_que_come`: el trigo de la previsión de la población, 0 con el trigo pausado, más el de la previsión de la guarnición, ya dividida por la saciedad; desde el 2026-12-02, de cada una lo más entre su previsión y lo que comió de verdad el último paso, Economia_Construccion §6.3) **más la ración en trigo de la tropa nueva** (`reserva_de_trigo(r, trigo_que_come, nuevos)`), por `horizonteMinutosComida`; ya no suma la ración entera de los soldados del campamento ni el consumo de la población sin más (`ResumenReclutamiento.consumo_poblacion` desaparece). Con el trigo pausado y sin tropa nueva no hay reserva de trigo. Desde el 2026-12-02 solo la usan las salidas, el repostaje y la carga del carro, sin tropa nueva (`reserva_de_trigo(r, trigo_que_come)`): la tropa que sale de la base no era guarnición y ya no se escala nada.
    En Rust (2026-11-10) el `consumoExtra` solo cuenta la escuadra que comerá del almacén: la que se va a una columna (la nueva de un ciudadano o la que se repone a la puerta) come de los víveres de esa columna y no entra en la reserva.

### 11.3 Coste

```
equipo[r]  = tropa.costoEquipo[r] × cantidad × factorCostoReclutamiento(plaza)         ; factor de la decisión de la ciudad: Leva 0,75, Guarnición 1,15, sin ellas 1
si tropa.edificio ≠ centroUrbano:                                                       ; la milicia del Centro Urbano no cuesta oro
    oroPorSoldado = RECLUTAMIENTO_ORO_POR_BANDA[tropa.banda] + (tropa.caballos ?? 0) × ORO_POR_CABALLO      ; desde el 2026-12-16 por banda (antes, por escalón: 1, 2, 4, 7 y 11)
    equipo.oro   += oroPorSoldado × cantidad                                            ; el factor de la decisión NO toca el oro
```

El oro y el equipo salen del **almacén de la plaza** (no del almacén personal del héroe). Un jinete de banda 1 cuesta 9 de oro (4 más 5 por su caballo); un héroe con el Liderazgo lleno paga unos 400 de oro por su tropa de banda 1 y unos 2.900 por la de banda 5. En un campamento de mercenarios se paga el oro de la banda más el equipo a `valorEquipoEnOro` la unidad, con el recargo de allí y la excepción de las levas (`Campamentos_Mercenarios.md` §5.2).

### 11.4 Efecto

- Si existe la escuadra: `cantidad += cantidad` (moral, nivel y experiencia **no cambian**). Si no: una nueva `escuadron-{plaza.id}-{ids.siguiente()}` con `PROGRESION_INICIAL` (nivel 1, experiencia 0, sin habilidades ni formaciones), `moral = 100`, `contenedor: campamento`, `enGuarnicion: false`.
  La de un `ciudadano` (Rust, 2026-11-10) nace en `contenedor: ejercito {la columna con la que entró}` y la columna la apunta: recalcula su hambre y su velocidad, y la escuadra come de sus víveres desde ese momento. La paga igual la plaza (almacén y población), con la plaza como origen de la escuadra.
- `plaza.poblacion[origen] −= cantidad`; `plaza.almacen −= coste`.
- El comando suma a los contadores de la tecnología: `reclutados.escuadrones` si la escuadra es nueva, `reclutados.caballeria` (× 5 para `carros_guerra`) si es de Caballerizas, y `reclutados.{tropaId}` si esa tropa tiene logro cantado ([`Tecnologia_Aedas.md`](Tecnologia_Aedas.md)).
- Anota en el historial del jugador `Recluta {n} de "{tropa}" en {plaza}` y emite `tropas.reclutadas { asentamientoId, heroeId, tropaId, origen, reclutados }` a la plaza.
- Resultado `{ reclutados }` = la `cantidad` final menos la anterior.

### 11.5 Reponer a distancia la tropa cedida (`reponerCedida`)

**Implementado en Rust (playtest del 2026-12-07, §4).** Una escuadra propia **cedida** (`Contenedor::Plaza`, `Pueblo` o `Avanzada`, es decir, en la guarnición de una plaza de visita, un pueblo, una aldea o una avanzada, o `Escolta` de una caravana) se repone **desde cualquier sitio**: orden `reponerCedida { heroe, escuadra }` (`reponer_cedida`, código 248, número 235 del `oneof`). La guarnición de la propia base (`Campamento` con `enGuarnicion`) no cuenta: se repone reclutando allí (§11.2).

- **Quién y qué:** el héroe de la cuenta, en el mundo (no hace falta estar dentro de ningún sitio ni con la columna a la puerta), con residencia (`heroe.sin_residencia`). La escuadra es suya (`escuadra.ajena`), está cedida (`escuadra.no_cedida`), no está reservada para una batalla (`escuadra.en_batalla`) y le faltan soldados (`reclutamiento.al_tope`). Repone **hasta completa**.
- **Lo que pide:** lo mismo que reclutar esa tropa en su **residencia**, salvo estar dentro y la columna a la puerta. Si su residencia es una plaza **tomada** por los rebeldes se rechaza con `orden.plaza_tomada` (de ella no sale nadie); reclutar en una tomada también ([`Orden_Publico.md`](Orden_Publico.md) §10.4). En una **plaza**: la tecnología de la Facción de la plaza (`reclutamiento.sin_tecnologia`), la población de su clase (`reclutamiento.sin_poblacion`, §11.2 punto 8) y el edificio activo de su nivel (`reclutamiento.sin_edificio`); la población sale de la plaza donde reside. En un **campamento**: que el campamento ofrezca la tropa (edificio y tecnología, `mercenarios.tropa_no_disponible`) y tenga los reclutas (`mercenarios.sin_reclutas`); los reclutas salen del campamento.
- **Precio:** el de reclutar esos soldados allí (§11.3 en una plaza, con el factor de la decisión de la ciudad; el oro de Campamentos_Mercenarios §5.2 en un campamento). **Lo paga el héroe de su almacén personal** (`Heroe.almacen_personal`, el de su residencia), no del almacén de la plaza; sin lo necesario, `reclutamiento.sin_recursos` o `mercenarios.sin_oro`. Todo o nada.
- **Efecto:** los soldados aparecen **al instante** donde está la escuadra (moral, nivel y experiencia no cambian); los logros `reclutados.*` y las misiones de reclutar cuentan la reposición como las demás. Hecho `escuadra.repuesta_a_distancia { heroe, escuadra, soldados; coste: [[recurso, cantidad]…] }`, al canal del héroe.
- **Proyección:** `Escuadron.precio_reponer` (campo 19, `Cantidades`; en un campamento, el oro) va solo en las escuadras propias cedidas con soldados que faltan y cuya reposición pasaría hoy todo salvo el pago (tecnología, edificio, población o reclutas); si no se puede, ausente, y si no cuesta nada (una leva), presente y vacío. Sale del mismo cálculo que la orden (`reposicion_en_residencia`).

## 12. Parámetros

Los bloques son los **vigentes de la reconstrucción** (reescritos el 2026-10-19): las velocidades de las tropas son las calibradas (×1,5 sobre las del motor TypeScript: montada 42 (84 desde el 2026-10-27, decisión del autor: la caballería va al doble), ligera 30, media 24, pesada 18) y el catálogo incluye a los **Mineros** (27 tropas; 37 desde el 2026-11-12, con las diez de las Eras IV y V). Los números de balance de combate y de ración de `MILITAR` están en [`Combate.md`](Combate.md) §12.

<!-- parametros:LIDERAZGO -->
```json
{
  "base": 14,
  "nivelDelTope": 25,
  "tope": 100,
  "costePorEscalon": {
    "1": 7,
    "2": 14,
    "3": 22,
    "4": 32,
    "5": 45
  }
}
```
<!-- /parametros -->

<!-- parametros:HEROE -->
```json
{
  "monedasIniciales": 1500,
  "topeAtributo": 100,
  "heridoMinutos": 2,
  "medallaMinutos": 120
}
```
<!-- /parametros -->

<!-- parametros:PROGRESION_HEROE -->
```json
{
  "experienciaBase": 3,
  "incrementos": [
    {
      "desdeNivel": 2,
      "suma": 3
    },
    {
      "desdeNivel": 10,
      "suma": 10
    },
    {
      "desdeNivel": 20,
      "suma": 20
    }
  ],
  "nivelDeTope": 50,
  "habilidadesEnNivel": [
    1,
    4,
    8,
    16
  ],
  "perksEnNivel": [
    11,
    20
  ]
}
```
<!-- /parametros -->

<!-- parametros:GUARNICION -->
```json
{
  "cupoPorNivelEdificio": [
    7,
    14,
    22
  ],
  "cupoPorNivelCaballerizas": [
    0,
    14,
    32
  ],
  "recintoCompletoPorNivel": [
    10,
    15,
    20
  ]
}
```
<!-- /parametros -->

### 12.1 Bandas de reposición, recetas y oro de reclutar (2026-12-16, decisión del autor)

Cada una de las 37 tropas lleva un campo `banda` (1 a 5) en `TROPAS_RECLUTABLES`, según lo que cuesta reponerla. Las horas son las de un héroe con el Liderazgo lleno que lo ha perdido todo, con una armería y una mina de nivel 1 (las cifras de producción, `Economia_Construccion.md` §5.2 y §5.3):

| Banda | Tropas (cuántas) | Materiales | Raro por soldado | Horas por héroe |
|---|---|---|---|---|
| 1 | Tier 1, 2 y 3 básica (14) | Solo material común de mina y cuero | 0 | 2,5 |
| 2 | Tier 3 experta (4) | Común en más volumen y poco raro | 1 | 4 |
| 3 | Tier 4 básica (6) | Común en alto volumen, raro medio, cadena larga | 2 | 6 |
| 4 | Tier 4 experta (6) | Común en alto volumen, raro alto, cadena larga | 5 o 6 | 14 |
| 5 | Tier 5 (7) | Como la banda 4 | 10 a 12 | 16 |

Las 14 y 16 h son con una sola fuente de raro; con todas en paralelo quedan en unas 8 a 10 h. Los jinetes escitas, los honderos rodios, los jinetes asirios y los pródromos están en la banda 1, pero sus armas de bronce o de hierro salen de armerías de más nivel, así que las 2,5 h no van con ellos. La escuadra aniquilada vuelve a nacer en nivel 1, como siempre. El raro de cada receta (alumbre, cobre arsenical, casiterita pura, hierro meteórico, piel de toro) llega por la armería y la curtiduría (`Economia_Construccion.md` §5.2 y §5.3), no por la receta de la tropa.

**14 recetas cambian** (la receta es por soldado; las 23 restantes se quedan): hacheros ligeros (ahora solo arma de cobre); lanceros de mimbre (+ armadura básica); hoplitas ciudadanos, caballería asiria y peltastas (2 armas de hierro y armadura de bronce); carros de guerra (+ armadura de bronce); Shardana (arma de bronce de calidad y armadura de bronce); caballería tesalia, Inmortales y peltastas de Ifícrates (arma de hierro de calidad y armadura de bronce, con el arma extra de siempre en los dos últimos); Hequetai, caballería noble persa y arqueros escitas (armadura de bronce de calidad); agrianos (2 armas de hierro de calidad y armadura de bronce). Los falangitas conservan la armadura intermedia porque su escuadra es de 32.

**Hacheros ligeros** bajan del todo a tier 2: escalón 2 (salen de campesinos y cuestan 14 de Liderazgo), barracón de nivel 1, tecnología `metalurgia_cobre` (antes `armamento_palacial`), solo el arma de cobre, `poderBase` 2 y la vida, la cadencia, el alcance y las defensas de la milicia de lanceros (800, 1,5 s, 2 y ninguna), con su daño de hacha rebajado (45 cortante y 19 contundente). **Lanceros de mimbre y espadachines de cobre** (tier 3 básica) piden el **barracón de nivel 2** (plaza 2, que pide Carpintería). Las caballerizas se quedan en la plaza 2: los exploradores a caballo son la excepción de tier 2 que no sale en la plaza 1.

**Oro de reclutar.** `RECLUTAMIENTO_ORO_POR_BANDA` (4, 10, 20, 40 y 80 por soldado) sustituye a `RECLUTAMIENTO_ORO_POR_ESCALON`; `ORO_POR_CABALLO` se sigue sumando. Lo paga quien lo pagaba: la plaza al reclutar en ella, el héroe al reclutar en un campamento (§11.3 y `Campamentos_Mercenarios.md` §5.2). El sueldo de la guarnición es de §7. `VERSION_CATALOGO_TROPAS` es 3 (cambian las cifras de combate de los hacheros ligeros).

<!-- parametros:RECLUTAMIENTO_ORO_POR_BANDA -->
```json
{
  "1": 4,
  "2": 10,
  "3": 20,
  "4": 40,
  "5": 80
}
```
<!-- /parametros -->

<!-- parametros:SUELDO_GUARNICION -->
```json
{
  "fraccionDelPrecioPorDia": 0.25
}
```
<!-- /parametros -->

<!-- parametros:ORO_POR_CABALLO -->
```json
5
```
<!-- /parametros -->

<!-- parametros:CHATARRA -->
```json
{
  "fraccion": 0.5
}
```
<!-- /parametros -->

<!-- parametros:RESERVA_CONSTRUCCION -->
```json
{
  "horizonteMinutosMantenimiento": 8,
  "horizonteMinutosComida": 8
}
```
<!-- /parametros -->

<!-- parametros:TROPAS_RECLUTABLES -->
```json
[
  {
    "id": "milicia_lanceros",
    "tecnologia": "leva_comunal",
    "nombre": "Milicia de lanceros",
    "edificio": "centroUrbano",
    "nivelRequerido": 1,
    "costoEquipo": {
      "madera": 2
    },
    "poderBase": 2,
    "velocidad": 30,
    "escalon": 2,
    "tier": 2,
    "banda": 1,
    "unidadesPorDefecto": 25,
    "formaciones": ["reposo", "linea"],
    "combate": {
      "vida": 800,
      "dano": { "perforante": 64, "cortante": 0, "contundente": 0 },
      "penetracion": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "defensa": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "alivio": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "bloqueo": 0,
      "cadencia": 1.5,
      "alcance": 2
    }
  },
  {
    "id": "lenadores",
    "tecnologia": "leva_comunal",
    "nombre": "Leñadores",
    "edificio": "centroUrbano",
    "nivelRequerido": 1,
    "costoEquipo": {},
    "poderBase": 1,
    "velocidad": 30,
    "escalon": 1,
    "tier": 1,
    "banda": 1,
    "unidadesPorDefecto": 30,
    "formaciones": ["reposo"],
    "combate": {
      "vida": 450,
      "dano": { "perforante": 0, "cortante": 41, "contundente": 18 },
      "penetracion": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "defensa": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "alivio": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "bloqueo": 0,
      "cadencia": 1.6,
      "alcance": 2
    }
  },
  {
    "id": "granjeros",
    "tecnologia": "leva_comunal",
    "nombre": "Granjeros",
    "edificio": "centroUrbano",
    "nivelRequerido": 1,
    "costoEquipo": {},
    "poderBase": 1,
    "velocidad": 30,
    "escalon": 1,
    "tier": 1,
    "banda": 1,
    "unidadesPorDefecto": 30,
    "formaciones": ["reposo"],
    "combate": {
      "vida": 450,
      "dano": { "perforante": 29, "cortante": 0, "contundente": 29 },
      "penetracion": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "defensa": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "alivio": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "bloqueo": 0,
      "cadencia": 1.6,
      "alcance": 2
    }
  },
  {
    "id": "mineros",
    "tecnologia": "leva_comunal",
    "nombre": "Mineros",
    "edificio": "centroUrbano",
    "nivelRequerido": 1,
    "costoEquipo": {},
    "poderBase": 1,
    "velocidad": 30,
    "escalon": 1,
    "tier": 1,
    "banda": 1,
    "unidadesPorDefecto": 30,
    "formaciones": ["reposo"],
    "combate": {
      "vida": 450,
      "dano": { "perforante": 35, "cortante": 0, "contundente": 23 },
      "penetracion": { "perforante": 2, "cortante": 0, "contundente": 2 },
      "defensa": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "alivio": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "bloqueo": 0,
      "cadencia": 1.6,
      "alcance": 2
    }
  },
  {
    "id": "lanceros_mimbre",
    "tecnologia": "escudos_ligeros",
    "nombre": "Lanceros con escudo de mimbre",
    "edificio": "barracon",
    "nivelRequerido": 2,
    "costoEquipo": {
      "armaMadera": 1,
      "armaduraBasica": 1
    },
    "poderBase": 3,
    "velocidad": 30,
    "escalon": 2,
    "tier": 3,
    "banda": 1,
    "unidadesPorDefecto": 25,
    "formaciones": ["reposo", "linea", "dispersa", "muro_escudos"],
    "combate": {
      "vida": 1200,
      "dano": { "perforante": 85, "cortante": 0, "contundente": 0 },
      "penetracion": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "defensa": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "alivio": { "perforante": 5, "cortante": 0, "contundente": 0 },
      "bloqueo": 100,
      "cadencia": 1.5,
      "alcance": 2
    }
  },
  {
    "id": "espadachines_cobre",
    "tecnologia": "armamento_palacial",
    "nombre": "Espadachines de espada corta de cobre",
    "edificio": "barracon",
    "nivelRequerido": 2,
    "costoEquipo": {
      "armaCobre": 1,
      "armaduraBasica": 1
    },
    "poderBase": 4,
    "velocidad": 24,
    "escalon": 2,
    "tier": 3,
    "banda": 1,
    "unidadesPorDefecto": 20,
    "formaciones": ["reposo", "linea", "dispersa"],
    "combate": {
      "vida": 1000,
      "dano": { "perforante": 28, "cortante": 65, "contundente": 0 },
      "penetracion": { "perforante": 5, "cortante": 5, "contundente": 0 },
      "defensa": { "perforante": 5, "cortante": 5, "contundente": 5 },
      "alivio": { "perforante": 5, "cortante": 5, "contundente": 10 },
      "bloqueo": 0,
      "cadencia": 1.4,
      "alcance": 2
    }
  },
  {
    "id": "hacheros_ligeros",
    "tecnologia": "metalurgia_cobre",
    "nombre": "Hacheros ligeros",
    "edificio": "barracon",
    "nivelRequerido": 1,
    "costoEquipo": {
      "armaCobre": 1
    },
    "poderBase": 2,
    "velocidad": 30,
    "escalon": 2,
    "tier": 2,
    "banda": 1,
    "unidadesPorDefecto": 18,
    "formaciones": ["reposo", "linea", "dispersa"],
    "combate": {
      "vida": 800,
      "dano": { "perforante": 0, "cortante": 45, "contundente": 19 },
      "penetracion": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "defensa": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "alivio": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "bloqueo": 0,
      "cadencia": 1.5,
      "alcance": 2
    }
  },
  {
    "id": "espadachines_bronce",
    "tecnologia": "aleacion_bronce",
    "nombre": "Espadachines con espadas y escudos de bronce",
    "edificio": "barracon",
    "nivelRequerido": 2,
    "costoEquipo": {
      "armaBronce": 2,
      "armaduraIntermedia": 1
    },
    "poderBase": 9,
    "velocidad": 24,
    "escalon": 3,
    "tier": 3,
    "banda": 2,
    "unidadesPorDefecto": 18,
    "formaciones": ["reposo", "linea", "dispersa", "muro_escudos"],
    "combate": {
      "vida": 1000,
      "dano": { "perforante": 28, "cortante": 65, "contundente": 0 },
      "penetracion": { "perforante": 10, "cortante": 10, "contundente": 0 },
      "defensa": { "perforante": 10, "cortante": 10, "contundente": 10 },
      "alivio": { "perforante": 15, "cortante": 10, "contundente": 10 },
      "bloqueo": 250,
      "cadencia": 1.4,
      "alcance": 2
    }
  },
  {
    "id": "lanceros_pesados",
    "tecnologia": "panoplia_bronce",
    "nombre": "Lanceros pesados micénicos",
    "edificio": "barracon",
    "nivelRequerido": 3,
    "costoEquipo": {
      "armaBronce": 2,
      "armaduraBronce": 1
    },
    "poderBase": 14,
    "velocidad": 18,
    "escalon": 4,
    "tier": 4,
    "banda": 3,
    "unidadesPorDefecto": 15,
    "formaciones": ["reposo", "linea", "dispersa", "muro_escudos"],
    "combate": {
      "vida": 1800,
      "dano": { "perforante": 98, "cortante": 17, "contundente": 0 },
      "penetracion": { "perforante": 10, "cortante": 10, "contundente": 0 },
      "defensa": { "perforante": 15, "cortante": 15, "contundente": 15 },
      "alivio": { "perforante": 30, "cortante": 20, "contundente": 10 },
      "bloqueo": 400,
      "cadencia": 1.5,
      "alcance": 2
    }
  },
  {
    "id": "hacheros_armados",
    "tecnologia": "aleacion_bronce",
    "nombre": "Hacheros armados",
    "edificio": "barracon",
    "nivelRequerido": 2,
    "costoEquipo": {
      "armaBronce": 1,
      "armaduraIntermedia": 1
    },
    "poderBase": 12,
    "velocidad": 18,
    "escalon": 3,
    "tier": 3,
    "banda": 2,
    "unidadesPorDefecto": 15,
    "formaciones": ["reposo", "linea", "dispersa"],
    "combate": {
      "vida": 850,
      "dano": { "perforante": 0, "cortante": 94, "contundente": 50 },
      "penetracion": { "perforante": 0, "cortante": 10, "contundente": 10 },
      "defensa": { "perforante": 10, "cortante": 10, "contundente": 10 },
      "alivio": { "perforante": 10, "cortante": 10, "contundente": 10 },
      "bloqueo": 0,
      "cadencia": 1.8,
      "alcance": 2
    }
  },
  {
    "id": "honderos",
    "tecnologia": "hostigamiento_tribal",
    "nombre": "Honderos",
    "edificio": "galeriaDeTiro",
    "nivelRequerido": 1,
    "costoEquipo": {
      "cuero": 1
    },
    "poderBase": 5,
    "velocidad": 30,
    "escalon": 2,
    "tier": 2,
    "banda": 1,
    "unidadesPorDefecto": 20,
    "formaciones": ["reposo", "linea", "dispersa"],
    "combate": {
      "vida": 470,
      "dano": { "perforante": 0, "cortante": 0, "contundente": 76 },
      "penetracion": { "perforante": 0, "cortante": 0, "contundente": 2 },
      "defensa": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "alivio": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "bloqueo": 0,
      "cadencia": 1.8,
      "alcance": 30,
      "precision": 30,
      "municion": 30
    }
  },
  {
    "id": "escaramuzadores_jabalina",
    "tecnologia": "hostigamiento_tribal",
    "nombre": "Escaramuzadores con jabalina",
    "edificio": "galeriaDeTiro",
    "nivelRequerido": 2,
    "costoEquipo": {
      "armaCobre": 1,
      "armaduraBasica": 1
    },
    "poderBase": 8,
    "velocidad": 30,
    "escalon": 3,
    "tier": 3,
    "banda": 1,
    "unidadesPorDefecto": 20,
    "formaciones": ["reposo", "linea", "dispersa"],
    "combate": {
      "vida": 800,
      "dano": { "perforante": 125, "cortante": 0, "contundente": 0 },
      "penetracion": { "perforante": 5, "cortante": 0, "contundente": 0 },
      "defensa": { "perforante": 5, "cortante": 5, "contundente": 5 },
      "alivio": { "perforante": 5, "cortante": 5, "contundente": 10 },
      "bloqueo": 0,
      "cadencia": 2.5,
      "alcance": 20,
      "precision": 60,
      "municion": 4
    }
  },
  {
    "id": "arqueros",
    "tecnologia": "arqueria_palacial",
    "nombre": "Arqueros",
    "edificio": "galeriaDeTiro",
    "nivelRequerido": 2,
    "costoEquipo": {
      "armaBronce": 1,
      "armaduraIntermedia": 1
    },
    "poderBase": 9,
    "velocidad": 24,
    "escalon": 3,
    "tier": 3,
    "banda": 2,
    "unidadesPorDefecto": 20,
    "formaciones": ["reposo", "linea", "dispersa"],
    "combate": {
      "vida": 700,
      "dano": { "perforante": 116, "cortante": 0, "contundente": 0 },
      "penetracion": { "perforante": 10, "cortante": 0, "contundente": 0 },
      "defensa": { "perforante": 10, "cortante": 10, "contundente": 10 },
      "alivio": { "perforante": 10, "cortante": 10, "contundente": 10 },
      "bloqueo": 0,
      "cadencia": 2,
      "alcance": 40,
      "precision": 50,
      "municion": 24
    }
  },
  {
    "id": "arqueros_compuesto",
    "tecnologia": "arco_compuesto",
    "nombre": "Arqueros con arco compuesto",
    "edificio": "galeriaDeTiro",
    "nivelRequerido": 3,
    "costoEquipo": {
      "armaBronce": 3,
      "armaduraIntermedia": 2
    },
    "poderBase": 15,
    "velocidad": 18,
    "escalon": 5,
    "tier": 4,
    "banda": 3,
    "unidadesPorDefecto": 20,
    "formaciones": ["reposo", "linea", "dispersa"],
    "combate": {
      "vida": 1050,
      "dano": { "perforante": 157, "cortante": 0, "contundente": 0 },
      "penetracion": { "perforante": 10, "cortante": 0, "contundente": 0 },
      "defensa": { "perforante": 10, "cortante": 10, "contundente": 10 },
      "alivio": { "perforante": 10, "cortante": 10, "contundente": 10 },
      "bloqueo": 0,
      "cadencia": 2,
      "alcance": 55,
      "precision": 60,
      "municion": 24
    }
  },
  {
    "id": "exploradores_caballo",
    "tecnologia": "cria_caballar",
    "nombre": "Exploradores a caballo",
    "edificio": "caballerizas",
    "nivelRequerido": 1,
    "costoEquipo": {
      "armaCobre": 1
    },
    "caballos": 1,
    "poderBase": 3,
    "velocidad": 84,
    "escalon": 2,
    "tier": 2,
    "banda": 1,
    "unidadesPorDefecto": 20,
    "formaciones": ["compacta", "dispersa", "cuna"],
    "combate": {
      "vida": 540,
      "dano": { "perforante": 48, "cortante": 20, "contundente": 0 },
      "penetracion": { "perforante": 5, "cortante": 5, "contundente": 0 },
      "defensa": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "alivio": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "bloqueo": 0,
      "cadencia": 1.6,
      "alcance": 2
    }
  },
  {
    "id": "carros_guerra",
    "tecnologia": "carros_guerra",
    "nombre": "Carros de guerra",
    "edificio": "caballerizas",
    "nivelRequerido": 2,
    "costoEquipo": {
      "carroGuerra": 1,
      "armaBronce": 1,
      "armaduraBronce": 1
    },
    "caballos": 2,
    "poderBase": 13,
    "velocidad": 30,
    "escalon": 4,
    "tier": 4,
    "banda": 3,
    "unidadesPorDefecto": 15,
    "formaciones": ["compacta", "dispersa", "cuna"],
    "combate": {
      "vida": 1650,
      "dano": { "perforante": 132, "cortante": 0, "contundente": 56 },
      "penetracion": { "perforante": 10, "cortante": 0, "contundente": 10 },
      "defensa": { "perforante": 10, "cortante": 10, "contundente": 10 },
      "alivio": { "perforante": 15, "cortante": 15, "contundente": 5 },
      "bloqueo": 0,
      "cadencia": 2.2,
      "alcance": 2
    }
  },
  {
    "id": "jinetes_asirios",
    "tecnologia": "equitacion_militar",
    "nombre": "Jinetes asirios",
    "edificio": "caballerizas",
    "nivelRequerido": 1,
    "costoEquipo": {
      "armaHierro": 1
    },
    "caballos": 1,
    "poderBase": 5,
    "velocidad": 84,
    "escalon": 2,
    "tier": 3,
    "banda": 1,
    "unidadesPorDefecto": 20,
    "formaciones": ["compacta", "dispersa", "cuna"],
    "combate": {
      "vida": 900,
      "dano": { "perforante": 94, "cortante": 23, "contundente": 0 },
      "penetracion": { "perforante": 20, "cortante": 20, "contundente": 0 },
      "defensa": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "alivio": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "bloqueo": 0,
      "cadencia": 1.6,
      "alcance": 2
    }
  },
  {
    "id": "guerreros_filisteos",
    "tecnologia": "forja_hierro_temprana",
    "nombre": "Guerreros filisteos (Peleset)",
    "edificio": "barracon",
    "nivelRequerido": 2,
    "costoEquipo": {
      "armaHierro": 1,
      "armaduraIntermedia": 1
    },
    "poderBase": 9,
    "velocidad": 24,
    "escalon": 3,
    "tier": 3,
    "banda": 2,
    "unidadesPorDefecto": 18,
    "formaciones": ["reposo", "linea", "dispersa", "muro_escudos"],
    "combate": {
      "vida": 1000,
      "dano": { "perforante": 28, "cortante": 65, "contundente": 0 },
      "penetracion": { "perforante": 20, "cortante": 20, "contundente": 0 },
      "defensa": { "perforante": 10, "cortante": 10, "contundente": 10 },
      "alivio": { "perforante": 15, "cortante": 10, "contundente": 10 },
      "bloqueo": 250,
      "cadencia": 1.4,
      "alcance": 2
    }
  },
  {
    "id": "shardana",
    "tecnologia": "bronce_calidad_militar",
    "nombre": "Shardana",
    "edificio": "barracon",
    "nivelRequerido": 2,
    "costoEquipo": {
      "armaBronceCalidad": 1,
      "armaduraBronce": 1
    },
    "poderBase": 15,
    "velocidad": 24,
    "escalon": 4,
    "tier": 4,
    "banda": 4,
    "unidadesPorDefecto": 15,
    "formaciones": ["reposo", "linea", "dispersa", "muro_escudos"],
    "combate": {
      "vida": 1500,
      "dano": { "perforante": 32, "cortante": 94, "contundente": 0 },
      "penetracion": { "perforante": 15, "cortante": 15, "contundente": 0 },
      "defensa": { "perforante": 5, "cortante": 5, "contundente": 5 },
      "alivio": { "perforante": 10, "cortante": 5, "contundente": 10 },
      "bloqueo": 250,
      "cadencia": 1.4,
      "alcance": 2
    }
  },
  {
    "id": "hequetai",
    "tecnologia": "panoplia_bronce",
    "nombre": "Hequetai",
    "edificio": "barracon",
    "nivelRequerido": 3,
    "costoEquipo": {
      "armaBronceCalidad": 1,
      "armaduraBronceCalidad": 1
    },
    "poderBase": 17,
    "velocidad": 18,
    "escalon": 5,
    "tier": 5,
    "banda": 5,
    "unidadesPorDefecto": 18,
    "formaciones": ["reposo", "linea", "dispersa", "muro_escudos"],
    "combate": {
      "vida": 2480,
      "dano": { "perforante": 86, "cortante": 86, "contundente": 0 },
      "penetracion": { "perforante": 15, "cortante": 15, "contundente": 0 },
      "defensa": { "perforante": 15, "cortante": 15, "contundente": 15 },
      "alivio": { "perforante": 25, "cortante": 20, "contundente": 10 },
      "bloqueo": 250,
      "cadencia": 1.5,
      "alcance": 2
    }
  },
  {
    "id": "honderos_rodios",
    "tecnologia": "pantalla_escaramuzadores",
    "nombre": "Honderos rodios",
    "edificio": "galeriaDeTiro",
    "nivelRequerido": 2,
    "costoEquipo": {
      "armaHierro": 1,
      "armaduraBasica": 1
    },
    "poderBase": 9,
    "velocidad": 30,
    "escalon": 3,
    "tier": 3,
    "banda": 1,
    "unidadesPorDefecto": 20,
    "formaciones": ["reposo", "linea", "dispersa"],
    "combate": {
      "vida": 700,
      "dano": { "perforante": 0, "cortante": 0, "contundente": 101 },
      "penetracion": { "perforante": 0, "cortante": 0, "contundente": 20 },
      "defensa": { "perforante": 5, "cortante": 5, "contundente": 5 },
      "alivio": { "perforante": 5, "cortante": 5, "contundente": 10 },
      "bloqueo": 0,
      "cadencia": 1.8,
      "alcance": 45,
      "precision": 45,
      "municion": 30
    }
  },
  {
    "id": "peltastas",
    "tecnologia": "pantalla_escaramuzadores",
    "nombre": "Peltastas",
    "edificio": "galeriaDeTiro",
    "nivelRequerido": 2,
    "costoEquipo": {
      "armaHierro": 2,
      "armaduraBronce": 1
    },
    "poderBase": 9,
    "velocidad": 30,
    "escalon": 3,
    "tier": 4,
    "banda": 3,
    "unidadesPorDefecto": 20,
    "formaciones": ["reposo", "linea", "dispersa"],
    "combate": {
      "vida": 1200,
      "dano": { "perforante": 169, "cortante": 0, "contundente": 0 },
      "penetracion": { "perforante": 20, "cortante": 0, "contundente": 0 },
      "defensa": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "alivio": { "perforante": 5, "cortante": 0, "contundente": 0 },
      "bloqueo": 80,
      "cadencia": 2.5,
      "alcance": 20,
      "precision": 70,
      "municion": 4
    }
  },
  {
    "id": "jinetes_escitas",
    "tecnologia": "caballeria_organizada",
    "nombre": "Jinetes escitas",
    "edificio": "caballerizas",
    "nivelRequerido": 2,
    "costoEquipo": {
      "armaBronce": 1,
      "armaduraBasica": 1
    },
    "caballos": 1,
    "poderBase": 8,
    "velocidad": 84,
    "escalon": 3,
    "tier": 3,
    "banda": 1,
    "unidadesPorDefecto": 20,
    "formaciones": ["compacta", "dispersa", "cuna"],
    "combate": {
      "vida": 700,
      "dano": { "perforante": 116, "cortante": 0, "contundente": 0 },
      "penetracion": { "perforante": 10, "cortante": 0, "contundente": 0 },
      "defensa": { "perforante": 5, "cortante": 5, "contundente": 5 },
      "alivio": { "perforante": 5, "cortante": 5, "contundente": 10 },
      "bloqueo": 0,
      "cadencia": 2,
      "alcance": 35,
      "precision": 50,
      "municion": 24
    }
  },
  {
    "id": "hoplitas_ciudadanos",
    "tecnologia": "ciudadania_militar",
    "nombre": "Hoplitas ciudadanos",
    "edificio": "barracon",
    "nivelRequerido": 2,
    "costoEquipo": {
      "armaHierro": 2,
      "armaduraBronce": 1
    },
    "poderBase": 10,
    "velocidad": 24,
    "escalon": 3,
    "tier": 4,
    "banda": 3,
    "unidadesPorDefecto": 18,
    "formaciones": ["reposo", "linea", "dispersa", "muro_escudos"],
    "combate": {
      "vida": 1800,
      "dano": { "perforante": 103, "cortante": 0, "contundente": 11 },
      "penetracion": { "perforante": 20, "cortante": 0, "contundente": 20 },
      "defensa": { "perforante": 15, "cortante": 15, "contundente": 15 },
      "alivio": { "perforante": 30, "cortante": 20, "contundente": 10 },
      "bloqueo": 400,
      "cadencia": 1.5,
      "alcance": 2
    }
  },
  {
    "id": "caballeria_asiria",
    "tecnologia": "caballeria_organizada",
    "nombre": "Caballería asiria",
    "edificio": "caballerizas",
    "nivelRequerido": 2,
    "costoEquipo": {
      "armaHierro": 2,
      "armaduraBronce": 1
    },
    "caballos": 1,
    "poderBase": 10,
    "velocidad": 84,
    "escalon": 3,
    "tier": 4,
    "banda": 3,
    "unidadesPorDefecto": 18,
    "formaciones": ["compacta", "dispersa", "cuna"],
    "combate": {
      "vida": 1500,
      "dano": { "perforante": 113, "cortante": 49, "contundente": 0 },
      "penetracion": { "perforante": 20, "cortante": 20, "contundente": 0 },
      "defensa": { "perforante": 15, "cortante": 15, "contundente": 15 },
      "alivio": { "perforante": 20, "cortante": 20, "contundente": 10 },
      "bloqueo": 0,
      "cadencia": 1.8,
      "alcance": 2
    }
  },
  {
    "id": "arqueros_escitas",
    "tecnologia": "arqueria_especializada",
    "nombre": "Arqueros escitas",
    "edificio": "galeriaDeTiro",
    "nivelRequerido": 3,
    "costoEquipo": {
      "armaHierroCalidad": 1,
      "armaduraBronceCalidad": 1
    },
    "poderBase": 17,
    "velocidad": 24,
    "escalon": 5,
    "tier": 5,
    "banda": 5,
    "unidadesPorDefecto": 20,
    "formaciones": ["reposo", "linea", "dispersa"],
    "combate": {
      "vida": 1580,
      "dano": { "perforante": 209, "cortante": 0, "contundente": 0 },
      "penetracion": { "perforante": 20, "cortante": 0, "contundente": 0 },
      "defensa": { "perforante": 5, "cortante": 5, "contundente": 5 },
      "alivio": { "perforante": 5, "cortante": 5, "contundente": 10 },
      "bloqueo": 0,
      "cadencia": 2,
      "alcance": 55,
      "precision": 70,
      "municion": 24
    }
  },
  {
    "id": "espartiatas",
    "tecnologia": "falange_hoplita",
    "nombre": "Espartiatas",
    "edificio": "barracon",
    "nivelRequerido": 3,
    "costoEquipo": {
      "armaHierroCalidad": 1,
      "armaduraBronceCalidad": 1
    },
    "poderBase": 17,
    "velocidad": 18,
    "escalon": 4,
    "tier": 5,
    "banda": 5,
    "unidadesPorDefecto": 16,
    "formaciones": ["reposo", "linea", "dispersa", "muro_escudos"],
    "combate": {
      "vida": 2700,
      "dano": { "perforante": 130, "cortante": 23, "contundente": 0 },
      "penetracion": { "perforante": 25, "cortante": 25, "contundente": 0 },
      "defensa": { "perforante": 20, "cortante": 20, "contundente": 20 },
      "alivio": { "perforante": 35, "cortante": 25, "contundente": 12 },
      "bloqueo": 400,
      "cadencia": 1.5,
      "alcance": 2
    }
  },
  {
    "id": "epilektoi",
    "tecnologia": "infanteria_profesional",
    "nombre": "Epílektoi",
    "edificio": "barracon",
    "nivelRequerido": 2,
    "costoEquipo": {
      "armaHierroCalidad": 1,
      "armaduraBronce": 1
    },
    "poderBase": 10,
    "velocidad": 24,
    "escalon": 3,
    "tier": 4,
    "banda": 4,
    "unidadesPorDefecto": 18,
    "formaciones": ["reposo", "linea", "dispersa", "muro_escudos"],
    "combate": {
      "vida": 1800,
      "dano": { "perforante": 98, "cortante": 17, "contundente": 0 },
      "penetracion": { "perforante": 25, "cortante": 25, "contundente": 0 },
      "defensa": { "perforante": 15, "cortante": 15, "contundente": 15 },
      "alivio": { "perforante": 30, "cortante": 20, "contundente": 10 },
      "bloqueo": 400,
      "cadencia": 1.5,
      "alcance": 2
    }
  },
  {
    "id": "inmortales",
    "tecnologia": "infanteria_profesional",
    "nombre": "Inmortales",
    "edificio": "barracon",
    "nivelRequerido": 3,
    "costoEquipo": {
      "armaHierroCalidad": 1,
      "armaBronce": 1,
      "armaduraBronce": 1
    },
    "poderBase": 15,
    "velocidad": 24,
    "escalon": 5,
    "tier": 4,
    "banda": 4,
    "unidadesPorDefecto": 15,
    "formaciones": ["reposo", "linea", "dispersa", "muro_escudos"],
    "combate": {
      "vida": 1420,
      "dano": { "perforante": 95, "cortante": 0, "contundente": 0 },
      "penetracion": { "perforante": 25, "cortante": 0, "contundente": 0 },
      "defensa": { "perforante": 10, "cortante": 10, "contundente": 10 },
      "alivio": { "perforante": 15, "cortante": 10, "contundente": 10 },
      "bloqueo": 100,
      "cadencia": 1.6,
      "alcance": 40,
      "precision": 55,
      "municion": 16
    }
  },
  {
    "id": "peltastas_ificrates",
    "tecnologia": "hostigadores_profesionales",
    "nombre": "Peltastas de Ifícrates",
    "edificio": "galeriaDeTiro",
    "nivelRequerido": 3,
    "costoEquipo": {
      "armaHierroCalidad": 1,
      "armaHierro": 1,
      "armaduraBronce": 1
    },
    "poderBase": 14,
    "velocidad": 30,
    "escalon": 4,
    "tier": 4,
    "banda": 4,
    "unidadesPorDefecto": 20,
    "formaciones": ["reposo", "linea", "dispersa"],
    "combate": {
      "vida": 1200,
      "dano": { "perforante": 169, "cortante": 0, "contundente": 0 },
      "penetracion": { "perforante": 25, "cortante": 0, "contundente": 0 },
      "defensa": { "perforante": 5, "cortante": 5, "contundente": 5 },
      "alivio": { "perforante": 10, "cortante": 5, "contundente": 10 },
      "bloqueo": 80,
      "cadencia": 2.5,
      "alcance": 25,
      "precision": 70,
      "municion": 4
    }
  },
  {
    "id": "caballeria_tesalia",
    "tecnologia": "carga_caballeria",
    "nombre": "Caballería tesalia",
    "edificio": "caballerizas",
    "nivelRequerido": 3,
    "costoEquipo": {
      "armaHierroCalidad": 1,
      "armaduraBronce": 1
    },
    "caballos": 1,
    "poderBase": 14,
    "velocidad": 84,
    "escalon": 4,
    "tier": 4,
    "banda": 4,
    "unidadesPorDefecto": 15,
    "formaciones": ["compacta", "dispersa", "cuna"],
    "combate": {
      "vida": 1500,
      "dano": { "perforante": 138, "cortante": 24, "contundente": 0 },
      "penetracion": { "perforante": 25, "cortante": 25, "contundente": 0 },
      "defensa": { "perforante": 10, "cortante": 10, "contundente": 10 },
      "alivio": { "perforante": 10, "cortante": 10, "contundente": 10 },
      "bloqueo": 0,
      "cadencia": 1.8,
      "alcance": 2
    }
  },
  {
    "id": "caballeria_noble_persa",
    "tecnologia": "carga_caballeria",
    "nombre": "Caballería noble persa",
    "edificio": "caballerizas",
    "nivelRequerido": 3,
    "costoEquipo": {
      "armaHierroCalidad": 1,
      "armaHierro": 1,
      "armaduraBronceCalidad": 1
    },
    "caballos": 1,
    "poderBase": 17,
    "velocidad": 84,
    "escalon": 4,
    "tier": 5,
    "banda": 5,
    "unidadesPorDefecto": 16,
    "formaciones": ["compacta", "dispersa", "cuna"],
    "combate": {
      "vida": 2250,
      "dano": { "perforante": 216, "cortante": 0, "contundente": 0 },
      "penetracion": { "perforante": 20, "cortante": 0, "contundente": 0 },
      "defensa": { "perforante": 15, "cortante": 15, "contundente": 15 },
      "alivio": { "perforante": 20, "cortante": 20, "contundente": 10 },
      "bloqueo": 0,
      "cadencia": 1.8,
      "alcance": 2
    }
  },
  {
    "id": "prodromos",
    "tecnologia": "formacion_cuna",
    "nombre": "Pródromos",
    "edificio": "caballerizas",
    "nivelRequerido": 2,
    "costoEquipo": {
      "armaHierro": 1
    },
    "caballos": 1,
    "poderBase": 9,
    "velocidad": 84,
    "escalon": 3,
    "tier": 3,
    "banda": 1,
    "unidadesPorDefecto": 18,
    "formaciones": ["compacta", "dispersa", "cuna"],
    "combate": {
      "vida": 900,
      "dano": { "perforante": 106, "cortante": 12, "contundente": 0 },
      "penetracion": { "perforante": 20, "cortante": 20, "contundente": 0 },
      "defensa": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "alivio": { "perforante": 0, "cortante": 0, "contundente": 0 },
      "bloqueo": 0,
      "cadencia": 1.6,
      "alcance": 2
    }
  },
  {
    "id": "falangitas",
    "tecnologia": "falange_sarisa",
    "nombre": "Falangitas",
    "edificio": "barracon",
    "nivelRequerido": 2,
    "costoEquipo": {
      "armaHierroCalidad": 1,
      "armaduraIntermedia": 1
    },
    "poderBase": 14,
    "velocidad": 18,
    "escalon": 4,
    "tier": 4,
    "banda": 4,
    "unidadesPorDefecto": 32,
    "formaciones": ["linea", "dispersa", "cuadro"],
    "poblacion": "artesanos",
    "combate": {
      "vida": 1800,
      "dano": { "perforante": 115, "cortante": 0, "contundente": 0 },
      "penetracion": { "perforante": 25, "cortante": 0, "contundente": 0 },
      "defensa": { "perforante": 10, "cortante": 10, "contundente": 10 },
      "alivio": { "perforante": 15, "cortante": 10, "contundente": 10 },
      "bloqueo": 80,
      "cadencia": 1.5,
      "alcance": 2
    }
  },
  {
    "id": "hipaspistas",
    "tecnologia": "cuerpo_hipaspistas",
    "nombre": "Hipaspistas",
    "edificio": "barracon",
    "nivelRequerido": 3,
    "costoEquipo": {
      "armaHierroCalidad": 1,
      "armaduraBronceCalidad": 1
    },
    "poderBase": 17,
    "velocidad": 24,
    "escalon": 5,
    "tier": 5,
    "banda": 5,
    "unidadesPorDefecto": 20,
    "formaciones": ["reposo", "linea", "dispersa", "muro_escudos"],
    "combate": {
      "vida": 2480,
      "dano": { "perforante": 103, "cortante": 68, "contundente": 0 },
      "penetracion": { "perforante": 25, "cortante": 25, "contundente": 0 },
      "defensa": { "perforante": 20, "cortante": 20, "contundente": 20 },
      "alivio": { "perforante": 35, "cortante": 25, "contundente": 12 },
      "bloqueo": 400,
      "cadencia": 1.5,
      "alcance": 2
    }
  },
  {
    "id": "companeros",
    "tecnologia": "companeros_reales",
    "nombre": "Compañeros",
    "edificio": "caballerizas",
    "nivelRequerido": 3,
    "costoEquipo": {
      "armaHierroCalidad": 1,
      "armaduraBronceCalidad": 1
    },
    "caballos": 1,
    "poderBase": 17,
    "velocidad": 84,
    "escalon": 5,
    "tier": 5,
    "banda": 5,
    "unidadesPorDefecto": 16,
    "formaciones": ["compacta", "dispersa", "cuna"],
    "combate": {
      "vida": 2250,
      "dano": { "perforante": 173, "cortante": 43, "contundente": 0 },
      "penetracion": { "perforante": 25, "cortante": 25, "contundente": 0 },
      "defensa": { "perforante": 20, "cortante": 20, "contundente": 20 },
      "alivio": { "perforante": 25, "cortante": 25, "contundente": 12 },
      "bloqueo": 0,
      "cadencia": 1.8,
      "alcance": 2
    }
  },
  {
    "id": "agrianos",
    "tecnologia": "reforma_macedonica",
    "nombre": "Agrianos",
    "edificio": "galeriaDeTiro",
    "nivelRequerido": 3,
    "costoEquipo": {
      "armaHierroCalidad": 2,
      "armaduraBronce": 1
    },
    "poderBase": 17,
    "velocidad": 30,
    "escalon": 5,
    "tier": 5,
    "banda": 5,
    "unidadesPorDefecto": 20,
    "formaciones": ["reposo", "linea", "dispersa"],
    "combate": {
      "vida": 1800,
      "dano": { "perforante": 225, "cortante": 0, "contundente": 0 },
      "penetracion": { "perforante": 25, "cortante": 0, "contundente": 0 },
      "defensa": { "perforante": 5, "cortante": 5, "contundente": 5 },
      "alivio": { "perforante": 5, "cortante": 5, "contundente": 10 },
      "bloqueo": 0,
      "cadencia": 2.5,
      "alcance": 25,
      "precision": 80,
      "municion": 4
    }
  }
]
```
<!-- /parametros -->

`TROPAS_RECLUTABLES` lleva de cada tropa, además de lo que usa el motor, su **tier** de combate y su bloque **`combate`** (2026-11-12, entrada 72). Son datos para Conquest y el cliente, que los leen de `GET /v1/datos`: el motor no los usa.
- **`tier`**, del 1 (leva) al 5 (élite): la rareza de la escuadra en Conquest. Es otro número que el `escalon`, que sigue fijando el Liderazgo y la clase de población (el oro de reclutar sale de la `banda`, §12.1).
- **`combate`**: `vida` por soldado; `dano`, `penetracion`, `defensa` y `alivio` (en %), cada uno con su terna `perforante`/`cortante`/`contundente`; `bloqueo` del escudo; `cadencia` (segundos entre golpes) y `alcance` (metros). Las tropas de distancia (`alcance` de más de 2) llevan además `precision` (1-100) y `municion`.
- **`unidadesPorDefecto`** son los soldados que fijó el autor el 2026-11-11, propios de cada tropa y que ya no bajan con el escalón: las de distancia, 20 todas; las falangitas, 32; los hipaspistas, 20; los hequetai, 18; los espartiatas y las caballerías de tier V, 16.

<!-- parametros:VERSION_CATALOGO_TROPAS -->
```json
{ "version": 6 }
```
<!-- /parametros -->

`VERSION_CATALOGO_TROPAS`: la versión de `TROPAS_RECLUTABLES`, que el ticket de una batalla de Unity manda en `BattleRules.version_catalogo_tropas` ([`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md) §3.2) para que Conquest sepa qué cifras leer. Se sube a mano al cambiar cualquier tropa. La 2 es la de las cifras de combate (2026-11-12), la 3, la del equilibrio del arranque (2026-12-16), y la 4 (2026-12-16) baja un 40 % el `dano` de todas las tropas de distancia (las que llevan `municion`): con todos sus hombres tirando a la vez, los honderos de tier 2 hacían casi tanto como una milicia trabada y los arqueros más que cualquier cuerpo a cuerpo de su tier. La 5 equipa a los honderos con 1 cuero en vez de 1 arma de madera y pone la velocidad de los hacheros ligeros en 30. La 6 (2026-12-26) añade a cada tropa sus `formaciones`. El 1 fijo era el de antes.

<!-- parametros:FORMACIONES -->
```json
{
  "familias": [
    { "id": "reposo", "nombre": "En reposo", "tecnologia": null },
    { "id": "linea", "nombre": "Línea", "tecnologia": null },
    { "id": "columna", "nombre": "Columna", "tecnologia": null },
    { "id": "dispersa", "nombre": "Dispersa", "tecnologia": null },
    { "id": "muro_escudos", "nombre": "Muro de escudos", "tecnologia": "disciplina_formacion" },
    { "id": "testudo", "nombre": "Testudo", "tecnologia": "disciplina_formacion" },
    { "id": "cuadro", "nombre": "Cuadro", "tecnologia": null },
    { "id": "cuna", "nombre": "Cuña", "tecnologia": null },
    { "id": "compacta", "nombre": "Compacta", "tecnologia": null }
  ]
}
```
<!-- /parametros -->

`FORMACIONES` (§10.4): las familias de formación de una escuadra, **en orden fijo** (el estado guarda la posición: solo se añaden al final); la primera es la de reposo y no pide tecnología. `columna` y `testudo` ya no son de ninguna tropa: se quedan por su posición. Cuáles tiene cada tropa, en `formaciones` de `TROPAS_RECLUTABLES`; la primera de la lista es la que toma si no se le ha elegido otra suya, y no puede pedir tecnología.

## 13. Invariantes

| Invariante | Test que lo vigila |
|---|---|
| Un héroe por jugador y partida, dentro del campamento que elige y como residente; nace con nivel 1, sin puntos, 500 de bronce y el loadout «Default» vacío y activo | `session/__tests__/comandosHeroe.test.ts` |
| Repartir puntos: +1 por punto, sin pasar de los que hay, sin negativos y sin pasar del tope | `comandosHeroe.test.ts` |
| Loadouts: nuevo e inactivo; activar desactiva los demás; reescribir por id no crea otro; rechaza escuadras ajenas, pasarse de Liderazgo y ids que no existen | `comandosHeroe.test.ts` |
| Guarnición: asigna dentro del cupo, rechaza pasarse, retirar la devuelve; sin Barracón ni Galería no hay cupo y quien no reside no tiene guarnición; mudarse la suelta | `comandosHeroe.test.ts`, `engine/__tests__/guarnicion.test.ts` |
| Cupo: Caballerizas no dan nada en el nivel 1; suma edificios y recinto completo, por el factor de las decisiones; sin Barracón ni Galería no hay guarnición aunque haya muralla | `guarnicion.test.ts` |
| Costes de Liderazgo por escalón (crecientes, independientes del poder, 0 para tropa desconocida); mezclas máximas; el límite es de salida; sin héroe usa el base; lo libre nunca es negativo | `engine/__tests__/liderazgo.test.ts` |
| Una escuadra reservada para una batalla no se repone | `tropas.test.ts` |
| Una escuadra reservada no entra ni sale de la guarnición, pero sí cabe en un loadout | `comandosHeroe.test.ts` |
| Dos héroes reclutan la misma tropa en la misma plaza → dos escuadras; reclutar de nuevo repone hasta el tope sin crear otra; al tope se rechaza | `engine/__tests__/tropas.test.ts` |
| Otra Facción no recluta; un ciudadano que no reside solo repone su columna a la puerta; reclutar no exige General; sin la tecnología no se recluta | `tropas.test.ts` |
| La clase de población sale del escalón; una tropa de nobleza sin nobles no se recluta | `tropas.test.ts` |
| Oro: la milicia del Centro Urbano no cuesta; el resto cuesta oro por escalón y soldado (desde el 2026-12-16, por banda: §12.1); la caballería paga 5 por caballo; el coste es creciente y positivo | `engine/__tests__/reclutamientoOro.test.ts` |
| Hambre: sube la moral con trigo, cae sin él, nunca se consume más del disponible; a moral 0 hay deserción narrada; una escuadra aniquilada conserva su identidad | `engine/__tests__/avanzarRacion.test.ts`, `eventosDominioTropas.test.ts` |

**Sin test propio:** la conversión de vistas (`conTropa`/`sinTropa`/`conEscolta`), el orden de las escuadras (`ordenarEscuadras`), `herir`/`estaHerido` fuera de los combates, la chatarra, la reserva de trigo al reclutar y el veto en `puedeReclutarEn`.

## 14. Casos límite y decisiones que parecen raras

- **El héroe sube de nivel desde el 2026-11-12** (antes no subía, CQ-001): un punto de atributo por nivel hasta el 50 y el Liderazgo de 14 a 100 en el 25 (desde el 2026-11-13; antes, 3 de Liderazgo por nivel hasta el 30); desde el 51 el nivel sigue subiendo sin dar nada.
- **`liderazgoBase` es por héroe pero solo lo cambia el nivel**: dos héroes del mismo nivel tienen el mismo Liderazgo (sin tecnología ni equipo: la armadura no da Liderazgo, D3). Es un campo propio para poder sumarle modificadores más adelante.
- **Reclutar paga del almacén de la plaza, no del héroe**: el oro-recurso y el equipo son de la plaza; las monedas del héroe son otra economía.
- **Una escuadra mermada paga el Liderazgo completo** (el coste mira el tipo, no la cantidad): anotado como punto abierto en el diseño del movimiento. Es lo que impide sacar a campaña élite «en dosis pequeñas».
- **«Una por tropa» es por héroe, no por plaza**: dos héroes de la misma plaza tienen cada uno la suya.
- **Se repone solo donde está la escuadra**: en su campamento si reside aquí, o en su columna si está a la puerta. Una escuadra en una escolta o fuera del mundo no se repone.
- **Reponer no cura moral ni cambia nivel**: solo añade soldados; la experiencia de la escuadra se «diluye» sin que el motor la corrija.
- **El pool de reclutamiento no es la población total** sino lo que no hace falta para producir: un reclutamiento puede fallar con población de sobra si toda ella trabaja.
- **Reclutar gasta la población que pide el siguiente ascenso**: el pool no se reserva para el nivel 2 (el batch militar lo vio: con los bots reclutando todo lo que pueden, ninguna plaza llega al nivel 2 en 5 días). **Es la regla** (decisión del autor del 2026-10-24, calibración del sistema 4, M9): crecer o armarse lo decide el jugador; los bots de la fase 7 lo han de tener en cuenta.
- **La tropa del Centro Urbano es gratis en oro**: solo cuesta su equipo; el resto de edificios añaden oro por banda (§12.1) y por caballo.
- **Sin loadout activo no defiende en persona**: borrar el activo no activa otro. La guarnición sigue defendiendo.
- **El candado `reservaBatalla`** (decidido el 2026-10-12) impide abrir otra batalla con esa escuadra, **reponerla** y **entrar o salir de la guarnición** mientras dura la batalla. **No** afecta a los loadouts: son selecciones, no mueven nada, y la misma escuadra puede estar en varios.
- **`guardarLoadout` no mira dónde están las escuadras**, ni si están heridas; solo que sean suyas y quepan.
- **`asignarGuarnicion` toma la primera plaza donde el héroe es residente**; un residente de un campamento de mercenarios no tiene guarnición (rechaza «no resides en ningún asentamiento»).
- **Una escuadra sin héroe es un error, no un caso**: `conEscuadrones` lanza si la escuadra apunta a un héroe que no existe.

## 15. Divergencias

Ninguna abierta.

## 16. Tropa del héroe y tropa prestada (decidido el 2026-10-13, Doc 5.15.2b; la prestada por un campamento se quitó el 2026-12-16)

- **Tropa del héroe**: la que va en su columna (`contenedor: ejercito`), en su campamento o en su guarnición. **La tropa que va con su héroe se queda con su héroe**; nunca vuelve sola a ningún sitio. Si el héroe saca una escuadra de una guarnición y se une a un ejército, y el ejército se desarma, la escuadra sigue con él (`desgajar`).
- **Tropa prestada** (en sentido de la regla; la que prestaba un campamento ya no existe): la que está **fuera de la columna de su héroe**: la guarnición de una plaza y la escolta cedida a una caravana. Cuando ya no puede estar donde está prestada (cae la plaza, se destruye la caravana, la caravana termina su viaje), **vuelve sin viaje al campamento de su héroe**: con 0 soldados si la causa es una derrota (Doc 5.15.5, 3.13.4), intacta si es un final normal.
- Mientras la escuadra siga prestada y su sitio en pie, su héroe puede ir a la plaza y sacarla de la guarnición.
- **Mineros** (Doc 5.8): tropa del Centro Urbano (leva, escalón 1, 30 unidades, velocidad 30, solo cuesta población); ya están en `TROPAS_RECLUTABLES`. Son una de las tres levas con las que nace el héroe (§3) y la guarnición de serie de los pueblos extractores.
- **Asedio**: `BATALLA.capacidad.asedio` = **15**: 15 contra 15.


> **Implementado en Rust (2026-10-20, fase 4D).** La foto es `BAN12` (rechaza `BAN11`) y la huella de reglas incluye los bloques de `combate`. `DarEscuadra { heroe, tropa, cantidad }` (97, administración) da una escuadra a un héroe para montar ejércitos sin pasar por el reclutamiento. Los héroes heridos no atacan (`heroe.herido`); el héroe sano suma +15 al poder del bando (decisión Q2, aditivo). `DarSuministro` **se mantiene**: el botín real (`cargar_botin`) llena el carro de la columna vencedora, pero el suministro de la administración sigue siendo útil para montar escenarios y no se retira (fila de paridad).

> **Implementado en Rust (2026-10-21, fase 4E).** El candado `reservaBatalla` ya lo pone y lo quita el ciclo de la batalla de Unity ([`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md) §4 y §9): al abrirse (y al unirse alguien) lo llevan las escuadras con dueño del ticket, incluidas las de la guarnición y la escolta (`Escuadra::reserva_batalla`), y se suelta al cerrarse la batalla, al salir su héroe o al vencer el plazo. Las rechaza `reponer`, `asignarGuarnicion` y `retirarGuarnicion` con `escuadra.en_batalla`. Una escuadra con bajas, experiencia o nueva cantidad por el resultado de Unity se actualiza por su id (`supervivientesAlCierre`), y la experiencia del héroe y sus monedas del botín también (desde el 2026-11-12 el botín, monedas y objetos, lo pone el motor: §4.3). Desde el 2026-11-12 la experiencia la pone el motor (4 o 2) y el héroe sube de nivel (§4.3). La foto es `BAN13`.

## Catálogo de eventos

Los códigos de los hechos de dominio de este documento (4H T5, 2026-10-23; contrato 05 §8). La prueba `crates/nucleo/tests/catalogo.rs` lee el bloque de cada documento de `Docs/Mechanics` y exige que todo código que emite el núcleo esté en alguno, y que los que el núcleo aún no emite figuren como paridad pendiente en `Docs/Mecanicas a desarrollar.md`. Todos se emiten (`heroe.almacen_personal` desde 5G-a, 2026-10-24).

<!-- eventos -->
```json
[
  "asentamiento.forja_configurada", "heroe.almacen_personal", "heroe.botin", "heroe.creado", "heroe.equipo_cambiado", "heroe.experiencia_de_batalla", "heroe.herido", "heroe.nivel_subio", "heroe.objeto_comprado", "heroe.objeto_forjado",
  "heroe.objeto_usado", "heroe.objeto_vendido", "heroe.puntos_repartidos", "heroe.reubicado", "heroe.sale_del_mundo", "heroe.se_desconecta", "heroe.viveres", "heroe.vuelve_al_mundo",
  "escuadra.repuesta_a_distancia", "reclutamiento.cierre_a_ciudadanos", "tropas.desercion", "tropas.reclutadas"
]
```
<!-- /eventos -->

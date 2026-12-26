# Campamentos de mercenarios

> **Reescrito el 2026-10-13** para el mundo reactivo: sin tick, la retirada de la tropa prestada ocurría al cambiar la residencia (Doc 5.15.2b); desde el 2026-12-16 esa tropa ya no existe (§6). Los campamentos están a 600 unos de otros (Doc 1.9c). El «cómo funcionaba» está en `typescript-final:Docs/Mechanics/Campamentos_Mercenarios.md`.

> **Equilibrio del arranque (2026-12-16, decisión del autor; equilibrio del arranque y la progresión).** Se quita el **préstamo de tropa** (órdenes `PedirPrestamo` 52 y `ReponerPrestamo` 53 retiradas, sin hechos `mercenarios.prestamo*` ni escuadra «prestada»): el héroe **nace con sus tres levas** y las repone aquí reclutando (§6). Los **reclutas** suben a **30 por hora** y el tope suma **30 por héroe residente** (§4). El campamento recluta ahora las tres **levas** (leñadores, granjeros y mineros) a **1 de oro por soldado** (desde el 2026-12-26, sin oro), sin recargo, reputación ni descuento (§5.2), y el precio del resto sale de la **banda** de la tropa (`RECLUTAMIENTO_ORO_POR_BANDA`). Vende además los **cinco materiales raros** a 50 de oro con cupo diario (`Comercio_Caravanas.md` §9). Pide **partida nueva**.

> **Mercenarios por contrato (2026-11-01, en Rust; [`Mercenarios_Por_Contrato.md`](Mercenarios_Por_Contrato.md) §3 y §8.3) y mercenarios del motor (2026-12-03, entrada 85).** El campamento es donde **nacen** los mercenarios: los crea el motor, sin cuenta (mínimo de tres ofrecidos por campamento, uno más por cada jugador humano que nace en él, máximo de cien) y esperan **ofrecidos en su tablón**, que va en el ámbito `CAMPAMENTO` con la ficha de cada ofrecido, su tropa y su tarifa; allí lo contrata en persona un cargo de una Facción humana (o un jugador para su Séquito), pagando con el carro, el almacén personal o las monedas **del firmante** (lo pagado desaparece: el mercenario no tiene almacén, §3.6 de ese documento). Ningún jugador se ofrece ni lleva a un mercenario, y un mercenario **no recluta** en el campamento: repone gratis su tropa propia (la leva propia: lanceros de milicia, granjeros, mineros y leñadores) al firmar o renovar y al volver a su campamento base. Ya no hay licencia de reclutar por rango ni orden de reclamar el premio de rango: los premios de tropa los gasta quien manda al mercenario, con las tropas que se entrenan en su plaza (`elegir_premio_de_tropa`). Los mercenarios del motor no cuentan entre los residentes del campamento que enseña la pantalla de elección.

> **Implementado en Rust (2026-11-08, tanda 69; [`Mercenarios_Por_Contrato.md`](Mercenarios_Por_Contrato.md) §3.3 y §10).** El tablón del campamento ya no se ve solo desde dentro: la **taberna de una plaza** (Taberna activa) enseña, gratis, en `Asentamiento.mercenarios_region` el tablón de todos los campamentos que caen en su misma región del relieve, y desde allí se contrata sin ir al campamento (pagando con el almacén de la plaza, `almacenPlaza`, o con monedas; si la plaza está **tomada** por los rebeldes la taberna no contrata, `orden.plaza_tomada`, [`Orden_Publico.md`](Orden_Publico.md) §10.4). Por eso cada `OfertaMercenario` lleva ahora `campamento_id`, el campamento donde se ofrece. La compra de intel de la taberna del propio campamento (Niebla §6) no cambia.

## 1. Alcance y fuentes

Un campamento de mercenarios es un **enclave neutral** del mundo abierto: sin Facción, sin zona de influencia, que no crece ni desaparece y al que se puede entrar, residir, comprar, reclutar y refundar. Su mecánica está repartida en varios documentos; este es el **índice** de todas
ellas (§3) y el lugar donde se describe lo que aún no tenía documento: la **población de reclutas**, el **reclutamiento**, las **levas** y la **planta** del campamento.

- **Verificado contra:** `6a71770` (2026-10-12).
- **Fuentes de lo nuevo:** `engine/reclutamientoMercenario.ts`, `engine/layoutCampamento.ts`, `session/proyecciones/escenaCampamento.ts`, `session/comandos/mercenarios.ts` (`reclutarEnCampamento`, `exigirEn`; el préstamo del TypeScript, `pedirPrestamo`, `reponerPrestamo` y `sinPrestamosAjenos`, ya no existe en Rust).
- **Canon:** [`Docs/Game/1_Sistema_de_Mundo_y_Territorio.md`](../Game/1_Sistema_de_Mundo_y_Territorio.md) 1.9b, Doc 2.5 (residencia), Doc 5.8 (reclutar).

> **Implementado en Rust (2026-10-19, fase 4A-1: reglas puras).** Crate `crates/militar`, módulo `mercenarios`: los reclutas del campamento (§4: valor e instante, la cantidad de ahora se calcula al mirar), las tropas que ofrece (§5.1; la tecnología del campamento llega como una función, es del sistema 6), el precio (§5.2, redondeado hacia arriba **una vez sobre el total**), reclutar (§5.3, con «se une a la columna» si cabe en el Liderazgo) y, hasta el 2026-12-16, la tropa prestada (quitada: §6). Quien paga (el almacén personal o el carro) lo descuenta el llamador. La planta, el mercado y el almacén personal no están en este crate.
>
> **Implementado en Rust (2026-10-20, fase 4B-1: el campamento real en el núcleo).** `crates/nucleo/src/nucleo/mercenarios.rs` sustituye el andamiaje de 3B (la columna hacía de héroe) por el héroe: reclutar, comprar, repostar y la residencia (y, hasta el 2026-12-16, el préstamo) son órdenes de un **héroe**, que debe estar dentro del campamento (`ubicacion = mercenarios`) o con su columna a la puerta (`campamento.fuera_de_la_puerta`): a `radioPuerta` de su borde, 1 u desde el 2026-11-23 (2 del centro hasta entonces).

> **Implementado en Rust (2026-10-23, fase 4H T3c): el campamento visto desde dentro por la sesión.** El ámbito `CAMPAMENTO:camp-N` lleva el `CampamentoMercenarios` completo (`proyeccion::interior::campamento`): los reclutas como un ritmo (valor e instante, tope por viviendas), el stock en venta, los contadores y la próxima reposición del mercado, los residentes y los presentes (residentes y visitantes), las tropas que ofrece y el tope diario por bien; lo comprado hoy y el almacén personal de cada héroe van en su `Heroe`. Se marca el campamento cuando cambia el stock, los reclutas o quién vive o está allí, y al cambiar las tecnologías. La planta del campamento (§7) viaja desde la paridad P7 (nota de §7).

> **Implementado en Rust (2026-10-20, fase 4B-2: el campamento con las columnas).** `SalirDelCampamento` (71) y `EntrarEnCampamento` (75) cierran el diagrama. **Salir** lo comprueba todo antes de tocar nada (`validar_salida`, `Movimiento_Ejercitos.md` §3): quien sale con otra política que `rechazar` lo hace como ejército; el **residente** elige tropa y carga de su almacén personal; **la ración gratis** (§8) llena sus víveres si pasaron `racion.cadaMinutos` (30) desde la última (`Heroe.racion_en`; no se acumula) y, si no, sale con los que lleva; el que está **de visita** sale con la columna con la que entró. **Entrar** devuelve la tropa al campamento y los víveres pasan al héroe; el carro, **desde el 2026-10-22 (entrar con todo), no se vuelca solo en el almacén personal**: se queda con el héroe (`vaciarCarro` lo pasa al almacén, hasta donde quepa) y sale con él. Entrar ya no rechaza por caravanas adjuntas (viajan con la columna). Un **ejército** entra entero si lo ordena su Líder y se desarma. **Reclutar** con la columna a la puerta **ya se une a la columna** (§5.3) si cabe en el Liderazgo, y la recompone. Hechos: `jugador.{sale_de_campamento, entra_en_campamento}`, `ejercito.entra_en_campamento`.
> - **El campamento** sale del artefacto de mundo (su índice y su posición). Su **edificio militar** es `edificiosMilitares[índice mod 3]` (desde el 2026-11-26; antes `huella mod 3` con `huella = |⌊x⌋·31 + ⌊y⌋·17 + índice|`, que en el mundo df603e9d no dejaba ninguna Galería de tiro: así todo mundo tiene de los tres; nada se guarda); sus viviendas, las de `edificiosFijos` (16 desde el 2026-11-19; antes 10); sus **reclutas**, `militar::mercenarios::Reclutas` (valor e instante) solo para los campamentos que alguien ha tocado: el que falta está lleno y nada los escribe por minuto. `Nucleo::{tropas_del_campamento, reclutas_de_campamento}` lo consultan.
> - **`ReclutarEnCampamento { heroe, tropa, pagar_con }`** (código 51): el campamento es donde el héroe reside (`mercenarios.no_resides`); `pagar_con` = `AlmacenPersonal` (por defecto en el TypeScript) o `Carro` (la columna del héroe a la puerta: `heroe.sin_columna` si no va en una). Rechazos de las reglas: `mercenarios.{tropa_no_disponible, ya_la_tienes_fuera, al_tope, sin_reclutas}`, `mercenarios.sin_oro`, `campamento.fuera_de_la_puerta` y, como en una plaza, `reclutamiento.reservada` si la escuadra que se repondría está reservada para una batalla (2026-11-29). La escuadra nueva que entra en una columna se pone al día con su hambre al momento (2026-11-29: en una columna que marchaba sin víveres no pasaba hambre hasta que algo la reprogramaba). El precio usa el factor de reputación de la Facción del héroe (×1,5 con la reputación en el umbral bajo) y el descuento de la Facción sin plazas; un héroe sin Facción no tiene ninguno. Hecho `mercenarios.reclutado`.
> - **`PedirPrestamo`** (52) y **`ReponerPrestamo`** (53): **retirados el 2026-12-16** (§6); el código se queda como «comando retirado» y no se reutiliza. Con ellos se fueron los rechazos `mercenarios.{prestamo_sin_tropas, no_se_presta, prestamo_repetida, ya_prestada, nada_que_reponer}` y los hechos `mercenarios.{prestamo, prestamo_repuesto, prestamo_retirado}`.
> - **`ComprarEnCampamento` / `RepostarEnCampamento`** toman `heroe`: el residente (cuya residencia es ese campamento) paga de su almacén personal y compra con su cupo diario; el visitante, con el carro de su columna, a la puerta o dentro, donde la columna que trajo lo espera (`heroe.sin_columna` si no trajo ninguna). Repostar llena los víveres de la columna del héroe, también la que lo espera dentro de visita, o, sin columna, los suyos (`capacidadViveresPorHeroe`). *(Corregido el 2026-10-28: dentro de visita se buscaba solo la columna en la que va a bordo y la compra se rechazaba con `heroe.sin_columna`.)*
> - **Tecnologías del campamento (§5.1, Tecnologia_Aedas §5), provisional:** las de arranque siempre; las demás cuando las tienen adoptadas al menos `porcentajeFacciones` (0,5) de las Facciones **vivas** (las que conservan alguna plaza) según `FijarTecnologias`. El plazo de `horasTrasLaPrimera` (72 h) no existe hasta el sistema de tecnología.
> - **Provisional:** la escuadra nueva de un héroe con columna a la puerta **nace en el campamento** (no «se une a la columna»: la columna no guarda aún sus escuadras, 4B-2); `FijarResidencia` y `DarAlmacenPersonal` (administración) siguen siendo el único modo de residir y de llenar el almacén personal hasta `cambiarResidencia`/`residirEnCampamento` y `guardarEnAlmacenPersonal` *(esta, hecha en 5G-a, 2026-10-24: orden 138, desde el carro de la columna a la puerta de la residencia; Movimiento_Ejercitos §9)*; no hay ración gratis al salir del campamento (4B-2).


| Campo | Significado |
|---|---|
| `id` | `mercenarios-{i}` (orden de aceptación al colocarlos). |
| `posicion` | Punto en tierra firme; pegado a un bosque si lo hay cerca (Generación del mundo §11). |
| `origen` | Variante de aspecto `0‥MERCENARIOS.origenes−1`; solo cambia cómo se ve. |
| `edificios` | `[taberna, vivienda ×16, mercado, un militar, armería]` (barracón, galería de tiro o caballerizas, elegido por la posición; la Armería de nivel 1, solo tienda, desde el 2026-11-19). Fijo: no se construye. |
| `residentesIds` | Héroes que residen aquí (cualquier Facción, sin límite, aunque su Facción tenga plazas). |
| `eligieronComoInicial` | Cuántos héroes lo eligieron al nacer (solo crece). En Rust (paridad P6, 2026-10-27), `EstadoMilitar::eligieron` (foto `BAN41`, hoy `BAN69`), sumado por `CrearHeroe`; sale en `Bienvenida.campamentos_para_elegir` y en el `CampamentoMercenarios` del ámbito `CAMPAMENTO`. |
| `poblacion`, `poblacionEn` | Reclutas disponibles en ese instante (§4). |
| `mercado` | Stock en venta ([`Comercio_Caravanas.md`](Comercio_Caravanas.md) §9). |
| `fondos` | Fondo de refundación por héroe ([`Fundacion_Y_Refundacion.md`](Fundacion_Y_Refundacion.md) §9). En Rust (5G-b), `Estado::fundacion.fondos`; el contrato lo da por Facción. |
| `bandidosEn?` | Cuándo puede aparecer el siguiente campamento de bandidos de su anillo ([`Generacion_Del_Mundo.md`](Generacion_Del_Mundo.md) §13). |
| `creadoEn` | Instante de mundo en que se colocó (al crear el mundo). |

## 3. Dónde está cada cosa

| Aspecto | Documento |
|---|---|
| **Colocación** (puntos al azar, separación, pegado al bosque, ficha) | `Generacion_Del_Mundo.md` §11 |
| **Alijos** a su alrededor, abrirlos | `Generacion_Del_Mundo.md` §12 |
| **Bandidos del anillo** (cuántos, cuándo) | `Generacion_Del_Mundo.md` §13 |
| **Crear el héroe dentro**, residir, el huérfano que se acoge, ruina de una plaza | `Heroe_Y_Tropa.md` §3; [`Diplomacia_Facciones.md`](Diplomacia_Facciones.md) (residencia) |
| **Entrar, salir**, salir con todo lo que se entró, `vaciarCarro`, ración gratis al salir | [`Presencia_Y_Convocatoria.md`](Presencia_Y_Convocatoria.md) §5; `Movimiento_Ejercitos.md` §3.3 |
| **Repostar** víveres gratis (cualquiera) | `Comercio_Caravanas.md` §9.2b |
| **Mercado** (qué vende, comprar, reponer), almacén personal | `Comercio_Caravanas.md` §9 (a la puerta, pagar con el carro de la columna es solo de su **Líder**, también al reclutar y al firmar: `columna.solo_el_lider`, desde el 2026-11-29) |
| **Refundar** (fondo, aportar, comprar la caravana) | `Fundacion_Y_Refundacion.md` §9 |
| **Tablón de quien llega**: las Facciones que buscan gente y los tres encargos de una sola vez (Implementado en Rust, 2026-12-24, rediseño del 23-12; `CampamentoMercenarios.facciones_que_buscan` y `encargos`) | [`Misiones.md`](Misiones.md) §6.2 |
| **Tecnología propia** del campamento (cuándo desbloquea cada una) | [`Tecnologia_Aedas.md`](Tecnologia_Aedas.md) |
| **Aedas**, taberna e intel (Miradas, Informes) | `Tecnologia_Aedas.md`; [`Niebla_De_Guerra.md`](Niebla_De_Guerra.md) (de visita se paga con el carro de la columna, que solo usa su Líder: `columna.solo_el_lider`, desde el 2026-11-29) |
| **Protección** (a `radioProteccion` nadie inicia un combate) | [`Combate.md`](Combate.md) §2 |
| **Reclutar**, **población**, **levas**, **planta** | este documento |

## 4. Población y reclutas

```
tope(c)      = (nº de viviendas en c.edificios) × MERCENARIOS.poblacionPorVivienda
               + (héroes que residen en c) × MERCENARIOS.poblacionPorHeroe                 ; 16 × 10 + 30 por héroe = 160, 190, 220…
actual(c, t) = min( tope(c),  c.poblacion + horas(t − c.poblacionEn) × MERCENARIOS.poblacionPorHora )
               horas = max(0, t − poblacionEn) / 60 min
```

Desde el 2026-12-16 (decisión del autor) recupera **30 por hora** (antes 10) y el tope **crece con los héroes que residen** en él: 30 cada uno (`Nucleo::tope_de_reclutas`; no cuentan los mercenarios del motor). La población **no se escribe nunca por minuto**: lo guardado es el valor y el instante, y la cantidad de ahora se calcula al mirar. Nace llena (`poblacion = tope`). Al reclutar se guarda `poblacion = actual − cantidad` y `poblacionEn = ahora`. No come ni cuesta mantenimiento; añadir viviendas al layout subiría el tope sin tocar nada más.

## 5. Reclutar en el campamento (`reclutarEnCampamento`)

Solo **donde se reside**, y estando en él: dentro, o con la columna a la puerta (`exigirEn`: `ubicacion = mercenarios` en ese campamento, o la columna a `≤ radioPuerta`; si no, `campamento.lejos`). Comando `{ tropaId, pagarCon? }` con `pagarCon ∈ almacenPersonal (por defecto) | carro`.

### 5.1 Qué se puede reclutar (`tropasDelCampamento`)

Una tropa del catálogo `TROPAS_RECLUTABLES` está disponible si **todas** se cumplen:

1. Su edificio existe en el campamento: `barracon`, `galeriaDeTiro` o `caballerizas` y el campamento lo tiene en `edificios`. **Excepción, las levas** (escalón 1: leñadores, granjeros y mineros, que son del Centro Urbano, que el campamento no tiene): se ofrecen siempre (2026-12-16). La **milicia de lanceros** (escalón 2, también del Centro Urbano) no se recluta aquí: la da la misión H1.
2. `tropa.nivelRequerido ≤ MERCENARIOS.nivelEdificios` (3: todas sus tropas, limitadas por la tecnología).
3. Su `tecnologia` está en las **tecnologías del campamento** (`tecnologiasDelCampamento`): las de arranque siempre; las demás, cuando la tiene al menos `MERCENARIOS.tecnologia.porcentajeFacciones` de las Facciones humanas **vivas** (las que conservan algún asentamiento; los bots cuentan igual) **o** han pasado `horasTrasLaPrimera` desde que la primera la desbloqueó, lo que llegue antes.
   Una tecnología que nadie ha desbloqueado (por hito, épica o compra) no está; sin Facciones vivas manda solo el plazo. Detalle en [`Tecnologia_Aedas.md`](Tecnologia_Aedas.md).

### 5.2 El precio (`precioPorSoldado`)

```
base     = RECLUTAMIENTO_ORO_POR_BANDA[banda] + (caballos ?? 0) × ORO_POR_CABALLO + (Σ unidades de equipo de tropa.costoEquipo) × MERCENARIOS.valorEquipoEnOro
conRecargo = base × MERCENARIOS.recargo × factorComisionPorReputacion(Facción)       ; la mala reputación (≤ −40) lo multiplica por 1,5
precio   = conRecargo                                    si la Facción tiene asentamientos (o el héroe no tiene Facción)
         = conRecargo × MERCENARIOS.descuentoSinAsentamientos   si la Facción no tiene ninguno
oro total = ceil(precio × cantidad)
```

El campamento **cobra todo en oro** (no recibe equipo fabricado): cada unidad de equipo vale `valorEquipoEnOro`. Para el héroe sin Facción no hay recargo por reputación ni descuento. **Las levas** (escalón 1) cuestan `MERCENARIOS.oroPorSoldadoDeLeva` (**0** desde el 2026-12-26, decisión del autor; antes 1) por soldado: solo gastan reclutas, sin recargo, sin reputación y sin descuento (`militar::mercenarios::precio`); el resto de la banda 1 sigue a 4 de la banda.

### 5.3 Condiciones y efecto, en orden

Todas lanzan `MercenariosInvalidoError`:

1. Reside en un campamento («solo se recluta en el campamento donde se reside») y el héroe existe.
2. La tropa está disponible (§5.1).
3. **Una escuadra por tropa**: si ya tiene la suya y no es reponible aquí (campamento, o columna a la puerta del campamento; nunca escolta ni fuera), rechaza.
4. `cantidad = unidadesPorDefecto − (existente?.cantidad ?? 0)`; si ≤ 0, ya está al tope.
5. `actual(campamento) ≥ cantidad` («no tiene reclutas suficientes»).
6. **Pago**: con `almacenPersonal`, `heroe.almacenPersonal.oro ≥ oro`; con `carro`, debe ser el Líder de una columna a `≤ radioPuerta` del campamento y llevar el oro en el carro. El oro se descuenta (la clave se borra si queda en 0).

Efecto: si la escuadra existe, `cantidad +=` (moral, nivel y experiencia no cambian); si no, nace `escuadron-{campamento.id}-{n}` en `contenedor: campamento` con la progresión inicial y `moral 100`.
**Se une a la columna**: si es nueva y su Líder tiene una columna a la puerta y la escuadra **cabe en su Liderazgo** contando lo que ya lleva en una columna (`puedeLlevar(héroe, [en columna + nueva])`; lo cedido a guarniciones o escoltas no cuenta, Rust 2026-11-18), nace directamente en esa columna (`contenedor: ejercito`, y se añade a `escuadronIds`) para no obligarle a entrar y volver a salir. Una escuadra que se repone no se mueve.
`poblacion = actual − cantidad`, `poblacionEn = ahora`. Evento `mercenarios.reclutado { campamentoId, heroeId, tropaId, cantidad, oro, seUne }`. Resultado `{ cantidad, oro, seUne }`.
Como en una plaza, **suma los contadores de tecnología** `reclutados.*` ([`Tecnologia_Aedas.md`](Tecnologia_Aedas.md) §2.1, Q4 del autor del 2026-10-24); a diferencia de la plaza, **no exige reserva de trigo ni población de plaza**.

## 6. Las levas del héroe (antes, la tropa prestada)

Desde el 2026-12-16 (decisión del autor) **no hay tropa prestada**: se quitaron el préstamo, su reposición gratuita, la marca «prestada» de la escuadra (`Escuadron.prestada_por_campamento_id` 17 y `EscuadraDelSequito.prestada` 5, reservados en el proto), la retirada al dejar de residir, los hechos `mercenarios.{prestamo, prestamo_repuesto, prestamo_retirado}` y el contador de misión `prestamos` (con la misión H2). En su lugar:

- **Nace con ellas.** `CrearHeroe` deja al héroe, dentro de su campamento, con las **tres levas de escalón 1** (leñadores, granjeros y mineros) **completas, suyas y gratis**, hasta donde llega su Liderazgo (con 14, dos de las tres: cada una gasta 7; `Heroe_Y_Tropa.md` §3). Los héroes creados con `CrearEjercito` no las llevan.
- **Se reponen aquí, reclutando.** El campamento ofrece las tres levas (§5.1) con el `ReclutarEnCampamento` de siempre, **sin oro** (§5.2): solo gastan reclutas del campamento (§4).
- **Son del héroe.** Ganan experiencia, cuentan para «una escuadra por tropa» y no se retiran al mudarse de residencia: como cualquier escuadra del héroe, una conquista de la plaza donde están las deja a 0, sin quitárselas.

## 7. La planta del campamento (`layoutCampamento`)

> **Implementado en Rust (2026-10-27, paridad P7).** `nucleo::urbanismo::planta_de_campamento` (y `Nucleo::planta_de_campamento`), con el trazado de Rust y la receta de abajo: la taberna con la huella del Centro Urbano en el origen, el Mercado con sus 5 puestos, el militar, la Armería de nivel 1 y las dieciséis viviendas (2026-11-19: antes no llevaba la Armería y eran diez; como la planta no se guarda, los campamentos que ya existían salen con la nueva sin partida nueva), cada uno con su ancla de saturación si la necesita y sin gate de nivel, en un radio de 60 u. l.; la empalizada a una celda de margen con la puerta de dos celdas al sur. La semilla es la de la partida y el índice del campamento (`trazado::hash(semilla, "campamento", [i])`), no el id del TypeScript, así que la planta no coincide pieza a pieza con la suya. No se guarda. Viaja en el `CampamentoMercenarios` del ámbito `CAMPAMENTO` (`planta`, `trazado`, `empalizada`, `empalizada_puerta`).

Presentación pura: ningún número cambia lo que hace el campamento. Reutiliza el motor de trazado de asentamientos ([`Trazado_Urbano.md`](Trazado_Urbano.md)) **una sola vez**: el campamento no crece, no se mantiene, no se degrada ni sube de nivel. Función pura de `{ id, edificios }`: no se guarda y la misma entidad siempre da lo mismo.

```
perfil = resolverPerfil(id)                 ← el id del campamento es la semilla de su planta (cada uno tiene la suya)
si hay taberna: se coloca un «centroUrbano» en (0, 0)         ← la taberna es el ancla principal
para tipo en [mercado, barracón, galería de tiro, caballerizas, armería, vivienda]:       ← en este orden
    para cada edificio de ese tipo del campamento:
        asegurarAncla(tipo): igual que la construcción pero sin cupo de nivel; si hace falta, crea un ancla nueva (plaza de armas, plaza, pozo, parque…)
        sitioParaTipo({ radioPotencial: MERCENARIOS.layout.radioLocal }, …)  → se coloca en el sitio que da el motor
        si es el mercado: coloca sus puestos de nivel MERCENARIOS.layout.nivelMercado (MERCADO_PUESTOS_POR_NIVEL[1] = [1,1,2,2,3] → 5 puestos)
trazado = trazadoParaAsentamiento(sin recintos) → huellas y calles
empalizada = un anillo de una celda a una celda de margen alrededor de todas las huellas y calles, con la puerta de dos celdas al sur
```

Resultado: `elementos` (edificios y, de relleno, `puestoMercado`, `plazaDeArmas`, `plaza`, `pozo`, `parque`), `calles` y `empalizada { muro, puerta }`. La empalizada es **decorativa**: dentro no hay combate.
Con las cifras del TypeScript, un campamento típico (taberna, mercado, barracón y diez viviendas) daba 19 elementos —1 taberna, 1 mercado, 5 puestos, 1 plaza de armas, 1 barracón y 10 viviendas—, 23 tramos de calle y una puerta de 6×3 unidades; en Rust lleva además la Armería y 16 viviendas.
**Para Conquest** (`escenaDeCampamento`): el mismo trazado en celdas (`unidadesPorCelda = REJILLA_ASENTAMIENTO.tamanoCelda`): `{ campamentoId, origen, layoutVersion: LAYOUT_VERSION, unidadesPorCelda, edificios[{ edificioId, tipo, posicion (centro), ancho, alto }], calles[], empalizada[celdas muro/puerta] }`.

## 8. Quién puede qué dentro

| Acción | Quién | Dónde |
|---|---|---|
| Residir | cualquier héroe, sin límite, cuesta el cooldown de residencia | `residirEnCampamento`, no exige estar allí |
| Entrar / salir | cualquiera con columna a la puerta (propio o ajeno) | [`Presencia_Y_Convocatoria.md`](Presencia_Y_Convocatoria.md) §5 |
| Reclutar (levas incluidas), comprar con el almacén personal | **solo el residente** | dentro o con la columna a la puerta |
| Comprar de visita | cualquiera, con el oro del carro (sin trigo) | `Comercio_Caravanas.md` §9.2 |
| Repostar víveres | cualquiera, gratis | `Comercio_Caravanas.md` §9.2b |
| Comprar y vender objetos en su Armería de nivel 1 (2026-11-19) | cualquiera, con sus monedas; solo lo que no pide tecnología (el tier I y las monturas), sin forja | dentro ([`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md) §4.6) |
| Aportar al fondo de refundación | ciudadano de una Facción **sin plazas**, dentro o con la columna a la puerta: del almacén personal residiendo allí, o del carro siendo su Líder (**implementado en Rust, 2026-10-24, 5G-b**: `aportarARefundacion` 153, `retirarDeRefundacion` 154, `comprarCaravanaDeRefundacion` 155; el fondo va por Facción en `CAMPAMENTO`) | `Fundacion_Y_Refundacion.md` §9 |
| Intel de la taberna | cualquier héroe **de una Facción** | `Niebla_De_Guerra.md` |
| Ver el campamento por dentro (mercado, tropas, tablón: el ámbito `CAMPAMENTO`) | cualquiera | dentro o, desde el 2026-11-10, con su columna **parada** a la puerta ([`Proyecciones_Y_Autorizacion.md`](Proyecciones_Y_Autorizacion.md), «Acciones a la puerta») |
| Iniciar un combate a `radioProteccion` (10) | **nadie** (ni jugadores ni bandidos) | `Combate.md` §2 |
| Abrir un alijo | héroe de una Facción **sin asentamientos** o sin Facción | `Generacion_Del_Mundo.md` §12 |

## 9. Parámetros

<!-- parametros:MERCENARIOS -->
```json
{
  "separacion": 600,
  "margenBorde": 60,
  "intentosColocacion": 2000,
  "salSemilla": 1835364963,
  "racion": {
    "cadaMinutos": 30
  },
  "radioExclusionFundar": 60,
  "radioProteccion": 10,
  "origenes": 3,
  "edificiosFijos": [
    "taberna",
    "vivienda",
    "vivienda",
    "vivienda",
    "vivienda",
    "vivienda",
    "vivienda",
    "vivienda",
    "vivienda",
    "vivienda",
    "vivienda",
    "vivienda",
    "vivienda",
    "vivienda",
    "vivienda",
    "vivienda",
    "vivienda",
    "mercado"
  ],
  "edificiosMilitares": [
    "barracon",
    "galeriaDeTiro",
    "caballerizas"
  ],
  "layout": {
    "radioLocal": 60,
    "nivelMercado": 1
  },
  "margenBosque": 100,
  "pegadoAlBorde": 10,
  "poblacionPorVivienda": 10,
  "poblacionPorHora": 30,
  "poblacionPorHeroe": 30,
  "oroPorSoldadoDeLeva": 0,
  "recargo": 1.5,
  "descuentoSinAsentamientos": 0.6,
  "nivelEdificios": 3,
  "valorEquipoEnOro": 8,
  "tecnologia": {
    "porcentajeFacciones": 0.5,
    "horasTrasLaPrimera": 72
  },
  "mercado": {
    "cadaHoras": 3,
    "proporcionRepone": 0.03,
    "topePorBien": 300,
    "stockInicial": 100,
    "pilas": {
      "madera": 300,
      "piedra": 60,
      "trigo": 300
    },
    "cupoDiario": {
      "madera": 60,
      "piedra": 10,
      "alumbre": 20,
      "cobreArsenical": 20,
      "casiteritaPura": 20,
      "hierroMeteorico": 20,
      "pielDeToro": 20
    },
    "precioFijo": {
      "alumbre": 50,
      "cobreArsenical": 50,
      "casiteritaPura": 50,
      "hierroMeteorico": 50,
      "pielDeToro": 50
    },
    "margen": 1.3,
    "fueraDeVenta": [
      "carne",
      "leche",
      "uva",
      "aceituna",
      "cebada",
      "sesamo"
    ]
  },
  "refundacion": {
    "porcentajeCoste": 0.4,
    "excluir": [
      "oro"
    ]
  }
}
```
<!-- /parametros -->

(`RECLUTAMIENTO_ORO_POR_BANDA` y `ORO_POR_CABALLO` en [`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md) §12; `REPUTACION.umbralBajoParaComision` (−40) y `factorComisionPorReputacionBaja` (1,5) en [`Diplomacia_Facciones.md`](Diplomacia_Facciones.md); `MERCADO_PUESTOS_POR_NIVEL` en `constants.ts`.)

## 10. Invariantes

| Invariante | Test que lo vigila |
|---|---|
| Colocación: separación mínima, lejos del borde, misma seed ⇒ mismos, nunca sobre agua, pegados a un bosque | `engine/__tests__/mercenarios.test.ts` |
| Población: el tope son sus viviendas por lo que da cada una más 30 por héroe residente y recupera 30 por hora; más viviendas, más tope; lo gastado se recupera sin ningún evento | `engine/__tests__/reclutamientoMercenario.test.ts` |
| Qué se recluta: edificio y tecnología; la tecnología del campamento por porcentaje de Facciones o por plazo; sin Facciones manda el plazo | `reclutamientoMercenario.test.ts` |
| Precio: oro de la banda, caballos y equipo × recargo; la mala reputación lo encarece; sin asentamientos lo abarata; una leva cuesta 1 por soldado sin nada de eso | `reclutamientoMercenario.test.ts` |
| Reclutar: crea la escuadra, cobra del almacén personal o del carro y gasta población; repone solo lo que falta; se une a la columna si cabe en el Liderazgo (contando lo que ya lleva en una columna); rechaza no residente, tropa que no ofrece, sin oro, sin reclutas, al tope | `reclutamientoMercenario.test.ts` |
| Planta: todo colocado, con calles, sin solapes y dentro de la empalizada; determinista y distinta por campamento | `engine/__tests__/layoutCampamento.test.ts`, `contratos/v1/__tests__/contratos.test.ts` |
| Residir y reubicar de una ruina | `session/__tests__/residenciaMercenaria.test.ts` |
| Mercado de campamento | `engine/__tests__/mercadoMercenario.test.ts` |

## 11. Casos límite y decisiones que parecen raras

- **La población gastada no se paga con tiempo de tick**: se recupera al mirar, así que un campamento sin visitas durante días está lleno sin que haya corrido nada.
- **Reclutar aquí no pide reserva de trigo ni población de plaza**: el campamento cobra todo en oro y gasta solo sus reclutas; por eso es la vía para recomponerse de quien no alcanza una tropa por edificio o materiales.
- **Una Facción sin plazas paga menos** (`descuentoSinAsentamientos`) **y una de mala reputación paga más** (×1,5): los dos factores se multiplican.
- **La escuadra reclutada puede nacer ya en la columna** si cabe en el Liderazgo; si no cabe, nace en el campamento aunque el héroe tenga la columna a la puerta.
- **«Una escuadra por tropa»** cuenta también la que esté en la columna a la puerta (se repone allí).
- **El Centro Urbano no existe en el campamento**: lo que sale de él no se recluta aquí, salvo las tres levas de escalón 1 (§5.1); la milicia de lanceros la da la misión H1.
- **La empalizada no defiende**: es decorado; la protección real es el radio `radioProteccion`, donde nadie inicia combates.

## 12. Divergencias

Ninguna abierta.

## Decisiones del autor del 2026-10-27 (paridad con TypeScript)

- Descartado como recorte (el autor, 2026-10-27): un campamento de mercenarios está abierto a todos, sin puerta ni vetos.
- **Lo que cobra el campamento, en el contrato** (pedido por el cliente de jugador, 2026-10-27): el `CampamentoMercenarios` de `CAMPAMENTO` lleva `precios_mercado`, el precio de cada bien en venta (ppm de oro por unidad, el mismo que cobra `comprarEnCampamento`: el precio de la tabla de precios del minuto, Comercio_Caravanas §3.1, × `MERCENARIOS.margen`) y, solo para quien reside en él, `reclutables`: cada tropa de su edificio militar a su nivel, con su precio por soldado para ese héroe (recargo, reputación de su Facción y descuento sin plazas, antes de redondear), el de una escuadra completa ya redondeado y si su tecnología está desbloqueada. El tope de reclutas es `poblacion.maximo`. Como los precios cambian sin que cambie la versión (la tabla de cada minuto, la reputación), la sesión los compara en cada reparto (leer la tabla es barato) y manda el campamento cuando cambian. No van en la `VISTA` ni en `ADMIN`.

## Catálogo de eventos

Los códigos de los hechos de dominio de este documento (4H T5, 2026-10-23; contrato 05 §8). La prueba `crates/nucleo/tests/catalogo.rs` lee el bloque de cada documento de `Docs/Mechanics` y exige que todo código que emite el núcleo esté en alguno, y que los que el núcleo aún no emite figuren como paridad pendiente en `Docs/Mecanicas a desarrollar.md`. El núcleo los emite todos.

<!-- eventos -->
```json
[
  "mercenarios.reclutado", "mercenarios.repostado"
]
```
<!-- /eventos -->

# Proyecciones y autorización

> **Reescrito el 2026-10-13** en lo que cambia con la reconstrucción; el resto es la autorización y la proyección tal como son y pasa al contrato 05. Ver §«Cambios de la reconstrucción» al final.

> **Implementado en Rust (2026-10-20, fase 4B-1), autorización provisional de los héroes.** Cada orden de un héroe la da su `cuenta` (`Peticion.actor`) o la administración; «fuera del mundo» bloquea todo menos `conectarse` (`heroe.fuera_del_mundo`); la presencia que pide `reclutarTropa` es `ubicacion = asentamiento` de esa plaza. Quién manda en una plaza está en §5.1. Las proyecciones y los canales del héroe son de la fase 4H.

> **Implementado en Rust (2026-10-20, fase 4B-2), autorización y proyección de las columnas.** Las 22 órdenes nuevas (69-90, `Movimiento_Ejercitos.md` y `Presencia_Y_Convocatoria.md`) las da la **cuenta del héroe** que las nombra (o la administración); un héroe fuera del mundo solo puede conectarse. Para una columna: `marcharA` y `estacionarEjercito` las da su **Líder** a bordo (no desde dentro de un lugar, no una formación, `columna.en_formacion`), la administración puede con todas; `comerciarEnPlaza` y `fundar`, también su Líder; `adjuntarCaravana`, `aparcarCaravana` y `entregarMateriales`, cualquier participante; las de convocatoria, la cuenta del héroe (cancelar, responder a una petición y partir son del Líder de la convocatoria). Lo demás (política, distancia, Facción, existencias) lo valida el núcleo antes de tocar nada y sus rechazos, con sus códigos propios, están en las notas de cada documento. **Una columna pertenece a las cuentas de todos sus participantes** (`sesiones`): las ve y recibe sus eventos cada una. La entidad `Ejercito` del contrato lleva `participantes`, `tipo`, `lider_id`, `politica_de_union`, `peticiones_de_union`, `escuadron_ids`, `suministro`, `viveres` y `capacidad_viveres`, `formacion_expira_en_ms`, `caravanas_adjuntas_ids`, el estado y el plan; los ids son `heroe-N` y `ej-N`. **Aún no:** la baja de una columna disuelta en un delta (las proyecciones y la fase 4H completa), la visión por bandera con soldados (`alcance_de_vista` ya la calcula), `ordenAtacar` y los eventos de combate.

> **Implementado en Rust (2026-10-23, fase 4H T3a), los ámbitos de la sesión.** Los canales de vista de §7.3 pasan a ser los ámbitos del contrato 05 §3, que el servidor abre y cierra solo (`sesiones/ambitos.rs`): `HEROE` (el héroe de la cuenta), `FACCION`, `ASENTAMIENTO` (el interior: ciudadano de la Facción dueña y dentro, la regla de `vista/asentamiento/<id>`), `CAMPAMENTO` (dentro o, desde el 2026-11-10, con su columna parada a su puerta), `VISTA` (la Facción, con el rectángulo de `CambiarVista`; sin Facción no hay) y `ADMIN` (solo administración; nadie más ve `ADMIN`, y la administración no abre los demás). Perder el derecho (salir de la plaza, cambiar de Facción, la ruina de la plaza) manda `Revocado{sin_derecho | ya_no_existe}` en el mismo reparto que lo causa y ganarlo manda la `Foto`; la reanudación decide por ámbito con `Hola.versiones_conocidas` (foto si el héroe cambió desde esa versión en los que dependen del sitio). El jugador sin héroe recibe `campamentos_para_elegir`. **Aún no** (T3b-T3e): el contenido de `FACCION` y `CAMPAMENTO`, el interior completo de la plaza, la niebla en `VISTA`, el resto del estado en `ADMIN` y las audiencias de eventos (hoy solo por `HEROE`).
>
> **Implementado en Rust (2026-10-23, fase 4H T3b), el contenido de `HEROE` y `FACCION`.** Del `heroe`/`ejercitos`/`caravanas`/`convocatorias`/`ordenes`/`acuerdos` de §6.3 salen las entidades del contrato 05: el héroe de la sesión con sus escuadras y loadouts (`Heroe` con `cupo_guarnicion`, Liderazgo de cada loadout y residencia derivados; nombre, clase, género y avatar por defecto hasta que Conquest publique su catálogo), las columnas en que participa alguna cuenta del héroe, las caravanas adjuntas a ellas o que escolta con una escuadra suya y las batallas en que combate (`HEROE`); y la Facción con sus ciudadanos, relaciones y tecnologías del andamiaje, sus plazas en resumen, su flota completa, sus pueblos y avanzadas (con sus obras de mapa), sus órdenes de mercado con historial y sus convocatorias con las peticiones redactadas (el Líder ve todas, cada solicitante la suya) (`FACCION`). **Quién recibe qué** lo decide una función pura del estado (`proyeccion::audiencia`) que el núcleo evalúa al cerrar cada versión y deja en el registro de cambios junto a los ámbitos de los que cada entidad salió (`CambioVersion.pertenencias`): así llega el `QUITA` de lo que desaparece (una columna disuelta, una caravana perdida) o cambia de dueño (una plaza conquistada). Los cambios viajan completos (`reemplaza = true`). La reanudación por versión de `HEROE` y `FACCION` es siempre por deltas. **Aún no** (T3d-T3e, T5; el interior, el ticket y el informe de inspección llegaron en T3c y T4): la niebla, lo ajeno redactado y las audiencias de eventos. Dudas y recortes: filas «Contrato (4H, T3b)» de `Docs/Mecanicas a desarrollar.md`.

> **Implementado en Rust (2026-10-23, fase 4H T3c), el contenido de `ASENTAMIENTO` y `CAMPAMENTO`** (foto `BAN22`). `vista/asentamiento/<id>` del TypeScript (el interior sin `edificios` más `edificios` como colección y `trazado`) pasa a ser **una** `Asentamiento` completa más los `Pueblo` de la plaza, y `admin/campamento/<id>` / la escena del campamento, **un** `CampamentoMercenarios` (`proyeccion::interior`). La plaza (y, desde el 2026-12-07, el campamento en `CAMPAMENTO`: `sesiones::ambitos::cambios_de_campamento`, recorte de tráfico) viaja como **cambio parcial con máscara de campos** (decisión 2 del autor: la sesión recuerda la plaza que tiene el cliente y manda solo los campos que cambiaron; una reanudación, la plaza entera) y el campamento y lo demás, completos. El almacén y la población van en escalones con la tendencia «+N/min» (decisión 3: el neto real del último paso de minuto, `tendencia` de la economía de la plaza, que entra en la foto: `BAN22`). El paso de minuto **no marca nada ni sube la versión del mundo** (con sesiones o sin ellas): el interior de la plaza lleva su propia secuencia, `Asentamiento.version_interior` (`Nucleo::version_interior`), que la sesión compara con la que recuerda del cliente y con la que este trae al reanudar (`Hola.versiones_interiores_conocidas`; contrato 05 §7); quién entra, sale, se muda o aparca marca la plaza o el campamento donde cambió (`Clase::Interior`, `nucleo/interiores.rs`, solo con sesiones y dentro de una versión que ya se cierra por otra razón). `ASENTAMIENTO` y `CAMPAMENTO` se reanudan siempre por deltas. Si una plaza en la vista de Facción o un campamento de mercenarios se tocan sin cambio visible pero sube su versión, va un delta solo con la versión (`sesiones/ambitos.rs::delta`, `proyeccion/interior.rs::CampamentosRepartidos::cambio`). Dudas: filas «Contrato (4H, T3c)» de `Docs/Mecanicas a desarrollar.md`.

> **Implementado en Rust (2026-10-23, fase 4H T3d), el ámbito `VISTA` con niebla** (foto `BAN23`). `vista/mapa` del TypeScript (§6.3, la capa «mapa», con lo de la capa «héroe» que es del mapa) pasa a ser el ámbito `VISTA` del contrato 05: `VISTA:f-N` para el ciudadano de una Facción y, sin bandera, `VISTA:heroe-N` (la niebla personal del héroe, que T3a dejaba sin vista), siempre dentro del rectángulo de `CambiarVista`. Lo que se ve lo decide `proyeccion::vista::Mirada` (una por perspectiva, para todas sus sesiones): los ojos propios y los de los aliados, las Miradas abiertas, lo explorado (la memoria más lo que cada columna propia lleva andado sin grabar) y lo recordado; `Mirada::contenido` da cada entidad con su **sello** (versión y, de lo ajeno que anda, dónde acaba el tramo que se le mandó) y la sesión recuerda los sellos que tiene el cliente (`Mapa`): **la `VISTA` no sale del registro de cambios** sino de comparar lo que se ve con lo que el cliente tiene, tras cada reparto y en un muestreo de 250 ms de mundo que no toca el estado (`ACTUALIZA` de lo que entra o cambia, `QUITA` de lo que sale de la vista o del rectángulo, `NieblaProyectada` cuando cambia). Lo propio viaja como en `FACCION`/`HEROE` (la columna entera, la ficha de la plaza, los pueblos y avanzadas con sus obras) y lo ajeno, con las formas públicas de la tabla de abajo (`EjercitoAvistado`, `CaravanaAvistada` → `Caravana.recursos_avistados`, `AsentamientoAvistado`, `HeroePublico` → `Heroe.escuadras_que_lleva`, `BatallaVisible` → `propios::batalla` del espectador) más `FichaConocida` (plazas, pueblos y avanzadas recordados), `CampamentoBandidos`, `CampamentoMercenarios` (los explorados y el suyo), `ZonaFaccion`, `RedCaminos` (aristas exploradas), `MiradaIntel` e `InformePlaza`. La vista no se reanuda: se pide con `CambiarVista` al reconectar. Desde el 2026-12-07 (recorte de tráfico) la vista se pone en pausa con el mapa cerrado (`CambiarVista.pausa`: solo lo que hay a 100 u del héroe, sin niebla; al volver, una `Delta` con lo que cambió), y las fichas conocidas y la intel comprada van siempre, aunque caigan fuera del rectángulo (contrato 05, «El mapa cerrado»). Desde la tanda 5 (2026-12-07) lo que el cliente ya tiene le llega con solo los campos que cambiaron (la sesión guarda de cada entidad una huella por campo; contrato 05 §5), y por el mapa va solo lo que se pinta: de cada pieza del equipo de un héroe ajeno, cuál es; de un campamento de mercenarios visto desde fuera, dónde está, su origen y sus edificios (su mercado, tablón, fondos, cupo y población, solo en `CAMPAMENTO`). Quién está dentro de un campamento (`presentes_ids`) ya no le llega al jugador ni en `CAMPAMENTO`: solo a la administración. `comprarMirada` y `comprarInformePlaza` existen (comandos 126-127): las da la cuenta del héroe, que tiene que estar dentro del lugar de la taberna (una plaza de su Facción o un campamento); DUDA: el cargo (Rey, Embajador, Gobernador) de §5 es del sistema 5. Dudas y recortes: filas «Contrato (4H, T3d)» de `Docs/Mecanicas a desarrollar.md`.

> **Implementado en Rust (2026-10-23, fase 4H T3e), el ámbito `ADMIN`** (sin cambio de foto; esquema aditivo: `Batalla.asignacion`). `vistaAdminDeEstado` y los canales `admin/*` de §6.1 y §7.3 pasan a ser **un** ámbito del contrato 05, `ADMIN:`, que solo abre una sesión `CLIENTE_ADMIN_WEB` (lo que otra clase de cliente diga conocer de él se ignora; la administración no abre ningún otro ni tiene vista). Lleva **todo el estado, sin niebla ni redacción**, con las proyecciones de los ámbitos de jugador vistas por la administración (`propios::Espectador::Admin`): cada plaza **con su interior** (lo que en el TypeScript era `admin/asentamiento/<id>`, con su secuencia interior y su máscara por minuto), todas las columnas, héroes (con sus escuadras, loadouts, almacén personal e informes de inspección), Facciones con sus tecnologías y relaciones, caravanas, pueblos, avanzadas y obras (también las huérfanas), órdenes de mercado con su historial, convocatorias con **todas** sus peticiones, campamentos de mercenarios (`admin/campamento/<id>`) y de bandidos, y batallas **enteras** (ticket, incorporaciones, resultado) con la asignación que ganó **sin tokens** (`tokensParticipante` vacío, como aquí; nunca `asignacion_propia`). Y todos los eventos (`admin/eventos`). Se reparte del registro de cambios (todo lo que toca cada versión; ninguna entidad entra ni sale de `ADMIN` sin cambiar) y se reanuda por deltas, con la secuencia interior de cada plaza en `Hola.versiones_interiores_conocidas` bajo `ASENTAMIENTO:as-N`. La versión y el hash del mundo son los mismos con sesiones de administración y sin ellas. **Aún no**: `preciosReferencia`, `relojDeMundoIntervaloMs` (el reloj va en la `Bienvenida` y en `Aviso{reloj.cambiado}`), `titulos`, Aedas, el historial de cada héroe (`admin/heroe/<id>`), la memoria de la niebla de cada Facción (lo explorado, las fichas, las Miradas y los Informes de plaza), `RedCaminos` y las zonas fundidas. **Un solo rol de administración** (§2.2). Dudas y recortes: filas «Contrato (4H, T3e)» de `Docs/Mecanicas a desarrollar.md`.

> **Implementado en Rust (2026-10-25, 6G), la tecnología y los Aedas en el contrato** (sin cambio de foto; esquema aditivo; `Sistema6_Contraste_y_Plan.md` (retirado el 2026-11-23; sigue en git), «Avance de 6G»). `tecnologia` de §6.3: en `FACCION`, `TecnologiasFaccion` entera (aparecidas, adoptadas, reveladas, el detalle de cada revelada con su descubridora y `cumplidas[i]`, y las épicas posibles), y en `HEROE` la **forma pública** del estado de tecnología del mundo (`EstadoTecnologia`, entidad nueva `ESTADO_TECNOLOGIA`: la Era, `era_desde_ms`, los logros cumplidos como `{contador, umbral, en}` sin id de tecnología, lo cantado con su descubridora y, desde el 2026-11-06 (pedido del autor), los contadores en curso, renovados con el muestreo de la vista cuando suben), la misma para todos; qué tecnología abre cada logro (`logros`), solo `ADMIN` (decisión Q6). `aedasResidentes`: `AedaResidente` en `FACCION` de la dueña (`Clase::Residente`, la 19.ª del registro), con su épica y sin `claves`. `aedasAvistados`: `AedaItinerante` en `VISTA`, redactado como una columna ajena (posición, tramo visible del plan y plaza; Niebla_De_Guerra §5.4), desde el muestreo. `alijos`: `Alijo` en `HEROE`, los que tiene a la vista si puede buscarlos, renovados con el muestreo de la vista. `ADMIN`: el estado de tecnología entero, los residentes con sus claves y los itinerantes enteros, comparados en cada reparto (no pasan por el registro). Diez hechos tipados nuevos cubren los quince códigos del sistema 6 (contrato 05 §8).

> **Implementado en Rust (2026-10-27, fase 7, paridad con el TypeScript), lo que quedaba de la proyección** (sin cambio de foto; esquema aditivo). (1) Una escuadra dentro de una avanzada sale `ContenedorEscuadron.avanzada_id` (`av-N`), no «en el campamento». (2) `Avanzada.almacen_por_recurso`: el almacén de la avanzada por recurso, con los recursos que tienen capacidad (el campo `almacen`, una sola `Existencia`, queda sin uso). (3) Los héroes de campo de una cuenta llegan enteros al `HEROE` del héroe de la sesión de esa cuenta, como el suyo. (4) `ADMIN` lleva también lo que no es una clase del registro de cambios: la memoria de la niebla de cada Facción (`MemoriaFaccion` `f-N`: lo explorado en bytes, sus fichas por id de sitio y sus Informes de plaza), las Miradas que aún enfrían su zona, la `ZonaFaccion` fundida de cada Facción con plazas y la `RedCaminos` entera con todas las rutas vigentes. La sesión guarda una huella de cada una y manda (en cada muestreo de la `VISTA` y en cada paso de minuto desde el 2026-12-08; antes, en cada reparto) `ACTUALIZA` de las que cambiaron y `QUITA` de las que ya no están (`vista::huellas_de_admin`). (5) Un informe de inspección caducado se retira con `QUITA` del `HEROE` que lo tenía. La ruta comercial del carro de acarreo de un pueblo lleva `destino_id = pueblo-N`. Queda un recorte: el almacén de un pueblo en `FACCION` solo se refresca con su último cambio discreto (fila «Contrato (4H)» de `Docs/Mecanicas a desarrollar.md`).

> **Implementado en Rust (2026-10-24, fase 4H T7), la matriz y lo que faltaba proyectar.** La matriz de §5.1 es la autorización de hoy, orden a orden, declarada en `Comando::autoriza` y comprobada contra este documento por una prueba; la de administración la aplica una sola vez `Nucleo::ejecutar` (antes, cada orden en su sitio). Los rechazos son un catálogo estable (`Docs/Coordinacion/07_Catalogo_de_Rechazos.md`). La vista lleva ya el suelo bajo cada columna propia (`territorioPorEjercito`), el almacén de la plaza propia a cuya puerta se está (`detalleDeAvistados`), la zona de la Facción fundida y la red de caminos con su escalón y las rutas propias; el héroe, el interior que recuerda de su plaza (`plazasRecordadas`); la administración, qué servidor de batalla tiene cada batalla. Lo que falta (de los sistemas 5 y 6 o de Conquest): filas «Contrato (4H)» de `Docs/Mecanicas a desarrollar.md`.

> **Implementado en Rust (2026-10-25, 5H), la política en el contrato.** Todo lo que el núcleo sabe de la política viaja, de forma aditiva (foto **`BAN35`** por los fundadores de cada plaza):
> - **Propuestas** (relación, anexión y fusión): clase nueva del registro de cambios (`Clase::Propuesta`, la 18.ª), a `FACCION` de las dos Facciones de su par y a `ADMIN`, entera (`Propuesta` con su clase y,
>   en `propuesta_por`, **el héroe que la hizo**: 5A-7, como Diplomacia §2.4 y el TypeScript). Viaja mientras está en el almacén, también caducada (caducar no es un hecho: el cliente la descarta por
>   `expira_en_ms`); sale con `QUITA` al contestarla, retirarla, podarla (al añadir otra de su clase) o descartarla el traslado. Lo marca `Nucleo::con_lo_politico`, que compara el almacén antes y
>   después de cada orden de política.
> - **La Liga y el Gran Rey**: `Faccion.liga` (`LigaDeFaccion`: miembros, si tiene vasallaje y su Gran Rey), derivada de las relaciones activas (`politica::liga::liga_de`); cada relación que nace o
>   acaba marca, al cerrar la versión, las Facciones de la Liga de sus dos extremos (`Nucleo::marcar_ligas`). El Gran Rey es además un título (5F).
> - **La Facción ajena en `VISTA`**: la de cada otra Facción (entidad) que nombra lo que se ve (sus columnas, caravanas, plazas, pueblos, avanzadas, fichas y batallas, y las relaciones y los títulos, que
>   son públicos) en su **forma pública** (`propios::faccion_publica`: la Facción sin `experiencia`, `capital_id` ni `capital_designada_en_ms`), sin niebla, reconciliada por su versión
>   (su clave y su sello, una vez por perspectiva). La propia sigue entera en `FACCION`.
> - **El héroe**: `Heroe.faccion_id` (5B-11) y `Heroe.solicitudes_faccion_ids` (las Facciones a las que pidió entrar), en `HEROE` y `ADMIN`; `con_lo_politico` marca al héroe cuyas solicitudes cambian.
> - **La plaza**: `Asentamiento.fundadores_ids` (5B-9; estado nuevo `Asentamiento::fundadores`: quienes la fundaron, el Líder primero; desde el 2026-12-11 mudarse no los quita, es solo un título, y la conquista los
>   borra), en el interior, en la ficha propia de `FACCION` y en `ADMIN` (no en la plaza ajena de la `VISTA`); y en el interior, `permite_reabastecer_aliados` y `ultima_caravana_creada_en_ms`.
> - **Ocho hechos tipados** de la política (`PropuestaDiplomatica`, `PropuestaResuelta`, `RelacionTerminada`, `FaccionesUnidas`, `CargoAsignado`, `TituloCambiado`, `SolicitudDeIngreso`,
>   `CiudadaniaCambiada`), además de `GuerraDeclarada`: 23 tipados en total.
> - **Se retira el alias `FijarAcceso`** (117, 5E-12): ninguna orden del contrato lo daba; el registro de peticiones ya no lo lee. No había campo del `.proto` que reservar.
> Las relaciones rotas siguen sin proyectarse (5D-2: sale con `QUITA` y su hecho dice cómo acabó). Ninguna orden de política da ya `orden.no_disponible` (quedan las cinco del sistema 6).

> **La plaza propia desde fuera (2026-11-04, pedido del autor; Rust).** «Desde fuera se debería poder ver el contenido del almacén a quienes sean de la misma Facción», y la ventana de Facción enseña más de sus plazas. En `FACCION`, al héroe de la Facción de la plaza (no a un mercenario marcado por ella) su ficha lleva además lo de dentro de [`propios::plaza_propia`]: la secuencia interior, la población, el **almacén con su tendencia**, el medidor de mantenimiento, la nutrición, los edificios (estado, nivel, obra y mejora), el ascenso, quiénes residen, la guarnición con el dueño de cada tropa y su cupo, y si la auto-construcción está apagada (`CAMPOS_DE_PLAZA_PROPIA`; desde el 2026-11-19, también lo que comen su población y su guarnición, `comida_poblacion` y `comida_guarnicion`, y desde el 2026-12-02 lo que necesitaban y la saciedad, `necesidad_poblacion`, `necesidad_guarnicion` y `saciedad`). Como el paso de minuto no sube la versión del mundo, `Mesa::propias_al_dia` manda en cada paso, por cada plaza cuya secuencia interior avanzó, un cambio parcial (`reemplaza = false`) con esos campos y nada más: desde el 2026-12-07 (recorte de tráfico) la `Mesa` recuerda la última que mandó de cada plaza y a quien la tiene le manda solo los que cambiaron (ninguno, nada); los demás, todos. La plaza se proyecta una vez por paso para todas las sesiones de la Facción. Sigue siendo solo de dentro (`ASENTAMIENTO`): el trazado, los recintos, quién está dentro, las aparcadas, las misiones y el tablón, la puerta y la reserva (la espera entre caravanas viaja también desde el 2026-11-10: ver el párrafo siguiente). En la `VISTA` la plaza propia sigue con la ficha de siempre (y el almacén a la puerta, §6.3). Prueba: `desde_fuera_quien_es_de_su_faccion_ve_el_almacen_y_lo_de_dentro_de_su_plaza_y_se_le_renueva_por_minuto` (`tests/interior.rs`).

> **Dos espacios de comercio (2026-12-11; Rust, contrato 0.56.0, sin partida nueva).** **`Asentamiento.espacio_comercio_oro_usado` (83)**: lo que tienen apartado las compras activas de la plaza, en el espacio de oro; desde entonces `espacio_comercio_usado` es solo lo de las ventas (el de mercancía) y `espacio_comercio_total` el tamaño de cada uno (Comercio_Caravanas §8.1). Mismo ámbito que los otros dos; `CAMPOS_DE_PLAZA_PROPIA` pasa a 40 campos.

> **Comercio y caravanas (2026-12-11; Rust, foto `BAN77`, contrato 0.54.0).** (1) **`Asentamiento.espacio_comercio_usado` (80), `espacio_comercio_total` (81) y `carros_libres` (82)** (`CarroCaravana`, su índice es el de `asignar_carro_libre` y `destruir_carro_libre`): interior, plaza propia (también en `FACCION`, `CAMPOS_DE_PLAZA_PROPIA` pasa de 37 a 39 campos con los dos espacios) y `ADMIN`; el espacio es lo que tienen apartado las órdenes activas y lo que da el Mercado (1.000, 3.000 o 5.000 unidades; 0 sin Mercado). (2) **`OrdenMercado.apartado`** (12): mercancía en una venta, oro en una compra; solo lo ve la Facción dueña: en las órdenes de plazas ajenas que se ven (en la `VISTA`) va a 0. Nuevo estado **`ORDEN_CANCELADA`** (4). (3) **`Faccion.acuerdos_comerciales`** (28, `AcuerdoComercial { faccion_id, desde_ms }`): público, también en la forma pública de la Facción. La `PropuestaRelacion` lleva el tipo nuevo **`RELACION_COMERCIO`** (4), que no existe como `RelacionPolitica`. (4) **Las órdenes de las plazas de una Facción que comercia con la tuya** (acuerdo comercial, alianza o vasallaje) llegan en vivo por `VISTA`, estén o no en el rectángulo (`Comercio_Caravanas.md` §8.4); el informe de órdenes de la Taberna sigue dándolas pero ya no sirve para tomarlas. (5) Los hechos nuevos `diplomacia.acuerdo_roto` y `comercio.encargo_cancelado` y el dato `perdido` de `mercado.orden_cancelada`, `mercado.orden_expirada` y `mercado.comercio_en_plaza` (Comercio_Caravanas §12, Diplomacia_Facciones §9).

> **Acciones a la puerta (2026-11-10, pedido del autor; Rust).** Lo que el héroe hace a la puerta de un sitio, a bordo de su columna y sin entrar (la puerta: a `radio_puerta` o menos de la posición de la plaza, el pueblo o la puerta del campamento):
> - **El campamento de mercenarios:** con la columna **parada** (sin plan) a su puerta, el héroe tiene su `CAMPAMENTO` como si estuviera dentro: el mercado con sus precios, las tropas que recluta y el tablón (`Nucleo::campamento_a_la_puerta`, en `ambitos::derechos`). Salir del campamento con la columna no lo quita; marchar, sí (`Revocado{sin_derecho}`), y parar otra vez a la puerta lo devuelve con su `Foto`. Como parar y arrancar tocan la columna y no al héroe, el reparto sincroniza además los derechos de las sesiones cuyo héroe va a bordo de una columna tocada (`Mesa::a_bordo_de`). Las órdenes del campamento ya valían a su puerta (`campamento.lejos`).
> - **El mercado interno y la flota de la plaza propia:** las órdenes de mercado (`colocar_orden_mercado`, `cancelar_orden_mercado`), las de la flota que manda su origen (crear, carros, animales, mover carros, renombrar, preparar y cancelar caravanas) y los encargos (`encargar_caravana`, `cambiar_encargo`, `cancelar_encargo`, `detener_encargo`, `tomar_orden_a_distancia`) valen también **con la columna a la puerta**: la matriz es la misma (residir y el cargo) y solo «estar dentro» pasa a «dentro o a bordo de una columna a su puerta» (`Comando::vale_desde_la_puerta`, la vista `DesdeLaPuerta` de `nucleo/cargos.rs`). Las de una caravana aparcada (`puedeOperarAparcada`), las obras y las demás órdenes de plaza siguen pidiendo estar dentro. Lo que el panel necesita le llega por `FACCION`: las órdenes y la flota ya iban; la ficha de la plaza propia lleva además `ultima_caravana_creada_en_ms` (`CAMPOS_DE_PLAZA_PROPIA`).
> - **La guarnición de la plaza propia:** `asignar_guarnicion` y `retirar_guarnicion` con la columna a la puerta de una plaza de su Facción ([`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md) §7).
> - **La guarnición de un pueblo o aldea de su Facción:** `guarnecer_pueblo` y `retirar_de_pueblo` con la columna a la puerta del pueblo ([`Economia_Construccion.md`](Economia_Construccion.md) §14.0.1).
>
> Pruebas: `con_la_columna_parada_a_la_puerta_de_un_campamento_se_tiene_su_ambito_y_al_marchar_se_pierde` (`tests/ordenes_mundo.rs`), `el_mercado_y_la_flota_se_mandan_tambien_con_la_columna_a_la_puerta_y_las_obras_no` (`tests/cargos.rs`), `de_la_puerta_de_una_plaza_de_su_faccion_se_guarnece_y_se_recoge_con_la_columna` (`tests/heroes.rs`) y `a_la_puerta_con_su_columna_tambien_se_deja_y_se_recoge_la_guarnicion_del_pueblo` (`tests/pueblos.rs`).

> **La taberna regional (2026-11-08, tanda 69; Rust).** (1) **`FACCION` propia lleva `Faccion.informes_region`** (campo 26): por cada informe de región comprado y no repetible aún, `InformeRegion { region, tipo (plazas | ordenes), comprado_en_ms, caduca_en_ms (solo el de órdenes), libre_en_ms }` (`proyeccion/propios.rs::informes_de_region`); comprar uno toca la Facción (`Clase::Faccion`) y la reparte a sus sesiones. La **forma pública** de otra Facción los lleva siempre vacíos (`faccion_publica`), como las misiones o los miembros; `ADMIN` los lleva. (2) **El interior de una plaza con Taberna activa lleva `Asentamiento.mercenarios_region`** (campo 51): el tablón gratis de los campamentos de su región (`OfertaMercenario`, con `campamento_id` nuevo, campo 7); solo en `ASENTAMIENTO` y `ADMIN`, nunca en la plaza avistada ni sin Taberna (`proyeccion/interior.rs`). (3) **Las órdenes ajenas en la `VISTA`** también por un informe de órdenes vigente (§10). Las filas de autorización de `comprar_informe_region` y `tomar_orden_a_distancia` están en §5.1; el permiso de contratar con `almacenPlaza` es el de `contratar_mercenario` más la condición de `compraIntel` de la plaza (Mercenarios_Por_Contrato §3.3), y desde el 2026-11-12 también el de contratar con `fondoPlaza`, el fondo de monedas de la plaza, con los mismos firmantes (el Rey, el Embajador o el Gobernador, dentro; §5.1 del mismo documento).

> **Mercenarios por contrato (2026-11-01, en Rust; [`Mercenarios_Por_Contrato.md`](Mercenarios_Por_Contrato.md) §10).** Un mercenario contratado (marcado) **no abre el ámbito `FACCION`**: lo suyo le llega por su `HEROE`, que lleva su contrato y su orden (`Heroe.contrato`), su ficha entera (`Heroe.ficha_mercenario`), la `Faccion` que le paga en su forma pública (`propios::faccion_publica`) y las entidades **de esa Facción** a las que apuntan su contrato o su orden (plaza, pueblo, avanzada, caravana, ejército, convocatoria; `audiencia::de` mira solo los marcados de la Facción dueña). Le llegan al firmar o al recibir la orden y salen con `QUITA` al acabar (el núcleo toca el objetivo). Su `VISTA` es la personal. Desde el 2026-12-03 los contratos de plaza ya no van en `Faccion.contratos` (campo retirado): cuelgan de su plaza y van en `Asentamiento.contratos`, en su interior, en la plaza propia de la `FACCION` y en `ADMIN`, y los ciudadanos sin marca reciben además la marca de cada miembro en `FACCION` (`MiembroFaccion.marca`); en la `VISTA`, el héroe público lleva la marca (`Heroe.contratado`) y la ficha reducida; el `CAMPAMENTO` (desde dentro) lleva el tablón (`CampamentoMercenarios.tablon`) con la tarifa de cada plazo. Las órdenes de los mercenarios están en la matriz de §5.1. Un mercenario es del motor y no tiene cuenta: no manda ninguna orden, y se le ven como a cualquier héroe sin `jugador_id`.

## 1. Alcance y fuentes

Cubre **quién puede hacer qué** y **qué ve cada uno**: los roles técnicos y las superficies del servidor, el camino de un comando desde la petición hasta el motor, los predicados de pertenencia en los que se apoya la autorización, **la matriz de autorización** (en Rust, las 258 órdenes del contrato y los 291 comandos del núcleo, §5.1, cuentas al día el 2026-12-23; la del TypeScript, de 122 comandos, en §5.2), lo que el servidor proyecta a cada audiencia (administración, jugador, eventos) y cómo se reparte por los canales de tiempo real (foto + delta).

- **Verificado contra:** `3d19d31` (2026-10-12).
- **Fuentes:** `acceso/tipos.ts`, `acceso/rolesDePartida.ts`, `acceso/servicioAutenticacion.ts`, `engine/pertenencia.ts`, `session/comandos/autorizacion.ts`, `session/comandos/registro.ts`, `session/comandos/tipos.ts`, `session/proyecciones/jugador.ts`, `session/canales.ts`, `session/vistas/{segmentos,diff,movimiento}.ts`, `session/estado.ts` (`vistaAdminDeEstado`), `server/rutas/*.ts`, `server/difusion/{hub,difusorDeVistas}.ts`, `server/runnerDePartida.ts` (`ejecutar`).
- **Canon:** [`Docs/Game/2_Sistema_Politico_Facciones_y_Cargos.md`](../Game/2_Sistema_Politico_Facciones_y_Cargos.md) 2.2 (cargos) y 2.5 (la ciudadanía habilita, la presencia ejerce), [`Docs/Game/1_Sistema_de_Mundo_y_Territorio.md`](../Game/1_Sistema_de_Mundo_y_Territorio.md) 1.10 (el héroe está situado). El contrato con los clientes está en `Docs/Coordinacion/` (`02`, `03`); la arquitectura de identidad, en `typescript-final:Docs/Arquitectura/5_Contratos_Identidad_Permisos.md`.
- **No está aquí** (está en su documento):
  - **Las reglas de la niebla** (qué se ve ahora, qué se recuerda, ojos, visión compartida, Miradas) → [`Niebla_De_Guerra.md`](Niebla_De_Guerra.md) §3–§5. Aquí solo se dice dónde encaja cada una en la proyección.
  - **Qué hace cada comando por dentro** → el documento de su familia (la tabla de §5 dice cuál).
  - **El ciclo de la batalla de Unity** (rutas `/v1/batallas/*` que usa el servidor de batalla, el candado, aplicar el resultado) → `Batalla_Unity_Ciclo` (pendiente). Aquí solo se nombra su lugar en el camino de un comando (§3).
  - La persistencia, el diario, los respaldos, la auditoría en disco y la telemetría: son de despliegue, no del juego.
  - El generador aleatorio: ninguna de estas piezas lo consume.

## 2. Actores

### 2.1 Identidad

```
Usuario            { id, creadoEn, deshabilitado }                 una cuenta, fuera de cualquier partida
IdentidadVinculada { usuarioId, proveedor, sujetoId, email? }      N identidades por Usuario
Sesion             { id, usuarioId, emitidaEn, expiraEn }          credencial activa; dura DURACION_SESION_MS
Membresia          { usuarioId, gameId, jugadorId|null, rol, desde, hasta?, motivoFin? }
                   — UNA por (Usuario, partida). Vigente si hasta == null ∨ hasta > ahora (`esVigente`).
```

- **Login** (`POST /v1/sesiones`, cabecera `Authorization: <esquema> <credencial>`): el proveedor del esquema verifica la credencial; se busca el `Usuario` de esa identidad externa y, si no existe, **se crea** (y se vincula la identidad). Un usuario `deshabilitado` es rechazado como credencial inválida. **Cada login emite una sesión nueva**; nunca reutiliza otra. Una credencial que falla, un esquema sin proveedor o una cabecera mal formada responden 401.
- **Resolver la sesión** (`Authorization: sesion <id>`; en WebSocket también `?sesion=<id>`, porque un navegador no puede poner cabeceras en el *handshake*): la sesión existe, `expiraEn > ahora` (ISO 8601, comparación lexicográfica) y su usuario no está deshabilitado. Si no, no hay actor (401).
- **Alta de cuenta** (`POST /v1/registro`, proveedor `clave`: nick + contraseña): el nick se normaliza (recortado, en minúsculas) y es la clave de búsqueda y el `sujetoId`. Con `CODIGO_REGISTRO_BOTS` configurado y coincidente, la cuenta es **de bot** (`bot: true`) y se salta el código de invitación; si no, con `CODIGO_REGISTRO` configurado hace falta que coincida (si no, 403); sin él el registro está abierto. No devuelve sesión: el cliente hace login después. Nick repetido = 409; datos inválidos = 400.
> **Implementado en Rust (2026-10-26, fase 7, 7B): el servicio de acceso mínimo** (`crates/acceso`, servido por `bronzeage-servidor` en el mismo puerto que el WebSocket). Alta y login como arriba, con estas diferencias: el login es `POST /v1/sesiones` con `{nick, clave}` en el cuerpo JSON (no por cabecera) y devuelve `{token, cuenta_id, nick, bot, admin, expira_ms}` (`admin`, booleano, también en las respuestas de `POST /v1/registro` y `GET /v1/sesiones/actual`); el token es opaco (32 bytes al azar, en hexadecimal) y va en `Hola.token`; `GET /v1/sesiones/actual` con `Authorization: sesion <token>`; el nick tiene de 3 a 32 caracteres (letras, cifras, `_`, `-`, `.`) y la clave de 8 a 128 (decisión técnica); las claves con Argon2id. El id de la cuenta (`u-N`) es el `cliente_id` de la sesión y la cuenta del héroe. **Qué clase de cliente abre cada cuenta**: la de bot, solo `CLIENTE_BOT` (rol `jugador`, sin ningún privilegio); la humana, `CLIENTE_UNITY`; la humana con la marca `admin`, además `CLIENTE_ADMIN_WEB` como `administrador_global`. **La marca `admin` vive en la cuenta** (`cuentas.jsonl`, una línea por cada cambio); desde el 2026-11-08 ya no existe la variable de entorno `ADMINISTRADORES`. Un bot nunca es administrador, y la partida nunca se queda sin ninguno. **Cómo nace el primero**: si al arrancar no hay ninguna cuenta administradora, el servidor imprime en su consola un código de un solo uso (solo en memoria, no se guarda); quien se registra con ese código (`POST /v1/registro` con `codigo`) nace administrador y lo gasta. **Después**, un administrador da y quita la marca con `GET`/`PUT /v1/admin/administradores` o por la entrada estándar del proceso (`admin dar <nick>`, `admin quitar <nick>`). Aún no hay membresías por partida (el moderador y el administrador de la partida), ni cuentas deshabilitadas, ni cierre de sesión. Desde el 2026-11-08: `DELETE /v1/sesiones/actual` cierra la sesión y anula ese token (también tras un reinicio) y corta las conexiones WebSocket abiertas con él, y los cálculos de Argon2 van acotados a los núcleos del servidor (`503 ocupado` si no hay turno en 2 s). **En disco**: `cuentas.jsonl` y `sesiones.jsonl` en la carpeta del servicio, una línea por alta, por cambio de la marca `admin`, por login o por cierre de sesión (la del token, con `expira_ms: 0`), con `sync_data` antes de contestar; de la sesión solo se guarda el SHA-256 del token. Al abrir, de una cuenta manda su última línea (igual que de un token) y `sesiones.jsonl` se reescribe sin las caducadas ni las anuladas: los tokens sobreviven a un reinicio.
>
> **Implementado en Rust (2026-11-11): las cuentas de servidor de batalla.** Con `CODIGO_REGISTRO_SERVIDORES` en el servidor, quien se registra con ese código tiene una cuenta **de servidor de batalla** (`servidor: true` en las respuestas de alta y login, en `cuentas.jsonl` y en `GET /v1/admin/partida`, que cuenta cuántas hay). Su token solo abre `CLIENTE_SERVIDOR_BATALLA` (rol `jugador`), nunca es administradora (`400 es_servidor` al darle la marca) y su id es el servidor de las batallas que asigna. Sin el código no hay ninguna. Es la cuenta del lanzador ([`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md) §8.8); sustituye a la lista `SERVIDORES_BATALLA` del TypeScript.

> **Implementado en Rust (2026-10-26, fase 7): las rutas de administración del proceso** (`crates/servicio/src/admin.rs`), solo para una cuenta con la marca `admin` por `Authorization: sesion <token>` (`401 token_invalido` sin sesión, `403 no_autorizado` con otra cuenta): los datos de la partida (`GET /v1/admin/partida`), el código de invitación en caliente (`GET`/`PUT /v1/admin/registro/codigo`; el cambio dura hasta el siguiente reinicio) los respaldos (`POST`/`GET /v1/admin/respaldos`: foto y copia de `mundo/` y `acceso/` hecha por el núcleo entre dos órdenes) y la medida de carga del motor (`GET`/`POST /v1/admin/carga`, desde el 2026-11-05: `Docs/Arquitectura/Medida_De_Carga.md`) y los administradores (`GET`/`PUT /v1/admin/administradores`, desde el 2026-11-08: `{ nick, admin }`; `404 no_encontrado`, `400 es_bot`, `409 ultimo_administrador`). Estas rutas, y el `Hola` de `CLIENTE_ADMIN_WEB`, solo se atienden desde la máquina del servidor o una IP de `BRONZEAGE_IPS_ADMIN` (`403 ip_no_permitida` / `rol_no_permitido`; detrás de un proxy inverso en la misma máquina todas las conexiones parecen locales y la protección es solo la cuenta). Restaurar, crear, cambiar y borrar partidas lo hace el panel de arranque, que para y arranca el proceso (`Docs/Coordinacion/08_Consumo_del_Contrato.md`).

> **Apertura de cuentas y sesiones (2026-12-20).** Antes de recortar una línea incompleta o compactar sesiones, el servicio lee y valida las líneas completas de `cuentas.jsonl` y `sesiones.jsonl`. Un fallo de lectura, una línea completa inválida o sesiones sin ninguna cuenta recuperable detienen el arranque. El diagnóstico identifica el archivo. Conservar ambos originales, corregir los permisos o restaurar una copia coherente y volver a arrancar. Una carpeta nueva sigue permitida. Desde el 2026-12-22 tampoco arranca si hay `partida.id` y faltan los datos del mundo, ni si la partida tiene héroes de jugadores y no hay ninguna cuenta: se restauran `mundo/` y `acceso/` del mismo respaldo.

> **Respaldo en caliente (BAN92).** Mientras se copia el acceso bajo su bloqueo, el núcleo mantiene fija la versión del mundo. Solo se publica `respaldo.json` cuando están listos el mundo, las cuentas y `partida.id`. Si la operación falla, se reanuda el mundo y una carpeta incompleta no figura en el listado. Para restaurar en una carpeta vacía con el servidor parado, copiar `mundo/`, `acceso/` y `partida.id` y proporcionar los mismos artefactos, semilla y modo de batalla. El respaldo no incluye los artefactos.

> **Recuperación en solo consulta (2026-12-20).** Si falta historial y queda un estado recuperable, se mantienen el acceso y las consultas autorizadas sobre ese estado. El tiempo del mundo queda fijo. Toda orden de partida, incluida la de administración, recibe el rechazo `no_autorizado` con el mensaje «historial incompleto: partida en solo consulta». `GET /v1/admin/partida` lo indica con `solo_consulta: true`. No se guardan cambios del mundo ni se generan respaldos. Las cuentas y sesiones siguen funcionando por separado. La crónica guardada no está disponible en este modo. Véase [arquitectura del mundo](../Arquitectura/13_Mundo_Reactivo_Rust.md).

- **La Facción del actor no se guarda en la membresía**: se deriva siempre de `Faccion.ciudadanosIds` en el momento de preguntar (una anexión o fusión mueve ciudadanos de Facción y una copia quedaría vieja).
- **`jugadorId`** de una membresía de jugador = el `id` del `Usuario`. El héroe del jugador es el que tiene `Heroe.jugadorId == jugadorId` (puede no existir todavía).

<!-- parametros:ACCESO -->
```json
{
  "duracionSesionMs": 43200000
}
```
<!-- /parametros -->

### 2.2 Los cinco roles técnicos

`RolTecnico = jugador | administrador_partida | moderador | administrador_global | servicio_npc`. **Son un eje distinto del de los cargos del juego** (Rey, Gobernador…): un administrador no hereda ningún cargo ni puede actuar como jugador por serlo.

> **En Rust, un solo rol de administración hasta el sistema 5** (decisión del autor, 2026-10-24): toda sesión `CLIENTE_ADMIN_WEB` ve lo mismo (el ámbito `ADMIN` entero) y da todas las órdenes de administración; `moderador` y `administrador_partida` no se distinguen hasta que el sistema 5 traiga las membresías.
>
> **Implementado en Rust (2026-10-25, 5E): los roles técnicos por membresía.** El servicio de acceso dice el rol de la membresía de la cuenta (`servidor::Identidad::rol`, `RolTecnico`: `jugador`, `administrador_partida`, `moderador`, `administrador_global`). En una sesión `CLIENTE_ADMIN_WEB` el **moderador ve el ámbito `ADMIN` y no da ninguna orden** (`no_autorizado`); el administrador de la partida y el global dan las de administración (el andamiaje de escenarios y el reloj: en Rust no hay `cancelarBatalla` de administrador, la batalla la cancela quien la inició). Para un jugador el rol no cuenta: lo que puede lo dice la matriz.

`rolEnPartida(actor)`: **manda la `Membresia` vigente** de esa partida; solo si no hay ninguna cae a `administrador_global` (si el usuario figura como tal en la instancia); si tampoco, no tiene rol. (Un administrador global que **además** es jugador de esa partida actúa con el rol `jugador` en los comandos.)

`administrador_global` **no es una membresía**: es una propiedad de la instancia, no repartible por partida. **En Rust (desde el 2026-11-08) es la marca `admin` de la cuenta**, que nace con el código de un solo uso del primer arranque y se reparte después entre cuentas humanas (§2.1); el diseño de membresías de arriba sigue sin implementar. (El diseño original, en TypeScript, la sacaba de una lista `proveedor:sujetoId` en la variable de entorno `ADMINISTRADORES`.) Sin ninguna cuenta administradora, **nadie** lo es. `servicio_npc` es el actor interno `'sistema'` (`ACTOR_SISTEMA`): el tick y los mensajes del servidor de batalla; **no pasa por la autorización de cliente**.

| Rol | `puedeJugar` | `puedeAdministrar` | `puedeCrearPartida` | `puedeDescartarPartida` | `puedeGestionarMembresias` | Comandos de partida (matriz §5) |
|---|:-:|:-:|:-:|:-:|:-:|---|
| `jugador` | ✔ | – | – | – | – | los que la matriz le da |
| `administrador_partida` | – | ✔ | – | ✔ | ✔ | solo `cancelarBatalla` |
| `moderador` | – | ✔ | – | – | – | **ninguno** |
| `administrador_global` | – | ✔ | ✔ | ✔ | ✔ | solo `cancelarBatalla` |
| `servicio_npc` | – | – | – | – | – | no aplica (actor `'sistema'`) |

- `puedeJugar(actor)` = la **membresía vigente** tiene rol `jugador`. Tener acceso técnico no es tener personaje: un administrador sin membresía de jugador no puede usar `/jugador/*`.
- `puedeAdministrar(actor)` = `esAdministradorGlobal` ∨ membresía con rol `administrador_partida` o `moderador`.
- `puedeDescartarPartida` = `esAdministradorGlobal` ∨ rol `administrador_partida` (el moderador queda fuera: no regenera el mundo). `puedeGestionarMembresias`, igual.
- **Roles otorgables** por `POST /admin/partidas/:gameId/membresias`: `administrador_partida`, `moderador`. `jugador` solo se obtiene uniéndose (`/membresia`); `administrador_global` y `servicio_npc` no se reparten. Otorgar a quien ya tiene membresía (vigente o no) es 409: hay que revocar antes.
- Quien **crea o reabre** una partida (solo `administrador_global`) recibe una membresía `administrador_partida` sobre ella si no tenía ninguna.

### 2.3 Superficies (todas bajo `/v1`)

| Superficie | Ruta | Exige |
|---|---|---|
| Sin sesión | `GET /salud` (fuera de `/v1`), `GET /v1/balance`, `GET /v1/openapi.json` | nada |
| Sesión | `POST /sesiones`, `POST /registro` (código de invitación), `GET /sesiones/actual?gameId=` | credencial / sesión |
| Jugador | `GET /jugador/partidas` (lista las abiertas con lo del propio usuario), `POST /jugador/partidas/:g/membresia` | sesión |
| Jugador | `GET /jugador/partidas/:g` (proyección), `.../eventos?desde=`, `.../cronica`, `.../mapa/:mapaId`, `POST .../comandos`, `GET .../batallas/:b/asignacion`, WebSocket `.../tiempo-real` | `puedeJugar` (+ la partida abierta) |
| Administración | `GET /admin/partidas/:g` (estado completo), `.../eventos`, `.../exportar`, `.../mapa/:mapaId`, `POST .../reloj` (acelerar, pausar o fijar el factor del reloj de mundo; sustituye a `POST .../tick`), `POST .../comandos`, `GET .../auditoria`, `PUT .../playtest`, `GET .../carga`, `GET .../membresias`, WebSocket `.../tiempo-real` | `puedeAdministrar` |
| Administración | `POST` y `DELETE .../membresias[/:usuarioId]` | `puedeGestionarMembresias` |
| Instancia | `GET /admin/partidas`, `POST /admin/partidas` (crear / reabrir), `GET` y `PUT /admin/registro/codigo`, `GET /admin/metricas`, `/admin/respaldos*` | `administrador_global` |
| Instancia | `POST /admin/partidas` con `forzar`, `DELETE /admin/partidas/:g` | `administrador_global` ∧ `puedeDescartarPartida` |
| Servidor de batalla | `/batallas/*` | cabecera con un token de servidor **declarado** (ni admin ni jugador) |

Orden de las comprobaciones en cada ruta de partida: **sesión (401) → rol de la superficie (403) → partida abierta en este proceso (404)**. En administración se comprueba el rol antes de la existencia de la partida para no revelarla a quien no puede verla. Un `GET /jugador/partidas/:g/batallas/:b/asignacion` exige además combatir en esa batalla (403) y que ya exista su token (404).

## 3. El camino de un comando

```
POST /jugador/partidas/:g/comandos   |   POST /admin/partidas/:g/comandos          { tipo, params, idempotencyKey? }

 1. sesión → membresía → puedeJugar / puedeAdministrar                              401 / 403 / 404
 2. validación del cuerpo contra `ESQUEMAS_PARAMS[tipo]` (un `oneOf` cerrado por comando; `additionalProperties: false`)
                                                                                    400 (y queda auditado: causa 'esquema')
 3. el ACTOR se arma desde la sesión, nunca desde el cuerpo:
      /jugador: { rol: 'jugador', heroeId: <su héroe o null> }
                si tipo == crearHeroe y la cuenta es de bot → params.controlador = 'bot' (lo decide la cuenta, no el cliente)
                (en Rust desde el 2026-11-01: `ordenes::traducir` recibe si la sesión es CLIENTE_BOT y crea el héroe bot; antes todo héroe del contrato nacía humano.
                 `CrearHeroe` ya no rechaza el controlador bot de quien no es administración: el núcleo confía en la sesión, y el cliente no puede elegirlo)
      /admin:   { rol: rolEnPartida(actor), heroeId: <su héroe, si tiene membresía de jugador> }
 4. verificarAutorizacion(tipo, params, estado, actor)                              403 { error: 'no autorizado (<motivo>)' }  (§4)
 5. runner.ejecutar(tipo, params, actorId, idempotencyKey)
      – entra en la COLA SERIAL de la partida (el núcleo de un solo hilo; los eventos programados comparten esa cola)
      – idempotencia: la clave es  actor ':' idempotencyKey ; un segundo intento (en curso o ya resuelto) devuelve LA MISMA promesa
        sin volver a aplicar el comando. No se compara que el comando coincida. Recuerda las últimas `limiteIdempotencia` (500) claves. *(En Rust, las últimas `limiteIdempotenciaPorCuenta` (64) de cada cuenta: Reloj_Y_Eventos §9.)*
 6. GameSession.ejecutar → candado de batalla → manejador del comando                (Tick §3)
      – el candado rechaza con `batalla.bloqueado` todo comando que toque algo en una batalla activa, salvo `unirseABatalla` y `cancelarBatalla`
 7. se difunden los eventos del comando por los canales de eventos (§7.2)
 8. respuesta 200 { gameId, instante, version, mapaId, resultado, [proyeccion] }   (`proyeccion` solo en /jugador: la del propio jugador ya actualizada)
```

- **Un rechazo del dominio NO es un error HTTP**: responde 200 con `resultado.ok == false`, `codigoError` (catálogo cerrado de `session/comandos/codigosDeError.ts`) y, si el motor da la causa concreta, `detalleError`. Un cliente decide por el código, nunca parseando el texto. Solo un fallo de persistencia (el comando se aplicó en memoria y no se guardó) responde 409.
- **Tipo desconocido**: 400. La validación de forma del paso 2 ya lo cubre en HTTP; `ejecutarComandoHttp` repite la comprobación como red de seguridad.
- **Actor en el motor** (`actorId`): el `id` del héroe; sin héroe todavía, el `jugadorId` que va a crearlo; en administración sin personaje, `admin:<usuarioId>`.
- **Auditoría**: cada petición deja **una** línea en una de cuatro salidas: tipo inválido o forma inválida (`esquema`), no autorizado (`autorizacion`, con el motivo), ejecutado (aceptado, o rechazado por el dominio con `causa: 'dominio'` y su `codigoError`) y fallo de persistencia. Con `instante`, `version` y milisegundos. Un administrador queda distinguible de un jugador por su `actor`.

## 4. La autorización de un comando

### 4.1 Algoritmo (`verificarAutorizacion`)

```
verificarAutorizacion(tipo, params, estado, actor):
  entrada = MATRIZ_AUTORIZACION[tipo]
  si actor.rol ∉ entrada.rolesPermitidos             → denegado 'rol_insuficiente'
  si actor.rol == 'jugador':
      si actor.heroeId == null                       → (tipo == 'crearHeroe') ? autorizado : denegado 'condicion_dominio'
      si tipo ≠ 'conectarse' ∧ héroe(actor).fuera    → denegado 'fuera_del_mundo'
      si entrada.condicionJugador ∧ ¬condicionJugador(estado, heroeId, params)
                                                     → denegado 'condicion_dominio'
  autorizado
```

- **La condición de dominio solo se evalúa si el actor entra con el rol `jugador`.** Un administrador que pasa el filtro de rol (solo `cancelarBatalla`) no está sujeto a ella: para él el rol ya es autoridad completa.
- **«Fuera del mundo»** (`Heroe.fuera`, el héroe desconectado, Presencia §7) bloquea **todo** menos `conectarse`.
- **Exhaustividad**: la matriz es un tipo indexado `{ [T in TipoComando]: … }`: un comando nuevo sin fila no compila, y `autorizacionComandos.test.ts` compara las claves con el registro real.
- **Lo que la matriz NO decide**: la autorización solo responde «¿tiene este actor, por su relación de juego con la entidad objetivo, derecho a *intentarlo*?». Las demás condiciones (hay oro, está a la puerta, la tropa cabe…) las comprueba el comando y las rechaza con su código de dominio.

### 4.2 Fail-open: una entidad que no existe pasa la matriz

Casi todos los resolutores devuelven «autorizado» cuando la entidad referenciada **no existe** (asentamiento, Facción, caravana, ejército, acuerdo, propuesta, relación, batalla, escuadra): el comando la rechaza después con su código (`asentamiento.no_existe`…), que dice mucho más que un «no tienes permiso» engañoso. Ninguna acción no autorizada llega a aplicarse, porque el comando no puede actuar sobre lo que no existe. **Excepción: `responderSolicitud` es fail-closed** (una Facción inexistente deniega: `faccion.reyId === héroe` es falso).

### 4.3 Predicados

Todos son funciones del estado y del héroe del actor (`yo`). Los de pertenencia viven en `engine/pertenencia.ts` y `engine/faccion.ts` (única definición); la matriz solo los combina.

| Predicado | Definición |
|---|---|
| `ciudadano(F)` | `yo ∈ F.ciudadanosIds` |
| `rey(F)` | `F.reyId == yo` |
| `reyOEmbajador(F)` | `F.reyId == yo ∨ F.embajadorId == yo` |
| `residente(A)` | `yo ∈ A.heroesFundadoresIds ∨ yo ∈ A.casasCompradas` |
| `presente(A)` | `estaEnAsentamiento`: la ubicación del héroe (la registrada, o `ubicacionDeducida` si no hay) es `asentamiento` de **esa** plaza. Para las órdenes del mercado interno y la flota (`Comando::vale_desde_la_puerta`, 2026-11-10), también ir a bordo de una columna a su puerta |
| `reside(A)` | `residente(A) ∧ presente(A)` — **si A no existe, verdadero** |
| `cargo(A, c)` | `reside(A) ∧ A.cargos[c] == yo` — **si A no existe, verdadero**. Pregunta si *tú* eres el titular, no si el puesto está cubierto |
| `autoridadDiplomatica(F)` | `ciudadano(F) ∧ reyOEmbajador(F)` (F inexistente: verdadero) |
| `reyDeFaccion(F)` | `ciudadano(F) ∧ rey(F)` (F inexistente: verdadero) |
| `reyDelAsentamiento(A)` | `reyDeFaccion(A.faccionId)` — **no exige residir ni estar presente**: designar Gobernador es un acto de nivel Facción, como designar Embajador |
| `reyDeLaPlaza(A)` | lo mismo, con la Facción dueña de `A` |
| `resideEnOrigen(caravana)` | `reside(caravana.origenAsentamientoId)` |
| `puedeOperarAparcada(caravana, A)` | `residente(origen de la caravana) ∧ presente(A)`: es suya (origen) y está **donde está aparcada**, no en el origen del que marchó |
| `puedeReclutarEnPlaza(A)` | `puedeReclutarEn(A, yo, mi Facción) ≠ 'no' ∧ presente(A)` (`'todo'` si resides; `'solo_reponer'` si eres de la Facción dueña y no estás vetado; si no, `'no'`) — detalle en [`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md) |
| `puedeMoverTropaDe(A)` | `residente(A) ∧ presente(A)` (A inexistente: verdadero) |
| `escuadrasPropias(ids)` | cada id que **existe** es una escuadra de `yo` (un id inexistente pasa) |
| `enEjercito(e)` | `yo ∈ e.participantes` ∨ `yo` tiene una escuadra con contenedor `ejercito` en `e` (un viajero solo también va dentro, Doc 5.12.1). Ejército inexistente: verdadero |
| `dirigeAedas(A)` | `presente(A)` ∧ (`rey(F de A)` ∨ `A.cargos.gobernador == yo`). No exige residir |
| `compraIntel(origen)` | origen = campamento: verdadero (el comando mira que esté dentro); origen = plaza: `presente(A)` ∧ (`reyOEmbajador(F de A)` ∨ `A.cargos.gobernador == yo`) |
| `yo` | `heroeId (actor) == params.heroeId`: nadie actúa a nombre de otro |

## 5. La matriz de autorización

### 5.1 En Rust: quién da cada orden hoy (4H T7, 2026-10-24)

Las **262 órdenes del jugador del contrato 05** (`orders.proto`, cuenta al día el 2026-12-24), la orden genérica de administración y los cinco mensajes del canal del servidor de batalla, con el comando del núcleo que da cada una y quién puede darla. Desde 5E es la matriz de §5.2 (cargos, residencia y presencia); las órdenes que el TypeScript no tenía (pueblos, avanzadas, murallas) siguen su misma lógica.


> **Implementado en Rust (2026-12-16): el grupo y lo social** ([`Grupos_Y_Chat.md`](Grupos_Y_Chat.md); contrato 0.76.0). Doce órdenes nuevas, todas del **héroe de la cuenta**, por el código extendido 206:
>
> - **El grupo** (subcódigos 66 a 72, órdenes 258 a 264): `invitar_a_grupo` (`nombre`; el jefe, o cualquiera sin grupo), `responder_invitacion_grupo` (`grupo_id`, `si`; el invitado), `pedir_entrar_en_grupo` (`nombre` de un miembro; quien no tiene grupo), `responder_solicitud_grupo` (`heroe_id`, `si`; solo el jefe), `salir_del_grupo` (cualquier miembro), `expulsar_del_grupo` y `pasar_mando_del_grupo` (`heroe_id` de otro miembro; solo el jefe). Piden estar **en el mundo** (`heroe.fuera_del_mundo`) y llevan el **candado de batalla** (`batalla.bloqueado`: quien combate no las da). Un bot que las diera, `grupo.es_bot`. Rechazos en [`07_Catalogo_de_Rechazos.md`](../Coordinacion/07_Catalogo_de_Rechazos.md).
> - **Amigos y bloqueados** (subcódigos 73 a 77, órdenes 265 a 269): `pedir_amistad` (`nombre`), `responder_amistad` (`heroe_id`, `si`), `quitar_amistad` (`heroe_id`), `bloquear` (`nombre`) y `desbloquear` (`heroe_id`). Valen **aunque el héroe esté fuera del mundo** y **no llevan candado de batalla**.
>
> **El grupo no tiene ámbito propio**: es la entidad `Grupo` (`TipoEntidad` `GRUPO` = 37; id `grupo-N`), que viaja en el ámbito `HEROE` de cada miembro con el mecanismo de pertenencias de siempre (`CambioVersion.pertenencias`, `proyeccion::audiencia`); las invitaciones que recibe un héroe van en su `Heroe` (`invitaciones_grupo`). **El chat no es un ámbito ni una orden**: lo reparte la centralita del servidor (`Hablar`, `PedirFicha`, `Dicho`, `ChatRechazado`, `FichaDeHeroe` y `AmigosConectados`: mensajes 7, 8 y 13 a 16 de la sesión), no pasa por la matriz, ni por las versiones, ni por la reanudación, ni gasta el cubo de órdenes ([`05_Contrato_de_Sesion.md`](../Coordinacion/05_Contrato_de_Sesion.md)).

> **Implementado en Rust (2026-12-13, orden público fase 4; [`Orden_Publico.md`](Orden_Publico.md) §10.4).** Una **plaza tomada por los rebeldes** se rechaza con `orden.plaza_tomada` en una puerta común (`rechazar_si_tomada`), no fila a fila: toda orden cuya clase es de plaza (`Autoriza::es_de_plaza`: un cargo, residir y estar dentro, fijar la puerta, designar cargos o dirigir Aedas), colocar una orden de mercado, comprar a un Aeda, renombrarla o renombrar un pueblo suyo, reclutar en ella, repostar de ella, cargar una caravana o sacar del almacén (`cargar_de_plaza`; `dejar_en_plaza` solo deja comida), salir al mundo con carga, operar una caravana aparcada o llamar a casa una de su origen, ordenar a un mercenario que guarde la plaza o lo suyo, dar cualquier orden a los mercenarios de la plaza, comprar intel o contratar en su Taberna, reponer una escuadra cedida con su gente, entregar materiales a las obras de sus pueblos y avanzadas, «Recuperar» una estructura suya ocupada, `volver_a_base` y `cambiar_residencia`. No la rechaza la administración del servidor. Siguen valiendo entrar, salir sin carga, guarnecer y retirar guarnición, dejar comida y las órdenes militares.

> **Implementado en Rust (2026-12-13, orden público fase 3; [`Orden_Publico.md`](Orden_Publico.md) §8.1).** Un pueblo o una atalaya **ocupados** por los rebeldes no se usan: entrar, guarnecer o retirar guarnición, cargar o dejar en su almacén, repostar o depositar, mejorar la atalaya y reponer el carro del pueblo se rechazan con `orden.estructura_ocupada` (a quien tenga la autorización de siempre; no cambia quién puede). Destruir sigue. Una resistencia no rechaza nada. «Recuperar» (`recuperar_estructura`) la lanza solo un héroe de la Facción dueña (no de una aliada: `orden.no_es_tuya`), y quien la lanzó la cancela con `cancelar_batalla` mientras no empiece; unirse a una batalla contra los rebeldes es `unirse_a_batalla` con el lado que fija su contexto: defensor desde dentro en el intento de ocupación y el levantamiento (héroes de la Facción dueña y sus aliadas); atacante desde el mapa en «Recuperar» y la retoma (los mismos), y en el ataque de un enemigo a una estructura ocupada (su Facción y aliadas, nunca la dueña); nadie se une a los rebeldes ([`Orden_Publico.md`](Orden_Publico.md) §8.3, §8.4, §9.3 y §10.5).

> **Implementado en Rust (2026-10-24, 5B):** las nueve órdenes de la Facción, la ciudadanía y la residencia (128-136) y dos clases nuevas de `Autoriza`: `ReyDeLaFaccion` (`responder_solicitud`, sin excepción, como `responderSolicitudes` de §5.2; `asignar_embajador`) y `CiudadanoDeLaFaccion` (`asignar_rey`: un ciudadano si no hay Rey; con Rey, solo él). Las comprueba el predicado del crate `politica` (`autorizacion::Actor`) sobre el núcleo (`Vista`, sin cargos hasta 5E). El resto de la matriz no cambia hasta 5E.

> **Implementado en Rust (2026-10-24, 5C):** `designar_capital` (137, `ReyDeLaFaccion`) y `renombrar_asentamiento` (143, clase nueva `ResidenteDeLaPlaza`: la cuenta del héroe, que reside en la plaza; basta residir, como el TypeScript). **Desde el 2026-12-07** la clase es `GobernadorDeLaPlaza` (el titular del Gobernador, residente, esté o no dentro) y vale también para `renombrar_pueblo` (`RenombrarPueblo`, 249). Con 5G-a, quedan 27 órdenes no disponibles.

> **Implementado en Rust (2026-10-25, 5F):** las seis órdenes de la anexión y la fusión (168-173; del 158 al 167 quedan para 5E), sin clase nueva de `Autoriza`: proponer y retirar una anexión, la autoridad diplomática de la absorbente (`AutoridadDiplomatica`); contestarla, el Rey de la absorbida; las tres de la fusión, el Rey (`ReyDeLaFaccion`) de A al proponer y retirar y de B al contestar (§5.2.7). Quedan 7 órdenes no disponibles.

> **Implementado en Rust (2026-10-24, 5D):** las nueve órdenes de las relaciones entre Facciones (144-152; las 153-157 son de 5G-b) y una clase nueva de `Autoriza`, `AutoridadDiplomatica` (la cuenta del héroe, ciudadano y Rey o Embajador de la Facción que actúa: `politica::autorizacion::Actor::autoridad_diplomatica`). `responder_relacion` y `admitir_otras_facciones` son del Rey (`ReyDeLaFaccion`); `alternar_reabastecer_aliados`, de quien manda en la plaza hasta 5E. Con 5G-b, quedan 13 órdenes no disponibles.

> **Implementado en Rust (2026-10-25, 6C):** `adoptar_tecnologia` (175, `ReyDeLaFaccion`: la cuenta del héroe, Rey de la Facción que nombra la orden), con los rechazos finos de `Tecnologia_Aedas.md` §4 en el orden del TypeScript; la tecnología va por su id del catálogo (una desconocida se rechaza en la traducción, `tecnologia.desconocida`). Quedan 3 órdenes no disponibles, las de los Aedas.

> **Implementado en Rust (2026-10-25, 6D):** `comprar_tecnologia_aeda` (176, clase nueva de `Autoriza`, `CompraTecnologiaAeda`: la cuenta del héroe, dentro de la plaza y Rey de la Facción dueña o su Gobernador titular, `politica::autorizacion::Actor::compra_tecnologia_aeda`), con los rechazos finos de `Tecnologia_Aedas.md` §6.4 en el orden del TypeScript; paga el almacén de la plaza y se vende a su Facción dueña (decisión 16 del plan del sistema 6). Quedan 2 órdenes no disponibles, las épicas.

> **Implementado en Rust (2026-10-25, 6E):** `empezar_epica` (177) y `abandonar_epica` (178), con una clase nueva de `Autoriza`, `DirigeAedas` (`dirigeAedas` de §4.3: el héroe de la cuenta dentro de la plaza y Rey de su Facción dueña o su Gobernador; no exige residir), y los nueve rechazos finos `epica.*` de `Tecnologia_Aedas.md` §7.2 en el orden del TypeScript. El Aeda va por su id `aeda-rN`; uno sin esa forma no vive en ninguna plaza (`epica.no_vive_aqui`, en la traducción). Con 6D (`comprar_tecnologia_aeda`) no queda ninguna orden no disponible.

> **Implementado en Rust (2026-10-25, 6F):** `abrir_alijo` (174, `CuentaDelHeroe`: el héroe de la cuenta, que el contrato no nombra) con su condición de `Generacion_Del_Mundo.md` §12, en su propia fila (C7 del plan del sistema 6: antes iba agrupada con las órdenes de campamento). Quedan 4 órdenes no disponibles, las de tecnología y Aedas.

> **Implementado en Rust (2026-10-25, 5E):** la matriz de las órdenes de plaza es la de §5.2. `Autoriza` gana
> `Cargo(..)` (el titular de alguno de esos cargos, que reside en la plaza y está dentro: `cargo(A, c)`), `CargoDeLaOrden` (el que nombra la orden: `comprometer_recinto`, `mejorar_recinto`),
> `ResidenteDentro` (`reside(A)`, `resideEnOrigen`), `OperaAparcada` (`puedeOperarAparcada`), `AsignaCargoLocal`, `FijaPuerta` y `CompraIntel`; las aplica una sola función (`Nucleo::autorizar_en_plaza`,
> `crates/nucleo/src/nucleo/cargos.rs`) con los predicados de `politica::autorizacion::Actor`. Las órdenes de plaza no nombran héroe: vale cualquiera de los héroes de la cuenta (índice cuenta → héroes,
> sin recorrer el mundo). Las obras de mapa (pueblos y la mejora, reparación, destrucción y cancelación de avanzadas) son del panel de la plaza madre (Doc 4.2.2): su Gobernador o su Maestro de Obras,
> dentro; elegir la tropa de serie, el Gobernador; guarnecer y retirar de una avanzada, la cuenta del héroe (como `asignar_guarnicion`). Órdenes nuevas: `asignar_cargo_local` (158), `fijar_puerta`
> (159, antes `FijarAcceso`, que se quedó en el núcleo como alias hasta 5H: retirado el 2026-10-25, 5E-12; el código 117 ya no se lee) y `vetar_jugador` (160); quedan 11 órdenes no disponibles. El `cargo` de las órdenes de obras no viaja al núcleo: vale el titular de
> cualquiera de los dos (Gobernador o Maestro de Obras).

- **Quién la da** es `Comando::autoriza` (`crates/nucleo/src/comando/autoriza.rs`, un `match` sin comodín sobre los 296 comandos: un comando nuevo no compila hasta decidirlo). Cada orden comprueba la suya en su sitio y rechaza con `no_autorizado`; la de administración la comprueba una sola vez `Nucleo::ejecutar`. La administración (`Peticion.admin`) puede con todas salvo las del servidor de batalla, que exigen su credencial (`batalla-servidor:<id>`, `batalla.sin_credencial`).
- **La sesión** añade dos filtros antes del núcleo (`sesiones::ordenes::traducir`, `sesiones.rs`): la orden genérica de administración y `controlar_reloj` solo los da una sesión `CLIENTE_ADMIN_WEB` (`no_autorizado` en cualquier otra), y los mensajes del canal de batalla solo llegan de una sesión `CLIENTE_SERVIDOR_BATALLA`. El actor de la petición es siempre la cuenta de la sesión, nunca un dato del cuerpo: las órdenes que no nombran héroe usan el de la cuenta.
- **«Además»** es lo que la orden exige después de autorizarla, con su rechazo de dominio (el catálogo de códigos está en `Docs/Coordinacion/07_Catalogo_de_Rechazos.md`). Un héroe fuera del mundo solo puede `conectarse` (`heroe.fuera_del_mundo`), salvo `cancelar_convocatoria`. Una entidad que no existe se rechaza con su código de «desconocida», antes de mirar quién la manda (como el fail-open de §4.2).
- **La prueba** `la_matriz_de_autorizacion_del_documento_es_la_del_codigo` (`crates/nucleo/src/sesiones/ordenes/pruebas.rs`) lee este bloque y lo compara con el código: falla si falta una orden, sobra una o no coincide su comando o quién la da. La columna «Además» no se compara.

<!-- autorizacion -->

**Los cargos de la plaza (sistema 5, 5E)**: titular del cargo, residente y dentro (`cargo(A, c)`); designar al Gobernador y fijar la puerta, también el Rey sin estar presente. De una caravana, la plaza de su origen; de una orden de mercado, la suya; de un pueblo o una avanzada, su plaza madre

| Orden del contrato | Comando | Quién la da | Además (lo comprueba la orden, con su código) |
|---|---|---|---|
| `abandonar_epica` | `AbandonarEpica` | el Rey de la dueña o el Gobernador de la plaza, dentro | `dirigeAedas` (no exige residir); el Aeda vive en la plaza (`epica.no_vive_aqui`) y canta una épica (`epica.no_canta`) (6E) |
| `abandonar_recinto` | `AbandonarRecinto` | el Gobernador de la plaza, residente y dentro | de la plaza |
| `abrir_alijo` | `AbrirAlijo` | la cuenta del héroe | sin Facción o de una sin plazas, sin haberlo abierto, con su columna en el mapa a `radioPuerta` del alijo (6F) |
| `elegir_decision` | `ElegirDecision` | el Gobernador de la plaza, residente y dentro | de la plaza; una decisión por nivel (diseño 105) |
| `adoptar_tecnologia` | `AdoptarTecnologia` | la cuenta del héroe, Rey de la Facción | la Facción existe (`faccion.no_existe`); la tecnología del catálogo (`tecnologia.desconocida`); con capital (`tecnologia.sin_capital`), el Rey dentro de ella (`tecnologia.rey_fuera_de_la_capital`), no adoptada (`tecnologia.ya_adoptada`), aparecida (`tecnologia.no_aparecida`) y la tarifa de su Era en el almacén de la capital (`tecnologia.sin_tarifa`) (6C) |
| `alternar_auto_construccion` | `AlternarAutoConstruccion` | el Gobernador o el Maestro de Obras de la plaza, residente y dentro | de la plaza |
| `alternar_reabastecer_aliados` | `AlternarReabastecerAliados` | el Gobernador o el Tesorero de la plaza, residente y dentro | de la plaza; sin cambio, `sin_cambios` |
| `alternar_receta` | `AlternarReceta` | el Gobernador o el Maestro de Obras de la plaza, residente y dentro | de la plaza |
| `anadir_edificio_manualmente` | `AnadirEdificio` | el Gobernador o el Maestro de Obras de la plaza, residente y dentro | de la plaza (el `cargo` de la orden no viaja al núcleo: vale cualquiera de los dos) |
| `asignar_cargo_local` | `AsignarCargoLocal` | el Rey (Gobernador) o el Gobernador, residente y dentro (los demás) | de la plaza; el designado es ciudadano de la Facción dueña (`cargo.no_ciudadano`) y reside en la plaza (`cargo.no_reside`, Q4); los otros cinco, con Gobernador (`cargo.sin_gobernador`); ya titular, `sin_cambios` (5E) |
| `pausar_consumo` | `PausarConsumo` | el Gobernador o el Tesorero de la plaza, residente y dentro | de la plaza; un bien de `BIENES_DE_CONSUMO`, **el trigo incluido desde el 2026-12-02** (entrada 83; cualquier otro recurso, `consumo.no_se_pausa`); sin cambio, `sin_cambios` (2026-11-10, Economia_Construccion §9.2) |
| `calibrar_reserva_manual` | `CalibrarReserva` | el Tesorero de la plaza, residente y dentro | de la plaza |
| `cambiar_encargo` | `CambiarEncargo` | el Gobernador, el Tesorero o el Maestro de Caravanas de la plaza, residente y dentro o con su columna a la puerta | del origen de la caravana, que tiene encargo (`encargo.no_tiene`); lo nuevo se valida como al encargar y vale para los pasos que no han empezado; las plazas del circuito (el destino y las de más) solo cambian con la caravana esperando en su origen (`caravana.no_disponible`); sin cambio, `sin_cambios`; si cambia alguna plaza, hay ruta por tierra entre cada par de paradas seguidas (`caravana.sin_ruta`) (Comercio_Caravanas §5.8.7 y §5.8.11) |
| `cancelar_encargo` | `CancelarEncargo` | el Gobernador, el Tesorero o el Maestro de Caravanas de la plaza, residente y dentro o con su columna a la puerta | del origen de la caravana, que tiene encargo (`encargo.no_tiene`); ya cancelado, `sin_cambios` (Comercio_Caravanas §5.8.7) |
| `detener_encargo` | `DetenerEncargo` | el Gobernador, el Tesorero o el Maestro de Caravanas de la plaza, residente y dentro o con su columna a la puerta | del origen de la caravana, que tiene encargo (`encargo.no_tiene`); un envío, ya cancelado o ya detenido, `sin_cambios` (Comercio_Caravanas §5.8.7, 2026-11-04) |
| `tomar_orden_a_distancia` | `TomarOrdenADistancia` | el Gobernador, el Tesorero o el Maestro de Caravanas de la plaza, residente y dentro o con su columna a la puerta | de la plaza, con Mercado activo (`mercado.sin_mercado`); la orden existe (`orden.desconocida`), activa (`orden.no_activa`) y la cantidad positiva (`orden.cantidad_no_positiva`); la plaza de la orden es de una Facción que **comercia** con la tuya (la propia, acuerdo comercial, alianza o vasallaje; `encargo.sin_acuerdo`; ya no se pide informe de órdenes) y se pide como mucho lo que le queda a la orden; una caravana comercial libre con capacidad (`caravana.no_disponible`); y lo de `encargar_caravana` (tanda 69 §7) |
| `cancelar_obra` | `CancelarObraDeAvanzada` | el Gobernador o el Maestro de Obras de la plaza, residente y dentro | de la plaza madre; una mejora o reparación en curso de la avanzada |
| `cancelar_obra` | `CancelarObraDePueblo` | el Gobernador o el Maestro de Obras de la plaza, residente y dentro | sobre la obra de un pueblo (2026-11-19): de la plaza madre, y también dentro del pueblo o con su columna a su puerta; la obra de levantarlo o su subida de nivel (`pueblo.sin_obra`) |
| `cancelar_orden_mercado` | `CancelarOrdenMercado` | el Gobernador o el Tesorero de la plaza, residente y dentro o con su columna a la puerta | de la plaza de la orden |
| `colocar_orden_mercado` | `ColocarOrdenMercado` | el Gobernador o el Tesorero de la plaza, residente y dentro o con su columna a la puerta | de la plaza; con Mercado activo; el recurso no es el oro (`orden.recurso_oro`), el precio es > 0 (`orden.precio_no_positivo`), la plaza tiene lo que la orden aparta —mercancía en una venta (`orden.sin_stock`), oro en una compra (`orden.sin_oro`)— y cabe en el espacio de comercio del Mercado de su sentido, mercancía u oro (`orden.sin_espacio`), y no hay ya una activa del mismo recurso y sentido (`orden.repetida`); aparta del almacén lo que promete (Comercio_Caravanas §8.1) |
| `comprometer_recinto` | `ComprometerRecinto` | el titular del cargo de la orden, residente y dentro | de la plaza |
| `destruir_avanzada` | `DestruirAvanzada` | el Gobernador o el Maestro de Obras de la plaza, residente y dentro | de la plaza madre |
| `destruir_pueblo` | `DestruirPueblo` | el Gobernador o el Maestro de Obras de la plaza, residente y dentro | de la plaza madre |
| `elegir_politica_alimentaria` | `ElegirPoliticaAlimentaria` | el Gobernador o el Tesorero de la plaza, residente y dentro | de la plaza; una de las cuatro políticas alimentarias (`bonanza`, `normal`, `austeridad`, `racionamiento`; otra, forma inválida); dentro de las 24 h del último cambio, `economia.politica_alimentaria_en_enfriamiento` con `{ disponible_en }`; la misma política, `sin_cambios` (2026-12-05, Economia_Construccion §9.2) |
| `celebrar_fiesta` | `CelebrarFiesta` | el Gobernador o el Tesorero de la plaza, residente y dentro | de la plaza; `banquete`, `festival` o `juegos` (otra, forma inválida); `fiesta.nivel_insuficiente`, `fiesta.en_curso`, `fiesta.en_descanso`, `fiesta.sin_bienes` (2026-12-16, Orden_Publico §11; comando extendido 206, subcódigo 65, orden 257) |
| `sofocar_levantamiento` | `SofocarLevantamiento` | la cuenta del héroe | héroe de la Facción dueña (`orden.no_es_tuya`) dentro de la plaza (`no_autorizado`), con un levantamiento convocado (`orden.sin_levantamiento`), sin batalla en la plaza (`batalla.bloqueado`) y con alguien que la defienda (`orden.sin_defensores`) (Orden_Publico §9.1; comando extendido 206, subcódigo 79, orden 271) |
| `invitar_a_grupo` | `InvitarAGrupo` | la cuenta del héroe | nombre del héroe invitado; `grupo.*` (Grupos_Y_Chat §3; comando extendido 206, subcódigos 66 a 72, órdenes 258 a 264) |
| `responder_invitacion_grupo` | `ResponderInvitacionGrupo` | la cuenta del héroe | grupo_id, si; `grupo.*` (Grupos_Y_Chat §3; comando extendido 206, subcódigos 66 a 72, órdenes 258 a 264) |
| `pedir_entrar_en_grupo` | `PedirEntrarEnGrupo` | la cuenta del héroe | nombre de un miembro; `grupo.*` (Grupos_Y_Chat §3; comando extendido 206, subcódigos 66 a 72, órdenes 258 a 264) |
| `responder_solicitud_grupo` | `ResponderSolicitudGrupo` | la cuenta del héroe | heroe_id, si (solo el jefe); `grupo.*` (Grupos_Y_Chat §3; comando extendido 206, subcódigos 66 a 72, órdenes 258 a 264) |
| `salir_del_grupo` | `SalirDelGrupo` | la cuenta del héroe | —; `grupo.*` (Grupos_Y_Chat §3; comando extendido 206, subcódigos 66 a 72, órdenes 258 a 264) |
| `expulsar_del_grupo` | `ExpulsarDelGrupo` | la cuenta del héroe | heroe_id (solo el jefe); `grupo.*` (Grupos_Y_Chat §3; comando extendido 206, subcódigos 66 a 72, órdenes 258 a 264) |
| `pasar_mando_del_grupo` | `PasarMandoDelGrupo` | la cuenta del héroe | heroe_id (solo el jefe); `grupo.*` (Grupos_Y_Chat §3; comando extendido 206, subcódigos 66 a 72, órdenes 258 a 264) |
| `elegir_tropa_de_avanzada` | `ElegirTropaDeAvanzada` | el Gobernador de la plaza, residente y dentro | de la plaza madre, o dentro de la avanzada (2026-11-07) |
| `empezar_epica` | `EmpezarEpica` | el Rey de la dueña o el Gobernador de la plaza, dentro | `dirigeAedas` (no exige residir); la tecnología del catálogo (`tecnologia.desconocida`) y los ocho de `Tecnologia_Aedas.md` §7.2 en el orden del TypeScript: el Aeda vive en la plaza (`epica.no_vive_aqui`), la tecnología tiene épica (`epica.sin_epica`), el Aeda es de la dueña (`epica.aeda_ajeno`), no canta otra (`epica.ya_canta`), el logro cumplido (`epica.sin_logro`), la Era abierta (`epica.era_cerrada`), sin aparecer a la Facción (`epica.ya_aparecida`) y ningún otro Aeda suyo la canta (`epica.otro_la_canta`) (6E) |
| `encargar_caravana` | `EncargarCaravana` | el Gobernador, el Tesorero o el Maestro de Caravanas de la plaza, residente y dentro o con su columna a la puerta | del origen de la caravana (`caravana.desconocida`); el destino y cada parada de más existen (`asentamiento.desconocido`); sin encargo (`encargo.ya_tiene`); destino distinto del origen (`encargo.mismo_origen`); cinco paradas como mucho (`encargo.demasiadas_paradas`) y ninguna plaza dos veces seguidas, contando el cierre (`encargo.parada_repetida`); hora de salida solo en un envío y en `(ahora, ahora + maxProgramacionDias]` (`caravana.salida_invalida`); líneas válidas (`encargo.linea_invalida`), con precio en una plaza ajena (`encargo.falta_precio`), que no dejan nada que no recoja ninguna parada (`encargo.deja_sin_recoger`) y que caben en el peor tramo (`encargo.supera_capacidad`); la caravana, comercial (`caravana.no_es_comercial`), disponible (`caravana.no_disponible`) y con algún carro con animal (`caravana.sin_capacidad`); y ruta por tierra entre cada par de paradas seguidas (`caravana.sin_ruta`), todo en ese orden (Comercio_Caravanas §5.8.3 y §5.8.11) |
| `fijar_puerta` | `FijarPuerta` | el Gobernador, residente y dentro, o el Rey de la Facción | de la plaza; los grupos `neutrales`, `aliados`, `enemigos` y `aedas` (`orden.forma_invalida` si no); sin cambio, `sin_cambios`; no con un pueblo o una avanzada de la plaza en batalla (`batalla.bloqueado`); quien ya no puede entrar sale al mapa (5E). `FijarAcceso` (117) es su alias en el núcleo |
| `marcar_aldea` | `MarcarAldea` | el Gobernador o el Maestro de Obras de la plaza, residente y dentro | de la plaza madre (la aldea agrícola, Economia_Construccion §14.0) |
| `marcar_pueblo` | `MarcarPueblo` | el Gobernador o el Maestro de Obras de la plaza, residente y dentro | de la plaza madre (el panel de la madre, Doc 4.2.2) |
| `mejorar_aldea` | `MejorarAldea` | el Gobernador o el Maestro de Obras de la plaza, residente y dentro | de la plaza madre; también dentro de la aldea, residente de la madre y con el cargo (Economia_Construccion §14.0.1, 2026-10-29) |
| `comprar_cabezas` | `ComprarCabezas` | el Gobernador o el Tesorero de la plaza, residente y dentro | de la plaza; aldea ganadera suya, activa y sin ocupar (Economia_Construccion §14.0; comando extendido 206, subcódigo 83, orden 275) |
| `mejorar_avanzada` | `MejorarAvanzada` | el Gobernador o el Maestro de Obras de la plaza, residente y dentro | de la plaza madre |
| `mejorar_edificio_ahora` | `MejorarEdificio` | el Gobernador o el Maestro de Obras de la plaza, residente y dentro | de la plaza |
| `mejorar_recinto` | `MejorarRecinto` | el titular del cargo de la orden, residente y dentro | de la plaza |
| `mover_en_cola` | `MoverEnCola` | el Gobernador o el Maestro de Obras de la plaza, residente y dentro | de la plaza |
| `quitar_de_cola` | `QuitarDeCola` | el Gobernador o el Maestro de Obras de la plaza, residente y dentro | de la plaza |
| `cancelar_construccion` | `CancelarConstruccion` | el Gobernador o el Maestro de Obras de la plaza, residente y dentro | de la plaza |
| `asignar_buey` | `AsignarBuey` | el Gobernador o el Maestro de Obras de la plaza, residente y dentro | de la plaza |
| `elegir_receta` | `ElegirReceta` | el Gobernador o el Maestro de Obras de la plaza, residente y dentro | de la plaza; desde el 2026-12-16 vale para todo taller de una receta y el campo `insumo` es el recurso producido (Economia_Construccion §6.4) |
| `reparar_avanzada` | `RepararAvanzada` | el Gobernador o el Maestro de Obras de la plaza, residente y dentro | de la plaza madre (o de la plaza que tiene ahora la zona de una ciudadela sin dueño) |
| `reponer_carro_de_acarreo` | `ReponerCarro` | el Gobernador o el Maestro de Obras de la plaza, residente y dentro | de la plaza madre |
| `mejorar_carro_de_acarreo` | `MejorarCarro` | el Gobernador o el Maestro de Obras de la plaza, residente y dentro | de la plaza madre |
| `solicitar_ascenso` | `SolicitarAscenso` | el Gobernador de la plaza, residente y dentro | de la plaza |
| `vetar_jugador` | `VetarJugador` | el Gobernador de la plaza, residente y dentro | de la plaza; a un residente no se le veta (`puerta.residente`); sin cambio, `sin_cambios`; vetar saca al mapa a quien está dentro de la plaza, de sus pueblos o de sus avanzadas (5E) |

**Los residentes de la plaza (sistema 5, 5E)**: residir y estar dentro (`reside(A)`, `resideEnOrigen`, `puedeOperarAparcada`)

| Orden del contrato | Comando | Quién la da | Además (lo comprueba la orden, con su código) |
|---|---|---|---|
| `agregar_carro_caravana` | `AnadirCarro` | un residente de la plaza, dentro o con su columna a la puerta | del origen de la caravana |
| `cancelar_caravana` | `CancelarCaravana` | un residente de la plaza, dentro o con su columna a la puerta | del origen de la caravana |
| `comprar_animal_caravana` | `AnadirAnimal` | un residente de la plaza, dentro o con su columna a la puerta | del origen de la caravana |
| `crear_caravana` | `CrearCaravana` | un residente de la plaza, dentro o con su columna a la puerta | de la plaza |
| `enviar_caravana_al_origen` | `EnviarCaravanaAlOrigen` | un residente del origen, dentro de la plaza donde está aparcada | de la caravana aparcada, como `mover_carga_caravana_aparcada` |
| `mover_carga_caravana_aparcada` | `MoverCargaAparcada` | un residente del origen, dentro de la plaza donde está aparcada | de la caravana aparcada: residir en su origen y estar dentro de la plaza que la hospeda (`puedeOperarAparcada`); desde el 2026-11-04, descargar la que está en casa (`disponible` o `esperando` en su origen con encargo): residir en su origen y estar dentro (Comercio_Caravanas §5.7) |
| `mover_carro_caravana` | `MoverCarro` | un residente de la plaza, dentro o con su columna a la puerta | del origen de la caravana de la que sale |
| `quitar_carro_caravana` | `QuitarCarro` | un residente de la plaza, dentro o con su columna a la puerta | del origen de la caravana; comercial, en el taller (`caravana.no_en_taller`) y sin carga (`caravana.con_carga`); el carro queda libre en la plaza |
| `asignar_carro_libre` | `AsignarCarroLibre` | un residente de la plaza, dentro o con su columna a la puerta | del origen de la caravana; comercial y en el taller (`caravana.no_en_taller`); el carro libre ha de existir (`caravana.carro_libre_inexistente`) |
| `destruir_carro_libre` | `DestruirCarroLibre` | un residente de la plaza, dentro o con su columna a la puerta | de la plaza; sin devolver nada |
| `disolver_caravana` | `DisolverCaravana` | un residente de la plaza, dentro o con su columna a la puerta | del origen; comercial y en el taller (`caravana.no_en_taller`): la descarta con sus carros y animales, sin devolver nada; su escolta queda libre |
| `llevar_caravana_al_taller` | `LlevarCaravanaAlTaller` | un residente de la plaza, dentro o con su columna a la puerta | del origen; comercial y disponible (`caravana.no_disponible`) |
| `terminar_caravana` | `TerminarCaravana` | un residente de la plaza, dentro o con su columna a la puerta | del origen; comercial y en el taller (`caravana.no_en_taller`), con al menos un carro con su animal (`caravana.sin_carro_con_animal`); queda disponible |
| `preparar_caravana` | `PrepararCaravana` | un residente de la plaza, dentro o con su columna a la puerta | del origen de la caravana; el destino ha de ser una plaza de la misma Facción (`caravana.destino_de_otra_faccion`, desde el 2026-12-11) |
| `renombrar_caravana` | `RenombrarCaravana` | un residente de la plaza, dentro o con su columna a la puerta | del origen de la caravana; el nombre se recorta y vacío la deja sin nombre; como mucho 32 caracteres (`caravana.nombre_largo`), sin mirar si otra se llama igual (2026-11-02) |

**La columna**

| Orden del contrato | Comando | Quién la da | Además (lo comprueba la orden, con su código) |
|---|---|---|---|
| `adjuntar_caravana` | `AdjuntarCaravana` | el Líder de la columna | a la puerta de la caravana |
| `cargar_caravana` | `CargarCaravana` | un participante de la columna | la caravana adjunta (`caravana.no_esta_adjunta`), a la puerta (`radioPuerta`) de una plaza de su Facción (`caravana.plaza_ajena`); hasta lo que le cabe (`caravana.sin_capacidad`) |
| `descargar_caravana` | `DescargarCaravana` | un participante de la columna | las mismas condiciones que la carga; hasta lo que lleva la caravana y lo que cabe en el almacén (`caravana.nada_que_mover`, `almacen.sin_sitio`) |
| `comerciar_en_plaza` | `ComerciarEnPlaza` | el Líder de la columna | a la puerta de la plaza de la orden |
| `comerciar_a_cambio` | `ComerciarACambio` | el Líder de la columna | a la puerta de la plaza de las órdenes |
| `depositar_en_avanzada` | `DepositarEnAvanzada` | un participante de la columna | a la puerta de la avanzada operativa, o un participante de la cuenta dentro de ella con la columna (2026-11-07) |
| `entregar_en_obra` | `EntregarMateriales` | un participante de la columna | a la puerta de la obra del pueblo; ciudadano de la Facción de la obra |
| `entregar_en_obra` | `EntregarMaterialesAAvanzada` | un participante de la columna | a la puerta de la obra de la avanzada; ciudadano de la Facción de la obra |
| `estacionar_ejercito` | `Estacionar` | el Líder de la columna | como `marchar_a` |
| `marcha_forzada` | `MarchaForzada` | el Líder de la columna | como `marchar_a` |
| `reclamar_recompensa` | `ReclamarRecompensa` | la cuenta del héroe: la suya, de su plaza si es su Gobernador (o residente sin Gobernador), de su Facción si es su Rey | Misiones §4. Da la recompensa entera o la rechaza entera: `heroe.sin_residencia`, `almacen_personal.lleno`, `mision.almacen_lleno` y `mision.sin_capital` (Misiones §4.3) |
| `colgar_encargo` | `ColgarEncargo` | la cuenta del héroe | [`Participacion.md`](Participacion.md) §5 |
| `aceptar_encargo` | `AceptarEncargo` | la cuenta del héroe | [`Participacion.md`](Participacion.md) §5 |
| `dejar_encargo` | `DejarEncargo` | la cuenta del héroe | [`Participacion.md`](Participacion.md) §5 |
| `retirar_encargo` | `RetirarEncargo` | la cuenta del héroe | [`Participacion.md`](Participacion.md) §5 |
| `cobrar_encargo` | `CobrarEncargo` | la cuenta del héroe | [`Participacion.md`](Participacion.md) §5 |
| `elegir_rama` | `ElegirRama` | la cuenta del héroe | Misiones §6; `tutorial.rama_fijada` |
| `saltar_capitulo` | `SaltarCapitulo` | la cuenta del héroe | Misiones §6; `tutorial.capitulo` |
| `premiar_encargo` | `PremiarEncargo` | la cuenta del héroe | [`Participacion.md`](Participacion.md) §5 |
| `fundar` | `Fundar` | el Líder de la columna | con la Caravana de Fundación (`fundacion.sin_caravana`) y Facción |
| `marchar_a` | `MarcharA` | el Líder de la columna | a bordo, no desde dentro de un lugar (`heroe.dentro_de_un_lugar`), no una formación (`columna.en_formacion`) |
| `soltar_caravana` | `SoltarCaravana` | el Líder de la columna | el héroe va en ella; la caravana adjunta, con la columna dentro de una plaza de su Facción (`caravana.soltar_solo_dentro`): queda aparcada; en su origen vuelve a la flota, `disponible` (2026-12-02) |
| `llamar_caravana_a_casa` | `LlamarCaravanaACasa` | el Gobernador, el Tesorero o el Maestro de Caravanas de la plaza de origen, residente, esté donde esté | solo la caravana comercial (`caravana.no_es_comercial`); no en casa (`caravana.ya_en_casa`) ni en una ruta o encargo en marcha (`caravana.en_ruta`); aparcada en otra plaza, sale ya; adjunta, pregunta al Líder (`caravana.llamada_pendiente` si ya hay una) o, si llama el Líder, se entrega (2026-12-11) |
| `responder_llamada_de_caravana` | `ResponderLlamadaDeCaravana` | la cuenta del héroe | el Líder de la columna a la que va adjunta, con la pregunta viva (`caravana.sin_llamada`, `columna.solo_el_lider`) |

**La cuenta del héroe**

| Orden del contrato | Comando | Quién la da | Además (lo comprueba la orden, con su código) |
|---|---|---|---|
| `aportar_a_refundacion` | `AportarARefundacion` | la cuenta del héroe | en un campamento (dentro o con su columna a la puerta, `campamento.fuera_de_la_puerta`), ciudadano (`faccion.no_pertenece`) de una Facción sin plazas (`refundacion.con_plazas`); del almacén personal residiendo allí (`refundacion.no_resides`) o del carro: dentro, el que lleva (2026-11-02; `heroe.sin_columna` si no trajo ninguno); a la puerta, el de su columna siendo su Líder (`columna.solo_el_lider`) (5G-b) |
| `asignar_escolta` | `AsignarEscolta` | la cuenta del héroe | escuadras suyas en el campamento del origen de la caravana o, de visita dentro del origen siendo de su Facción, en la columna con la que entró (2026-11-04); cupo de escolta |
| `asignar_guarnicion` | `AsignarGuarnicion` | la cuenta del héroe | residente de la plaza o, de visita dentro de una plaza de su Facción, una escuadra de la columna con la que entró (2026-11-04); o, con la columna a la puerta de una plaza de su Facción, una escuadra de esa columna: a su campamento de guarnición si reside en ella, de visita si no (2026-11-10); cupo de guarnición |
| `atacar` | `Atacar` | la cuenta del héroe | en guerra o con `declara_guerra` (`guerra.confirmar`); a la puerta del objetivo |
| `recuperar_estructura` | `RecuperarEstructura` | la cuenta del héroe | héroe sano de la Facción dueña, a la puerta de su pueblo o atalaya ocupados (`orden.no_es_tuya`, `orden.no_ocupada`) o, con `asentamiento_id` («Retomar»), de su plaza tomada (`orden.no_es_tuya`, `orden.no_tomada`) |
| `borrar_loadout` | `BorrarLoadout` | la cuenta del héroe | — |
| `cambiar_seleccion_de_convocatoria` | `CambiarSeleccionDeConvocatoria` | la cuenta del héroe | integrante |
| `cancelar_batalla` | `CancelarBatalla` | la cuenta del héroe | quien la inició, antes de que empiece la partida (`batalla.no_puede_cancelar`) |
| `bajarse_de_batalla` | `BajarseDeBatalla` | la cuenta del héroe | quien combate en ella, antes de que empiece la partida (`batalla.ya_empezada`); la batalla sigue para los demás (Batalla_Unity_Ciclo §7.2, 2026-11-16) |
| `elegir_escuadras_de_batalla` | `ElegirEscuadrasDeBatalla` | la cuenta del héroe | quien combate en ella, antes de que empiece la partida (`batalla.ya_empezada`): cambia sus escuadras elegidas (Batalla_Unity_Ciclo §7.3, 2026-11-16) |
| `cancelar_convocatoria` | `CancelarConvocatoria` | la cuenta del héroe, aunque esté fuera | el Líder de la convocatoria |
| `cancelar_formacion` | `CancelarFormacion` | la cuenta del héroe | el héroe es el Líder de su columna (`columna.solo_el_lider`) |
| `ceder_liderazgo` | `CederLiderazgo` | la cuenta del héroe | el Líder |
| `colocar_avanzada` | `ColocarAvanzada` | el Gobernador o el Maestro de Obras de la plaza, residente y dentro | desde dentro de la madre, como la aldea, sin columna (2026-11-04, pedido del autor; antes, de 5E-1, con la columna del héroe en el sitio): el sitio, en tierra firme (`avanzada.fuera_del_sitio`), en su zona, sin pisar su ciudad ni otro elemento del mapa y con ruta por tierra hasta la madre (`avanzada.sin_ruta`) |
| `comprar_caravana_de_refundacion` | `ComprarCaravanaDeRefundacion` | la cuenta del héroe | en un campamento, ciudadano de una Facción sin plazas (`refundacion.con_plazas`) ni otra Caravana de Fundación (`refundacion.ya_tiene_caravana`); el fondo de su Facción cubre el coste (`refundacion.fondo_corto`) (5G-b) |
| `comprar_en_campamento` | `ComprarEnCampamento` | la cuenta del héroe | dentro del campamento o a su puerta; cupo diario; `pagar_con` (2026-11-02): el almacén personal solo residiendo allí (`almacen_personal.fuera_de_tu_residencia`), o el carro que lleva |
| `comprar_informe_plaza` | `ComprarInformePlaza` | la cuenta del héroe; en una plaza, dentro y Rey, Embajador o Gobernador | como `comprar_mirada`; conocer la plaza |
| `comprar_informe_region` | `ComprarInformeRegion` | la cuenta del héroe; en una plaza, dentro y Rey, Embajador o Gobernador | como `comprar_informe_plaza`, en la taberna de la plaza propia de la región; sin conocer plaza |
| `comprar_rumor` | `ComprarRumor` | la cuenta del héroe; en una plaza, dentro y Rey, Embajador o Gobernador | como `comprar_mirada`; algo que la Facción aún no tenga explorado (`rumor.sin_novedad`, sin cobrar) (2026-11-10, Niebla_De_Guerra §6.4) |
| `comprar_mirada` | `ComprarMirada` | la cuenta del héroe; en una plaza, dentro y Rey, Embajador o Gobernador | ciudadano, dentro de una plaza de su Facción con Taberna (el Rey, el Embajador o el Gobernador, `compraIntel`, 5E) o en un campamento |
| `comprar_tecnologia_aeda` | `ComprarTecnologiaAeda` | la cuenta del héroe, dentro de la plaza y Rey o Gobernador | la plaza existe (`asentamiento.desconocido`); un Aeda itinerante parado en ella (`aedas.no_hay_aeda`); la tecnología del catálogo (`tecnologia.desconocida`), de una Era vendible (`aedas.era_no_vendible`), que el Aeda conoce (`aedas.no_la_conoce`), no aparecida a la Facción dueña (`aedas.ya_aparecida`) y el oro del precio en el almacén de la plaza (`aedas.sin_oro`) (6D) |
| `conectarse` | `Conectarse` | la cuenta del héroe, aunque esté fuera | el único permitido fuera del mundo |
| `convocar_ejercito` | `ConvocarEjercito` | la cuenta del héroe | dentro de la plaza o del campamento |
| `crear_heroe` | `CrearHeroe` | su cuenta | una por cuenta (`heroe.ya_existe`); la administración crea los de otra cuenta y los bots |
| `dejar_de_perseguir` | `DejarDePerseguir` | la cuenta del héroe | el héroe es el Líder de su columna (`columna.solo_el_lider`) |
| `desarmar_caravana_fundacion` | `DesarmarCaravanaFundacion` | la cuenta del héroe | su titular (`fundacion.no_titular`), con la caravana suelta en su origen (`caravana.no_disponible`) (5G-b) |
| `desconectarse` | `Desconectarse` | la cuenta del héroe | — |
| `cerrar_sesion` | `CerrarSesion` | la cuenta del héroe | — (sin candado de batalla: combatiendo, sale al acabar la batalla) |
| `reponer_cedida` | `ReponerCedida` | la cuenta del héroe | una escuadra suya (`escuadra.ajena`), cedida a una guarnición o de escolta (`escuadra.no_cedida`), no reservada para una batalla y a la que le faltan soldados; paga de su almacén personal y toma la población de su residencia, como reclutar allí (Heroe_Y_Tropa §11.5, 2026-12-07) |
| `elegir_formacion` | `ElegirFormacion` | la cuenta del héroe | una escuadra suya (`escuadra.ajena`); una formación de su tropa (`formacion.desconocida`) que permite la tecnología de su Facción (`formacion.sin_tecnologia`); sin héroe ni Facción, solo las que no piden tecnología (Heroe_Y_Tropa §10.4, 2026-11-11) |
| `equipar_objeto` | `EquiparObjeto` | la cuenta del héroe | dentro de una plaza, un pueblo o un campamento (`equipo.fuera_de_lugar`) y sin escuadras reservadas para una batalla (`equipo.en_batalla`, D2); las reglas de Objetos_Del_Heroe §3.2 (Heroe_Y_Tropa §4.5, 2026-11-12) |
| `desequipar_objeto` | `DesequiparObjeto` | la cuenta del héroe | donde se equipa (D2); el arma no se quita (`equipo.arma_fija`) y lo quitado tiene que caber en la mochila (`mochila.llena`) |
| `guardar_objeto` | `GuardarObjeto` | la cuenta del héroe | dentro de su residencia (`heroe.sin_residencia`, `almacen_objetos.fuera_de_tu_residencia`; D22): de la mochila al almacén de objetos (`almacen_objetos.lleno`) |
| `sacar_objeto` | `SacarObjeto` | la cuenta del héroe | dentro de su residencia (D22): del almacén de objetos a la mochila (`mochila.llena`) |
| `comprar_objeto` | `ComprarObjeto` | la cuenta del héroe | dentro de una plaza con la Armería activa (`armeria.sin_armeria`, D1) o, desde el 2026-11-19, de un campamento de mercenarios (sin Facción: solo lo que no pide tecnología); el metal, con la tecnología de la Facción de la plaza (`armeria.sin_tecnologia`); sus monedas (`heroe.sin_monedas`) y sitio en la mochila (`mochila.llena`) (Heroe_Y_Tropa §4.6, 2026-11-12) |
| `vender_objeto` | `VenderObjeto` | la cuenta del héroe | dentro de una plaza con la Armería activa (D1) o de un campamento de mercenarios (2026-11-19); una casilla de su mochila |
| `forjar_objeto` | `ForjarObjeto` | la cuenta del héroe | dentro de una plaza con la Armería activa (`armeria.sin_armeria`, D1), con su forja abierta a su grupo (`forja.cerrada`; la misma Facción, siempre) y la Era del tier (`forja.era_cerrada`); plano y crisoles (mochila), materiales (almacén personal y carro en su residencia, carro en las demás) y el impuesto en monedas (`heroe.sin_monedas`) (Heroe_Y_Tropa §4.6, 2026-11-12) |
| `usar_objeto` | `UsarObjeto` | la cuenta del héroe | donde se equipa (D2); una medalla de tropa, sobre una escuadra suya que no esté en el nivel máximo |
| `entrar_en_asentamiento` | `EntrarEnAsentamiento` | la cuenta del héroe | su columna a la puerta (`radioPuerta`); el acceso de la plaza (`acceso.cerrado`) |
| `entrar_en_avanzada` | `EntrarEnAvanzada` | la cuenta del héroe | como `entrar_en_pueblo` |
| `entrar_en_campamento` | `EntrarEnCampamento` | la cuenta del héroe | el héroe es el Líder de su columna (`columna.solo_el_lider`) si no va solo; su columna a la puerta (`radioPuerta`) |
| `entrar_en_pueblo` | `EntrarEnPueblo` | la cuenta del héroe | el héroe es el Líder de su columna (`columna.solo_el_lider`) si no va solo; su columna a la puerta (`radioPuerta`); el acceso heredado |
| `guardar_loadout` | `GuardarLoadout` | la cuenta del héroe | — |
| `guardar_en_almacen_personal` | `GuardarEnAlmacenPersonal` | la cuenta del héroe | dentro de su residencia; o el Líder de su columna (`columna.solo_el_lider`) con ella a la puerta de su residencia (`almacen_personal.fuera_de_tu_residencia`) |
| `guarnecer` | `Guarnecer` | la cuenta del héroe | el héroe es el Líder de su columna (`columna.solo_el_lider`); su columna a la puerta (`radioPuerta`) |
| `guarnecer_avanzada` | `GuarnecerAvanzada` | la cuenta del héroe | residente de la plaza madre (`avanzada.no_resides`); su columna a la puerta (`radioPuerta`) de la avanzada, o él dentro con ella (2026-11-07) |
| `inspeccionar` | `Inspeccionar` | la cuenta del héroe | el objetivo en el mapa (`inspeccion.a_cubierto`) y a su alcance |
| `lanzar_caravana_fundacion` | `LanzarCaravanaFundacion` | la cuenta del héroe | ciudadano de la Facción de la plaza (`fundacion.no_ciudadano`) que reside y está en ella (`fundacion.no_resides`, Proy §5.2.4); nivel operativo 2 (`fundacion.nivel_insuficiente`), cooldown de caravanas (`caravana.en_cooldown`), cap con las caravanas vivas (`fundacion.cap_alcanzado`) y el coste (`caravana.sin_recursos`) (5G-b) |
| `movilizar_ejercito` | `MovilizarEjercito` | la cuenta del héroe | como `salir_al_mundo` |
| `ordenar_escuadras` | `OrdenarEscuadras` | la cuenta del héroe | — |
| `organizar_ejercito` | `OrganizarEjercito` | la cuenta del héroe | el Líder |
| `partir_convocatoria` | `PartirConvocatoria` | la cuenta del héroe | el Líder de la convocatoria; las `caravanas` comerciales, solo en una plaza, de su Facción y con la carga de su almacén; si algo se rechaza, no sale nada |
| `pasar_a_viveres` | `PasarAViveres` | la cuenta del héroe | el héroe es el Líder de su columna (`columna.solo_el_lider`) |
| `perseguir` | `Perseguir` | la cuenta del héroe | el héroe es el Líder de su columna (`columna.solo_el_lider`) |
| `quitar_escolta` | `QuitarEscolta` | la cuenta del héroe | las escuadras que él cedió |
| `recuperar_escolta` | `RecuperarEscolta` | la cuenta del héroe | todas las suyas, esté donde esté la caravana; no en batalla (`caravana.no_disponible`) |
| `reclamar_caravana` | `ReclamarCaravana` | la cuenta del héroe | a bordo de su columna, en mundo abierto, a `radioEncuentro` (`caravana.lejos`) de la Caravana de Fundación de su Facción (`caravana.faccion_ajena`) que vuelve sola (`caravana.no_reclamable`); su columna personal pasa a ser un ejército (5G-b) |
| `reclutar_en_campamento` | `ReclutarEnCampamento` | la cuenta del héroe | dentro del campamento o a su puerta |
| `reclutar_tropa` | `ReclutarTropa` | la cuenta del héroe | dentro de la plaza; residente (todo) o de la Facción dueña sin veto: escuadra nueva, que va a la columna con la que entró (`heroe.sin_columna`, `liderazgo.superado`), y reponer; con el reclutamiento cerrado a los ciudadanos, solo reponer (`reclutamiento.solo_reponer`) (2026-11-10) |
| `repartir_puntos` | `RepartirPuntos` | la cuenta del héroe | — |
| `repostar` | `Repostar` | la cuenta del héroe | el héroe es el Líder de su columna (`columna.solo_el_lider`); su columna a la puerta (`radioPuerta`) de la plaza (`repostar.sin_lugar`) |
| `repostar` | `RepostarEnAvanzada` | la cuenta del héroe | el héroe es el Líder de su columna (`columna.solo_el_lider`); su columna a la puerta (`radioPuerta`) de la avanzada, o él dentro con ella (2026-11-07) |
| `repostar_en_campamento` | `RepostarEnCampamento` | la cuenta del héroe | a la puerta del campamento |
| `responder_peticion_de_convocatoria` | `ResponderPeticionDeConvocatoria` | la cuenta del héroe | el Líder de la convocatoria |
| `responder_peticion_de_union` | `ResponderPeticionDeUnion` | la cuenta del héroe | el Líder de la columna |
| `responder_mudanza_al_fundar` | `ResponderMudanzaAlFundar` | la cuenta del héroe | un fundador que reside en una plaza, con la fundación de su columna pendiente (`fundacion.sin_pendiente`) |
| `cancelar_fundacion_pendiente` | `CancelarFundacionPendiente` | la cuenta del héroe | el Líder de la columna con la fundación pendiente (`fundacion.sin_pendiente`, `columna.solo_el_lider`) |
| `retirar_de_refundacion` | `RetirarDeRefundacion` | la cuenta del héroe | como `aportar_a_refundacion`, sin mirar las plazas; lo que aportó (`refundacion.sin_aporte`), hasta el hueco (5G-b) |
| `retirar_de_avanzada` | `RetirarDeAvanzada` | la cuenta del héroe | escuadras suyas; su columna a la puerta (`radioPuerta`) de la avanzada, o él dentro con ella (2026-11-07) |
| `retirar_guarnicion` | `RetirarGuarnicion` | la cuenta del héroe | la dejada de visita, desde dentro de esa plaza; con la columna a la puerta de una plaza de su Facción, la que la guarnece (de visita o de su campamento) vuelve a la columna, sin pasar de su Liderazgo (2026-11-10) |
| `sacar_del_almacen_personal` | `SacarDelAlmacenPersonal` | la cuenta del héroe | como `guardar_en_almacen_personal`; hasta lo que cabe en el carro (`carro.no_cabe`) |
| `salir_al_mundo` | `SalirAlMundo` | la cuenta del héroe | desde su residencia (`salida.solo_de_tu_residencia`); escuadras suyas |
| `salir_de_asentamiento` | `SalirDeAsentamiento` | la cuenta del héroe | estar dentro |
| `salir_de_avanzada` | `SalirDeAvanzada` | la cuenta del héroe | estar dentro |
| `ampliar_almacen_de_cerco` | `AmpliarAlmacenDeCerco` | la cuenta del héroe | [`Cerco.md`](Cerco.md) |
| `armar_en_cerco` | `ArmarEnCerco` | la cuenta del héroe | [`Cerco.md`](Cerco.md) |
| `depositar_en_cerco` | `DepositarEnCerco` | un participante de la columna | [`Cerco.md`](Cerco.md) |
| `elegir_fin_de_cerco` | `ElegirFinDeCerco` | la cuenta del héroe | [`Cerco.md`](Cerco.md) |
| `entrar_en_cerco` | `EntrarEnCerco` | la cuenta del héroe | a la puerta del campamento y de la Facción atacante, o admitida en sus ataques |
| `fijar_hora_de_asalto` | `FijarHoraDeAsalto` | la cuenta del héroe, Rey de la Facción | [`Cerco.md`](Cerco.md) |
| `guarnecer_cerco` | `GuarnecerCerco` | la cuenta del héroe | [`Cerco.md`](Cerco.md) |
| `levantar_cerco` | `LevantarCerco` | la cuenta del héroe | [`Cerco.md`](Cerco.md) |
| `plantar_cerco` | `PlantarCerco` | la cuenta del héroe | [`Cerco.md`](Cerco.md) |
| `reparar_brecha` | `RepararBrecha` | el titular del cargo de la orden, residente y dentro | [`Cerco.md`](Cerco.md) |
| `repostar` | `RepostarEnCerco` | la cuenta del héroe | dentro del campamento de cerco |
| `retirar_de_cerco` | `RetirarDeCerco` | la cuenta del héroe | [`Cerco.md`](Cerco.md) |
| `salir_de_cerco` | `SalirDeCerco` | la cuenta del héroe | estar dentro |
| `salir_de_pueblo` | `SalirDePueblo` | la cuenta del héroe | estar dentro |
| `guarnecer_pueblo` | `GuarnecerPueblo` | la cuenta del héroe | dentro del pueblo o con la columna a su puerta (2026-11-10), ciudadano de la Facción de la madre, escuadrones de esa columna y dentro de su cupo (Economia_Construccion §14.0.1) |
| `retirar_de_pueblo` | `RetirarDePueblo` | la cuenta del héroe | dentro del pueblo o con la columna a su puerta (2026-11-10), ciudadano de la Facción de la madre; a su columna sin pasar de su Liderazgo (§14.0.1) |
| `cargar_de_pueblo` | `CargarDePueblo` | la cuenta del héroe | dentro del pueblo o, desde el 2026-11-19, con su columna a su puerta siendo su Líder; ciudadano de la Facción de la madre; del almacén local al carro de su columna (§14.0.1) |
| `dejar_en_pueblo` | `DejarEnPueblo` | la cuenta del héroe | dentro del pueblo o, desde el 2026-11-19, con su columna a su puerta siendo su Líder; ciudadano de la Facción de la madre; solo lo que el pueblo produce (§14.0.1) |
| `cargar_de_plaza` | `CargarDePlaza` | la cuenta del héroe | dentro de la plaza o, desde el 2026-11-19, con su columna a su puerta siendo su Líder; ciudadano de su Facción (resida o no); si el Gobernador lo cerró, solo él y el Tesorero (Movimiento_Ejercitos §9.1) |
| `dejar_en_plaza` | `DejarEnPlaza` | la cuenta del héroe | dentro de la plaza o, desde el 2026-11-19, con su columna a su puerta siendo su Líder; de su Facción o de una aliada o vasalla (Movimiento_Ejercitos §9.1) |
| `cerrar_almacen_a_ciudadanos` | `CerrarAlmacenACiudadanos` | el Gobernador de la plaza, residente y dentro |
| `cerrar_reclutamiento_a_ciudadanos` | `CerrarReclutamientoACiudadanos` | el Gobernador o un General de la plaza, residente y dentro | de la plaza; sin cambio, `sin_cambios`; cerrado, los ciudadanos que no residen solo reponen (2026-11-10, Heroe_Y_Tropa §11.1) |
| `configurar_forja` | `ConfigurarForja` | el Gobernador o el Tesorero de la plaza, residente y dentro | de la plaza, a un grupo de fuera (aliados, neutrales o enemigos; nunca los Aedas, que no forjan); el recargo, uno de `OBJETOS.forja.recargosPct` (`forja.recargo_invalido`); sin cambio, `sin_cambios` (Heroe_Y_Tropa §4.6, 2026-11-12) |
| `contratar_mercenario` | `ContratarMercenario` | la cuenta del héroe | con un cargo que alcance (`mercenario.sin_alcance`), Facción que no es de bots (`mercenario.faccion_de_bots`), mercenario ofrecido (`mercenario.no_ofrecido`), en su campamento (`campamento.fuera_de_la_puerta`), plazo válido (el comando no lleva objetivo), la tarifa en el carro o, en el campamento donde reside, en el almacén personal (`pagar_con`; `almacen_personal.fuera_de_tu_residencia`, `heroe.sin_columna`, `mercenarios.sin_oro`) (Mercenarios_Por_Contrato §3 a §5) |
| `prorrogar_contrato` | `ProrrogarContrato` | la cuenta del héroe | contrato temporal con su Facción, quien podría firmarlo hoy, en persona y con el oro; el contrato personal, también a distancia con monedas (Mercenarios_Por_Contrato §6.2 y §3.5) |
| `ordenar_mercenario` | `OrdenarMercenario` | la cuenta del héroe | de 1 a 16 mercenarios con contrato con su Facción (`mercenario.lista_invalida`), un cargo que alcance y una orden que admita su trabajo (Mercenarios_Por_Contrato §6) |
| `terminar_orden_mercenario` | `TerminarOrdenMercenario` | la cuenta del héroe | de 1 a 16 mercenarios con contrato con su Facción y una orden vigente (`mercenario.lista_invalida`, `mercenario.sin_orden`), y un cargo que alcance y rango para sustituirla, todo o nada (Mercenarios_Por_Contrato §6.3) |
| `mudar_mercenario` | `MudarMercenario` | la cuenta del héroe | Rey o Embajador, un permanente (`mercenario.tipo_de_contrato`) y una plaza de la Facción (Mercenarios_Por_Contrato §6.2) |
| `priorizar_sequito` | `PriorizarSequito` | la cuenta del héroe | solo el comandante jugador y con su Séquito entero, sin repetidos (`mercenario.lista_invalida`, `mercenario.solo_jugadores`; Mercenarios_Por_Contrato §3.4) |
| `despedir_mercenario` | `DespedirMercenario` | la cuenta del héroe | quien podría firmar el contrato; si combate, el fin se aplaza (Mercenarios_Por_Contrato §7) |
| `valorar_mercenario` | `ValorarMercenario` | la cuenta del héroe | quien lo firmó o el Rey, con un contrato acabado sin valorar y en plazo (`mercenario.sin_valoracion`) (Mercenarios_Por_Contrato §8.2) |
| `elegir_premio_de_tropa` | `ElegirPremioDeTropa` | la cuenta del héroe | solo quien manda al mercenario (`mercenario.sin_alcance`), con contrato (`mercenario.sin_contrato`) y un premio pendiente (`mercenario.sin_premio`), una tropa que se entrene hoy en su plaza (`mercenarios.sin_plaza`) hasta el escalón de su rango (`mercenario.fuera_de_licencia`) (Mercenarios_Por_Contrato §8.3) |
| `proponer_cesion` | `ProponerCesion` | la cuenta del héroe | Rey o Embajador, un permanente del pool y un ciudadano jugador de la Facción (Mercenarios_Por_Contrato §6.7) |
| `responder_cesion` | `ResponderCesion` | la cuenta del héroe | a quien se propuso, con plaza libre en su Séquito si acepta (Mercenarios_Por_Contrato §6.7) |
| `acabar_cesion` | `AcabarCesion` | la cuenta del héroe | Rey, Embajador o el comandante del cedido; en batalla se aplaza (Mercenarios_Por_Contrato §6.7) |
| `juramentar_mercenario` | `Juramentar` | la cuenta del héroe | solo el comandante y sobre su contrato personal vigente (`mercenario.sin_contrato`), no un cedido (`mercenario.tipo_de_contrato`), con la lealtad al tope (`mercenario.sin_lealtad`) y pagando la tarifa de 30 días como una prórroga (Mercenarios_Por_Contrato §3.5) |
| `reponer_mercenario` | `ReponerMercenario` | la cuenta del héroe | solo el comandante, sobre un mercenario de su Séquito (`mercenario.sin_contrato`), con los dos dentro de su residencia (`sequito.no_estan_juntos`), algo que reponer (`sequito.nada_que_reponer`) y las monedas del total (`heroe.sin_monedas`) (Mercenarios_Por_Contrato §3.6) |
| `configurar_renovacion` | `ConfigurarRenovacion` | la cuenta del héroe | solo el comandante y sobre su contrato personal vigente (`mercenario.sin_contrato`), con un plazo de la tabla (`mercenario.plazo_invalido`) o sin él para apagarla (Mercenarios_Por_Contrato §3.5) |
| `equipar_a_mercenario` | `EquiparAMercenario` | la cuenta del héroe | el comandante de ese mercenario (`mercenario.sin_contrato`), los dos juntos en una plaza, un pueblo o un campamento (`mercenario.no_juntos`, `equipo.fuera_de_lugar`) y sin tropa reservada para una batalla (`equipo.en_batalla`); sin mover otro hueco fijado (`mercenario.fijado`) (Mercenarios_Por_Contrato §3.7) |
| `fijar_loadout_de_mercenario` | `FijarLoadoutDeMercenario` | la cuenta del héroe | el comandante de ese mercenario, los dos juntos y sin tropa en batalla como en `equipar_a_mercenario` (`mercenario.no_juntos`, `equipo.fuera_de_lugar`, `equipo.en_batalla`), con las escuadras que el mercenario ya tiene y dentro de su Liderazgo (las reglas de `guardar_loadout`; Mercenarios_Por_Contrato §3.7) |
| `soltar_equipo_de_mercenario` | `SoltarEquipoDeMercenario` | la cuenta del héroe | el comandante de ese mercenario; una pieza prestada vuelve a su almacén de objetos (soltar el arma devuelve la del mercenario, y si eso movería otro hueco fijado, `mercenario.fijado`); soltar lo que no está fijado no cambia nada (Mercenarios_Por_Contrato §3.7) |
| `soltar_loadout_de_mercenario` | `SoltarLoadoutDeMercenario` | la cuenta del héroe | el comandante de ese mercenario; sin loadout fijado no cambia nada (Mercenarios_Por_Contrato §3.7) |
| `anadir_mercenario_a_caravana` | `AnadirMercenarioACaravana` | la cuenta del héroe | un mercenario presente en la plaza de origen que puede mandar (de su Séquito o del pool de la plaza), con la caravana parada en su origen, `Disponible` o `Esperando` con encargo (`caravana.no_disponible`, `mercenario.sin_contrato`, `mercenario.no_esta_presente`, `mercenario.ya_va_en_caravana`); le da la orden `guardar` de esa caravana y entra (Mercenarios_Por_Contrato §6.9) |
| `quitar_mercenario_de_caravana` | `QuitarMercenarioDeCaravana` | la cuenta del héroe | quien lo puso: su comandante, quien firmó su contrato o quien le dio la orden (`mercenario.no_va_en_la_caravana`, `mercenario.sin_alcance`); en el origen queda en la plaza y en ruta, en el mapa donde esté la caravana (Mercenarios_Por_Contrato §6.9) |
| `entrar_en_caravana` | `EntrarEnCaravana` | la cuenta del héroe | el mercenario con la orden `guardar` de esa caravana; solo la da el motor desde su conducta (`mercenario.sin_orden`, `mercenario.no_esta_presente`; Mercenarios_Por_Contrato §6.9) |
| `recoger_de_la_consigna` | `RecogerDeLaConsigna` | la cuenta del héroe | la pieza de esa casilla de su consigna (`consigna.sin_pieza`), con sitio en su mochila (`mochila.llena`) |
| `anadir_al_ejercito` | `AnadirAlEjercito` | la cuenta del héroe | un miembro de su Séquito presente en el lugar donde prepara su ejército (`mercenario.sin_contrato`, `sequito.sin_ejercito`, `sequito.no_esta_presente`) |
| `quitar_del_ejercito` | `QuitarDelEjercito` | la cuenta del héroe | un miembro de su Séquito que añadió al ejército (`mercenario.sin_contrato`, `sequito.no_va_en_el_ejercito`) |
| `elegir_pieza_de_mercenario` | `ElegirPiezaDeMercenario` | la cuenta del héroe | quien manda al mercenario al completar su contrato: una pieza de las que se le ofrecen (`mercenario.sin_eleccion`, `mercenario.pieza_invalida`) |
| `repartir_puntos_de_mercenario` | `RepartirPuntosDeMercenario` | la cuenta del héroe | quien manda a un mercenario del motor con contrato (`mercenario.sin_contrato`), con las reglas de `repartir_puntos` |
| `salir_del_campamento` | `SalirDelCampamento` | la cuenta del héroe | desde el campamento donde está |
| `separarse_de_convocatoria` | `SepararseDeConvocatoria` | la cuenta del héroe | integrante |
| `separarse_del_ejercito` | `SepararseDelEjercito` | la cuenta del héroe | participante |
| `unirse_a_batalla` | `UnirseABatalla` | la cuenta del héroe | en el sitio del bando (dentro para defender, fuera para atacar; en el asalto de un cerco, dentro del campamento para atacar) |
| `unirse_a_convocatoria` | `UnirseAConvocatoria` | la cuenta del héroe | dentro del lugar de la convocatoria |
| `unirse_a_ejercito` | `UnirseAEjercito` | la cuenta del héroe | su columna a la puerta (`radioPuerta`) de la columna; la política de unión |
| `unirse_en_campo` | `UnirseEnCampo` | la cuenta del héroe | a la vista de la columna; la política de unión; con un ejército propio, solo su Líder (`columna.solo_el_lider`) y manda el del ejército que acepta |
| `desechar` | `Desechar` | la cuenta del héroe | carro propio o carga común si es el Líder, fuera de batalla |
| `desechar` | `Desechar` | el Gobernador, el Tesorero o el Maestro de Caravanas de la plaza de origen, residente, esté donde esté | caravana fuera de batalla |
| `vaciar_carro` | `VaciarCarro` | la cuenta del héroe | dentro de su residencia |
| `volver_a_base` | `VolverABase` | la cuenta del héroe | con residencia; su columna personal en el mapa, no en un ejército ni en formación ni en batalla; sin perseguidor (`heroe.volver_base_perseguido`); con el enfriamiento cumplido (`heroe.volver_base_enfriamiento`); su residencia no es una plaza tomada (`orden.plaza_tomada`) ni tiene un levantamiento convocado (`orden.levantamiento_convocado`); no mira la puerta |
| `pedir_amistad` | `PedirAmistad` | la cuenta del héroe, aunque esté fuera | a un héroe de jugador por su nombre, esté o no en el mundo; `social.heroe_desconocido`, `social.es_bot`, `social.uno_mismo`, `social.ya_amigos`, `social.bloqueado`, `social.tope_solicitudes`; si te tiene bloqueado se acepta igual y no le llega (Grupos_Y_Chat §5; comando extendido 206, subcódigo 73, orden 265) |
| `responder_amistad` | `ResponderAmistad` | la cuenta del héroe, aunque esté fuera | con una solicitud suya sin contestar; `social.sin_solicitud`, `social.tope_amigos` (subcódigo 74, orden 266) |
| `quitar_amistad` | `QuitarAmistad` | la cuenta del héroe, aunque esté fuera | deshace la amistad y retira la solicitud que mandaste; sin nada que quitar, sin cambios (subcódigo 75, orden 267) |
| `bloquear` | `Bloquear` | la cuenta del héroe, aunque esté fuera | a un héroe de jugador por su nombre; rompe la amistad y quita las solicitudes entre los dos; `social.tope_bloqueados` (subcódigo 76, orden 268) |
| `desbloquear` | `Desbloquear` | la cuenta del héroe, aunque esté fuera | sin cambios si no lo tenía bloqueado (subcódigo 77, orden 269) |

**La Facción, la ciudadanía y la residencia (sistema 5, 5B)**

| Orden del contrato | Comando | Quién la da | Además (lo comprueba la orden, con su código) |
|---|---|---|---|
| `asignar_embajador` | `AsignarEmbajador` | la cuenta del héroe, Rey de la Facción | el designado es ciudadano (`faccion.no_ciudadano`); la Facción existe (`faccion.no_existe`) |
| `asignar_rey` | `AsignarRey` | la cuenta del héroe, ciudadano de la Facción (con Rey, solo él) | el designado es ciudadano (`faccion.no_ciudadano`) |
| `cambiar_residencia` | `CambiarResidencia` | la cuenta del héroe | una plaza de su Facción (`residencia.plaza_ajena`) que no esté tomada por los rebeldes (`orden.plaza_tomada`) y donde aún no reside (`residencia.ya_reside`); sin cooldown (`residencia.cooldown`) ni ejército en preparación (`heroe.en_convocatoria`); ni la plaza de destino ni la suya están en batalla (`batalla.bloqueado`, 5B-10) ni tiene tropa en una batalla (`escuadra.en_batalla`, 2026-11-29) |
| `crear_faccion` | `CrearFaccion` | la cuenta del héroe | nombre (`faccion.nombre_vacio`, `faccion.nombre_duplicado`), sigilo (`faccion.sigilo_invalido`, `faccion.sigilo_duplicado`), sin Facción (`faccion.ya_pertenece`); desde el 2026-11-19 sin enfriamiento tras dejar otra |
| `dejar_faccion` | `DejarFaccion` | la cuenta del héroe | es ciudadano (`faccion.no_pertenece`); no va en un ejército ni en uno en preparación, ni en una formación (`faccion.en_ejercito`, Q7); su plaza no está en batalla (`batalla.bloqueado`, 5B-10) ni tiene tropa en una batalla (`escuadra.en_batalla`, 2026-11-29) |
| `dejar_residencia` | `DejarResidencia` | la cuenta del héroe | reside en una plaza (`residencia.sin_plaza`); sin cooldown ni ejército en preparación; su plaza no está en batalla (`batalla.bloqueado`, 5B-10) ni tiene tropa en una batalla (`escuadra.en_batalla`, 2026-11-29) |
| `residir_en_campamento` | `ResidirEnCampamento` | la cuenta del héroe | el campamento existe y aún no reside en él (`residencia.ya_reside`); sin cooldown ni ejército en preparación; su plaza no está en batalla (`batalla.bloqueado`, 5B-10) ni tiene tropa en una batalla (`escuadra.en_batalla`, 2026-11-29) |
| `ascender_recluta` | `AscenderRecluta` | la cuenta del héroe, Rey, Embajador o Gobernador de la Facción | el Gobernador, solo a los que residen en su ciudad; el ascendido es ciudadano (`faccion.no_ciudadano`) y sin marca |
| `expulsar_de_faccion` | `ExpulsarDeFaccion` | la cuenta del héroe, Rey, Embajador o Gobernador de la Facción | el Rey, a cualquiera menos a sí mismo; el Embajador y el Gobernador (a los de su ciudad), solo a Reclutas; los rechazos de `dejar_faccion` |
| `fijar_puerta_de_faccion` | `FijarPuertaDeFaccion` | la cuenta del héroe, Rey de la Facción | — |
| `fijar_busca_de_faccion` | `FijarBuscaDeFaccion` | la cuenta del héroe, Rey de la Facción | como mucho `CIUDADANIA.textoJugadorMaximo` (120) caracteres (`faccion.busca_larga`), sin caracteres de control (`faccion.busca_control`) |
| `responder_solicitud` | `ResponderSolicitud` | la cuenta del héroe, Rey, Embajador o Gobernador de la Facción | sin excepción: si la Facción no existe, `faccion.no_existe`; el héroe lo pidió (`faccion.no_ha_pedido`) y no es ciudadano de otra; aceptar a quien va en un ejército, `faccion.en_ejercito` (5B-6) |
| `solicitar_ingreso` | `SolicitarIngreso` | la cuenta del héroe | la Facción existe y no es ciudadano de ninguna (`faccion.ya_pertenece`); no va en un ejército (`faccion.en_ejercito`, 5B-6); no dejó una Facción hace menos de `cooldownIngresoFaccionHoras`, tampoco esa (`faccion.cooldown_ingreso`, 2026-11-19); pedir dos veces no cambia nada |
| `cancelar_solicitud` | `CancelarSolicitud` | la cuenta del héroe | solo la suya; la Facción existe (`faccion.no_existe`) y tiene su solicitud abierta (`faccion.no_ha_pedido`); 2026-11-19 |

**La capital y el nombre de la plaza (sistema 5, 5C)**

| Orden del contrato | Comando | Quién la da | Además (lo comprueba la orden, con su código) |
|---|---|---|---|
| `designar_capital` | `DesignarCapital` | la cuenta del héroe, Rey de la Facción | la Facción existe (`faccion.no_existe`); una plaza suya (`capital.plaza_ajena`) con Palacio activo (`capital.sin_palacio`) que no es ya la capital (`capital.ya_es_la_capital`); con la designada en pie, `CAPITAL.cooldownDias` (`capital.cooldown`) |
| `renombrar_asentamiento` | `RenombrarAsentamiento` | la cuenta del héroe, Gobernador de la plaza, residente | **solo el Gobernador** (2026-12-07; antes, cualquier residente), esté o no dentro; el nombre se recorta y vacío deja la plaza sin nombre; como mucho 32 caracteres (`asentamiento.nombre_largo`), sin caracteres de control (`asentamiento.nombre_control`, 2026-11-29) y único entre las plazas y los pueblos vivos (`asentamiento.nombre_duplicado`, 5C-6 y 2026-12-07) |
| `renombrar_pueblo` | `RenombrarPueblo` | la cuenta del héroe, Gobernador de la plaza, residente | del Gobernador de la **plaza madre** del pueblo o aldea (2026-12-07), esté o no dentro; sin límite de veces; mismas reglas de texto y de unicidad que la plaza (`pueblo.desconocido` si no existe) |

**Las relaciones entre Facciones (sistema 5, 5D)**

| Orden del contrato | Comando | Quién la da | Además (lo comprueba la orden, con su código) |
|---|---|---|---|
| `admitir_otras_facciones` | `AdmitirOtrasFacciones` | la cuenta del héroe, Rey de la Facción | la Facción existe (`faccion.no_existe`); sin cambio, `sin_cambios` |
| `declarar_guerra` | `DeclararGuerra` | la cuenta del héroe, Rey o Embajador de la Facción | de `faccion_a_id`; sin relación activa entre las dos (`diplomacia.ya_hay_relacion`: a una aliada hay que romperle antes la alianza), las dos existen; arrastre por vasallaje; `guerraTrasRomperAlianza` si toca |
| `proponer_paz` | `ProponerPaz` | la cuenta del héroe, Rey o Embajador de la Facción | de `faccion_id`; una guerra activa (`diplomacia.relacion_desconocida`, `diplomacia.relacion_rota`, `diplomacia.no_es_guerra`) de la que es parte (`diplomacia.no_es_parte`) y en la que aún no la ofreció (`diplomacia.ya_ofrecio_paz`) |
| `proponer_relacion` | `ProponerRelacion` | la cuenta del héroe, Rey o Embajador de la Facción | de `faccion_a_id`; par válido (`diplomacia.ya_hay_relacion`), las dos con Rey (`diplomacia.sin_rey`), en un vasallaje ninguna vasalla de nadie (`diplomacia.vasalla_de_tercera`), en una alianza la reputación de A ≥ `umbralBajoParaEmbajador` (`diplomacia.reputacion_baja`); una sola pendiente por par (`diplomacia.ya_pendiente`); el tributo, solo en un vasallaje y no negativo (`diplomacia.tributo_invalido`) |
| `rebelion_vasallo` | `RebelionVasallo` | la cuenta del héroe, Rey o Embajador de la Facción | de la vasalla de la relación; un vasallaje activo (`diplomacia.no_es_vasallaje`, `diplomacia.relacion_rota`) |
| `responder_relacion` | `ResponderRelacion` | la cuenta del héroe, Rey de la Facción | de la Facción B de la propuesta; vigente (`diplomacia.propuesta_desconocida`, `diplomacia.propuesta_caducada`); aceptar revalida todo y exige que ninguna de las dos combata en una batalla abierta (`diplomacia.batalla_abierta`) |
| `retirar_relacion` | `RetirarRelacion` | la cuenta del héroe, Rey o Embajador de la Facción | de la Facción que propuso; vigente |
| `romper_relacion` | `RomperRelacion` | la cuenta del héroe, Rey o Embajador de la Facción | de `iniciador_faccion_id`; una alianza (cualquiera de las dos) o un vasallaje (solo la señora: `diplomacia.solo_la_senora`); una guerra no (`diplomacia.guerra_no_se_rompe`) |
| `proponer_acuerdo_comercial` | `ProponerAcuerdoComercial` | la cuenta del héroe, Rey o Embajador de la Facción | de `faccion_a_id`; las dos con Rey (`diplomacia.sin_rey`), sin guerra entre ellas (`diplomacia.en_guerra`), sin acuerdo ya firmado (`diplomacia.ya_hay_acuerdo`); una sola pendiente por par (`diplomacia.ya_pendiente`); se contesta y se retira con `responder_relacion` y `retirar_relacion` |
| `romper_acuerdo_comercial` | `RomperAcuerdoComercial` | la cuenta del héroe, Rey o Embajador de la Facción | de `faccion_a_id`; con acuerdo firmado (`diplomacia.sin_acuerdo`) |

**La anexión y la fusión (sistema 5, 5F)**

| Orden del contrato | Comando | Quién la da | Además (lo comprueba la orden, con su código) |
|---|---|---|---|
| `proponer_anexion` | `ProponerAnexion` | la cuenta del héroe, Rey o Embajador de la Facción | de la absorbente (`faccion_a_id`); distintas (`relacion.consigo_misma`) y existentes (`faccion.no_existe`), la absorbida con Rey (`diplomacia.sin_rey`) y no vasalla de una tercera (`diplomacia.vasalla_de_tercera`); una sola pendiente por par (`diplomacia.ya_pendiente`) |
| `proponer_fusion` | `ProponerFusion` | la cuenta del héroe, Rey de la Facción | de `faccion_a_id`; las dos con Rey, el Rey nuevo el de una de las dos (`diplomacia.rey_no_valido`), el nombre no vacío (`faccion.nombre_vacio`) ni de una tercera (`faccion.nombre_duplicado`), ninguna vasalla de una tercera; una sola pendiente por par |
| `responder_anexion` | `ResponderAnexion` | la cuenta del héroe, Rey de la Facción | de la absorbida; vigente (`diplomacia.propuesta_desconocida`, `diplomacia.propuesta_caducada`); aceptar revalida, exige que quien la propuso siga siendo Rey o Embajador de la absorbente (`diplomacia.proponente_ya_no_es_rey`, 2026-12-21) y que ninguna de las dos combata en una batalla abierta (`diplomacia.batalla_abierta`); el traslado, en el acto |
| `responder_fusion` | `ResponderFusion` | la cuenta del héroe, Rey de la Facción | de la Facción B; vigente; aceptar revalida todo, que el Rey de A siga siendo quien la propuso (`diplomacia.proponente_ya_no_es_rey`) y sin batalla abierta; nace la Facción nueva (`creadas`) |
| `retirar_anexion` | `RetirarAnexion` | la cuenta del héroe, Rey o Embajador de la Facción | de la absorbente; vigente |
| `retirar_fusion` | `RetirarFusion` | la cuenta del héroe, Rey de la Facción | de la Facción A; vigente |

**Administración y servidor de batalla**

| Orden del contrato | Comando | Quién la da | Además (lo comprueba la orden, con su código) |
|---|---|---|---|
| `administracion:agrandar_zona` | `AgrandarZona` | administración | andamiaje hasta los sistemas 5 y 6; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `administracion:colocar_bandidos` | `ColocarBandidos` | administración | andamiaje hasta los sistemas 5 y 6; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `administracion:colocar_heroe` | `ColocarHeroe` | administración | andamiaje hasta los sistemas 5 y 6; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `administracion:crear_ejercito` | `CrearEjercito` | administración | andamiaje hasta los sistemas 5 y 6; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `administracion:dar_almacen_personal` | `DarAlmacenPersonal` | administración | andamiaje hasta los sistemas 5 y 6; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `administracion:dar_caravana_fundacion` | `DarCaravanaFundacion` | administración | andamiaje hasta los sistemas 5 y 6; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `administracion:dar_escuadra` | `DarEscuadra` | administración | andamiaje hasta los sistemas 5 y 6; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `administracion:dar_recursos` | `DarRecursos` | administración | andamiaje hasta los sistemas 5 y 6; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `administracion:dar_suministro` | `DarSuministro` | administración | andamiaje hasta los sistemas 5 y 6; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `administracion:fijar_controlador` | `FijarControlador` | administración | andamiaje hasta los sistemas 5 y 6; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `fijar_misiones_unicas` | `FijarMisionesUnicas` | administración | el catálogo de las misiones únicas (H, A, F) en caliente: se modifican y se crean, no se borran (`mision.unicas_invalidas`, `mision.unicas_falta`, `mision.unicas_cambia_de_dueno`) |
| `administracion:dar_monedas` | `DarMonedas` | administración | solo pruebas (2026-11-16): monedas a un héroe; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `administracion:dar_fondo_monedas` | `DarFondoMonedas` | administración | solo pruebas (2026-11-16): el fondo de monedas de una plaza; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `administracion:colocar_aeda` | `ColocarAeda` | administración | solo pruebas (2026-11-16): un Aeda itinerante parado en una plaza o un residente; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `administracion:fijar_faccion_de_heroe` | `FijarFaccionDeHeroe` | administración | andamiaje hasta los sistemas 5 y 6; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `administracion:fijar_via_rapida` | `FijarViaRapida` | administración | herramienta de administración; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `administracion:fijar_nivel_asentamiento` | `FijarNivelAsentamiento` | administración | andamiaje hasta los sistemas 5 y 6; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `administracion:fijar_nivel_faccion` | `FijarNivelFaccion` | administración | andamiaje hasta los sistemas 5 y 6; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `administracion:fijar_relacion` | `FijarRelacion` | administración | andamiaje hasta los sistemas 5 y 6; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `administracion:fijar_residencia` | `FijarResidencia` | administración | andamiaje hasta los sistemas 5 y 6; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `administracion:fijar_tecnologias` | `FijarTecnologias` | administración | andamiaje hasta los sistemas 5 y 6; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `administracion:abrir_asalto` | `AbrirAsalto` | administración | la orden genérica; abre el asalto de un cerco sin esperar a la cita |
| `administracion:herir_heroe` | `HerirHeroe` | administración | andamiaje hasta los sistemas 5 y 6; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `administracion:reclamar_parcela` | `ReclamarParcela` | administración | andamiaje hasta los sistemas 5 y 6; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `administracion:soltar_parcela` | `SoltarParcela` | administración | andamiaje hasta los sistemas 5 y 6; la orden genérica solo desde una sesión `CLIENTE_ADMIN_WEB` |
| `controlar_reloj` | `Reloj` | administración | y solo desde una sesión `CLIENTE_ADMIN_WEB` (la sesión lo comprueba) |
| `servidor:asignacion` | `RegistrarAsignacion` | servidor de batalla | por el canal del servidor de batalla (`MensajeDeServidorDeBatalla`), con su credencial; responde con un `AcuseBatalla` |
| `servidor:inicio` | `ConfirmarInicio` | servidor de batalla | por el canal del servidor de batalla (`MensajeDeServidorDeBatalla`), con su credencial; responde con un `AcuseBatalla` |
| `servidor:resultado` | `AplicarResultado` | servidor de batalla | por el canal del servidor de batalla (`MensajeDeServidorDeBatalla`), con su credencial; responde con un `AcuseBatalla` |
| `servidor:salida` | `RegistrarSalida` | servidor de batalla | por el canal del servidor de batalla (`MensajeDeServidorDeBatalla`), con su credencial; responde con un `AcuseBatalla` |
| `servidor:tokens` | `RegistrarTokens` | servidor de batalla | por el canal del servidor de batalla (`MensajeDeServidorDeBatalla`), con su credencial; responde con un `AcuseBatalla` |

**Aún no disponibles (`orden.no_disponible`)**

| Orden del contrato | Comando | Quién la da | Además (lo comprueba la orden, con su código) |
|---|---|---|---|

<!-- /autorizacion -->

### 5.2 La matriz del TypeScript (lo que pedirá el sistema 5)

La autorización del motor TypeScript (`session/comandos/autorizacion.ts`, verificada contra `3d19d31`): con cargos, residencia y presencia. En Rust aún no existe (§5.1); queda aquí como la regla que el sistema 5 tiene que traer. Las secciones siguientes son sus filas.

> **Implementado en Rust (2026-10-24, 5A, solo los predicados):** `crates/politica::autorizacion` (`Actor` sobre una `Vista` de las plazas que dará el núcleo): `ciudadano`, `rey`, `rey_o_embajador`, `residente`, `presente`, `reside`, `cargo`, `algun_cargo`, `autoridad_diplomatica`, `rey_de_faccion`, `rey_de_la_plaza`, `responde_solicitudes` (fail-closed), `asigna_rey`, `asigna_cargo_local`, `fija_puerta`, `veta`, `opera_aparcada`, `dirige_aedas`, `compra_intel_en`, `compra_tecnologia_aeda`, `se_muda_a` y `ciudadano_o_sin_faccion`, con el fail-open de §4.2.

> **Implementado en Rust (2026-10-25, 5E):** las filas de esta sección son las de §5.1 (ver su nota). `moverCargaCaravanaAparcada` y `enviarCaravanaAlOrigen` miran la plaza donde está aparcada (la de la
> caravana, no un `asentamientoId` de la orden); `asignarEscolta` y `quitarEscolta` siguen siendo de la cuenta del héroe con la regla de la orden (escuadras suyas en el campamento del origen).

Todas las filas admiten únicamente el rol `jugador` (más `cancelarBatalla`, §5.2.9). La columna «Condición» es lo que se evalúa **además** de «héroe existente y dentro del mundo».

#### 5.2.1 Sin condición adicional (23)

El actor es siempre el héroe de la sesión: estos comandos no reciben un `heroeId` con el que suplantar. Quién puede de verdad lo decide el comando.

| Comando | Qué lo limita (en el comando, no aquí) | Documento |
|---|---|---|
| `crearHeroe` | único comando de quien aún no tiene héroe (`heroe.ya_existe` si ya lo tiene) | [`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md) |
| `repartirPuntos`, `guardarLoadout`, `borrarLoadout`, `ordenarEscuadras`, `pasarAViveres` | siempre sobre el héroe del actor | [`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md), [`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md) |
| `asignarGuarnicion`, `retirarGuarnicion` | residir donde guarnece y el cupo | [`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md) |
| `guardarEnAlmacenPersonal`, `sacarDelAlmacenPersonal` | ser el Líder de su columna | [`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md) |
| `crearFaccion`, `solicitarIngreso`, `cancelarSolicitud`, `dejarFaccion` | «1 jugador, 1 Facción» y el enfriamiento de ingreso son reglas de negocio de la partida (qué transición es válida), no de autorización | [`Diplomacia_Facciones.md`](Diplomacia_Facciones.md) |
| `fundar` | ser el titular de la Caravana de Fundación que lleva (lo mira el comando) | [`Fundacion_Y_Refundacion.md`](Fundacion_Y_Refundacion.md) |
| `aportarARefundacion`, `retirarDeRefundacion`, `comprarCaravanaDeRefundacion` | dónde está, que su Facción no tenga plazas y el fondo | [`Fundacion_Y_Refundacion.md`](Fundacion_Y_Refundacion.md) |
| `reclutarEnCampamento`, `comprarEnCampamento`, `repostarEnCampamento` | residir en el campamento / estar dentro o a su puerta (`campamento.lejos`) y el pago | [`Campamentos_Mercenarios.md`](Campamentos_Mercenarios.md) |
| `abrirAlijo` | ser de una Facción sin asentamientos o sin Facción (`buscaAlijos`), no haberlo abierto y la columna a `≤ radioPuerta` **del alijo** (no del campamento; C7 del plan del sistema 6) | [`Generacion_Del_Mundo.md`](Generacion_Del_Mundo.md) §12 |

#### 5.2.2 Solo «yo» (29)

Condición: `yo` (`params.heroeId == héroe del actor`). La geometría y el resto lo comprueba el comando.

| Comando | Documento |
|---|---|
| `conectarse` (el único permitido con el héroe fuera del mundo), `desconectarse`, `cerrarSesion`, `salirDeAsentamiento`, `entrarEnAsentamiento`, `entrarEnCampamento`, `salirDelCampamento`, `guarnecer`, `marcharA`, `residirEnCampamento`, `dejarResidencia` | [`Presencia_Y_Convocatoria.md`](Presencia_Y_Convocatoria.md), [`Diplomacia_Facciones.md`](Diplomacia_Facciones.md) |
| `convocarEjercito`, `unirseAConvocatoria`, `responderPeticionDeConvocatoria`, `cambiarSeleccionDeConvocatoria`, `separarseDeConvocatoria`, `cancelarConvocatoria`, `partirConvocatoria` | [`Presencia_Y_Convocatoria.md`](Presencia_Y_Convocatoria.md) §9 |
| `unirseEnCampo`, `responderPeticionDeUnion`, `separarseDelEjercito`, `cederLiderazgo`, `organizarEjercito`, `cancelarFormacion` | [`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md) |
| `inspeccionar`, `perseguir`, `dejarDePerseguir` | [`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md), [`Niebla_De_Guerra.md`](Niebla_De_Guerra.md) |
| `atacar` | [`Combate.md`](Combate.md) |
| `comerciarEnPlaza` | [`Comercio_Caravanas.md`](Comercio_Caravanas.md): estar a la puerta con la columna lo comprueba el motor |
| `unirseABatalla` | [`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md) |

#### 5.2.3 «Yo» y algo más (12)

| Comando | Condición |
|---|---|
| `cambiarResidencia` | `yo` ∧ (el destino no existe ∨ `ciudadano` de la Facción dueña del destino) |
| `reclutarTropa` | `yo` ∧ `puedeReclutarEnPlaza(params.asentamientoId)` |
| `salirAlMundo` | `yo` ∧ `reside(params.asentamientoId)` ∧ `escuadrasPropias(params.escuadronIds)` |
| `movilizarEjercito` | `yo` ∧ `puedeMoverTropaDe(params.asentamientoId)` ∧ `escuadrasPropias(params.escuadronIds)` |
| `unirseAEjercito` | `yo` ∧ `reside(params.asentamientoId)` ∧ `escuadrasPropias(params.escuadronIds)` |
| `prepararCaravana`, `asignarEscolta`, `quitarEscolta` | `yo` ∧ `resideEnOrigen(params.caravanaId)` (la escolta la cede cada residente con lo suyo) |
| `moverCargaCaravanaAparcada`, `enviarCaravanaAlOrigen` | `yo` ∧ `puedeOperarAparcada(params.caravanaId, params.asentamientoId)` |
| `fijarPuerta` | `yo` ∧ (`cargo(A, gobernador)` ∨ `reyDeLaPlaza(A)`) — el Rey **no** tiene que estar presente |
| `vetarJugador` | `yo` ∧ `cargo(A, gobernador)` — **el Rey no puede** (asimetría con `fijarPuerta`, ver [`Presencia_Y_Convocatoria.md`](Presencia_Y_Convocatoria.md) §8) |

#### 5.2.4 Residente presente (8)

Condición: `reside(A)` — residente **y** dentro de la plaza. «La ciudadanía habilita, la presencia ejerce» (Doc 2.5): un Gobernador de campaña sigue siéndolo pero no gobierna desde el camino.

| Comando | Plaza `A` | Documento |
|---|---|---|
| `lanzarCaravanaFundacion` | `origenAsentamientoId` | [`Fundacion_Y_Refundacion.md`](Fundacion_Y_Refundacion.md) |
| `renombrarAsentamiento` | `asentamientoId` (solo el Gobernador, desde el 2026-12-07) | [`Economia_Construccion.md`](Economia_Construccion.md) |
| `crearCaravana` | `asentamientoId` | [`Comercio_Caravanas.md`](Comercio_Caravanas.md) |
| `agregarCarroCaravana`, `comprarAnimalCaravana`, `reservarCaravana`, `cancelarCaravana` | `resideEnOrigen(caravanaId)` | [`Comercio_Caravanas.md`](Comercio_Caravanas.md) |
| `moverCarroCaravana` | `resideEnOrigen(desdeCaravanaId)` | [`Comercio_Caravanas.md`](Comercio_Caravanas.md) |

#### 5.2.5 Cargo local (18)

Condición: `cargo(A, c)`. En los comandos con `params.cargo`, **el cliente declara con qué cargo actúa** y la matriz comprueba que sea el titular de **ese** cargo; que el cargo declarado sirva para esa acción lo rechaza el comando.

| Comando | Cargo exigido |
|---|---|
| `anadirEdificioManualmente`, `quitarDeCola`, `cancelarConstruccion`, `moverEnCola`, `mejorarEdificioAhora`, `comprometerRecinto`, `mejorarRecinto` | `params.cargo` |
| `abandonarRecinto`, `solicitarAscenso` | `gobernador` (sin `cargo` en `params`: decisión de gobierno, no de obra) |
| `alternarReabastecerAliados` | `gobernador` ∨ `tesorero` |
| `alternarAutoConstruccion`, `alternarReceta` | `gobernador` ∨ `maestroObras` |
| `calibrarReservaManual` | `tesorero` |
| `proponerTrueque` (en `asentamientoAId`), `colocarOrdenMercado` | `tesorero` ∨ `gobernador` (decidido el 2026-10-12: el canon da el comercio al Tesorero y el Gobernador manda en la plaza) (retirado en Rust el 2026-12-24) |
| `aceptarTrueque`, `rechazarTrueque` | `tesorero` ∨ `gobernador` **del asentamiento `asentamientoBId` del acuerdo**: contesta el lado receptor, no quien propuso. Acuerdo inexistente: pasa (retirado en Rust el 2026-12-24) |
| `asignarCargoLocal` | si `params.cargo == 'gobernador'`: `reyDelAsentamiento(A)` (sin presencia); si no: `cargo(A, gobernador)` |

Documentos: [`Economia_Construccion.md`](Economia_Construccion.md) (decisiones de la ciudad, cola, mejoras, ascenso, auto-construcción, recetas, reserva), [`Comercio_Caravanas.md`](Comercio_Caravanas.md) (trato a cambio y Mercado), [`Murallas.md`](Murallas.md), [`Diplomacia_Facciones.md`](Diplomacia_Facciones.md) (cargos), [`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md) (reabastecer aliados).

#### 5.2.6 Tecnología e intel (6)

| Comando | Condición | Documento |
|---|---|---|
| `adoptarTecnologia` | `rey(params.faccionId)` (Facción inexistente: verdadero). Que esté en la capital y pueda pagar, lo mira el motor | [`Tecnologia_Aedas.md`](Tecnologia_Aedas.md) |
| `empezarEpica`, `abandonarEpica` | `dirigeAedas(params.asentamientoId)` | [`Tecnologia_Aedas.md`](Tecnologia_Aedas.md) |
| `comprarTecnologiaAeda` | plaza y Facción existen ⇒ `presente(A)` ∧ (`rey(F)` ∨ `A.cargos.gobernador == yo`) | [`Tecnologia_Aedas.md`](Tecnologia_Aedas.md) |
| `comprarMirada`, `comprarInformePlaza` | `compraIntel(params.origen)` | [`Niebla_De_Guerra.md`](Niebla_De_Guerra.md) §6 |
| `comprarInformeRegion` (solo Rust, tanda 69) | `compraIntel` de la plaza de `params.asentamientoId` (nunca un campamento) | [`Niebla_De_Guerra.md`](Niebla_De_Guerra.md) §6.3 |

#### 5.2.7 Facción y diplomacia (19)

Todas con «F inexistente ⇒ pasa» salvo `responderSolicitud`.

| Comando | Condición |
|---|---|
| `responderSolicitud` | `F.reyId == yo` (**fail-closed**) — `D31`, `D46` |
| `asignarRey` | `ciudadano(F) ∧ (F.reyId == null ∨ rey(F))`: la primera asignación está abierta a cualquier ciudadano; una vez hay Rey, solo él traspasa el trono |
| `designarCapital`, `admitirOtrasFacciones`, `asignarEmbajador` | `reyDeFaccion(params.faccionId)` |
| `proponerRelacion`, `declararGuerra`, `proponerAnexion` | `autoridadDiplomatica(params.faccionAId)` (la que propone, declara o absorbe) |
| `proponerPaz` | `autoridadDiplomatica(params.faccionId)` (la paz la ofrece cualquiera de las dos en guerra) |
| `romperRelacion` | `autoridadDiplomatica(params.iniciadorFaccionId)` |
| `rebelionVasallo` | `autoridadDiplomatica(relación.faccionBId)`: se rebela el **vasallo**, no el señor |
| `responderRelacion` | `reyDeFaccion(propuesta.faccionBId)`: contesta **solo el Rey** de la otra Facción |
| `retirarRelacion` | `autoridadDiplomatica(propuesta.faccionAId)` |
| `responderAnexion` | `rey(propuesta.absorbidaId)` |
| `retirarAnexion` | `autoridadDiplomatica(propuesta.absorbenteId)` |
| `proponerFusion`, `retirarFusion` | `reyDeFaccion(faccionAId)` (en `retirarFusion`, la `faccionAId` de la propuesta) |
| `responderFusion` | `reyDeFaccion(propuesta.faccionBId)` |
| `desarmarCaravanaFundacion` | `ciudadano` de la Facción de la caravana (sin Facción derivable: pasa). Que además sea el titular lo mira el comando |

Documento: [`Diplomacia_Facciones.md`](Diplomacia_Facciones.md) (y [`Fundacion_Y_Refundacion.md`](Fundacion_Y_Refundacion.md) para la última).

#### 5.2.8 Dentro de un ejército (6)

Condición: `enEjercito(params.ejercitoId)`. **No exige ser el Líder**: cualquier participante puede estacionar (la cesión de mando de una coalición no existe en esta fase); que el comando exija además ser el Líder (cancelar la marcha, Doc 5.14.3) lo comprueba el motor.

`adjuntarCaravana`, `soltarCaravana`, `cargarCaravana`, `entregarDeCaravana`, `estacionarEjercito` — [`Movimiento_Ejercitos.md`](Movimiento_Ejercitos.md).

**No se adopta en Rust** (contraste del sistema 5, C16): que cualquier participante estacione choca con la decisión de la 4B-2 (lo da el Líder, [`Presencia_Y_Convocatoria.md`](Presencia_Y_Convocatoria.md)); queda lo de §5.1.

#### 5.2.9 Administración (1)

| Comando | Roles | Condición (solo si entra como `jugador`) |
|---|---|---|
| `cancelarBatalla` | `jugador`, `administrador_partida`, `administrador_global` (**no** `moderador`) | la batalla no existe ∨ `batalla.iniciadaPor == yo`. El administrador cancela cualquiera |

## 6. Qué ve cada audiencia

La proyección es una **frontera de seguridad**, no una capa de presentación: lo que no sale del servidor no se puede leer en un DevTools. Lo que decide qué secciones viajan es siempre el servidor.

### 6.1 Administración (`vistaAdminDeEstado`)

`GET /admin/partidas/:g` y los canales `admin/*` (§7.3). **Todo el estado, sin niebla ni redacción**, menos:
- `mapa` (viaja su identidad, `mapaId`; el mapa real se pide una vez por `GET …/mapa/:mapaId`) y `eventosDominio` (se piden con el cursor).
- Los **tokens de entrada a una batalla** (`batallas[].asignacion.tokensParticipante` se manda vacío): son de cada jugador, ni el administrador los ve.
- Se le suman los campos impuros que calcula el *runner*: `preciosReferencia`, `relojDeMundoIntervaloMs`, y la geometría de todos los asentamientos (`zonas`, `zonasFusionadas`, `trazadoPorAsentamiento`). `moderador` ve lo mismo que `administrador_partida`.

### 6.2 Jugador sin héroe

Si la membresía no tiene héroe, `GET /jugador/partidas/:g` y la respuesta de cualquier comando devuelven `{ gameId, instante, version, mapaId, sinHeroe: true, campamentos }`, con `campamentos = campamentosParaElegir`: de **cada** campamento de mercenarios, `{ id, posicion, origen, eligieronComoInicial, residentes (cuenta) }`. Es lo único que ve: dónde nacer.

### 6.3 Jugador con héroe: tres lecturas, una sola regla

`proyectarParaJugador(estado, heroeId, geometria)` se compone de dos mitades, y **los canales de tiempo real reparten esas mismas mitades**, de modo que la regla de qué se ve está escrita una vez y no puede separarse entre el `GET` y el empuje:

```
perspectiva = perspectivaDeMapa(estado, heroeId)           ← desde dónde se mira (Facción, columnas, explorado, aliados)
mapa        = proyectarMapa(estado, perspectiva, geometria) ← lo del mundo; igual para quien tenga la misma perspectiva.clave   → vista/mapa
{ajustes, dentroDe, personal} = proyectarPersonal(...)      ← lo de este héroe                                                   → vista/heroe
proyección  = componerProyeccion(mapa, heroeId, ajustes) + personal + { asentamientos: dentroDe ? [dentroDe] : [], trazadoPorAsentamiento }
              + (el runner añade) preciosReferencia, produccionDeAsentamiento*, ascensoDeAsentamiento*   (* solo si está dentro de una plaza)
```

**Perspectiva** (`PerspectivaDeMapa`):
- `faccionId` = la Facción de la que es ciudadano (o `null`).
- `ejercitosPropios` = columnas que `esColumnaDe`: **de su Facción**, **o** en las que va dentro (`participantes`), **o** en las que lleva una escuadra suya (un huérfano conserva las suyas). *Todos los miembros de una Facción ven enteras todas las columnas de la Facción.*
- `faccionesQueComparten` = Facciones con alianza o vasallaje `activa` con la propia (`compartenVision`).
- `explorado` = la memoria de la Facción fundida con `héroe.exploracionPersonal`.
- **`clave`** = `f:<facciónId>|<aliadas ordenadas, separadas por coma>` si es **compartible**, y `h:<heroeId>` si no. Es compartible si `faccionId ≠ null` ∧ todas sus columnas propias son de la Facción ∧ `explorado` es idéntico a la memoria de la Facción (no ha explorado por su cuenta más que ella). Dos héroes con la misma clave reciben exactamente el mismo mapa.

#### Cada campo, su capa y su regla

La regla fina de cada cosa del mundo (qué se ve, redactado a qué, con memoria o sin ella) está en [`Niebla_De_Guerra.md`](Niebla_De_Guerra.md) §5.4; aquí, el mapa completo de qué campo viaja por dónde.

| Campo | Capa | Quién lo recibe y qué | Forma |
|---|---|---|---|
| `mapaId`, `estadoMapa` | mapa | todos (el estado de los recursos del mapa) | escalar |
| `facciones` | mapa | **todas**, sin redactar: nombre, nivel, reputación, Rey/Embajador, ciudadanía, solicitudes, sigilo — público en la ficción (en Rust, 5H: la forma pública en `VISTA`, sin la experiencia ni la capital) | colección |
| `relaciones`, `titulos` | mapa | **todas**: la diplomacia y el ranking son públicos | colección |
| `asentamientosAvistados` | mapa | las plazas que se **ven ahora**, redactadas a ficha (`AsentamientoAvistado`); incluye las propias y la que pisa (que `componerProyeccion` quita para el que está dentro) | colección |
| `asentamientosConocidos` | mapa | la última foto de las vistas alguna vez (`FichaConocida` + `conocidoEn`), menos las que se ven ahora | colección |
| `ejercitosAvistados`, `caravanasAvistadas`, `aedasAvistados` | mapa | lo ajeno que se ve ahora (una caravana `esperando` está dentro de su plaza y no se ve; tampoco la que hace escala en una plaza de su camino, desde el 2026-11-23, Comercio_Caravanas §7.5), redactado (en Rust, 6G, los Aedas como `AedaItinerante` en `VISTA`, con el tramo visible de su plan) | colección (móviles) |
| `heroesVisibles` | mapa (+ héroe) | solo la parte pública (`HeroePublico`) de quienes van en una columna propia o avistada | colección |
| `batallas` | mapa (+ héroe) | las que se ven; el bando propio (`ladoPropio`) lo añade la capa de héroe | colección |
| `campamentosBandidos` | mapa | los que se ven **ahora**, sin memoria | colección |
| `campamentosMercenarios` | mapa (+ héroe) | los explorados; la capa de héroe añade los suyos (casa y donde está dentro) aunque no los haya explorado | colección |
| `caminos` | mapa | tramos de la red con algún extremo explorado, fusionados en polilíneas | colección |
| `exploracion` | mapa | las dos máscaras (`celdas` exploradas, `visibles` ahora) que aplica el **cliente de jugador** | bloque |
| `territorioPorEjercito` | mapa | por cada columna **propia**, la Facción cuya zona contiene su posición (solo el `faccionId`, nunca qué plaza); se resuelve en el servidor porque el cliente solo tiene las zonas de lo que ve | mapa `id → valor` |
| `nombresDeDirigentes` | mapa | `heroeId → nombre` del Rey y del Embajador de **cada** Facción | mapa |
| `nombresDeCompaneros` | mapa | `heroeId → nombre` de cada ciudadano de la Facción propia (se le vea o no) **y de quienes piden entrar** | mapa |
| `zonas`, `zonasFusionadas` | mapa | **solo las de la Facción propia**: calcularlas exige las posiciones de todos los vecinos (entrada privilegiada) | colección |
| `faccionId`, `miConvocatoriaId`, `plazaPisadaId` | héroe | escalares propios | escalar |
| `heroe` | héroe | el héroe propio completo, **sin** `plazasRecordadas` ni `exploracionPersonal`, más lo derivado: `costeLiderazgo` por escuadra, `liderazgoTotal` por loadout, `cupoGuarnicion` y `guarnicionOcupada`, `capacidadAlmacenPersonal` (en Rust `capacidad_almacen_personal`, desde 5G-a), `residenciaId` | única |
| `ejercitos` | héroe | las columnas propias **completas** (+ `capacidadCarga` derivado) | colección (móviles) |
| `caravanas` | héroe | las propias **completas**: las de plazas propias, las de la Facción, y **las que tienen una plaza propia como destino** aunque sean ajenas; las comerciales de una plaza propia llevan `escoltaLiderazgo { usado, cupo }` y, si tienen un encargo (Comercio_Caravanas §5.8.9, 2026-10-31), `encargo`: `modo` (`ruta` o `envio`), `destino_asentamiento_id`, `salir_en_ms`, `vueltas`, `cancelado`, las dos paradas (`parada_origen` y `parada_destino`, con sus líneas de recoger y de dejar, sus interruptores y los recursos con su id de catálogo), `parada_actual` (`origen` o `destino`), `fase` (`espera`, `descarga` o `carga`), `fin_paso_ms` y la cuenta de los últimos siete días (`dias` y `robos`, 2026-12-25). La proyección ajena (`caravanasAvistadas`) nunca lleva el encargo | colección (móviles) |
| `ordenes` | héroe | todas las de las plazas propias (más el historial de cumplidas), y de una plaza ajena **en cuya puerta tiene columna**, solo las `activa` (el escaparate, no la contabilidad) | colección |
| `informesDeInspeccion` | héroe | los suyos no caducados (`ahora < expiraEn`) | colección |
| `convocatorias` | héroe | las de **su lugar** (plaza o campamento donde está) y de **su Facción**, más la propia; las peticiones: el Líder ve todas, cada solicitante la suya | colección |
| `miradasIntel` | héroe | las de la Facción propia, abiertas o en cooldown (`libreEn > ahora`); las de los aliados no viajan, solo lo que ven | colección |
| `propuestasAnexion`, `propuestasRelacion`, `propuestasFusion` | héroe | las vigentes que hace o recibe la Facción propia | colección |
| `informesPlaza` | héroe | los de la memoria de la Facción (el último de cada plaza, con fecha) | colección |
| `tarifasIntel` | héroe | las tarifas y cupos (para cotizar sin copiar la regla) | bloque |
| `aedasResidentes` | héroe | los de las plazas propias, con su épica; los rivales no ven los suyos (en Rust, 6G, `AedaResidente` en `FACCION`) | colección |
| `alijos` | héroe | los a la vista de su columna, solo si puede buscarlos (Facción sin asentamientos, o sin Facción) (en Rust, 6G, `Alijo` en `HEROE`, renovados con el muestreo de la vista) | colección |
| `escenaCampamento`, `mercadoCampamento` | héroe | **solo dentro de un campamento de mercenarios**: la planta; los precios por unidad, el cupo que le queda hoy y (si reside) lo que se puede reclutar | bloque |
| `historial` | héroe | las líneas de su historial personal | colección |
| `tecnologia` | héroe | la Era, los logros del servidor (públicos, sin decir qué abren) con sus contadores en curso (desde el 2026-11-06), y las tecnologías de la Facción propia (las de un rival no viajan nunca) (en Rust, 6G: `EstadoTecnologia` público en `HEROE` y `TecnologiasFaccion` en `FACCION`; `eraDe` y `capitalId` no viajan: salen del catálogo y de `Faccion.capital_id`) | bloque |
| `detalleDeAvistados` | héroe | de las plazas avistadas, lo que solo él ve: su `almacen` (si es de su Facción y su columna está a la puerta) e `interiorRecordado` | mapa |
| `campamentosPropios`, `heroesVisiblesExtra`, `ladoPropioPorBatalla`, `batallasPropias` | héroe | los ajustes de §6.3: campamentos que conoce por vivir en ellos; héroes dentro de la plaza que pisa; su bando en cada batalla; las batallas en que combate aunque el mapa no las vea | varios |
| `preciosReferencia` | runner | el precio de referencia por recurso (necesita el almacén de todas las plazas) | bloque |
| `produccionDeAsentamiento`, `ascensoDeAsentamiento` | runner | **solo dentro de una plaza**, la que pisa | bloque |

#### Lo que solo viaja si estás dentro de una plaza de tu Facción

`asentamientos` es un array de **cero o un** elemento: el interior **completo** (`Asentamiento` entero: almacén, cola, cargos, decisiones, edificios en obra, población…) de la plaza donde el héroe **está** (`ubicacion.tipo == 'asentamiento'`, la registrada o, si no hay, la deducida) **y** es de su Facción. Con él viaja el `trazadoPorAsentamiento` de las plazas propias. Dentro de una plaza **ajena** (aliada, neutral) no se ve ningún interior: la plaza aparece, si se ve, como ficha. El resto de plazas de la propia Facción, desde fuera, se ven como cualquier otra, más `cargos` (público dentro de casa) y, con una columna a la puerta, el `almacen`.

#### Lo redactado: formas públicas

| Forma | Lleva | Deliberadamente NO lleva |
|---|---|---|
| `AsentamientoAvistado` | id, nombre, `faccionId`, posición, `nivel`, `zona` (la tierra de la ciudad según el terreno y lo construido, en lazos: bordes exteriores antihorarios y huecos horarios; un solo polígono hasta el contrato 0.80.0, 2026-12-21), `tiene_muralla` y `mercado_activo` (2026-11-07), `armeria_activa` (2026-11-12), `protegida_hasta_ms` (hasta cuándo es inatacable, por fundación o por conquista; 2026-11-11, sin cambio de contrato: antes solo lo llevaba el interior) (2026-11-07: la lista `edificios`, solo los `activo`, solo con el héroe dentro); si es propia: `cargos`, y con columna a la puerta el `almacen`; `interiorRecordado` si el héroe la pisó; `tomada` (`desde_ms` y `nivel`) y `levantamiento` (sin la hora) cuando los hay, para todos (2026-12-13) | almacén (ajena), escuadras, la lista de edificios (desde fuera), edificios en obra, colas, cargos y políticas (ajena), trazado |
| `EjercitoAvistado` | id, `tipo`, `faccionId`, posición, `enFormacion?`, nº de `participantes` (los rombos), `heroeIds`, `teSigue?` (solo a quien es perseguido) | composición, `ruta`, `objetivo`, `estado`, origen, suministro |
| `CaravanaAvistada` | id, posición, `faccionId?` (por su plaza de origen), `escoltada`, `recursos` (nombres, **sin cantidades**, ordenados) | cantidades, ruta, destino |
| `HeroePublico` | id, nombre, clase, Facción, `escuadrasQueLleva` (solo la tropa) y equipo puesto; de los de tu Facción, además nivel, `heridoHasta?`, cantidad y nivel de cada escuadra, marca y ficha reducida (2026-12-14) | campamento, puntos, Liderazgo, si es humano o bot; del de otra Facción, lo que va en el informe de inspección de su columna |
| `BatallaVisible` | id, estado, contexto, punto, por bando: Facción, nº de héroes y capacidad; `ladoPropio?` | tokens, escuadras, listas de héroes |
| `AedaAvistado` | id, posición, `enAsentamientoId?` (en Rust, 6G, también el tramo visible de su plan, como una columna ajena) | qué sabe; hasta cuándo se queda, adónde va y dónde estuvo |
| `ConvocatoriaProyectada` | lugar, Líder, política de unión, integrantes (escuadras con tropa, nivel, moral, cantidad; carga), peticiones, `soyLider`, `soyIntegrante` | – |

> **La forja de la plaza (2026-11-12; [`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md) §4.6).** `Asentamiento.armeria_activa` (55) va en toda ficha, también en la avistada: si tiene una Armería activa, sin más. `Asentamiento.forja` (56: la apertura y el recargo de aliados, neutrales y enemigos y el fondo de monedas) y `Asentamiento.metales_armeria` (57: los metales de `OBJETOS.metales` cuya tecnología tiene adoptada la Facción de la plaza, `inicio` incluido; vacío sin Armería activa) son de dentro: el interior (`ASENTAMIENTO`), la plaza ajena vista desde dentro en la `VISTA` (`vista::plaza_desde_dentro`) y `ADMIN`; no la ficha de `FACCION` ni la avistada. No se manda nada por espectador: el cliente saca su grupo, lo que pagaría y qué tier puede forjar con eso, `OBJETOS.forja` de `/v1/datos` y la Era del mundo. Como la plaza ajena vista desde dentro solo se vuelve a mandar cuando cambia su versión, una adopción de tecnología (`adoptar_tecnologia` y `FijarTecnologias`) toca las plazas de su Facción con Armería activa (`Nucleo::tocar_armerias_de`).

> **El estilo de época (2026-11-16; [`Tecnologia_Aedas.md`](Tecnologia_Aedas.md) §4.2).** `Asentamiento.estilo_epoca` (58) va a quien ve la plaza por dentro: el interior (`ASENTAMIENTO`), la plaza propia (también la ficha de `FACCION`, `propios::plaza_propia`), la ajena vista desde dentro en la `VISTA` y `ADMIN`; no la avistada, porque lo adoptado por otra Facción es privado. `Pueblo.estilo_epoca_madre` (24) va con la planta, en `vista::pueblo_desde_dentro`; `Avanzada.estilo_epoca_madre` (16), en la avanzada propia y en la ajena donde está el héroe de la sesión (con otro sello: llega al entrar y se va al salir). Cuando sube, el núcleo toca la plaza, sus pueblos y sus avanzadas, y la auditoría lo mira en la huella de las tres.

> **Fuga aceptada** (decisión del autor, 2026-09-05): la `zona` de una plaza vista depende de *todos* sus vecinos, incluidos los que el jugador no ha visto; la forma de la frontera delata un tercero en esa dirección. Se prefiere «exacta con una pista de más» a «limpia pero falsa».

#### El cerco (2026-12-22; Rust)

Reglas en [`Cerco.md`](Cerco.md). Las órdenes de cerco y quién las da están en §5.1.

- **Entidad `Cerco`** (`TipoEntidad.CERCO`, `Entidad.cerco`, id `cerco-N`). Va a los ámbitos `FACCION` de atacante y defensora. En `VISTA` la ve quien está dentro del campamento, y quien tiene su posición en el rectángulo y además es parte, ve esa posición, ve la plaza o está dentro de ella.
- **Público:** `asentamiento_id`, `faccion_atacante_id`, `faccion_defensora_id`, `lider_id`, `posicion`, `plantado_en_ms`, `hora`, `primera_hora_ms`, `cita` (`en_ms`, `fase`, `fases`, `peso`), `peso`, `peso_de_turno`, `lazo_roto`, `eleccion_hasta_ms`, `sin_salidas_hasta_ms`, `batalla_id`. `peso`, `peso_de_turno` y `lazo_roto` se recalculan al cambiar la entidad, no al pasar el tiempo (`shortcut:` del código).
- **Solo de la atacante** (`del_cerco`: administración, quien está dentro del campamento o la Facción que cerca): `almacen`, `ampliaciones_de_almacen` (22), `armas` (32, `ArmasDeAsedio`: `escalas`, `arietes`, `torres`), `armando` (33, `ArmaEnObra`: `arma` y `lista_en_ms`; ausente si no se arma ninguna), `consumo_por_minuto`, `sin_viveres_desde_ms`, `guarnicion_ids` y, solo con la elección abierta, `opciones_de_fin` (23, `OpcionesDeFin`: `oro`, `nivel_al_arrasar` (el nivel en que quedaría al arrasarla; 0 = ruinas), `sin_vasallaje` con el código del rechazo y `tributo_maximo_por_minuto`).
- **Quién está en él:** `UbicacionHeroe.cerco_id` y `ContenedorEscuadron.cerco_id`.
- **Plaza** (`Asentamiento.brechas`: `id`, `recinto_id`, `desde`, `celdas`, `abierta_en_ms`, `cierra_en_ms`; y `descanso_de_asalto`: `hasta_ms`, `peso`): en el interior, en la ficha propia de `FACCION` y en la ficha de `VISTA` de quien la ve (`con_brechas_y_descanso`).
- **Facción** (`Faccion` y `FaccionDelDirectorio`): `hora_de_asalto`, `hora_de_asalto_nueva` y `hora_nueva_en_ms`, públicos.
- **Cuándo se toca:** al plantarlo, desmontarlo o cambiarlo, al guarnecer o retirar, al abrir o cerrar su batalla y cuando se toca la Facción atacante o un héroe con escuadras en él (`tocar_cercos`); con la elección abierta, además cada minuto. Las brechas y el descanso tocan la plaza; la hora, la Facción.
- **Hechos `cerco.*`:** los que avisa el cerco (`avisar_de_cerco`) llevan la plaza, el punto y las dos Facciones como audiencia. La lista de códigos está en [`Cerco.md`](Cerco.md).

#### El rediseño del 23-12 y las fronteras (2026-12-24; Rust)

Qué campos nuevos del contrato ve cada quién. Lo que no sale del servidor no se puede leer; «propia» es la Facción del héroe (sin mercenarios marcados) y la administración lo ve todo.

| Qué | Quién lo ve |
|---|---|
| `Asentamiento.reconquista_faccion_id`, `reconquista_hasta_ms`, `arrasada_hasta_ms`, `ruina_en_ms`, `abandonada_desde_ms`, `pierde_nivel_en_ms` | todo el que ve la plaza (ficha avistada, propia e interior) |
| `FichaConocida.zona` (el contorno tal como se vio; ya no `radio_potencial`) | la memoria de la Facción |
| `Asentamiento.decisiones` | interior, plaza propia, quien la cerca (ficha de `VISTA`), inspección (`InspeccionPlaza.decisiones`) y `ADMIN` |
| `Asentamiento.decisiones_elegibles`, `via_rapida`, `relevos`, `base_por_nivel` (contornos por nivel sin rivales) | interior, plaza propia y `ADMIN`; un rival no recibe `base_por_nivel` |
| `Asentamiento.encargos` (`TablonDeEncargos`) | interior, plaza propia y `ADMIN`; los `borradores`, solo dentro; desde fuera el `fondo` es el de la última vez que se tocó el tablón |
| `Asentamiento.destacados_de_la_semana` | interior y `ADMIN` |
| `Pueblo.sin_sujetar_hasta_ms` | quien ve el pueblo |
| `Faccion.puerta`, `busca` (y en el directorio) | todos |
| `Faccion.solicitudes` (héroe, nivel y clase), `tratos_de_hoy`, `abandono_en_ms`, `relevo_rey_en_ms`, `encargos`, `MiembroFaccion.rango` | solo la Facción propia (`FACCION`) y `ADMIN` |
| `CampamentoMercenarios.facciones_que_buscan` (con `conectados_hoy` y `ciudad`, el punto de su capital aunque no se vea) | quien tiene `CAMPAMENTO`, no la administración |
| `CampamentoMercenarios.encargos` | los encargos del tutorial aún sin cobrar del héroe que mira |
| `Cerco.clasificacion`, `encargos`, `faltan_en_el_campamento` | la atacante, quien está dentro del campamento y `ADMIN` |
| `Cerco.clasificacion_defensora`, `faltan_en_la_ciudad` | la Facción defensora y `ADMIN` |
| `Cerco.reconquista` | todos los que ven el cerco |
| `Heroe.medalla_*`, `medallas_de_encargos_hoy`, `sacado_de_ciudades`, `encargos_con_participacion_hoy`, `semana`, `rama`, `rama_fija`, `capitulos_saltados`, `capitulo`, `faccion_libre_en_ms` | solo el héroe propio (`HEROE`) y `ADMIN` |
| `EstadoTecnologia.ciudades_activas`, `logros_pendientes` | todos |

**La frontera que saldría** (`pedir_frontera` / `frontera_prevista`, mensajes 9 y 17 de la sesión; no es una orden ni toca el estado): con plaza propia y etapa 1 a 3, la tierra que tendría esa plaza con una avanzada en el punto; sin plaza, la de una ciudad nueva de su Facción a techo de nivel 1; sobre una avanzada ajena que ve, cómo quedaría la tierra de su propia plaza. Solo responde si el punto está en tierra de su Facción (aunque nadie la vea) o si su Facción lo ve o lo ha explorado (en zona explorada se recorta también por un rival llegado después). No responde a una plaza ajena, ni a una avanzada ajena que no ve, ni fuera del mundo.

### 6.4 Eventos

- **Hechos del rediseño (2026-12-24):** `zona.avanzada_rival` llega solo a la Facción que perdería tierra y ve la obra (con `tierraPerdida`); `heroe.experiencia_de_batalla`, solo a la cuenta del héroe; `participacion.semana`, solo a la Facción dueña y no entra en la crónica; el punto de un campamento de descontento viaja solo si algún ojo de la dueña lo ve. Los demás hechos nuevos, en 05 §8.
- **Audiencia de un jugador** (`eventosVisiblesParaJugador`): le llegan los eventos **sin plaza** (`asentamientoId` ausente: globales), los de **una plaza de su Facción** y los que **nombran a su héroe** (`heroesNombrados`). *(En Rust, reglas del autor del 2026-10-24: un hecho sin plaza que nombra a alguien llega **solo a los nombrados y a sus Facciones**, no a todos —a todos, solo los públicos: la crónica y la reposición de los mercados—, y los de una plaza los oye su Facción y **quien esté dentro**, ciudadano o visitante; contrato 05 §8.)*
- **`heroesNombrados(evento)`** = la unión de `payload.heroeId`, `payload.liderId` (a quién se le pide algo), `payload.heroesIds` y los `heroesIds` de cada lado (`atacante`, `defensor`) de un informe de combate. Hace falta porque la atribución por plaza no cubre una columna salida de un campamento (`asentamientoId: ''`) ni un combate entre Facciones (el evento va a la plaza de un solo bando). La misma función filtra el cursor HTTP y el canal `heroe/<id>`: no pueden separarse.
- **Cursor**: `GET …/eventos?desde=<versión>` devuelve los de `version > desde`, ya filtrados. `desde` no entero o negativo = 400. Sin héroe: lista vacía. El historial **no viaja** en las lecturas de estado (solo crece y era casi toda la lectura): se pide una vez con `desde=0` y luego por cursor; los de los comandos propios ya vienen en `resultado.eventos`.
- **Crónica** (`GET …/cronica`): los eventos `esDeCronica` (la entrada derivada `cronica.entrada` y los públicos de la lista: logros, Eras, títulos, descubrimientos y épicas, **siempre sin plaza**) — **la misma para todos**. `limite` (200 por defecto, entre 1 y 1000) las más recientes, en orden cronológico. Sin `desde` mira solo los eventos en memoria; con `desde`, el historial completo.
- **Administración**: `GET …/eventos` sin filtro.

> **Implementado en Rust (2026-10-23, 4H T5).** Sin cursor ni canales: los hechos viajan en las `Delta` de la sesión (contrato 05 §8). Quién oye cada uno se decide al emitirlo (`EventoNucleo::completar`): los nombrados (`heroesNombrados` por las claves `heroe` y `lider`, más los participantes de las columnas que nombra), las Facciones dueñas de sus plazas y las que nombran sus datos; y en la sesión (`Mesa::oyentes`) cada sesión lo recibe **una vez**, por el primero de sus ámbitos que lo oye: `ASENTAMIENTO` (quien está dentro), `BATALLA` (quien combate), `HEROE` (el nombrado), `FACCION` y la `VISTA` de quien ve la batalla. Los globales son solo los públicos (`cronica.entrada`, `mercenarios.repuesto`): un hecho sin plaza que nombra a alguien ya no es de todos (no puede revelar lo que la niebla oculta). La administración, todos (`ADMIN`). La crónica es la de Tecnologia_Aedas §8, como hechos públicos en las mismas `Delta`.

## 7. Tiempo real

Una conexión WebSocket por cliente y superficie —`/jugador/partidas/:g/tiempo-real`, `/admin/partidas/:g/tiempo-real`— con canales lógicos encima. **La autenticación va ANTES de completar el *handshake*** (`preValidation`): sin sesión, 401; sin el permiso de la superficie, 403; con la partida cerrada, 404 — como respuesta HTTP a la petición de *upgrade*, no como un socket que se abre y se cierra. No hay mensaje de «conectado»: lo es el evento `open`. **Al reconectar se pierden las suscripciones**: el cliente se suscribe de nuevo.

Mensajes del cliente: `{ accion: 'suscribir' | 'desuscribir' | 'resincronizar', canal, ritmo? }`. Un mensaje que no es JSON o no tiene esa forma responde `error` con código `formato`.

### 7.1 Presencia por la conexión

Abrir el socket de jugador ejecuta `conectarse` para su héroe (si lo tiene); cerrar **el último** socket del jugador (varias pestañas cuentan) ejecuta `desconectarse`. Lo hace el servidor con el id del héroe como actor (no pasa por la matriz). Un fallo al anotarlo se registra y no tumba el socket: la presencia se corrige en la siguiente conexión. Apagar el servidor (un despliegue) **no** desconecta a nadie. Qué hacen ambos comandos: [`Presencia_Y_Convocatoria.md`](Presencia_Y_Convocatoria.md) §7.

Cerrar el socket es la **caída** (salida a los 2:30). Quien cierra sesión a propósito desde el cliente manda antes la orden `cerrar_sesion` y sale del mundo al instante (decisión del autor del 2026-11-02); el socket que se cierra después ya no cambia nada.

> **Implementado en Rust (2026-11-02).** Hasta ahora el servidor de Rust no hacía nada de esto: cerrar el cliente no sacaba a nadie del mundo y volver no lo conectaba. Ahora el actor de sesiones (`nucleo::sesiones`, `Principal::presencia`) lo aplica a las sesiones `CLIENTE_UNITY` (y, desde el 2026-12-24, a las `CLIENTE_BOT`): al abrir la sesión, antes de su foto, `Conectarse` del héroe de verdad de la cuenta (`Nucleo::heroe_de_cuenta`: un héroe de campo de la administración no cuenta), y al cerrarse la última sesión de esa cuenta, `Desconectarse`. La orden va con la cuenta como actor y un id `presencia:conecta:vN` o `presencia:desconecta:vN` (la versión de antes, que una aceptada siempre sube); un rechazo (sin héroe, ya conectado, ya fuera) no deja rastro; a los mapas de los demás la entrada o salida llega en el muestreo siguiente, no al momento (2026-12-08, escalado). Solo un cierre es la caída (también una conexión muda: 30 s sin nada del cliente, ni el pong del ping del WebSocket, desde el 2026-11-29, contrato 05 §4): el servidor dice por qué terminó cada sesión (`ComandoSesion::Desconecta { sesion, fin }`, con `servidor::FinDeSesion` `Cierre`, `Reemplazada(id_sucesor)` o `Apagado`). Un relevo de sesión conserva la presencia del héroe. Si el sucesor falla y queda sin conexión, su baja programa la salida normal a los 2 min 30 s. Apagar el servidor conserva la presencia y, **al arrancar el actor, se da `Desconectarse` a cada héroe que siga dentro** (menos los de campo de la administración): quien vuelve antes de 2 min 30 s la cancela y quien no, sale. **Un bot (`CLIENTE_BOT`) se trata como un jugador** (2026-12-24; sus órdenes `conectarse`, `desconectarse` y `cerrar_sesion` siguen valiendo). Prueba en `crates/nucleo/tests/ambitos.rs` (`el_socket_de_unity_lleva_la_presencia_de_su_heroe_y_cerrar_sesion_le_saca_ya`, `el_socket_de_un_bot_lleva_la_presencia_como_el_de_un_jugador`, `al_arrancar_sale_a_los_dos_y_medio_quien_estaba_dentro_y_no_vuelve`).

### 7.2 Canales de eventos (el *hub*)

Un evento por canal, serializado una vez por evento y canal, y solo si alguien lo escucha. No hay foto ni versión de canal: es un canal de hechos.

| Canal | Lleva | Quién puede suscribirse (`puedeSuscribirseA`) |
|---|---|---|
| `mapa/general` | eventos **sin** `asentamientoId` | cualquier jugador de la partida |
| `asentamiento/<id>` | eventos de **esa** plaza | `ciudadano` de la Facción dueña. Plaza inexistente = no autorizado (no se distingue de «ajena») |
| `batalla/<id>` | los `batalla.*` y `evento_pve.*` con ese `battleId` | `combateEn(batalla, héroe)` (también quien salió) ∨ la batalla está en `proyectarParaJugador(...).batallas` (la ve bajo la niebla). Batalla inexistente = no |
| `heroe/<id>` | lo que nombra al héroe y **no** va ya por `mapa/general` | solo ese héroe |
| `admin/eventos` | **todos** los eventos de la partida, sin filtro | `puedeAdministrar`, reevaluado al difundir |

- **Canales de un evento** (`canalesDeEvento`): `canalDeEvento` (general si no tiene plaza; si no, el de la plaza) + el de la batalla si es un `batalla.*`/`evento_pve.*` con `battleId` + el `heroe/<id>` de **cada héroe nombrado**, **salvo** que el evento sea global (ya les llega por el general). Más `admin/eventos`.
- **No se revalida una suscripción de jugador activa** (una anexión que cambie la Facción dueña de la plaza no la corta; el cliente se resuscribe al reconectar). **Sí** se revalida la de administración en cada difusión: si pierde el derecho, `revocado { motivo: 'sin_derecho' }` y fuera.
- Un canal de forma desconocida, o que no existe: `no_autorizado` (los de jugador) — no se revela si existe.

### 7.3 Canales de vista (foto y delta)

Siete canales, dos audiencias. Un canal de una audiencia **no existe** para la otra (`canal_desconocido`: ni se revela su nombre).

| Canal | Audiencia | Foto | `puedeVer` | Grupo (comparten foto, diff y serialización) |
|---|---|---|---|---|
| `admin/partida` | admin | la partida **ligera**: asentamientos sin `almacen`, `recintos` ni edificios no `mapa` (más `resumen`), héroes, campamentos de mercenarios sin `mercado`/`fondos`, ejércitos, caravanas, Facciones, relaciones, batallas, bandidos, Aedas, títulos, tecnología, red, acuerdos, órdenes, residentes, `preciosReferencia` | siempre | el propio canal |
| `admin/asentamiento/<id>` | admin | el asentamiento entero + sus edificios como colección | el asentamiento existe | el propio canal |
| `admin/campamento/<id>` | admin | el campamento (entidad única) | existe | el propio canal |
| `admin/heroe/<id>` | admin | `almacenPersonal` + historial con ids sintéticos | existe | el propio canal |
| `vista/mapa` | jugador | `MapaProyectado` de su perspectiva | tiene héroe | `vista/mapa|<perspectiva.clave>` |
| `vista/heroe` | jugador | su capa personal + ajustes + impuros | tiene héroe | `vista/heroe|<heroeId>` |
| `vista/asentamiento/<id>` | jugador | el interior: asentamiento (sin `edificios`), `edificios` como colección y `trazado` | ciudadano de la Facción dueña **y** pisándola (`ubicacion` = esa plaza) | el propio canal (la foto no depende de quien mira; el derecho se comprueba por suscriptor) |

Sin héroe (aún) todos los `vista/*` de jugador son `no_autorizado`. Si lo mirado deja de existir (plaza destruida, héroe borrado) el canal se **revoca** con `ya_no_existe`.

**Esquema de cada canal** (qué claves son colecciones con id, mapas, entidades únicas, escalares, bloques y cabecera): `admin/partida` — colecciones `asentamientos, heroes, campamentosMercenarios, ejercitos, caravanas, facciones, relaciones, batallas, campamentosBandidos, aedas, titulos (por tituloId), acuerdos, ordenes`; escalares `mapaId, estadoMapa`; móviles propios `ejercitos, caravanas`. `vista/mapa` — colecciones `ejercitosAvistados, caravanasAvistadas, asentamientosAvistados, asentamientosConocidos (por asentamientoId), aedasAvistados, batallas (por battleId), campamentosBandidos, campamentosMercenarios, heroesVisibles (por heroeId), facciones, zonas (por asentamientoId), zonasFusionadas (por faccionId), caminos, relaciones, titulos`; mapas `territorioPorEjercito, nombresDeCompaneros, nombresDeDirigentes`; escalares `mapaId, estadoMapa`; móviles **ajenos** `ejercitosAvistados, caravanasAvistadas`. `vista/heroe` — colecciones `ejercitos, caravanas, convocatorias, informesDeInspeccion (con id sintético `tipo:id` del objetivo), miradasIntel, informesPlaza (por asentamientoId), propuestas*, acuerdos, ordenes, aedasResidentes, historial (id sintético), alijos, campamentosPropios, heroesVisiblesExtra (por heroeId), batallasPropias (por battleId)`; mapas `detalleDeAvistados, ladoPropioPorBatalla`; única `heroe`; escalares `faccionId, miConvocatoriaId, plazaPisadaId`; móviles propios `ejercitos, caravanas`. Todo lo demás (`tecnologia`, `tarifasIntel`, `escenaCampamento`, `mercadoCampamento`, `preciosReferencia`, `produccionDeAsentamiento`, `ascensoDeAsentamiento`, `exploracion`) son **bloques**: se reemplazan enteros si cambian. En la cabecera de cada mensaje, no en `datos`: `instante`, `version`, `tick`.

> El `historial` de `admin/heroe` y de `vista/heroe` se identifica con un id **sintético y estable**: `momento#<hash djb2 del texto en base 36>.<n>`, con `n` = cuántas líneas idénticas hay antes. Así dos líneas iguales del mismo instante no chocan.

### 7.4 Foto, delta y su aplicación

Cada grupo guarda **una** foto (ya filtrada para su audiencia) y una `version` (= `estado.version`). Un cambio del estado la reproyecta **una vez** y calcula **un** diff, serializado **una vez** para todos los del grupo. **El delta es siempre el diff de dos fotos ya filtradas para ese grupo**: nada de lo que el grupo no podía ver entra en ninguna.

**Mensajes del servidor:**

| Mensaje | Cuándo |
|---|---|
| `suscrito { canal, intervaloTickMs, ritmo }` | tras suscribirse (el `ritmo` es el aplicado) |
| `foto { gameId, canal, version, instante, datos }` | al suscribirse, en `resincronizar`, tras recuperarse un socket lento, tras cambiar de grupo. `datos` sin `instante`/`version`/`tick` |
| `delta { gameId, canal, desde, hasta, instante, cambios, escalares }` | en cada volcado con algo que contar, **o** si avanzó el reloj (cada tick manda al menos el latido) |
| `resync { canal, motivo }` | seguida de una foto: motivos `visibilidad`, `cliente_lento`, `partida_reemplazada` |
| `revocado { canal, motivo }` | `sin_derecho` o `ya_no_existe` |
| `desuscrito { canal }` | tras desuscribir |
| `error { canal?, error, codigo }` | `canal_desconocido`, `no_autorizado`, `demasiado_frecuente`, `formato` |

**Diff** (`diferenciar(antes, despues, esquema)`), por cada clave del esquema:
- *Escalar*: viaja en `escalares` solo si cambia; quitarlo es ponerlo a `null`.
- *Entidad única*: `remove` si desaparece, `upsert` si aparece, y si cambia, un `patch` (o `upsert` si la entidad nueva tiene algún `null`).
- *Colección con clave* (array de entidades, `id` por defecto): `remove` de las que faltan, `upsert` de las nuevas, y para las que están en las dos: ninguna operación si es la **misma referencia**; si no, `patch` con las claves de primer nivel que cambian (las que desaparecen van a `null`). **Una entidad con algún `null` legítimo se manda entera (`upsert`)**, para no confundir un valor con un borrado.
- *Mapa* `id → valor`: `remove` de las claves que faltan, `upsert` de las nuevas o cambiadas.
- *Bloque*: `set` entero si cambia.
- **Orden de los cambios: primero todos los `remove`, luego `upsert`/`patch`** (así un id reutilizado no se borra tras reinsertarse). Las colecciones salen en el orden del esquema, las entidades en el de la foto nueva. Igualdad = estructural de JSON, cortada por identidad.

**Aplicar** (`aplicarDiferencia`, lo que hace el cliente): `foto + N deltas ≡ foto final`. Un `patch` sobre una entidad que no existe es un **hueco** y falla; `null` en un `patch` borra la clave.

**Movimiento** (`anotarMovimiento`): para las colecciones móviles, la `ruta` viaja una vez y luego solo `progreso` + `avancePorTick` (propios) o `posicionActual` + `desplazamientoPorTick` (ajenos, sin ruta). El avance **no sale de un cálculo nuevo**: es la diferencia con la foto anterior del mismo canal dividida por `ticksEntre` (= `round(Δinstante / duracionTickMs)`, mínimo 1; **0 si es el mismo instante**). Reglas: sin foto anterior no se anota; `estado == 'estacionado'` ⇒ `avancePorTick = 0`; con la **misma** `ruta` y `progreso` numérico en las dos fotos, el avance es la diferencia entre ellos; con otra ruta no se inventa (se espera al siguiente tick); **un comando entre dos ticks (mismo instante) hereda lo anotado en vez de poner cero**.

### 7.5 Cuándo y a quién se entrega

- **Coalescencia**: un cambio solo *programa* un volcado; como mucho **uno por partida cada `coalescerMs`**, y los cambios de dentro se juntan en un delta. Sin suscriptores no se proyecta nada.
- **Reevaluación del derecho en cada volcado**, antes de proyectar para nadie: quien pierde el permiso (`derecho()` del socket) o ya no `puedeVer` recibe `revocado { sin_derecho }` y sale del grupo.
- **Cambio de grupo**: si la clave de un suscriptor cambió (otra Facción, una alianza creada o rota, una columna que ya no es de la Facción, exploración propia) pasa a su grupo nuevo con `resync { visibilidad }` + la foto de ese grupo. **Nunca un delta entre grupos distintos.**
- **Partida reemplazada** (`forzar`: la versión del estado es *menor* que la del grupo): foto nueva a todos con `resync { partida_reemplazada }`.
- **Suscribir** a un grupo que ya existe lo vuelca primero, para que la foto que se da esté al día y la cadena `desde → hasta` no tenga hueco. Un `suscribir` repetido manda la foto otra vez pero no reinicia el reloj de `minMsEntreFotos` (que arranca en la primera alta).
- **Ritmo** (`ritmo` al suscribir): se recorta a un entero en `[1, ritmoMaximo]` (sin pedirlo o no finito: 1). Con `ritmo > 1` el suscriptor recibe **un delta coalescido cada `ritmo` ticks**, calculado desde lo último que se le entregó; dos de ritmo lento a la par comparten el mensaje.
- **Contrapresión**: si el búfer de un socket supera `umbralLentoBytes`, **no se le envía nada** (se marca desactualizado). Cuando baja de `umbralRecuperadoBytes` recibe `resync { cliente_lento }` + foto. Si sigue desactualizado más de `lentoMaxMs`, se cierra con el código **4408**.
- **`resincronizar`**: foto de nuevo, a lo sumo **una por canal y socket cada `minMsEntreFotos`** (si no, `demasiado_frecuente`); sobre un canal al que no se está suscrito, `no_autorizado`.
- **Tope** de `maxSuscripcionesPorSocket` canales por socket (`formato`).
- **Borrar la partida** cierra todos los sockets con **4404** y descarta sus grupos.

> **Implementado en Rust (2026-10-23, 4H T6).** Sin grupos ni diff de fotos: cada ámbito de cada sesión lleva su versión y el servidor reparte lo que dice el registro de cambios (contrato 05 §5-§7). Lo que aquí se garantiza con `aplicarDiferencia` («foto + N deltas ≡ foto final») lo prueba `crates/nucleo/tests/reanudacion.rs` en los siete ámbitos a la vez con mundos y órdenes aleatorios de semilla fija, y también que reanudar (todos los ámbitos a la vez, al día o con un hueco) deja lo mismo que una foto nueva. La versión de una entidad que no ha cambiado desde que arrancó el proceso es la de arranque, nunca menor que la que un cliente conserva de antes. Los registros de cambios solo saben a qué ámbito iba cada entidad desde la versión en que se empezaron a seguir las pertenencias (en el núcleo persistente, la de su foto; el registro que se repite al recuperar las lleva, así que quien conserva una versión desde la foto reanuda por deltas tras el reinicio): quien reanuda desde antes recibe la foto. Igual con los contadores de los logros (`contar`, `subir_record`), que suben sin tocar el `HEROE`: su versión no se persiste (2026-12-02). **Sin suscriptores no se proyecta nada**: sin ningún ámbito abierto el reparto no busca ni los oyentes de los hechos, y el ticket de una batalla solo se proyecta si hay un servidor de batalla que deba oírlo. La **coalescencia** es la del actor (un reparto por despertar, la vista también en cada muestreo de 250 ms) y la **contrapresión**, la de `servidor` (un cliente lento se descarta y reanuda). La niebla de la vista viaja como cambio parcial (los bytes que cambiaron de cada máscara) a quien tiene la anterior, y se calcula y se compara una vez por perspectiva. Con 500 sesiones (450 en el mapa con vista, 45 en su plaza, 5 de administración) repartir 5 minutos de mundo ocupa al actor 22 s (el 7 % de un núcleo en tiempo real; antes, 105-108 s) y cada orden 15 ms (antes, 54 ms), casi todo en la vista.

## Decisiones del autor del 2026-10-27 (dudas abiertas del contrato)

Confirmadas por el autor al cerrar las dudas abiertas (doc «Dudas abiertas del motor: propuesta de cierre»; detalle en `Consideraciones/Dudas_Del_Codigo_Decisiones.md`). Describen lo que hace el motor y pasan a ser la regla; se revisan si los bots o los clientes muestran un problema.

- **Cambian:** el héroe público de la `VISTA` lleva `faccion_id` (la ciudadanía es pública); `movilizarEjercito` guarda el interior recordado como `salirAlMundo` (Niebla_De_Guerra §4.5).
- **Niebla parcial.** Solo se envían tramos si ocupan menos bytes Protobuf que la niebla completa. El almacén rechaza una foto parcial y cualquier delta de niebla parcial sin base compatible o con tramos fuera de las máscaras. Conserva el ámbito y su versión para recuperar una foto completa.
- **Retención y reparto (4H 1-6, 9-11):** se guardan 65.536 versiones (≈ 7 h sin órdenes, ≈ 22 min con 500 jugadores activos; más allá, `Foto`); la niebla parcial viaja en tramos; un cliente descartado por lento a mitad de un reparto puede perder un hecho de un ámbito (el estado le llega igual y el hecho queda en la crónica); la vista barre lo andado sin grabar en cada muestreo; un `QUITA` de lo que nació y murió dentro del tramo llega aunque el cliente no lo tuviera (lo ignora); las Facciones que nombran los datos de un hecho lo oyen entero; una caravana, un pueblo o una avanzada tocados buscan su plaza recorriéndolas; la `Batalla` entera llega a cada combatiente en cada cambio, la carga del carro en el ticket es proporcional a su capacidad y la experiencia y la moral de una escuadra viajan en puntos; las incorporaciones tras la asignación van solo al servidor de la asignación.
- **Hechos (4H 7-8, T7 3-4):** la crónica de la caída sale de `asentamiento.conquistada` y la frase la compone el cliente; `jugador.marcha_fijada` lleva el destino como `objetivoX`/`objetivoY`; un pueblo no tiene nivel (su `ObraTerminada.nivel` va ausente); el contexto de `BatallaAbierta` se rehace de los datos del hecho y lo que el ticket no congela se lee del estado de ahora.
- **Vista (T7 2, 5H 1-3):** en la `VISTA` viajan solo las rutas comerciales de la propia Facción (el escalón de cada arista cuenta todas) y solo las Facciones ajenas que nombra lo que se ve; la forma pública de una Facción ajena vuelve a viajar cuando cambia su versión; se acepta el coste por orden de 2,9-6,6 % con 500 vistas. Desde el 2026-10-29 (decisión del autor, opción ligera) viaja además el **directorio de las Facciones** (`DIRECTORIO_FACCIONES`, id `facciones`): todas, con nombre, sigilo, nivel, número de ciudadanos y si está derrotada, para quien tiene Facción también; no viaja con cada cambio de versión de una Facción, solo cuando cambia lo que lleva. Desde el 2026-12-08 (escalado) es una entidad por Facción (`FACCION_DEL_DIRECTORIO`, id `f-N`) y vuelve a viajar solo la que cambia (`propios::directorio_facciones`, que el muestreo calcula una vez para todas las sesiones). Desde el mismo día (pedido del autor), quien está **dentro de una plaza ajena** (sea de la Facción que sea; desde fuera no) recibe en su `VISTA` esa plaza con su **trazado urbano** (`vista::plaza_desde_dentro`: la ficha de fuera más `trazado` y, desde el 2026-11-07, la lista de edificios activos, que la ficha de fuera ya no lleva: fuera solo `mercado_activo`, `tiene_muralla` y, desde el 2026-11-12, `armeria_activa`) y sus **órdenes de mercado abiertas**; el resto del interior sigue siendo solo de la Facción dueña. Desde el 2026-11-11 (decisión del autor del 2026-11-02, para la vista 3D de la ciudad: quien está dentro ve lo que vería con sus ojos) esa plaza lleva **todos sus edificios en el suelo** (en pie, en obra y los dañados en la cola; los demás de la cola no) con su obra (`completa_en_ms`), su mejora en curso y su daño, y sus **recintos de muralla** con su anillo, lo que está en pie (`avance`) y su mejora, sin la cita de la próxima celda; de cada edificio no lleva la prioridad, la pausa, la fuente ni la receta. Desde el 2026-11-02 (pedido del cliente de jugador para la vista 3D, aprobado por el autor), quien está **dentro de un pueblo** (extractor o aldea agrícola, de su Facción o ajeno) recibe en su `VISTA` ese pueblo siempre, aunque no se vea ni caiga en el rectángulo, con su **planta** (`vista::pueblo_desde_dentro`: lo de fuera —entero si es de su Facción, avistado si no— más `planta`, `trazado` y `nivel_madre`). La planta es presentación pura (`urbanismo::planta_de_pueblo`, la misma para el mismo pueblo y nivel): sus piezas van como las del campamento de mercenarios (`pueblo-N-K`, el tipo de cada una, su centro, su huella y si va girada). Llega con otro sello que la copia sin planta, así que entra al entrar y se va al salir.
- **Nombres en sesión.** El servidor adjunta cada nombre una vez por conexión, al aparecer una referencia estructurada al héroe. Escribir `heroe-42` en texto libre no consulta el directorio ni consume el primer envío.
- **Nombre del héroe y lista de Facciones (2026-10-27, a petición del cliente):** el héroe guarda el `display_name` de `crearHeroe` (1-24 caracteres; foto BAN43; desde el 2026-11-06 único en la partida sin distinguir mayúsculas, `heroe.nombre_en_uso`) y lo enseñan su proyección, el héroe público, el ticket de batalla y la ADMIN; sin nombre sale «Héroe N». Una `VISTA` de quien no tiene Facción lleva **todas** las Facciones públicas (nombre, sigilo, colores, miembros y nivel), para que el jugador sin Facción pueda elegir a cuál pedir el ingreso; con Facción siguen viajando solo las que nombra lo que se ve.
- **Nombres de los héroes en cada mensaje (2026-10-27, a petición del cliente):** el contrato nombra a los héroes por id en muchos sitios (la Facción y sus solicitudes, la convocatoria, las columnas, los cargos, las batallas, los informes, los hechos). Cada `MensajeDeServidor` lleva en `nombres_heroes` el nombre de los héroes con nombre cuyo `heroe-N` aparece en él y que esa conexión aún no mandó (2026-12-07, recorte de tráfico: cada nombre va una vez por conexión; los clientes los guardan toda la sesión y al reconectar vuelven a llegar); el que falta se pinta «Héroe N». Lo calcula la tarea de cada sesión sobre los bytes que envía (recorre los campos que el contrato marca como id de héroe, las claves de los mapas y los valores del `payload` de los hechos, y lo añade al final), fuera del hilo del núcleo, que solo apunta cada nombre nuevo en un directorio compartido (`servidor::NombresHeroes`).
- **Precios del campamento (2026-10-27, a petición del cliente):** el `CampamentoMercenarios` del interior lleva, para el héroe que está dentro, `precios_mercado` (oro en millonésimas por unidad de cada bien) y `reclutables` (cada tropa del edificio con su estado y su precio por soldado y por escuadra, con su reputación); se comparan en cada reparto aunque el campamento no cambie de versión; los del mercado salen de la tabla de precios de cada minuto (Comercio_Caravanas §3.1), así que cambian como mucho una vez por minuto (Campamentos_Mercenarios).
- **Misiones (2026-10-27, mecánica 49):** orden `reclamar_recompensa` (`dueno_id`, `mision_id`; el héroe es el de la cuenta) y hechos `mision.cumplida` y `mision.reclamada` (`Misiones.md`).
- **Recompensas de misión flexibles (2026-11-01, mecánica 66):** `Mision` lleva la fija en `participacion` o `recompensa_experiencia` y la lista libre en `recompensas` (`RecompensaMision`; el campo `recompensa` se quitó); `mision.reclamada` cuenta lo que se dio (`participacion`, `xp`, `oro`, `recursos` y `escuadras`); rechazo nuevo `mision.sin_capital` (`Misiones.md` §4).
- **Botín, alijos, misiones editables, volver a la base y mejoras en cola (2026-12-11, contrato 0.55.0, foto `BAN78`):** órdenes `volver_a_base` (246) y `fijar_misiones_unicas` (247; solo administración); campos nuevos, todos aditivos: `Heroe.volver_a_base_desde_ms` (52, opcional: desde cuándo puede volver a la base, solo en `HEROE` y `ADMIN`), `Edificio.mejora_en_cola` (21, opcional: el nivel objetivo de una mejora pagada que espera cuadrilla en la cola; el edificio sigue `EDIFICIO_ACTIVO` y lleva su `prioridad`; no viaja en la vista desde dentro de una plaza ajena), `Mision.titulo` (9) y `Mision.texto` (10) (opcionales: los de una misión que el admin creó o cambió), `Alijo.monedas` (5; con `recurso` vacío en un alijo de monedas) y `AlijoAbierto.monedas` (6, evento `alijo.abierto`). Ruta de administración `GET /v1/admin/misiones/unicas`. Hecho `heroe.vuelta_a_base`.
- **Fundar con aviso de mudanza (2026-12-11, contrato 0.58.0, foto `BAN79`; `Fundacion_Y_Refundacion.md` §5.6):** órdenes `responder_mudanza_al_fundar` (250; `heroe_id`, `mudarse`) y `cancelar_fundacion_pendiente` (251; `heroe_id`); `Heroe.mudanza_al_fundar` (campo 54: `ejercito_id`, `punto`, `vence_en_ms`, `ya_contestado?`; solo en el héroe propio y en `ADMIN`) y `Ejercito.fundacion_pendiente_hasta_ms` (campo 26; solo en lo propio); rechazos `fundacion.en_mudanza` y `fundacion.sin_pendiente`; hechos `fundacion.mudanza_pendiente`, `fundacion.cancelada` y `fundacion.no_fundada` (con `motivo`).
- **Mercenarios sin orden (2026-12-12, contrato 0.60.0, foto `BAN80`; `Mercenarios_Por_Contrato.md`):** orden `terminar_orden_mercenario` (252; `mercenario_ids`); `OrdenContratarMercenario.objetivo` reservado (el contrato no lleva objetivo); `Contrato.trabajo` es `temporal`, `permanente` o `servicio_personal` (ya no `defender`, `escoltar`, `atacar` ni `acompanar`); `OrdenMercenario.tipo` ya no lleva `ir_a`, `OrdenMercenario.contra_faccion_id` (7) y `ObjetivoMercenario.punto` (9) quedan reservados, y `Contrato.orden` va ausente mientras un contrato de plaza está disponible.
- **Caravanas perdidas (2026-12-12, contrato 0.63.0, foto `BAN82`; `Comercio_Caravanas.md` §5.3d):** `Asentamiento.caravanas_perdidas` (campo 84, interior, como `flota_ids`): las perdidas de la plaza en las últimas 24 h (`CaravanaPerdida`: id, nombre, tipo, `CausaPerdidaCaravana`, posición, contenido, carros, `perdida_en_ms`).
- **Quién propuso el trueque (2026-12-12, contrato 0.64.0, foto `BAN83`):** `AcuerdoTrueque.propuesto_por_heroe_id` (campo 10): el héroe que lo propuso, el único que puede retirarlo; vacío si lo puso el administrador. **Retirado el 2026-12-24** con los trueques.
- **Caravana en taller (2026-12-12, contrato 0.61.0, foto `BAN81`; `Comercio_Caravanas.md` §5.3c):** `EstadoCaravana` gana `CARAVANA_EN_TALLER` (8); órdenes `llevar_caravana_al_taller` (253; `caravana_id`) y `terminar_caravana` (254; `caravana_id`); `crear_caravana` deja la caravana en el taller y `disolver_caravana` pasa a descartar la del taller (con sus carros y animales; su escolta queda libre). Rechazos `caravana.no_en_taller` y `caravana.sin_carro_con_animal`; desaparece `caravana.con_carros`.
- **Orden público, fase 1 (2026-12-13, contrato 0.65.0, foto `BAN84`; [`Orden_Publico.md`](Orden_Publico.md) §1 a §5):** `Asentamiento.orden_publico` (campo 85, `OrdenPublico`: efectivo, `hacia`, `sin_tope_de_comida`, `estado`, `factores`, `guarnicion` y `guarnicion_requerida`, `factor_produccion` y `factor_demografico`). Es **interior**: solo lo ve quien está dentro de la plaza (y la administración) y no está en `CAMPOS_DE_PLAZA_PROPIA`; la plaza propia vista desde fuera y las ajenas no llevan nada del orden (solo `tomada` y `levantamiento`, fase 4). Hecho `orden.tramo_cambio`.
- **Orden público, fase 2 (2026-12-13, contrato 0.66.0, foto `BAN85`; [`Orden_Publico.md`](Orden_Publico.md) §6 y §7):** `CampamentoBandidos.origen` (campo 10, `OrigenCampamento`: `ORIGEN_FUNDACIONAL` y `ORIGEN_DESCONTENTO` para los interiores, que llevan su plaza en `asentamiento_id`; sin especificar = exterior); `Caravana.protegida_hasta_ms` (campo 30, solo la caravana propia y el carro de acarreo; ausente si no está protegida: lo que dura la protección de su último saqueo); `OrdenPublico.sin_incidentes` (campo 10: lo que valdría `hacia` sin los campamentos de descontento) y el factor `campamentos` en `OrdenPublico.factores`; `CausaPerdidaCaravana.PERDIDA_POR_BANDIDOS` (2) retirada y reservada (con números el saqueo ya no pierde la caravana).
- **Orden público, fase 4 (2026-12-13, contrato 0.68.0, foto `BAN87`; [`Orden_Publico.md`](Orden_Publico.md) §9 y §10):** `Asentamiento.tomada` (campo 86, `PlazaTomada`: `desde_ms` y `nivel` para todos, también en la plaza avistada; `poblacion_minima` y `proximo_deterioro_ms`, este ausente en el nivel 1, solo en el interior y en la plaza propia vista desde fuera), `Asentamiento.levantamiento` (87, `LevantamientoConvocado`: que lo hay lo ve todo el mundo; `batalla_en_ms`, la hora, solo la Facción dueña, en el interior y en la plaza propia) y `Asentamiento.retomada_hasta_ms` (88, opcional, interior y plaza propia); los tres entran en `CAMPOS_DE_PLAZA_PROPIA` (43 campos). `ContextoEstrategico.levantamiento` (10) y `retoma` (11); `OrdenRecuperarEstructura.asentamiento_id` (4); el factor `retoma` en `OrdenPublico.factores`. Hechos `orden.levantamiento_convocado`, `orden.levantamiento_cancelado`, `orden.levantamiento_empieza`, `orden.levantamiento_sofocado`, `orden.plaza_tomada`, `orden.retoma_convocada`, `orden.retoma_fallida` y `orden.plaza_retomada`. Rechazos `orden.plaza_tomada`, `orden.levantamiento_convocado` y `orden.no_tomada`.
- **Equilibrio del arranque y la progresión (2026-12-16, decisión del autor):** `Asentamiento.empuje_hasta_ms` (89; el empuje de la fundación, ausente cuando ya pasó, [`Economia_Construccion.md`](Economia_Construccion.md) §3), `oro_protegido` (90; milésimas: lo que su Tesoro activo protege del saqueo, 0 sin Tesoro, §9.4), `tesoro_sin_saqueo_hasta_ms` (91; el descanso del saqueo, ausente si ya se puede, [`Combate.md`](Combate.md) §8.1), `fiesta` (96, `FiestaEnCurso { id, hasta_ms }`; ausente si no hay) y `fiesta_descanso_hasta_ms` (97; [`Orden_Publico.md`](Orden_Publico.md) §11). Los cinco van en el interior, con la plaza propia de `FACCION` y en `ADMIN`, y entran en `CAMPOS_DE_PLAZA_PROPIA` (48 campos); ninguno va en la plaza ajena ni en la avistada. Sale `Escuadron.prestada_por_campamento_id` (17) y `EscuadraDelSequito.prestada` (5), reservados; las órdenes 95 y 114 (`PedirPrestamo` y `ReponerPrestamo`) quedan retiradas y la 257 es `celebrar_fiesta`.
- **Grupos, amigos y chat (2026-12-16, decisión del autor; contrato 0.76.0, foto `BAN90`, partida nueva; [`Grupos_Y_Chat.md`](Grupos_Y_Chat.md)):** órdenes 258 a 269 (§5.1) y `TipoEntidad.GRUPO` (37, porque el 35 está reservado), con la entidad `Grupo`, `MiembroGrupo` y `SolicitudGrupo` en el `HEROE` de cada miembro (`Grupo.solicitudes` solo en el del jefe); `Heroe.grupo_id` (55) e `invitaciones_grupo` (56, `InvitacionGrupo`), solo en el héroe propio y en `ADMIN`; `Heroe.amigos` (57), `solicitudes_amistad_recibidas` (58), `solicitudes_amistad_enviadas` (59) y `bloqueados` (60), solo en el héroe propio y en `ADMIN`. Mensajes de sesión del chat: de cliente 7 `Hablar` y 8 `PedirFicha`; de servidor 13 `Dicho`, 14 `ChatRechazado`, 15 `FichaDeHeroe` y 16 `AmigosConectados`; el enum `CanalChat`. Entrar o salir de un grupo manda `Revocado` y `Foto` del ámbito `VISTA` (los ojos del grupo, [`Niebla_De_Guerra.md`](Niebla_De_Guerra.md) §5.2). Los hechos `grupo.*` (siete) y los rechazos `grupo.*` y `social.*` están en el catálogo.
- **La batalla de una plaza, igual que la visita (2026-12-24, contrato 0.85.0, foto `BAN97`, partida nueva; [`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md) §3.3 y §3.4):** `SettlementBattleSnapshot.trazado` (6), `nivel` (7), `estilo_epoca` (8), `ascenso` (9, `AscensoEnBatalla`), `por_levantar` (10), `centro` (11) y `recorte` (12); `EdificioEnBatalla.receta` (9), `buey` (10) y `mejorando` (11). El levantamiento y la retoma llevan `mapa_asentamiento`, como el asedio; antes llevaban `mapa_referencia`.
- **La clase de compañeros y amigos (2026-12-24, decisión del autor; contrato 0.84.0, sin partida nueva; [`Grupos_Y_Chat.md`](Grupos_Y_Chat.md) §7):** `MiembroGrupo.clase` (9), `MiembroFaccion.clase` (7) y `FichaDeHeroe.clase` (5): el `class_definition_id` del arma que llevan. La ven los del grupo, los ciudadanos de la Facción (nunca en su forma pública) y, en la ficha, solo los amigos. Cambiar a un arma de otra clase vuelve a mandar el grupo y la Facción.
- **La ficha del mercenario en el Séquito (2026-12-26, contrato 0.94.0, sin partida nueva; [`Mercenarios_Por_Contrato.md`](Mercenarios_Por_Contrato.md) §10):** `Contrato.ficha` (37, `FichaMercenario` entera) y `Contrato.nivel` (38), solo en el `Heroe.sequito` del comandante, esté o no el mercenario a la vista.
- **El agua de la ciudad en su batalla (2026-12-25, contrato 0.93.0, sin partida nueva; [`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md) §3.3):** `SettlementBattleSnapshot.trazado.agua` viaja lleno, igual que en la visita; antes iba vacío.
- **La Era de una avanzada en su batalla (2026-12-25, decisión del autor; contrato 0.92.0, sin partida nueva; [`Batalla_Unity_Ciclo.md`](Batalla_Unity_Ciclo.md)):** `ContextoAvanzada.estilo_epoca_madre` (4), el estilo de época de su plaza madre.
- **Los avisos de la ausencia (2026-12-25, contrato 0.91.0, foto `BAN103`, partida nueva; [`Presencia_Y_Convocatoria.md`](Presencia_Y_Convocatoria.md) §7):** `Foto.eventos` (5), solo en la de `HEROE`: lo que ese jugador habría oído mientras estuvo fuera.
- **Armas de asedio (2026-12-25, contrato 0.89.0, foto `BAN101`, partida nueva; [`Cerco.md`](Cerco.md) §3.12):** orden `armar_en_cerco` (287; `heroe_id`, `cerco_id`, `arma`: `ArmaDeAsedio`); `Cerco.armas` (32) y `Cerco.armando` (33); `ContextoAsedio.armas` (6). Hecho `cerco.arma_lista` (`arma`), solo al atacante, y `armaPerdida` en `cerco.salida`. Rechazos `cerco.sin_tecnologia`, `cerco.arma_no_sirve`, `cerco.armas_al_maximo` y `cerco.ya_se_arma`.
- **El almacén del cerco y las opciones del final (2026-12-23, contrato 0.83.0, foto `BAN96`, partida nueva; [`Cerco.md`](Cerco.md)):** orden `ampliar_almacen_de_cerco` (286); `Cerco.ampliaciones_de_almacen` (22) y `Cerco.opciones_de_fin` (23). Rechazos `cerco.almacen_lleno`, `cerco.almacen_al_maximo` y `cerco.no_es_la_capital`.
- **Orden, hambre y levantamiento (2026-12-22, contrato 0.81.0, foto `BAN94`, partida nueva):** órdenes `sofocar_levantamiento` (271), `descargar_caravana` (272), `recuperar_escolta` (274) y `comprar_cabezas` (275), y `OrdenPartirConvocatoria.caravanas` (3). Solo en lo propio: `Ejercito.tropas` (27) y `OrdenMercado.comision_propia` (13) y `comision_ajena` (14), a 0 en las órdenes ajenas que se ven en la `VISTA`, como `apartado`. Además `Existencia.autonomia_minutos` (6), `Edificio.nota_nutricion` (22), `OrdenPublico.retirada_de_resistencias` (11), `Caravana.en_creacion` (31), `SeleccionDeSalida.cantidades` (4), `Convocatoria.capacidad_carga` (11) y `AsignacionPropia.asignada_en_ms` (4).
- **Mercenarios en la ficha del grupo (2026-12-16, decisión del autor; contrato 0.77.0, sin partida nueva; [`Grupos_Y_Chat.md`](Grupos_Y_Chat.md)):** `MiembroGrupo.mercenarios` (8, `MercenarioDelMiembro`: `heroe_id`, `nombre`, `nivel`, `rango`), el Séquito de cada miembro para la tira del grupo. Sin cambio de órdenes ni de quién ve qué.
- **Orden público, fase 3 (2026-12-13, contrato 0.67.0, foto `BAN86`; [`Orden_Publico.md`](Orden_Publico.md) §8):** `Pueblo.incidente` (campo 26) y `Avanzada.incidente` (17), `Incidente` (`tipo` resistencia u ocupación, `gravedad`, `desde`, `nivel_plaza`; los dos últimos a 0 en la resistencia), en la vista propia y en la ajena: lo ve todo el mundo; `ContextoEstrategico.intento_ocupacion` (8) y `contra_rebeldes` (9); orden `recuperar_estructura` (256; `heroe_id` y `pueblo_id` o `avanzada_id`). Hechos `orden.resistencia`, `orden.resistencia_fin`, `orden.ocupacion_convocada`, `orden.ocupacion`, `orden.ocupacion_rechazada`, `orden.liberada`, `orden.recuperacion_convocada` y `orden.recuperacion_fallida`. Rechazos `orden.estructura_ocupada`, `orden.no_ocupada` y `orden.no_es_tuya`.
- **Marcha forzada (2026-10-27, decisión del autor):** orden `marcha_forzada` (`ejercito_id`, `activa`) del Líder de la columna; `Ejercito.marcha_forzada` la enseña solo en lo propio (Movimiento_Ejercitos §4.1).
- **Política (5H 4-8):** las propuestas caducadas viajan hasta que otra de su clase las poda (el cliente las descarta por `expira_en_ms`); la Liga viaja dentro de cada Facción miembro; los fundadores solo en la plaza propia; `FijarAcceso` no deja `reserved` en el `.proto` (nunca fue orden del contrato); `PropuestaResuelta` tipa también la relación que fija la administración, sin `propuesta_id`.

## 8. Parámetros

Las cifras de **infraestructura** de la difusión (cuánto tarda en llegar lo que se ve, no lo que se ve) son las del servidor (`servidor::Config`, `nucleo::Ajustes`); el bloque `DIFUSION` del TypeScript (`coalescerMs`, los umbrales de cliente lento, `minMsEntreFotos`…) se quitó el 2026-11-11 porque el motor no lo leía. La duración de la sesión (`ACCESO.duracionSesionMs`, §2.1) y `INFRA.limiteIdempotencia` (§3, [`Reloj_Y_Eventos.md`](Reloj_Y_Eventos.md) §8) son las otras dos. Las del juego que intervienen en lo que se ve (`VISION`, `INSPECCION`, `INTEL`, `ALMACEN_PERSONAL`…) están en [`Niebla_De_Guerra.md`](Niebla_De_Guerra.md) §7.

## 9. Invariantes

| Invariante | Test |
|---|---|
| La matriz tiene exactamente una fila por cada comando del registro, y este documento nombra todos los comandos del registro en §5 | `session/__tests__/autorizacionComandos.test.ts`, `mecanicas/__tests__/matrizDocumentada.test.ts` |
| Un rol no listado se rechaza sin evaluar la condición de dominio; un jugador sin héroe solo puede `crearHeroe` | `autorizacionComandos.test.ts` |
| La Facción del actor se deriva de `ciudadanosIds`, no de la membresía | `autorizacionComandos.test.ts` |
| Solo el Rey responde a las solicitudes de ingreso, designa la capital, decide la admisión de otras Facciones; `solicitarAscenso` es solo del Gobernador; `fijarPuerta`: Gobernador o Rey; `vetarJugador`: Gobernador; designar Gobernador es del Rey, los demás cargos del Gobernador vigente | `autorizacionComandos.test.ts` |
| El cargo se comprueba sobre el titular, no sobre si el puesto está cubierto | `autorizacionComandos.test.ts` |
| Nadie recluta (ni actúa) a nombre de otro | `autorizacionComandos.test.ts` |
| Trueques y órdenes de Mercado, solo el Tesorero o el Gobernador (residente y dentro); las caravanas, cualquier residente | `autorizacionComandos.test.ts` |
| `membresía` manda sobre `administrador_global`; `puedeJugar` solo con rol `jugador`; el moderador no descarta | `acceso/__tests__/rolesDePartida.test.ts` |
| Un canal de evento de plaza solo lo abre un ciudadano de su Facción; el personal, solo su héroe; la batalla, quien combate o la ve | `session/__tests__/canales.test.ts`, `canalDeBatalla.test.ts` |
| `foto + deltas ≡ foto final`, tick tras tick, y dos suscriptores del mismo grupo reciben el MISMO texto con UNA proyección | `server/difusion/__tests__/difusorDeVistas.test.ts`, `session/vistas/__tests__/diff.test.ts` |
| `vista/mapa` + los ajustes de `vista/heroe` ≡ la proyección HTTP, para cada jugador de cada Facción | `server/difusion/__tests__/mapaPorFaccion.test.ts`, `server/__tests__/tiempoRealVistas.test.ts` |
| Lo que una Facción no ve no está en su mapa, ni en la foto ni en los deltas; lo personal de un jugador no llega al mapa de su Facción | `mapaPorFaccion.test.ts` |
| Perder el derecho revoca el canal en el mismo volcado; salir de la plaza revoca `vista/asentamiento` | `difusorDeVistas.test.ts`, `tiempoRealVistas.test.ts` |
| Un jugador no ve los canales de administración (`canal_desconocido`); un administrador no puede nombrar `vista/*` | `tiempoRealVistas.test.ts`, `difusorDeVistas.test.ts` |
| Ningún evento del ciclo de batalla lleva tokens, escuadras ni listas de héroes | `canalDeBatalla.test.ts` |
| El avance por tick es la diferencia entre fotos; un comando entre ticks conserva lo anotado | `session/vistas/__tests__/movimiento.test.ts` |

## 10. Casos límite y decisiones que parecen raras

- **El administrador global que también juega** actúa con el rol `jugador` en los comandos (la membresía manda). Por `/admin/…/comandos` pasa entonces la condición de dominio de su héroe, no la de un administrador.
- **`moderador` puede controlar el reloj a mano** (`POST …/reloj` pide `puedeAdministrar`) y leer todo, pero **no ejecuta ningún comando** (ni siquiera `cancelarBatalla`).
- **La condición de `fijarPuerta` y `vetarJugador` difiere**: el Rey puede fijar la puerta de cualquier plaza de su Facción sin estar presente; no puede vetar.
- **`asignarCargoLocal` de Gobernador no pide presencia, el resto de cargos sí**: designar Gobernador es un acto de la Facción; los demás cargos los designa el Gobernador *desde la plaza*.
- **Un forastero con columna a la puerta de una plaza ajena ve su mostrador** (`ordenes` activas), pero no su interior.
- **Las caravanas ajenas con destino en una plaza propia viajan completas** en `caravanas` (con su contenido): es lo que llega a tu puerta.
- **Una caravana `esperando` no sale en el mapa de nadie** (Comercio_Caravanas §5.8.4, 2026-10-31): está dentro de su plaza, propia o ajena, como una `disponible`; ni su Facción ni quien tenga ojos sobre la plaza la ven en `VISTA`. Su Facción la sigue teniendo entera, con su `encargo`, en `FACCION`, como a las `disponible`. En `VISTA` solo salen las `preparando`, `en_transito` y `retornando`.
- **Las órdenes de mercado activas de una plaza ajena llegan a la `VISTA` en tres casos** (Comercio_Caravanas §5.8.8, «Qué se ve», y §5.8.10): el héroe de la sesión está dentro de la plaza, una caravana de su Facción está `esperando` en ella con encargo, en su destino (`parada_actual = destino`), o (desde el 2026-11-08, tanda 69) la Facción tiene un **informe de órdenes vigente** de la región de la plaza (Niebla_De_Guerra §6.3: comprado hace menos de `INTEL.region.caducidadMinutos`, 200) y la plaza ni es de la Facción ni de una en guerra con ella (sí las aliadas, vasallas y de bots). Es la misma regla y las mismas órdenes (solo las `activa`); si se dan varios casos, la plaza no repite sus órdenes. No dependen del rectángulo de la vista. La lista de plazas con informe vigente se calcula una vez por perspectiva (`Mirada.con_informe_de_ordenes`, `proyeccion/vista.rs`) y se revisa en cada proyección: al caducar el informe, al cambiar la plaza de Facción o al entrar en guerra, dejan de llegar. Desde fuera, sin ninguno de los tres, no llega ninguna. Cuando la caravana se va, dejan de llegar.
- **`dirigeAedas` y `comprarTecnologiaAeda` no exigen residir**, solo estar dentro de la plaza con el cargo.
- **El mapa se agrupa por perspectiva, no por Facción**: un miembro que explora por su cuenta (o va en una columna que no es de la Facción) deja el grupo de su Facción y recibe su propia foto, con `resync { visibilidad }`.
- **El mapa de una Facción sin aliados y el de la misma Facción con una alianza nueva** son grupos distintos: crear o romper una alianza rehace los grupos con foto nueva.
- **La batalla en el mapa sustituye a sus participantes**: las columnas y caravanas que están en una batalla activa no viajan en `ejercitosAvistados`/`caravanasAvistadas`.
- **Un `patch` sobre una entidad ausente es un hueco y falla en el cliente** (`aplicarDiferencia` lanza): por eso el difusor nunca manda un delta entre grupos y siempre foto al cambiar de grupo.
- **Un id inexistente pasa la matriz** (§4.2): un `404` lógico (`*.no_existe`) llega del comando, no un 403.

## 11. Divergencias

Ninguna abierta. Las resueltas (2026-10-12): comerciar por la plaza es del Tesorero o del Gobernador (§5.2.5), y el rol `observador` («solo lectura») se retiró porque ninguna ruta lo admitía.

## Cambios de la reconstrucción (2026-10-13)

- **Sin tick.** Los canales de vista ya no mandan «progreso por tick» ni `avancePorTick`: lo propio viaja como **plan completo** (vértices con su instante) una vez, y un cambio de plan llega como plan nuevo que empieza donde está la columna; lo ajeno, solo el tramo dentro de la vista con horizonte corto (~30 s), renovado (Niebla §5.4). Las economías y obras viajan como `(cantidad en t₀, ritmo)` y «termina en t». Se conservan fotos + deltas por canal, agrupación por clave de visión, serialización única por grupo y `resync`/`revocado`. El `ritmo` de suscripción (§ de difusión) deja de existir: lo sustituye el reloj de mundo. Detalle: contrato 05 (fase 2).
- **Comandos retirados**: `replegarEjercito` (no hay vuelta a casa; cancelar = `estacionarEjercito`), el `POST …/tick`.
- **Comandos nuevos o ampliados** (parámetros por fijar en el contrato 05, ver [`Comandos_Parametros.md`](Comandos_Parametros.md)): `repostar` (el Líder, con el ejército en la puerta), `reclamarCaravana` (junto a una caravana suelta), `atacar` con `declaraGuerra: true` y los objetivos `pueblo` y `avanzada`, y los de las obras de mapa: marcar un pueblo, colocar una avanzada, entregar materiales en el sitio, cancelar o destruir una obra, mejorar y reparar una avanzada, elegir la tropa de serie de una avanzada, guarnecer una avanzada y reponer el carro de acarreo. Autorización: las obras de mapa las usan el Gobernador o el Maestro de Obras **presentes** en la plaza madre; entregar materiales, cualquier ciudadano de la Facción con la columna en el sitio.
- **Proyección** (rediseño del 23-12, 2026-12-24): los ojos son fijos (ciudad, pueblo y avanzada por etapa, Niebla §3) y no salen de la zona; pueblos y avanzadas ajenos se recuerdan como una ciudad.
- **Predicado nuevo**: «en guerra o declarable» para `atacar` (toda agresión contra lo que es de una ciudad o de la Facción exige guerra o la declara; desde el 2026-12-24, una columna neutral sin caravanas se ataca sin guerra).


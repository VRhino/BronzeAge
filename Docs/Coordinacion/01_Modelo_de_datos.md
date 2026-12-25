# Modelo de datos completo

> **Estado (2026-10-13): reescrito en la fase 2.** El modelo es [`proto/bronzeage/v1/entities.proto`](../../proto/bronzeage/v1/entities.proto) y
> [`battle.proto`](../../proto/bronzeage/v1/battle.proto): **todas las entidades del dominio**, no solo las de la feature del momento. Este
> documento es el mapa: qué entidad es cada mensaje, de qué documento del canon sale y qué invariantes la gobiernan. El modelo anterior
> (`typescript-final:Docs/Coordinacion/01_Modelo_de_datos_compartido.md`, JSON del servidor TypeScript) está en `typescript-final:Docs/Coordinacion/`.
> Sale del canon (`Docs/Game`) y de `Docs/Mechanics`, **no** del código viejo.
>
> **Qué proyecta hoy el servidor Rust (4H, cerrada el 2026-10-24).** Todas las entidades del dominio que el núcleo tiene salen por la sesión (contrato 05 §3), con sus ids reales. Las que aún no
> tienen dominio en el núcleo (`Propuesta`, `Titulo`, `Sigilo` de la Facción, `EstadoTecnologia`, `AedaResidente`, `AedaItinerante`, `EpicaEnCurso`, `Alijo`, el inventario y el equipo del héroe)
> son de los sistemas 5 y 6 o de Conquest y están en las filas de paridad «Contrato (4H)» de `Docs/Mecanicas a desarrollar.md`. Desde T7: `Heroe.plazas_recordadas` (`InteriorRecordado`, la foto
> del interior de cada plaza de la que el héroe salió al mundo; estado en la foto `BAN25`), `Ejercito.territorio_faccion_id` (solo en `VISTA`), `ZonaFaccion` fundida, `RedCaminos.escalones` y
> `BattleServerAssignment.servidor_id` (solo en `ADMIN`).

> **Campos del rediseño del 23-12 y las fronteras (2026-12-24; Rust).** `Asentamiento.decisiones` (`DecisionDeCiudad`, sustituye a `PoliticaActiva`), `decisiones_elegibles`, `via_rapida`, `relevos` (`RelevoPendiente`), `encargos` (`TablonDeEncargos`, con `EncargoDeTablon`, `AceptacionDeEncargo`, `BorradorDeEncargo`, `CupoDeEncargos`), `destacados_de_la_semana`, `base_por_nivel` (`BaseDeNivel`), y los plazos de reconquista, arrasado, ruina, abandono y pérdida de nivel; `Edificio.arrasado` y `Recinto.arrasado`; `Faccion.puerta`, `busca`, `solicitudes` (`SolicitanteDeIngreso`), `tratos_de_hoy` (`TratoDeHoy`), `encargos` y `MiembroFaccion.rango`; `Heroe.semana` (`SemanaDeHeroe`), las medallas de encargos, la rama y el capítulo del tutorial y `faccion_libre_en_ms`; `FichaConocida.zona` (antes `radio_potencial`). Desaparecen `AcuerdoTrueque`, `LineaTrueque`, `PoliticaActiva`, `MisionRecurrente`, `Tablon` y sus enumeraciones. Quién ve cada uno: [`Proyecciones_Y_Autorizacion.md`](../Mechanics/Proyecciones_Y_Autorizacion.md) §6.3.

> **Campos de la tanda 69 (2026-11-08, contrato 0.19.0).** `Heroe.monedas` (un solo saldo de monedas, aparte del oro de las plazas; sustituye a `Monedas { bronce, plata, oro }`, que desaparece, y `Botin.monedas` es ahora un número); `Faccion.prestigio` y `Faccion.tope_alianzas` (públicos); `Edificio.buey` (el molino con su buey); `Pueblo.cultivo` (`trigo`, `vid` u `oliva`, solo en la aldea) y el almacén local de la aldea con más recursos; `TarifaMercenario.monedas` (la tarifa del tablón en monedas); nueve recursos nuevos de la comida (38 en total) y seis tipos de edificio nuevos (molino, horno, quesera, bodega, prensa y estatua). Las capas nuevas del mundo (`region`, `fertilidad_vid`, `fertilidad_oliva`) están en [`06_Contrato_de_Mundo.md`](06_Contrato_de_Mundo.md). Las fotos anteriores a `BAN59` ya no se leen.

> **Nombre del pueblo (playtest del 2026-12-07, §6).** `Pueblo.nombre` (25): el pueblo extractor y la aldea llevan nombre (las avanzadas no), de la lista de las ciudades, único entre plazas y pueblos vivos; lo ven todos (también el pueblo avistado). Lo cambia el Gobernador de la plaza madre con `renombrar_pueblo` (`OrdenRenombrarPueblo`, 236: `pueblo_id`, `nombre`; mismas reglas de texto que `renombrar_asentamiento`, que desde ahora también es solo del Gobernador).

> **Niveles del pueblo extractor (2026-11-10, contrato 0.22.0).** `Pueblo.nivel_aldea` (13) lleva el nivel también en un extractor (Cantera o mina, 1 a 3; antes ausente) y `mejorar_aldea` (158) sube también un extractor, hasta el nivel de su plaza madre; su mejora en marcha llega como la de la aldea (`ObraDeMapa` de tipo `OBRA_MEJORA_ALDEA`). Hechos nuevos `pueblo.mejora_marcada` y `pueblo.subio`. Sin formato de foto nuevo; las reglas cambian (partida nueva). Ver [`Economia_Construccion.md`](../Mechanics/Economia_Construccion.md) §14.

> **Campos de la cebada y el sésamo (2026-11-09, contrato 0.20.0).** `Edificio.receta` y `Edificio.receta_parada` (la receta que trabaja una bodega o una prensa, por su insumo, y si está parada porque la plaza bajó de nivel); `Pueblo.cultivo` admite además `cebada` y `sesamo`; tres recursos nuevos (cebada, cerveza y sésamo: 41 en total); la orden `elegir_receta` (187). Las capas nuevas del mundo (`fertilidad_cebada`, `fertilidad_sesamo`) están en [`06_Contrato_de_Mundo.md`](06_Contrato_de_Mundo.md). Las fotos anteriores a `BAN60` ya no se leen.

> **Campos del grupo, los amigos y los bloqueados (2026-12-16, contrato 0.76.0, foto `BAN90`; [`Grupos_Y_Chat.md`](../Mechanics/Grupos_Y_Chat.md)).** La entidad `Grupo` (`id` `grupo-N`, `version`, `jefe_id`, `miembros` en orden de entrada y `solicitudes`, esta última solo en el grupo que ve el jefe), con `MiembroGrupo` (`heroe_id`, `nombre`, `nivel`, `faccion_id` y `faccion_nombre` si tiene Facción, `plaza_id` si está dentro de una plaza, `batalla_id` si combate y, desde el contrato 0.77.0, `mercenarios`: los de su Séquito como `MercenarioDelMiembro` con `heroe_id`, `nombre`, `nivel` y `rango`; desde el 0.84.0, `clase`) y `SolicitudGrupo` (`heroe_id`, `nombre`, `nivel`, `vence_en_ms`); `TipoEntidad.GRUPO` es el **37** (el 35 está reservado). Viaja en el ámbito `HEROE` de cada miembro: **no hay ámbito `GRUPO`**. En el `Heroe` propio: `grupo_id` (55), `invitaciones_grupo` (56, `InvitacionGrupo`: `grupo_id`, `de_heroe_id`, `de_nombre`, `vence_en_ms`; solo las vivas), `amigos` (57), `solicitudes_amistad_recibidas` (58), `solicitudes_amistad_enviadas` (59) y `bloqueados` (60), estos cuatro como ids `heroe-N` con el nombre en `nombres_heroes`; los seis también en `ADMIN` (que lleva el `Heroe` entero, como lo proyecta el código) y nunca en el público. Doce órdenes nuevas (258 a 269; contrato 05 y matriz en [`Proyecciones_Y_Autorizacion.md`](../Mechanics/Proyecciones_Y_Autorizacion.md) §5.1) y, en `session.proto`, el enum `CanalChat` y los mensajes del chat (`Hablar`, `PedirFicha`, `Dicho`, `ChatRechazado`, `FichaDeHeroe` y `AmigosConectados`), que no son entidades ni órdenes ([`05_Contrato_de_Sesion.md`](05_Contrato_de_Sesion.md) §6). Quién ve cada cosa: contrato 05 §3.

> **La cesta en la población (2026-12-16, contrato 0.75.0).** `Poblacion.cesta` (5): por bien que suma a la saciedad y se comió el último minuto, su cobertura en ppm; con ella el cliente enseña qué falta para subir de nivel (`ascenso.sin_cesta`).

> **Campos del equilibrio del arranque (2026-12-16, contrato 0.74.0).** `Asentamiento.empuje_hasta_ms` (89), `oro_protegido` (90), `tesoro_sin_saqueo_hasta_ms` (91), `fiesta` (96, `FiestaEnCurso`) y `fiesta_descanso_hasta_ms` (97); la orden `celebrar_fiesta` (257); `Edificio.receta` pasa a ser el recurso que produce la receta activa. Se retiran `Escuadron.prestada_por_campamento_id` (17), `EscuadraDelSequito.prestada` (5), `CampamentoMercenarios.prestamos_ids` (16) y las órdenes `pedir_prestamo` (95) y `reponer_prestamo` (114), todos reservados; 47 recursos en el almacén (los cinco raros) y foto `BAN89`. Quién ve cada cosa: contrato 05 §3.

> **Campos del orden público (2026-12-13, contratos 0.65.0 a 0.68.0; [`Orden_Publico.md`](../Mechanics/Orden_Publico.md)).** `Asentamiento.orden_publico` (85, `OrdenPublico` y `FactorDeOrden`, solo interior), `Asentamiento.tomada` (86, `PlazaTomada`), `Asentamiento.levantamiento` (87, `LevantamientoConvocado`) y `Asentamiento.retomada_hasta_ms` (88); `Pueblo.incidente` (26) y `Avanzada.incidente` (17), con `Incidente` y `TipoIncidente` (resistencia u ocupación), a la vista de todos; `CampamentoBandidos.origen` (10, `OrigenCampamento`: fundacional o de descontento, los interiores); `Caravana.protegida_hasta_ms` (30); los contextos de batalla `ContextoSaqueoCaravana`, `ContextoIntentoOcupacion`, `ContextoContraRebeldes`, `ContextoLevantamiento` y `ContextoRetoma`; la orden `recuperar_estructura` (256); y `CausaPerdidaCaravana.PERDIDA_POR_BANDIDOS` retirada. Quién ve cada cosa: contrato 05 §3.

## 1. Reglas del modelo

1. **Entidad con identidad** = mensaje con `id` y `version` (la versión de mundo del último cambio). Es lo que el almacén del cliente guarda por id.
2. **Movimiento = `Plan`** (vértices con su instante de paso). **Cantidades que crecen o se gastan = `Ritmo`** (valor en t₀ + ritmo por minuto). Ninguna entidad guarda «progreso por tick». La excepción es la economía de una plaza (almacén y población), que cambia en escalones en el paso de minuto: su `Ritmo` lleva `en_escalones = true`, el cliente no interpola y `por_minuto` es la tendencia «+N/min».
3. **Tiempo** en ms de mundo (`*_ms`); **espacio** en milésimas de unidad estratégica; **cantidades** de juego en milésimas.
4. **Presencia de campos**: lo opcional es `optional`. Un cambio de entidad viaja **completo** (sustituye a la anterior) salvo el `Asentamiento`, el `CampamentoMercenarios` y, en la `VISTA`, cualquier entidad que el cliente ya tiene (desde el 2026-12-07), que pueden ir parciales con máscara de campos (`Cambio.reemplaza` y `Cambio.campos`, contrato 05 §5).
5. **Catálogos** (recursos, edificios, tropas, tecnologías, decisiones): ids de cadena del archivo común de datos de juego, no enumeraciones.
6. **Lo derivado** (zona de un asentamiento, cupo de guarnición, liderazgo total de un loadout) viaja marcado como derivado y no se escribe.
7. **Nada de la antigua cadena por tick**: no existen `ruta`/`progreso`, `origenAsentamientoId`, el estado `regresando`, `extractoresTicksSinCupo` ni las caravanas `militar` y `contrabando`.

## 2. Entidades por dominio

| Dominio | Mensajes (entities.proto) | Canon / Mechanics |
|---|---|---|
| **Encargos** | `TablonDeEncargos`, `EncargoDeTablon`, `AceptacionDeEncargo`, `BorradorDeEncargo`, `Encargo` (el de caravana, con `DiaDeRuta` y `RoboEnRuta`, 2026-12-25) | `Participacion`; `Comercio_Caravanas` |
| **Facción y política** | `Faccion`, `RelacionPolitica`, `Propuesta` (relación, anexión, fusión), `Titulo`, `Sigilo` | Doc 2; `Diplomacia_Facciones` |
| **Asentamiento** | `Asentamiento` (población y mantenimiento como `Ritmo`), `Edificio`, `Recinto`, `CeldaMuro`, `Cargos`, `DecisionDeCiudad`, `RelevoPendiente`, `BaseDeNivel`, `AscensoEnCurso`, `Existencia`, `OrdenPublico`, `PlazaTomada`, `LevantamientoConvocado` | Doc 1.2-1.3, 4; `Economia_Construccion`, `Murallas`, `Trazado_Urbano`, `Orden_Publico` |
| **Guerra logística** | `Pueblo`, `Avanzada`, `ObraDeMapa`, `Incidente` | Doc 4.2.2, 5.17; `Economia_Construccion` §14; `Orden_Publico` §8 |
| **Héroe y tropa** | `Heroe`, `Escuadron`, `Loadout`, `Equipamiento`, `ItemInstancia`, `InteriorRecordado`, `ContenedorEscuadron`, `Grupo` (con `MiembroGrupo`, `SolicitudGrupo`) e `InvitacionGrupo` | Doc 5.11, 5.15-5.16; `Heroe_Y_Tropa`, `Presencia_Y_Convocatoria`, `Grupos_Y_Chat` |
| **Columnas y caravanas** | `Ejercito` (con `Plan`, víveres propios, sin origen), `Caravana` (plan, estado, carros), `Convocatoria` | Doc 5.12-5.14, 3.13; `Movimiento_Ejercitos`, `Comercio_Caravanas` |
| **Campamentos y mundo vivo** | `CampamentoMercenarios`, `CampamentoBandidos`, `Alijo`, `NodoRecurso`, `ZonaBosque`, `ZonaFaccion` | Doc 1.4, 1.9-1.9c; `Campamentos_Mercenarios`, `Generacion_Del_Mundo` |
| **Comercio** | `OrdenMercado`, `RutaComercial`, `RedCaminos` | Doc 3; `Comercio_Caravanas` |
| **Tecnología, Aedas, intel** | `TecnologiasFaccion`, `EstadoTecnologia`, `AedaResidente`, `AedaItinerante`, `EpicaEnCurso`, `MiradaIntel`, `InformePlaza`, `InformeRegion`, `MemoriaFaccion`, `FichaConocida`, `NieblaProyectada` | Doc 6, 5.12.7-5.12.10; `Tecnologia_Aedas`, `Niebla_De_Guerra` |
| **Batalla de Unity** | `Batalla`, `BattleTicket`, `IncorporacionBatalla`, `BattleServerAssignment`, `TokensBatalla`, `InicioBatalla`, `SalidaBatalla`, `BattleResult`, y los contextos (asedio, campo abierto, caravana disputa/aguante, campamento de bandidos, saqueo de pueblo, avanzada, saqueo de caravana, intento de ocupación, contra rebeldes, levantamiento, retoma) | Doc 5.15; `Batalla_Unity_Ciclo` |
| **Mundo** | `ArtefactoDeMundo` y sus capas (`world.proto`) | [`06_Contrato_de_Mundo.md`](06_Contrato_de_Mundo.md) |

## 3. Invariantes del modelo

- Un héroe tiene **una** ubicación: plaza, columna, campamento o fuera del mundo (solo si salió con su columna).
- Una escuadra tiene **un** contenedor. **La tropa que va con su héroe se queda con él; la cedida** (guarnición, escolta) **vuelve sin viaje al campamento de su héroe** cuando no puede seguir donde está (Doc 5.15.2b).
- Un ejército es un conjunto de héroes con sus columnas y caravanas adjuntas: **no guarda tropa por su cuenta** y **no tiene destino fijo ni vuelve solo**.
- Una caravana adjunta está en `caravanas_adjuntas_ids` de **exactamente** un ejército y su posición es la de él; una caravana aparcada en una plaza que cae **se destruye**.
- El almacén nunca baja de 0 ni supera su capacidad y cambia en escalones (paso de minuto); la población es **entera** (habitantes enteros, con un resto de crecimiento oculto que no viaja); el medidor de mantenimiento ∈ [0, 100]; la reputación ∈ [−100, 100]; el `nivel` de una plaza puede bajar (mantenimiento, abandono o arrasamiento).
- El orden público de una plaza ∈ [−100, +100] (en milésimas); una plaza **tomada** lo tiene fijo en −100 y no se administra hasta que la retoman o la conquistan (`Orden_Publico` §10).
- Un pueblo extractor o una avanzada **cuenta como edificio activo de su plaza madre**; los pueblos pasan al conquistador con la madre y desaparecen con su ruina.
- Los `Plan` son monótonos en el tiempo (`en_ms` no decrece) y su primera posición es la de la entidad en el instante en que se emite.
- El prestigio de una Facción **solo sube** (no se gasta ni se pierde) y `Heroe.monedas` nunca es negativo; un molino pierde su buey con el molino (ruinas, obra cancelada o dañado en una conquista).
- Un identificador nunca se reutiliza dentro de una partida. Todos son `<prefijo>-<n>` (la Facción, `f-3`; ver `common.proto`).
- Cada punto del mapa es como mucho de una plaza, también entre las de la misma Facción: `ZonaFaccion` es la unión de las suyas (`Ejercito.territorio_faccion_id`).
- Un héroe puede estar además **dentro de un pueblo extractor o de una avanzada** (`UbicacionHeroe.pueblo_id`/`avanzada_id`); la columna que entró en un lugar queda fuera del mapa (`Ejercito.dentro_de`).

## 4. Cierre de las propuestas BA

Las propuestas BA-001 a BA-006 se absorbieron en este contrato. Su cierre y la correspondencia con el `.proto` están en el
historial de git (`Docs/Coordinacion/propuestas/CIERRE_FASE_2.md`, retirado el 2026-11-13 con el modelo de cooperación).

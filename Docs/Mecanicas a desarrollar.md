# Mecánicas por desarrollar

La **lista única de lo pendiente**. El estado completo de todas las mecánicas del juego —hechas, descartadas y
estas— vive en `typescript-final:Consideraciones/Checklist_Mecanicas.md`, que para lo pendiente solo resume y apunta aquí.
Lo que solo necesita calibración con números (batch, mediciones) vive en `Docs/Mecanicas a balancear.md`. Las ideas
aparcadas sin plan van a `Docs/Ideas a diseñar.md`.

Cuando una entrada se cierra (diseño **y** implementación), se **borra entera** de este archivo: lo útil que
no esté ya en el canon (`Docs/Game/`) o en una ficha de `Consideraciones/` se mueve allí primero. Mientras una
mecánica se está diseñando, sus acuerdos provisionales pueden vivir aquí como notas.

> **Revisado al cerrar la fase 6 (2026-10-26).** Se borró lo cerrado por los sistemas 1-6 y por las decisiones del autor
> (`Consideraciones/Calibracion_Sistema4_Decisiones.md`, `Consideraciones/Dudas_Del_Codigo_Decisiones.md` y
> `Consideraciones/Politica_Tecnologia_Decisiones.md`); quedan los recortes de paridad abiertos, las dudas sin decidir (cerradas el 2026-10-27) y,
> reunido en un solo sitio, todo lo que se dejó **para la fase 7**. La prueba `crates/nucleo/tests/catalogo.rs` exige que
> los códigos de evento del catálogo que el núcleo aún no emite tengan aquí su fila (hoy, los dos de los yacimientos).

## Índice

| # | Área | Mecánica | Código hoy |
|---|---|---|---|
| 20 | TECNOLOGÍA | Lo que falta de la tecnología tras las Eras I-V: la Maravilla y las tecnologías de asedio de las Eras IV y V | las cinco Eras en canon y en Rust desde el 2026-11-12 |
| 39 | POLÍTICA | Elección del Rey de Facción por voto entre representantes (decidido el 2026-10-17: queda aquí, no implementada) | el Rey se asigna, sin votación |
| 61 | MISIONES | H13 «Forjar al héroe» no tenía camino: el héroe no ganaba puntos de atributo porque el servidor no subía su nivel (visto al probar las misiones una a una, 2026-10-28). **Parada** hasta que hubiera Unity para los perks (decisión del autor del 2026-10-28). Desde el 2026-11-12 el héroe sube de nivel y gana un punto por nivel: falta que el autor la dé por cerrada y que la prueba una a una la cumpla | la misión existe y se prueba que repartir sin puntos no cuenta |
| 62 | MERCENARIOS | El campamento visto desde la puerta (2026-10-28): el héroe con la columna parada a la puerta (≤ `radioPuerta`) recibe el ámbito `CAMPAMENTO` como si estuviera dentro (stock y precios del mercado, reclutas, tropas que ofrece) y se le quita al alejarse; la sesión recalcula ese derecho cuando la columna para o arranca. Pendiente de decidir si desde fuera se recorta la lista de residentes y presentes. El cliente de jugador enseña mercado y reclutar con ese ámbito, dentro o fuera. Aparcada por el autor el 2026-10-28 | las órdenes ya se aceptan a la puerta (`comprarEnCampamento`, `reclutarEnCampamento`, repostar), pero `CAMPAMENTO` solo se abre dentro: desde fuera el jugador no ve qué hay |
| 63 | MUNDO / REGLAS | El mundo en 3D, lo que queda (2026-10-31): generador v2 (bosque, llanos, montañas, altiplanos, metales), revisión a fondo de las reglas del terreno para la vista 3D, el encuadre de la caravana grande y los cabos sueltos del cliente 3D. Sección «63» | cliente 3D en `main` (BronzeAgeClient 0.65.0); generador y reglas sin tocar |
| 65 | INTEL / BOTS | Informes de taberna por niveles (diseño del 2026-10-31; `Docs/Disenos_Por_Implementar/Informes_De_Taberna.md`): el Informe de plaza se separa en Población, Guarnición, Tecnologías, Trazado y Rutas según la taberna del comprador, y Cuentas, Agravios, Corte y Planes, solo contra Facciones de bots, los vende el motor y los responde el servicio de bots | un solo `comprar_informe_plaza` |
| 68 | MERCENARIOS | Huecos de los mercenarios por contrato tras implementarlos (2026-11-01): visión del objetivo enemigo, recursos del anillo para el temporal, sucesión en `militar`, auditoría. Sección «68» | entrada 48 en `main` (7aa44b9), `Docs/Mechanics/Mercenarios_Por_Contrato.md` |
| 69 | POLÍTICA / MAPA | Marcas de Facción en el mapa (pedidas por el autor el 2026-10-29; acotadas en la sección «69»; rescatadas el 2026-11-11 de una rama que no llegó a `main`, donde eran la 63) | nada: el cliente de jugador no tiene dónde guardarlas |
| 75 | MILITAR / HÉROE | Estandartes y aspecto de las escuadras (D20, 2026-11-12): un tipo de objeto `estandarte`, su sitio en la escuadra y una orden para elegirlo, cuando haya estandartes en el catálogo y arte. Sección «75» | `SquadSnapshot.estandarte` y `aspecto` viajan vacíos |
| 76 | BOTS / ADMIN | Lo que piden la clase y los objetos del héroe a BotsBrain y al AdminClient (D21, 2026-11-12). Sección «76» | el motor rechaza un héroe sin clase |
| 78 | BATALLA / MUNDO | Campo de batalla del lugar (diseño de Conquest del 2026-11-22, en `Docs/Design/Campo_De_Batalla_Del_Lugar.md` de Conquest; aquí solo lo que toca al motor): el mapa interior de la batalla sale del punto del mundo (relieve, río y vado, costa, bosque, caminos), con escala interna de 8 u por 600 m. El vado es el único paso y el único efecto nuevo. Sección «78» | el ticket trae `mapa_referencia{mapa_id, centro}`, pero Conquest lo ignora y carga siempre el mismo campo plano |
| 81 | GUERRA | Lo que queda junto al cerco: ciudades fundables de 1 a 10, arrasar pueblos y avanzadas, y clientes, bots y Conquest. Sección «81» | cerco en el motor desde el 2026-12-22 (`Mechanics/Cerco.md`) |
| 82 | MERCENARIOS / CLIENTES | Séquito, lo que queda fuera del motor (el motor se implementó el 2026-12-02 y la conducta del mercenario, el 2026-12-03, entrada 85: Doc 7.8 y `Mechanics/Mercenarios_Por_Contrato.md`): las órdenes tácticas al Séquito en la batalla de Conquest y las pantallas del Séquito y de los permanentes en el cliente y en Unity. Sección «82» | el motor guarda el Séquito, el Mando, la cesión, la lealtad y lo fijado del equipo, da los permisos y mueve a los mercenarios; faltan Conquest y pantallas |
| 85 | MERCENARIOS / CLIENTES | Mercenarios del motor (2026-12-03, implementado): nacen sin cuenta, los mueve la conducta del motor, sin economía propia; fuera el proceso de bots mercenarios. Queda fuera del motor lo de la sección «85» | implementado en `Mechanics/Mercenarios_Por_Contrato.md` (entrada 85) y Doc 7 |
| 88 | TECNOLOGÍA | Umbral por plaza distinto para cada tecnología (punto 2 del playtest del 2026-12-07): diseñado en la entrada 100. Sección «88» | `porPlaza × N` con todas las plazas vivas |
| 93 | SOCIAL / CLIENTES | Grupos, amigos y chat (2026-12-16, implementado en `Mechanics/Grupos_Y_Chat.md`), lo que queda fuera del motor: el cliente de jugador, Conquest, el AdminClient, BotsBrain y la moderación. Sección «93» | el motor lo tiene todo; faltan los clientes y la moderación |
| 24 | SERVIDOR | Final de temporada (ciclo de 12 meses, Maravilla y legado). **Hay que diseñarlo** después de la prueba del cerco (decisión del autor, 2026-12-23). Sección «24» | solo el edificio Maravilla: terminarla no cierra la partida |
| 98 | GUERRA | El cerco, segunda parte (diseño del 2026-12-23; `Docs/Disenos_Por_Implementar/Cerco_Arrasar_Y_Tablon.md`): arrasar en vez de saquear, reconquista, espera sin tope en el turno, tablón del cerco con clasificación y ataques a jugadores sin guerra. Sección «98» | el cerco acaba en quedársela, saquearla o vasalla; toda agresión entre Facciones exige guerra o la declara |
| 99 | MUNDO | Fronteras según el terreno y visión desde lo construido (diseño del 2026-12-23; `Docs/Disenos_Por_Implementar/Fronteras_Y_Vision.md`). Sección «99» | zonas de influencia por plaza y visión de toda la zona |
| 100 | TECNOLOGÍA | Umbrales por ciudad activa, fijados al empezar cada Era (diseño del 2026-12-23; `Docs/Disenos_Por_Implementar/Umbrales_De_Tecnologia.md`). Sección «100» | 23 umbrales con cifra fija y 14 por plaza viva, que suben con cada fundación |
| 101 | ASENTAMIENTO | Ciudad abandonada y relevo de cargos (diseño del 2026-12-23; `Docs/Disenos_Por_Implementar/Ciudad_Abandonada_Y_Relevo.md`). Sección «101» | ninguna ciudad sin nadie llega a ruinas; el cargo de quien no vuelve se queda ocupado |
| 102 | FACCIÓN | Rangos de Facción (Rey, Embajador, Miembro y Recluta) y puerta abierta (diseño del 2026-12-23; `Docs/Disenos_Por_Implementar/Rangos_Y_Puerta_Abierta.md`). Sección «102» | solo el Rey acepta gente; cualquier ciudadano vacía el almacén o empieza una guerra |
| 103 | SOCIAL | Encargos que cuelgan los cargos, con cupo de medallas y planos por ciudad; Participación por guarnición y crónica de la semana (diseño del 2026-12-23; `Docs/Disenos_Por_Implementar/Encargos_Y_Participacion.md`). Sección «103» | tablón automático de misiones diarias y semanales |
| 104 | HÉROE | Experiencia del héroe según el rival y medallas que duran dos horas (diseño del 2026-12-23; `Docs/Disenos_Por_Implementar/Experiencia_Y_Medallas.md`). Sección «104» | 4 al ganar y 2 al perder contra cualquiera; la medalla da un porcentaje del nivel |
| 105 | ASENTAMIENTO | Decisiones permanentes de la ciudad, una por nivel, en vez de políticas (diseño del 2026-12-23; `Docs/Disenos_Por_Implementar/Decisiones_De_La_Ciudad.md`). Sección «105» | 13 políticas de 150 minutos que renuevan los cargos |
| 106 | COMERCIO | Pagar una orden de venta con lo que pide una de compra, y fuera el trueque (diseño del 2026-12-23; `Docs/Disenos_Por_Implementar/Pagar_Con_Ordenes.md`). Sección «106» | órdenes de 200 minutos pagadas en oro y trueques aparte |
| 107 | JUGADOR | Tutorial con dos caminos, unirse o fundar, y tablón del campamento de mercenarios (diseño del 2026-12-23; `Docs/Disenos_Por_Implementar/Tutorial_Elige_Casa.md`). Sección «107» | cadena H14 a H19, que solo enseña a fundar |
| — | PARIDAD | Recortes temporales del motor Rust frente al TypeScript (sección «Paridad con TypeScript») | el motor no está migrado hasta cerrarlos |
| — | DUDAS | Ninguna sin decisión desde el 2026-10-27 (sección «Dudas abiertas»: las `// DUDA:` que quedan en el código) | — |
| — | FASE 7 | Todo lo que se dejó para los bots reales y la fase 7 (sección «Para la fase 7») | — |

**Descartado** (decisión del usuario): los **landmarks** (antes §10, 2026-10-05), la **curva de progresión inicial gradual** (antes §29, 2026-10-06), el **bloqueo de la explotación del bosque por los campamentos de bandidos** y el **catálogo ampliado de políticas** (los dos, antes en los cabos sueltos §32/§35, 2026-10-06), y también, de los cabos sueltos §33/§35 (2026-10-06): la **riqueza acumulada** por comisiones, el **bonus por distancia en el mostrador**, **cortar rutas como guerra económica**, la **cola de prioridad de reclutamiento** y las **armas de asedio** como mecánica aparte (y, el 2026-10-19, todo efecto del equipo de asedio en el combate con números).

**Pospuesto explícitamente, fuera de esta lista:** el **Attack Timer** (Doc 5.6, decidido y aplazado a
fase posterior a Fase 0; el cerco de la entrada 81 ocupa su sitio) y el **comercio marítimo / unidades navales** (fuera del alcance de Fase 0 por
diseño).

## 24. Final de temporada

**Estado: el EDIFICIO Maravilla implementado (único, nivel de asentamiento máximo, vía cola manual, coste
placeholder); el CICLO no.** Diseño cerrado en `typescript-final:Consideraciones/Roadmap_Escalado.md` Eje 4 y
`typescript-final:Consideraciones/Preguntas_Abiertas.md` §14d: 12 meses de servidor, cierre anticipado por la primera Facción que complete la
Maravilla, y la Facción ganadora persiste como Facción-legado NPC de solo mantenimiento y comercio.

Requiere infraestructura de servidor / multi-instancia (reset, generación del nuevo mapa, destino de las
Facciones no ganadoras, si la legado es atacable). Nada de eso tiene código. Ver la lista completa en el
Roadmap.

**Se diseña después de la prueba del cerco** (decisión del autor, 2026-12-23). Lo que hay que decidir:

- Cuándo acaba la partida y qué la cierra. Hoy terminar la Maravilla no cierra nada.
- Cómo se anuncia el final con tiempo, para que ordene lo anterior: alianzas, ciudades que tomar, cuándo pelear.
- Qué gana la Facción que vence y qué conserva cada jugador en la partida siguiente.
- El calendario: la quinta Era dura 26 de las 52 semanas, sin una Era nueva que esperar.

## 20. Tecnología por Eras: lo que falta tras las Eras I-V

**Estado: las cinco Eras en el canon (Doc 6) y en el núcleo Rust** (las I-III en el sistema 6, 2026-10-25/26; la IV y la V el 2026-11-12, con sus 12 tecnologías, sus 12 contadores, sus 6 condiciones de hito, sus épicas y sus 10 tropas: `Docs/Mechanics/Tecnologia_Aedas.md`). La subida 4 → 5 ya no espera a una tecnología: pide bienes (`Docs/Mechanics/Economia_Construccion.md` §11.2) y el techo provisional del nivel 4 desapareció. Falta:

- **La Maravilla**: el canon la define a medias y no está ni documentada ni implementada (`Docs/Mechanics/README.md`, «Qué NO está aquí»).
- **Las tecnologías de asedio de las Eras IV y V** (BA-006 EIV-3, EIV-4 y EV-4: Maestría de asedio, Maestros de obras militares y la catapulta de torsión) esperan a que el motor tenga equipo de asedio (decisión del autor del 2026-11-11): hoy la Carpintería solo fabrica el carro de guerra, ninguna de las tres haría nada y el logro de Maestros de obras («piezas de equipo de asedio fabricadas») no se podría cumplir.
- **Otras vías** (conquista y comercio, Doc 6.1): descartadas el 2026-10-11 (van a `Docs/Ideas a diseñar.md`). El equipo de asedio (`carpinteria_militar`, `trabajos_asedio`) se adopta pero no tiene efecto en el combate con números (decidido el 2026-10-19); en Unity, si llega, lo decide la partida.
- **Los umbrales de las Eras IV y V son provisionales** (autor, 2026-11-11): puestos al ritmo de las Eras II y III, se miden con bots en la fase 7, como los demás (Q3 de «Para la fase 7»). Las épicas de 6 y 7 capítulos y sus nombres los cerró el autor el 2026-11-12 (D10).
- **Clientes**: en BronzeAgeClient, el panel de tecnología con las cinco Eras; en Conquest, las definiciones de escuadra de las tropas nuevas y los modelos de los edificios nuevos (CQ-006; `Docs/Coordinacion/Trabajo_En_Conquest.md` §2 y §6).

## 39. Elección del Rey por voto

Decidido el 2026-10-17: la elección del Rey por voto entre representantes (antes ligada a la Liga por alianza) **no existe hoy** y queda como mecánica pendiente. Hoy el Rey de una Facción lo asigna el anterior (el primero es quien la crea; la sucesión sigue el orden de ingreso). La Liga no tiene Rey ni cargos (Doc 2.2, `Diplomacia_Facciones.md` §3.4 y §5.7).

## Paridad con TypeScript: recortes temporales del motor Rust (2026-10-18)

**Regla del autor:** los recortes de funcionalidad al implementar un sistema en Rust son **temporales**. El motor **no se considera migrado** hasta que tenga todas las funcionalidades de la versión TypeScript (`typescript-final`, ver su `Consideraciones/Checklist_Mecanicas.md`), adaptadas a los ritmos, eventos y demás del mundo reactivo. Cada vez que se recorta algo se anota aquí; al volver, se borra la fila. **Antes de retirar el TypeScript (fase 9) esta tabla debe estar vacía.** Los seis sistemas del canon están implementados desde el 2026-10-26 (fase 6); lo que sigue es lo que les falta.

| Sistema | Recorte temporal hoy | Dónde vuelve |
|---|---|---|
| Territorio y fundación | `Fundar` no deshace la columna dentro de la plaza nueva (Fundacion §5.5-6; duda 9 de 5G-b, técnica: cambiaría cientos de pruebas que siguen usando la columna tras fundar). De la Caravana de Fundación queda que, adjunta a una columna con héroes y con servidores de batalla, entre en la batalla de acoso de Unity (hoy no se juega en ella: si la columna lleva también comerciales, la batalla se juega las comerciales y, si ganan los bandidos, se la llevan como con números; si no lleva ninguna, el acoso se resuelve con números. P2 hizo la persecución, el acoso de bandidos y la velocidad de la columna) | Fundación (Doc 1.3, 1.8), Movimiento_Ejercitos §9, Combate §7.1 |
| Población y construcción | El batch de población usa la ciudad real pero no construye Mercados (no se auto-construyen), así que no mide los puestos | Bots (fase 7) |
| Población y construcción | Pueblos y obras de mapa: los materiales salen del carro común de la columna y de sus caravanas adjuntas (el héroe ciudadano que entrega da lo de toda la columna, no lo suyo: no hay carga por héroe); no hay panel (solo `candidatos_de_pueblo`); la obra pendiente no se puede atacar; un pueblo completado no agranda la zona de la madre | Héroes y columnas |
| Población y construcción | Avanzadas, obras de mapa: sin panel (solo las consultas `avanzada`, `avanzadas_de`, `posicion_de_avanzada`); no hay orden para sacar cosas del almacén (solo repostar y el saqueo); costes, duraciones y cupo de guarnición son los placeholders del canon; sin planta de avanzada (su diámetro de `TAMANOS_MAPA`, 0,2 por ahora, solo evita que se pisen elementos; la ciudad de la madre se toma como una décima del radio de su zona, Calibración §4.2, y no hay una cifra de canon para ella) | Calibración con bots |
| Población y construcción | Solvencia del ascenso con acarreo (C2): cuenta la media de lo ingresado en 24 h en cubos horarios (`BAN8`), por lo que un pueblo recién levantado no pesa del todo hasta tener un día de entregas y la ventana abarca 23-24 h; la división trunca y el divisor es siempre 1.440 min | Refinar con bots (fase 7) |
| Comercio | Manufacturados (C4): el precio base se deriva de la receta más barata del catálogo y no se venden a los mercenarios (`BIENES_EN_VENTA` solo con `PRECIO_BASE`) | Fase 7 y bots que fabriquen y consuman |
| Población y construcción | Murallas: falta medir la piedra (nivel 3) y la reparación tras una conquista (plan en `Murallas_Contraste_y_Plan.md` (retirado el 2026-11-23; sigue en git)); las cifras de la empalizada se mantienen (decisión M2) hasta medir con bots | Bots (fase 7) |
| Población y construcción | Murallas, tercera tanda: las pruebas de `tests/urbanismo.rs` siguen usando muros inventados para bloquear sitio a propósito (la colocación con recintos reales se prueba en `tests/murallas_asedio.rs`) | `Murallas.md` |
| Militar y combate (4A-1) | Héroe y escuadra, solo lo que las reglas interpretan: sin género ni avatar y sin habilidades de la escuadra (las saca Unity de su nivel, en los de `MILITAR.nivelesHabilidadEscuadra`; las formaciones, desde el 2026-11-11: Heroe_Y_Tropa §10.4). Desde el 2026-11-12 el héroe tiene clase, mochila, almacén de objetos y equipo, sube de nivel y cobra el botín de Unity del motor (los perks los abre el nivel en Conquest: el motor no los guarda) | Conquest (CQ-001 y CQ-004); el contrato proyecta el género y el avatar con valores por defecto |
| Militar y combate (4C) | Encuentros: no hay estado «a la espera de combate» ni se recuerda que un par estaba cerca. Un par que ya estaba junto cuando cambia una condición (un herido que se cura, una alianza que se rompe) no deja encuentro nuevo hasta que se alejen y vuelvan. Radio fijo de 3 (`radioEncuentro`). Los de mercenarios siguen fuera de la rejilla | Refinar con bots |
| Militar y combate (4B-1) | `crearHeroe` sin género ni avatar (la proyección los lleva por defecto, decisión 4 del autor; el nombre sí se guarda desde el 2026-10-27 y la clase, obligatoria, desde el 2026-11-12); los hechos de héroe llevan el héroe en `datos` | Conquest (CQ-001) |
| Militar y combate (4B-1) | La reubicación por ruina y el desalojo por conquista solo alcanzan a residentes y presentes; los cargos que tenían en la plaza que dejan se vacían y nadie los reasigna solo; la residencia de héroes no tiene cupo de viviendas que el traslado pueda mirar | Política |
| Militar y combate (4E) | Unirse a una batalla: la persecución entre columnas personales no se prueba contra un mundo real (solo el `Contexto`) | Pruebas |
| Militar y combate (4E) | Candado de batalla: la administración no lo lleva (sus órdenes son andamiaje de escenarios); `Comando::implicados` mira los héroes, columnas, caravanas, plazas, pueblos y campamentos de bandidos que nombra cada orden, no el `actor` salvo por su héroe de cuenta (`heroe_de_cuenta`); no hay `sinCandadosVencidos` (el evento de prioridad 1 hace innecesario soltar a mano el candado de una vencida) | Revisar con la autorización por cargos (5E) |
| Militar y combate (4E) | Batalla en curso y el resto del mundo: la columna apartada que pasa hambre sigue pasándola; el campamento de bandidos atacado no saquea a ninguna caravana mientras dura su batalla (`Orden_Publico.md` §7.1); la columna retoma su plan pero **no** la persecución que llevaba; una plaza asediada que cae en ruinas durante la batalla no la cancela (el resultado ya no conquista nada) | Refinar con bots |
| Población y construcción | Obra de pueblo con precisión de un minuto (sin evento propio: la termina el paso de minuto de su plaza; los pueblos siguen por minuto por decisión del 2026-10-22); cobertura parcial de hambre y reemplazo de fuentes con regeneración resueltos por simplificación | Refinar con bots (fase 7) |
| Población y construcción | Mejora que espera hueco (la Granja sin sitio): conserva su cuadrilla y se reintenta en cada paso de minuto, no en el instante en que se libera un hueco | Refinar si en las pruebas con bots pasa a menudo |
| Batch | `batch territorio` simula plazas con economía propia: sus cifras de Leñera y tiempo ya no valen; se recorta a las invariantes de territorio | Informe de cada sistema |
| Batch | `batch comercio` usa un «jugador» mínimo con andamiaje de administración (oro en el carro de las columnas, residencia y almacén personal del sondeo de cupo, Facciones de nivel 8): un héroe visitante sin tropa por plaza, sin guerra (ningún encuentro se resuelve), sin demanda de tropas ni obras que gasten los bienes escasos (el comercio se apaga a los 9 días), sin mostrador entre plazas más allá del sondeo de minerales, sin caravanas adjuntas ni aparcadas, solo pueblos de Cantera, y la conservación exacta solo cubre estaño y hierro. Las tecnologías llegan por la vía de juego desde 6H (el Rey pasa la corona al Gobernador de oficio de la capital) | Bots de la fase 7 |
| Economía y comercio (3B-2) | Andamiaje provisional que queda: `DarRecursos` y `DarSuministro` (administración: montan escenarios sin salir de un lugar). Engancharse, aparcar y soltar caravanas son órdenes del Líder de la columna (desde el 2026-10-27), con la puerta de 2 u y la Facción comprobadas (la administración salta la puerta) | Héroes y columnas; Movimiento_Ejercitos §9-§11 |
| Economía y comercio (3B-2) | Las órdenes de mercado de una plaza conquistada se quedan; el aviso de experiencia de Facción por trueque cumplido no lleva cifra (no está en ningún bloque); el umbral de reputación solo es el bajo (−40). (Los pasos de río se cerraron el 2026-10-27, D7: solo los vados del mapa, Comercio_Caravanas) | Facciones (Doc 2.2.1) |
| Economía y comercio (3A) | Escolta cedida: la escolta destruida de una caravana pierde sus soldados; una escolta sin soldados cuenta como sin escolta. Falta decidir la escolta de la flota traspasada por una conquista (hoy vuelve a sus héroes; `// DUDA:` en `comercio/ruina.rs`) | Militar y combate |
| Militar y combate (4B-2) | Un evento invalidado (`Desercion`, `Caduca*`, `Umbral`) permanece en la cola hasta que pasa su instante y entonces se descarta; no hay borrado activo | Medir con 500 bots (fase 7); si pesa, purga activa o cola con borrado |
| Militar y combate (Entrar con todo) | Con servidores de batalla **toda batalla va a Unity, también bot contra bot**; sin servidores, todo con números. El lanzador (`bronzeage-lanzador`, 2026-11-11) ya las reclama y arranca un proceso por batalla (Batalla_Unity_Ciclo §8.8); falta Conquest como ese proceso, y que un bot cuya batalla no asigne nadie reintente (falla por plazo sin castigo) | Unity (CQ), bots (fase 7) |
| Militar y combate (Entrar con todo) | La batalla de caravana contra bandidos (con algún héroe sano y servidores de batalla): falta del lado de Unity la IA que maneja a los bandidos (el prefijo de sus hechos, `batalla.`, lo decidió el autor el 2026-10-27, D11) | Unity (CQ) |
| Batch militar (4G) | **Lo que `batch militar` no ejercita** (bots mínimos, `crates/batch/src/simmil.rs`): las batallas de Unity (corre sin servidores de batalla), la desconexión y la vuelta al mundo, el recluta de campamento, entrar en pueblos y avanzadas para defenderlos, la guarnición de jugadores de una avanzada, mejorar, reparar o cancelar avanzadas, mejorar recintos, el vasallaje, la intel de la taberna, `UnirseEnCampo` con `Preguntar`, `CederLiderazgo`, `SepararseDelEjercito` y las formaciones en campo. La ciudadanía, la residencia, las alianzas y el nivel de Facción son andamiaje de administración (P9) | Fase 7 (bots) |
| Batch político (5I) | **Lo que `batch politica` no ejercita**: la Gran Fundición (P3), el tributo que no cabe en la capital, las batallas de Unity, la elección de Rey por voto y los gremios (no existen), el veto a un residente, retirar propuestas (`RetirarRelacion`, `RetirarAnexion`, `RetirarFusion`), `RenombrarAsentamiento`, `ResidirEnCampamento`, `DejarResidencia`, `LanzarCaravanaFundacion` y `DesarmarCaravanaFundacion`. **Andamiaje que queda:** el nivel de partida de las Facciones (`FijarNivelFaccion` a 3), la colonia de cada plaza (`crear_ejercito` + `DarCaravanaFundacion`) y colocar a cada héroe dentro de su plaza al nacer (`ColocarHeroe`). **Pruebas del núcleo** con el andamiaje de 5E (`tests/comun::mandaba`, `como_dueno`; `BRONZEAGE_SIN_ANDAMIAJE=1` lo apaga y mide): 179 de 539 pruebas en 20 binarios; la puerta de antes abierta a los neutrales (`comun::acceso`) en 7 binarios (42 usos) | Fase 7 (bots) |
| Batch tecnológico (6H) | **Lo que `batch tecnologia` no ejercita**: las batallas de Unity, una épica cumplida (T1), el estaño y el bronce (T2), las Eras por todos sus logros y la III (42 días), la Gran Fundición y la Maravilla, comprar en una plaza ajena y el título «Mecenas de los Aedas» con épicas cumplidas. **Andamiaje que queda:** el del político, y el oro de los buscadores de alijos al nacer (`DarAlmacenPersonal`, declarado: el de los alijos no paga un recluta, T3) | Fase 7 (bots) |
| Contrato (4H) | Lo que depende de Conquest o de mecánicas que no existen: del héroe, el género y el avatar (`crear_heroe` los ignora; el nombre se guarda desde el 2026-10-27 y la clase, el inventario y el equipo desde el 2026-11-12; el `Heroe` y el `HeroSnapshot` del ticket los llevan por defecto, decisión 4; CQ-001); `nombresDeCompaneros`/`nombresDeDirigentes`, el historial del héroe y `preciosReferencia`. Las órdenes sin héroe usan el de la cuenta: un jugador con varios héroes no existe aún | Conquest (CQ-001, CQ-004), columnas |
| Contrato (4H) | **Recorte de la proyección que queda** (la paridad del 2026-10-27 cerró la escuadra en una avanzada, el almacén de la avanzada, los héroes de campo en el `HEROE` de su cuenta, la memoria de la niebla, las zonas y la red en `ADMIN` y la retirada del informe de inspección caducado): el almacén de un pueblo solo se refresca por minuto en `ASENTAMIENTO`; en `FACCION` llega con el último cambio discreto del pueblo (refrescarlo por minuto pediría recordar por sesión cada pueblo, como la plaza). Los pueblos van completos en cada delta del interior. No es un hueco frente al TypeScript, que no tenía almacén de pueblo | Proyecciones, cliente |
| Aedas itinerantes (6D) | (1) el plan del viaje se fija al salir, con la red de caminos de ese instante: un camino que se abre a mitad del viaje no lo acelera (el TS avanzaba cada tick con las aristas del momento); (2) sin `pasosRio` en las posiciones de las plazas: el A* es el de las caravanas, con los vados del grafo. Decisión del autor (2026-10-25, duda 4 de 6D): dejarlo hasta medir con bots | Fase 7 |

## Dudas abiertas

**Ninguna sin decisión** (2026-10-27): el autor cerró las de 4H, T7, 5H, 6A, la crónica y la Granja inicial. Dos cambiaron (`movilizarEjercito` guarda el interior recordado; el héroe público lleva `faccion_id`) y el resto quedó como está, escrito como regla en `Proyecciones_Y_Autorizacion.md` y `Tecnologia_Aedas.md` («Decisiones del autor del 2026-10-27») y anotado en `Consideraciones/Dudas_Del_Codigo_Decisiones.md`.

**`// DUDA:` que siguen en el código** (`git grep -n "DUDA" -- '*.rs'`, 23 marcas al 2026-10-27, tras cerrar las dudas abiertas y la paridad de la proyección). Ninguna espera decisión: marcan lo que depende de Conquest (valores por defecto del héroe, `proyeccion/batalla.rs`, `proyeccion/propios.rs`, `sesiones/ordenes.rs`), costes que se miden con bots (`nucleo/pertenencias.rs`, `distribuir` en `sesiones/ambitos.rs`) y detalles técnicos anotados: `combate/src/resolucion.rs` (el id 0 como héroe «sin dueño»), `comercio/src/red_caminos.rs` (dos puntos que redondean al mismo entero no son tramo), `comercio/src/ruina.rs` (escolta de la flota traspasada; caravana `EnBatalla`), `proyeccion.rs` (la obra de mapa antes de ser `Pueblo` o `Avanzada`), `proyeccion/ambito.rs` (id de la `VISTA`), `proyeccion/interior.rs` (el trazado en milésimas de unidad local), `proyeccion/propios.rs` (pueblos en `FACCION`; la obra de un pueblo en marcha; lo que `ADMIN` aún no lleva) y `sesiones/ambitos.rs` (lo que una entidad enseña de otra; el héroe de una cuenta con solo héroes de campo; los pueblos completos en cada delta).

## Para la fase 7

Todo lo que se ha ido dejando «para la fase 7» (bots en Rust y admin web, `Consideraciones/Reconstruccion_Definicion.md` §4) en las decisiones del autor y en la documentación, en un solo sitio. **La fase 7 no empieza sin una orden directa del autor.** Cada entrada lleva su origen.

**Calibración con bots reales** (las reglas están hechas; faltan cifras medidas con jugadores que juegan de verdad):

| Qué | Por qué espera a la fase 7 | Origen |
|---|---|---|
| Saqueo de pueblos extractores (el atacante gana siempre: 2.144 saqueos en 30 días) | Defenderlos es parte del juego; se vuelve a mirar con bots | M1, `Calibracion_Sistema4_Decisiones.md`; `Combate.md` §14 |
| Equipo de las tropas de Barracón y Galería de tiro (ninguna escuadra en 30 días) | El bot de hoy no encarga armas a la Armería | M7, `Calibracion_Sistema4_Decisiones.md`; `militar.json` |
| Reclutar gasta la población que pide el ascenso | Es la regla (decisión del jugador); los bots tienen que tenerlo en cuenta | M9; `Heroe_Y_Tropa.md` §14; `militar.json` |
| Nivel 3 en el batch de población (ninguna plaza llega) | Pide Mercados, Barracón y Galería a mano y cupo de Facción | C1, `Calibracion_Sistema4_Decisiones.md`; `poblacion.json` |
| Cifras de la empalizada (madera, piedra, puertas, minutos por celda, upkeep) | Se mantienen hasta medir con bots que compitan por la madera y con asedios; la empalizada temprana (M1) ya se arregló con `LAYOUT_VERSION` 5; falta medir la piedra (nivel 3) y la reparación tras una conquista | Murallas M2, `poblacion.json`; balancear «Murallas»; fila «Murallas» de Paridad |
| Ganado (Corral en el 12-13 % de las plazas) | Se deja y se mide con comercio | P5 del batch de población, `poblacion.json` |
| Reputación concentrada (una Facción a 99,7) | Esperar a bots que incumplan trueques | C1b, `comercio.json`; balancear §32 |
| Salto de la reputación mediana con la economía entera (5,45 → 34,1) | Se investiga con C1b | EE-7, `Calibracion_Sistema4_Decisiones.md`; balancear §32 |
| Reputación que no sube en el batch político (mediana 0) | Con EE-7 y C1b | P6, `politica.json`; `Politica_Tecnologia_Decisiones.md`; balancear §32 |
| Comisión acuñada contra el oro lleno (0,44 % del valor) | Se deja (se pierde); medir con bots con sumideros de oro (taberna, tropas, obras) | C7, `comercio.json`; `Calibracion_Sistema4_Decisiones.md` |
| Sumideros de bienes escasos (el comercio se apaga a los 9-13 días) | Bots con demanda de tropas y obras | C5 (2026-10-19), `Calibracion_Sistema4_Decisiones.md` |
| Ventana del acarreo en la solvencia del ascenso (cuenta el 2,2 % del nominal) | Se medirá con un ascenso al nivel 3 | C2b, `comercio.json`; `Calibracion_Sistema4_Decisiones.md`; fila «Solvencia» de Paridad |
| Peajes de `batch comercio` (22 % de la carga con el cupo nuevo de nivel 2; 28 % con la cantería desde 6H) | Se deja para la fase 7 | Calibración 5I (2026-10-25), `Politica_Tecnologia_Decisiones.md` |
| Gran Fundición inalcanzable en 30 días | Batches de más semanas | P3, `politica.json`; balancear §35b |
| Refundación en solitario lenta (más de un día para el fondo) | Es cosa de los bots | P8, `politica.json` |
| Qué recurso sale cuando la carga no cabe | Abierta para la fase 7 | Cal-8, `Calibracion_Sistema4_Decisiones.md` |
| Calibración de la reputación, cifras de mercenarios (`MERCENARIOS`) y caravanas del Mercado | Dejadas como están hasta medir con bots | `Handoff_Fase6.md` (retirado el 2026-11-23; sigue en git); balancear §32, §40 |
| Cobertura de metales por zonas (gradiente 5 / 25 / 70 % de estaño y oro) y Facciones sin plaza (26 %) | El batch nunca se aleja más de 120 u del campamento ni busca sitio más lejos | `Mecanicas a balancear.md` (territorio) |
| **Tecnología, Q3:** las X de los logros (las del TS; las de las Eras II y III eran placeholder), la velocidad (20 u/min) y la estancia (360 min) de los Aedas itinerantes | Se portaron del TypeScript sin medir. El batch 6H dejó, con las X del TS (60 plazas, 42 días, semillas 42 / 7), la Era II **por plazo el día 35**; Era I: carros de guerra 3,1 / 4,7, arquería palacial 4,6 / 5,6, armamento palacial 5,5 / 5,5, metalurgia del cobre 15,6 / 22,2, cantería 18,7 / 20,2, cría caballar 24,6 / —, escudos ligeros 26,0 / —, aleación del bronce — (sin estaño); de las Eras II y III, casi ninguno | Q3, `Sistema6_Contraste_y_Plan.md` (retirado el 2026-11-23; sigue en git) («Avance de 6H»); `tecnologia.json`; balancear §20 y §42 |
| **T1** Ninguna épica se cumple (el hito llega antes que la épica) | La épica es la vía de quien no puede cumplir el hito; lo medirán los bots | T1, `tecnologia.json` (decisión del 2026-10-26) |
| **T2** No se extrae estaño en este mundo con estos bots (sin aleación del bronce ni bronce) | Medir con bots que comercian el estaño o fundan cerca de él, con las X | T2, `tecnologia.json` (2026-10-26) |
| **T3** Los alijos dan ≈ 4 u de oro y un recluta de campamento cuesta 300 u | Medir con la refundación y los héroes sin plaza de verdad | T3, `tecnologia.json` (2026-10-26) |
| El viaje de los Aedas itinerantes con la red de caminos del momento y los pasos de río | Dejarlo hasta medir con bots | Duda 4 de 6D; fila «Aedas itinerantes (6D)» de Paridad |

**Rendimiento con 500 bots:** la cola con eventos invalidados que no se borran (fila de Paridad «4B-2»), la vista que se reconcilia en cada reparto (≈ 15 ms por orden con 450 vistas: un techo de ≈ 65 órdenes/s; T6 de 4H) y el coste por orden de la forma pública de las Facciones (5H, duda 3). Medidas de referencia en `Handoff_Fase6.md` (retirado el 2026-11-23; sigue en git).

**Bots y lo que los batches no ejercitan:** las filas «Batch militar (4G)», «Batch político (5I)», «Batch tecnológico (6H)» y `batch comercio` de Paridad; los batches militar y de comercio siguen con el andamiaje de ciudadanía y residencia para seguir comparables (P9); el bot cuya batalla de Unity no asigna nadie tiene que reintentar (fila «Entrar con todo» de Paridad); los perfiles de bots que usan las órdenes del sistema 4 (`Sistema4_Contraste_y_Plan.md` (retirado el 2026-11-23; sigue en git)); comprometer el recinto como el TypeScript (`bots/cerebro/gobierno.ts`, `Murallas_Contraste_y_Plan.md` (retirado el 2026-11-23; sigue en git)); la calibración de los cerebros de bot (ritmo, prudencias, margen y «sin plaza»; balancear §36); la lista de bots emergentes y sus reglas (`12_NPC_Fuera_Del_Motor.md` (retirado el 2026-11-23; sigue en git) §15-§16, con la rotación de guarnición del NPC y la política «Presión Fiscal», `Consideraciones/Fase1_Verificacion_B.md` Y5); el batch de territorio (D2 y D3, sin decidir).

**Telemetría, auditoría e informe de carga del servidor (pendiente; anotado el 2026-10-26 por orden del autor, que pidió documentarlo y no acometerlo todavía).** El servicio Rust (`bronzeage-servidor`, `crates/servicio`) no expone nada de esto: solo `GET /salud`, y el núcleo cuenta en memoria `Metricas` (eventos, órdenes aceptadas, rechazadas, sin cambios y duplicadas, rutas calculadas) sin servirlas. El TypeScript (`typescript-final`) tenía tres piezas, que el admin web (7H) necesita para las pruebas de carga del panel:

| Pieza del TS | Qué hacía | Lo que haría falta en Rust |
|---|---|---|
| `src/server/telemetria.ts` | Muestreo cada 10 s (apagado por defecto; `TELEMETRIA_INTERVALO_MS` o `PUT /admin/partidas/:gameId/playtest`): retraso del bucle, memoria, coste del tick y por canal de difusión (bytes, fotos, sockets lentos) en `<partida>.carga.jsonl`, con p50/p95/máx por ventana; no anotaba la partida ociosa | Muestras del actor del núcleo, del reparto de `sesiones` y del proceso, en un jsonl de la carpeta de datos; servidas como `GET /v1/telemetria` (y encenderla por petición) |
| `src/server/auditoria.ts` | Quién pidió qué, desde qué sesión y con qué resultado, también los rechazos (la señal de moderación), en `<partida>.auditoria.jsonl` con poda por edad; `GET /admin/partidas/:gameId/auditoria` con filtros y el recuento por comando de `GET /admin/metricas` | Un registro por orden (cuenta, héroe, tipo de cliente, código de orden, resultado o código de rechazo, coste en µs) junto a la crónica; servido con filtros |
| `src/server/informeDeCarga.ts` (+ `scripts/informe-carga.ts`) | Informe puro de una prueba de carga: agrega muestras y auditoría, compara bytes/min por cliente con el sondeo y dice qué mejora de rendimiento pide cada umbral (`UMBRALES`) | `GET /v1/telemetria/informe` (o el cálculo en el admin web a partir de las muestras) |

Todo, solo para cuentas de administrador (`Authorization: sesion <token>` de una cuenta con la marca `admin`), y fuera del camino caliente del núcleo (bots y cargas de 500 jugadores, ver «Rendimiento con 500 bots» arriba). Las rutas y formatos son una propuesta, sin decidir: se cierran con el frente admin web cuando el autor dé la orden.

## 63. El mundo en 3D: generador, reglas y lo que queda (2026-10-31)

**Estado.** El modo mundo del cliente de jugador es 3D desde BronzeAgeClient 0.65.0 (`docs/Mundo_3D.md` del cliente). Las escalas y la
cámara se decidieron con la mesa de escalas 3D (`Consideraciones/Escalas_Mundo_3D_Definicion.md`, §3, §5 y §7). El autor fijó el orden el
2026-10-30: **primero la cámara y la visión (hecho), después el generador y las reglas de juego**. Esta sección reúne lo que quedó para
entonces.

Lo ya hecho del generador está en `Docs/Mechanics/Generacion_Del_Mundo.md`; aquí queda lo abierto de 63.1 y 63.2.

### 63.1 Generador v2: el relieve, el bosque y los recursos

Lo que el autor vio en la mesa (ventana de la seed 42, mundo `71697908`) y lo que pidió:

- **Bosque.** Hoy es una alfombra continua: el 50 % de la tierra, denso, en una sola mancha que tiene el 99 % del bosque denso. Se quiere
  como el boceto de la mesa: manchas densas y separadas (117 manchas en la ventana, la mayor con el 13 %), y aún menos bosque. En 3D se
  nota más, porque cada árbol se dibuja (copa de 0,3 u).
- **Llano.** Demasiado plano: el 43 % de la tierra baja por debajo de 5°, frente al 11,5 % del boceto. Se quieren colinas suaves en casi
  toda la tierra baja y llanuras de verdad solo en algunas regiones.
- **Montaña.** Gustan los valles que abren los ríos. Hay que quitar las agujas sueltas (un punto llega a sobresalir 142 m de lo que tiene
  a 4 u alrededor), que en 3D se leen como pinchos verticales.
- **Altiplanos.** El boceto los tiene y gustan; el generador no hace ninguno. Mesetas altas con uno o dos accesos, que sirvan de posición
  defensiva (ver 63.2: hoy las reglas los castigarían).
- **Más relieve.** Acercarse al 43 % de laderas cerradas del boceto pide abrir collados en las crestas o subir el tope vertical de
  1.000 m del raster (`ESCALA_TERRENO.metrosVerticalesPorElevacion`), que también limita las cumbres. Hoy, en la cordillera se ve un borde
  recto con dientes que viene del generador.
- **Metales en zonas montañosas** (pendiente desde el análisis del generador). Depende de qué sea «montaña» en el relieve nuevo y de la
  revisión de 63.2.
- **Ríos y vados.** En el mundo, 16 de los 7.360 recursos quedan en bolsas entre ríos sin vado, fuera de la red principal.
- **Receta de partida.** La del boceto está en la ficha de escalas (§3.1): macizo, piedemonte de colinas, llano con lomas, valles
  gaussianos alrededor de los ríos y bosque por manchas.
- Cada cambio rehace el artefacto y su paquete de relieve: hay que volver a pasar las pruebas del núcleo que dependen de la geografía,
  como se hizo con el mundo `71697908`.

### 63.2 Revisión de las reglas del terreno (a fondo)

Decisión del autor (2026-10-30): las reglas del terreno se pensaron con un generador más inmaduro y vistas solo en 2D; hay que
modificarlas para llegar a modos de juego más interesantes y estratégicos. Puntos ya señalados:

- **La clase de terreno sale solo de la altura** (umbrales: agua 375 m, costa 420, colina 545, montaña 600, cima 685). Un altiplano llano por
  encima de 600 m cuesta ×3,5 al andar (`COSTE_MOVIMIENTO` de montaña), y por encima de 685 m no se puede fundar. Habría que contar también
  la pendiente, o separar «alto» de «abrupto».
- **Fundar en alto.** Hoy no se puede fundar en las cimas ni compensa hacerlo en la montaña; con altiplanos, una plaza en alto podría ser
  una elección defensiva con su coste (accesos, abastecimiento).
- **Pendientes.** El coste por pendiente es `1 + min(2; 0,45·pendiente)` y no se pasa de 0,7 (35°, `pendienteMaximaTransitable`). Se
  miden con la exageración de altura (decisión del 2026-10-30): lo que se ve es lo que se anda. Revisar con el relieve nuevo.
- **Bosque y tránsito.** Con bosques en manchas (63.1), revisar qué aportan al juego: cobertura, coste de paso y escondite de bandidos.
- **Rutas del servidor.** Visto al probar el cliente 3D (2026-10-31): desde `camp-0`, un destino en tierra firme a 3 u al oeste y 5 al sur
  se rechaza con «no hay ruta por tierra hasta el destino», mientras al este y al sureste sí hay ruta. El punto que manda el cliente es el
  correcto. Hay que mirar si es la rejilla de navegación o la geografía del mundo nuevo.

### 63.3 Cámara y visión: lo que quedó abierto

- **Encuadre de la caravana grande** (visión 60 u, `VISION.caravanaGrande`). Las demás están decididas: héroe solo 15 u (en pantalla
  15 / 22), con soldados 30 u (30 / 45). El cliente usa hoy, para cualquier otro radio, el radio y 1,5 veces.
- Con la cámara inclinada se ve suelo más allá de la visión. La niebla no enseña de más (el servidor solo manda lo que se ve y el terreno
  es público), pero la pantalla se llena de suelo en niebla; se valorará al revisar las reglas de visión.

### 63.4 Cliente 3D: cabos sueltos

Decisiones provisionales tomadas al construirlo, para revisar (detalle en `BronzeAgeClient/docs/Mundo_3D.md`):

- Las columnas ajenas solo enseñan a sus héroes: su tropa no viaja en la proyección. Si se quiere verla, tiene que mandarla el servidor
  (redactada).
- Caminos (0,2 / 0,35 / 0,55 u) y fronteras van más anchos que en la realidad para que se lean; la zona propia va sin relleno.
- Solo hay árboles en lo explorado.
- Sin medir en una tarjeta gráfica de verdad: la escena va de 0,43 a 0,88 millones de triángulos según el encuadre.
- Móvil y Unity: el prototipo es solo de sobremesa; el paso a Unity (CQ) usa los mismos valores y el mismo paquete de relieve.

## 65. Informes de taberna por niveles (diseño del 2026-10-31)

Diseño: `Docs/Disenos_Por_Implementar/Informes_De_Taberna.md`. Nace del libro de agravios de los bots, que vive entero en el servicio de bots: el motor no guarda relaciones ni rasgos de bots.

Lo que toca al motor:

- Orden `comprar_informe` con tipo y objetivo, que sustituye a `comprar_informe_plaza`.
- Catálogo de tipos en `INTEL`, con nivel de taberna, precio y enfriamiento.
- Informes de plaza separados por tipo, con residentes como cantidad, tecnologías y rutas.
- Recibo firmado en los informes de bots, y aviso al objetivo con el tipo de informe.

## 68. Mercenarios por contrato: huecos tras implementarlos (2026-11-01)

La entrada 48 está en el motor (`Docs/Mechanics/Mercenarios_Por_Contrato.md`). Quedan estos huecos, ninguno bloquea:

- **Visión del objetivo enemigo.** Un mercenario con orden `atacar` (lo cumple la conducta del motor) solo ve del objetivo lo que alcanzan sus ojos (su `VISTA`); el contrato no le enseña dónde está si cae en su niebla. Decidir si la orden debe darle la posición del objetivo.
- **Recursos del anillo de bandidos.** Esos recursos (la madera, la piedra y el trigo del campamento caído desde la tanda 69; antes, oro) solo los cobran los héroes sin plaza (`Nucleo::sin_plaza`, Cal-5). Un temporal contratado por una Facción con plazas deja de cobrarlos y de contar en la demanda del anillo de su campamento mientras dura el contrato. Decidir si un temporal sigue contando como sin plaza.
- **Sucesión en `militar`.** `Columna::separarse` elige al sucesor por antigüedad sin mirar la marca, así que un mercenario podría quedar al mando de una formación aunque haya alguien sin marca. La sucesión del núcleo (`sucesor_automatico`) ya prefiere a los ciudadanos sin marca.
- **Auditoría.** `auditoria.rs` no comprueba las invariantes de los contratos (`Mercenarios_Por_Contrato.md` §16).
- **Orden `atacar` inicial.** En el trabajo «Atacar un objetivo», si el mercenario no ataca en 24 h su orden caduca y se le vuelve a dar, con un `mercenarios.orden_caducada` cada vez.

## 69. Marcas de Facción en el mapa

Pedida por el autor el 2026-10-29 desde el cliente de jugador. Puntos en el mapa que solo ve la propia Facción: puntos de reunión, de interés, de peligro u objetivos.

- **Quién las pone y las quita:** el Rey, el Embajador, los Generales y los Gobernadores de la Facción.
- **Tope:** 5 marcas vivas por Facción, entre todos.
- **Tipos:** reunión, interés, peligro y objetivo. Llevan un texto corto opcional.
- **Duración:** no caducan; se quitan a mano.
- **Quién las ve:** todos los ciudadanos de la Facción (ámbito `FACCION`); nadie de fuera.
- **Pendiente de decidir al implementar:** si cualquiera de esos cargos puede quitar la marca de otro y si el tope cuenta por Facción o por cargo (el autor dijo «un número limitado de marcas (5)»; se lee por Facción).
- **Toca:** una orden para poner y otra para quitar, la entidad en la proyección de la Facción y el panel y la capa del mapa en BronzeAgeClient.

## 75. Estandartes y aspecto de las escuadras (D20, 2026-11-12)

El autor quiere estandartes como objetos que solo cambian el aspecto, sin ninguna cifra (2026-11-11, 22:32), y un aspecto propio de cada escuadra (vacío para el de serie, 22:16). Tienen rareza, para el botín, pero no tier de combate, y cada estandarte se diseña con su arte. Hoy (D20) solo existen los dos campos del contrato que va a Conquest, `SquadSnapshot.estandarte` (13) y `aspecto` (14), que viajan vacíos: el motor no tiene el tipo de objeto `estandarte` en `OBJETOS`, ni sitio en la escuadra (`Escuadron`), ni orden para ponerlo, ni ninguna fuente que lo dé. Se hace cuando haya un estandarte en el catálogo y su arte.

## 76. La clase y los objetos del héroe en los bots y la administración (D21, 2026-11-12)

Desde el 2026-11-12 `crear_heroe` rechaza un héroe sin clase o con una que no está en `CLASES_HEROE` (`heroe.clase_desconocida`). Se les avisa al pasar a `main`:

- **BotsBrain** tiene que mandar la clase al crear cada héroe y repartirla entre sus héroes. Sin equiparse ni comprar, sus héroes van a las batallas de Unity con el equipo de inicio de su clase; las órdenes de la Armería y del equipo son las de cualquier jugador (`Docs/Mechanics/Heroe_Y_Tropa.md` §4.5 y §4.6). Sus héroes nacen con 14 de Liderazgo, no con 100, y lo leen de su observación.
- **AdminClient**: crear héroes con clase, ver la clase, la mochila, el almacén de objetos y el equipo de un héroe en su ficha (`ADMIN` los lleva) y, si se quiere, darle objetos para probar, que hoy no tiene orden de administración.
- **La forja en cualquier plaza (2026-11-12)**, para los dos (`Docs/Mechanics/Heroe_Y_Tropa.md` §4.6 y `Mercenarios_Por_Contrato.md` §5.1):
  - **BotsBrain**: sus héroes forjan en cualquier plaza con la Armería activa cuya forja esté abierta a su grupo (la de su Facción, siempre) y pagan en monedas el impuesto de `OBJETOS.forja` con el recargo de su grupo (sin monedas, `heroe.sin_monedas`); fuera de su residencia los materiales salen del carro de la columna con la que entraron (`forja.sin_materiales` si no los trae), y los tiers III a V esperan a su Era (`forja.era_cerrada`). Lo que necesitan lo leen de la plaza donde están dentro (`forja` y `metales_armeria`) y, desde fuera, de `armeria_activa`. Sus Tesoreros y Gobernadores, residentes y dentro, pueden abrir o cerrar la forja de su plaza a aliados, neutrales y enemigos y fijarles el recargo con `configurar_forja` (200); de partida está cerrada a los tres con +100 %, y una conquista la devuelve a eso. Pagar contratos de mercenarios con el fondo de la plaza (`pagar_con = fondoPlaza`) no les toca: las Facciones de bots no contratan (`mercenario.faccion_de_bots`).
  - **AdminClient**: `ADMIN` lleva en cada plaza `armeria_activa`, `forja` (la apertura y el recargo de cada grupo de fuera y el fondo de monedas) y `metales_armeria`; el hecho `asentamiento.forja_configurada` y el `impuesto` de `heroe.objeto_forjado`. Mostrarlos en la ficha de la plaza. No hay orden de administración para poner monedas en el fondo.

## 78. Campo de batalla del lugar (diseño del 2026-11-22)

Diseño: `Docs/Design/Campo_De_Batalla_Del_Lugar.md` del repositorio de Conquest. Casi todo es de Conquest. El ticket lleva solo lo que la batalla necesita (decisión del autor, 2026-11-23): nadie descarga el artefacto para la batalla.

**En el motor desde el 2026-11-26** (contrato 0.34.0, núcleo 0.62.0, BAN70; `crates/nucleo/src/nucleo/lugar.rs`, `crates/mundo/src/fino.rs`), tras revisar con el autor dato a dato qué se deduce de otros (2026-11-26):

- **Va:** el recorte (alturas cada 0,5 u con el agua en 2 bits: tierra, lago o mar; bosque, humedad y fertilidad por celda de 4 u; ríos con sus vados y anchos), el `centro` apartado del agua y de un río sin vado, y la procedencia de cada bando (guardada al abrir la batalla, a 2 u hacia atrás sobre su plan).
- **No va, porque se deduce:** `punto` (el defensor quieto lleva su posición en su procedencia), la clase de terreno (es la altura por los umbrales del mundo) y `solitarios` en la caravana. El tamaño sale de lo que trae cada bando: grande con 6 héroes o más en un bando, o con un defensor sin héroes y una caravana de 5 carros o más. El motor lo usa para saber cuánto recortar, y Conquest, con la misma regla, para el campo.
- **El mar no se deduce de la altura:** en el mundo de prueba, el 37 % de las muestras de lago están por debajo del nivel del mar.
- **Falta:** los caminos (van vacíos, como en la mesa) y los asedios (`centro` y el mismo recorte en `SettlementBattleSnapshot`).

La regla vigente (tamaño, tierra firme, ríos sin vado) está en [`Batalla_Unity_Ciclo.md`](Mechanics/Batalla_Unity_Ciclo.md) §3.4.

Unos 8 KB el recorte de la pequeña y 11 KB la grande. Sin paquete de relieve, el ticket va sin recorte. `cargo run -p nucleo --example ticket_del_lugar -- <x> <y> [grande]` saca el recorte en el JSON de la mesa para cargarlo allí.

## 81. El cerco y la guerra entre Facciones

**El cerco está en el motor** (2026-12-22; canon: Doc 5.6; reglas: `Mechanics/Cerco.md`). Es la única forma de asediar una ciudad. Sustituye a la «conquista programada» que el autor propuso el 2026-11-28 (en git, `ab92b00b`). **Pide partida nueva.**

De aquella propuesta quedan aquí, sin cerrar, las dos piezas que el cerco no toca:

- **Ciudades fundables de 1 a 10.** El nivel de Facción daría tantas ciudades fundables como su número (hoy `CAP_FUNDACION_POR_NIVEL` es `[1,2,3,3,4,5,5,6,6,7]`), con los cupos de nivel 2 a 5 (`CUPO_NIVEL_ASENTAMIENTO`) recalibrados. Conquistar no tiene límite fijo ni da miembros o capacidad de fundación, y perder ciudades no quita plazas de miembro (establecido por el autor). El máximo de miembros por nivel ya está hecho (2026-12-02). Falta decidir cómo cuenta la capacidad de fundación al perder, transferir o recuperar una ciudad.
- **Arrasar pueblos, aldeas y avanzadas.** Hoy un pueblo o una aldea solo se saquean y la ciudadela queda en ruinas sin destruirse (`Combate.md` §7.3 y §7.4). La propuesta deja arrasarlos en la guerra abierta; las ciudades se arrasan solo con un cerco (decisión del autor del 2026-12-23, que cambia la de entonces; entrada 98).

Del cerco, lo que queda fuera del motor:

- **Contrato que hay que consumir.** Quitado `asentamiento_id` del objetivo de `atacar`. Órdenes 276 a 286 (`plantar_cerco`, `levantar_cerco`, `entrar_en_cerco`, `salir_de_cerco`, `guarnecer_cerco`, `retirar_de_cerco`, `depositar_en_cerco`, `fijar_hora_de_asalto`, `elegir_fin_de_cerco`, `reparar_brecha`, `ampliar_almacen_de_cerco`), el repostaje en el campamento y `atacar` con `cerco_id` (salida); la entidad `Cerco`; `hora_de_asalto` y `hora_de_asalto_nueva`; `Asentamiento.brechas` y `descanso_de_asalto`; la ubicación del héroe en un cerco; los hechos `cerco.*` y los rechazos `cerco.*` (`07_Catalogo_de_Rechazos.md`).
- **Cliente de jugador (TypeScript).** Plantar y levantar (con la confirmación de guerra), el campamento en el mapa y por dentro (almacén con su tope y sus ampliaciones, guarnición, víveres, consumo), la hora de asalto de la Facción y su cambio pendiente, el turno y la cita, las brechas y su reparación, el descanso, la elección de fin (con su plazo, el tributo y lo que daría cada uno, `opciones_de_fin`) y los textos de los rechazos y los hechos. Quitar el «Atacar» a una ciudad.
- **Batallas del navegador.** El asalto se juega como un campo llano: falta dibujar la ciudad, la muralla con sus brechas, la puerta abierta y el mapa del Interior.
- **Conquest.** El asalto y la salida contra el campamento (`Coordinacion/Trabajo_En_Conquest.md` §1, punto 13).
- **BotsBrain.** Hoy asedia con `atacar` contra una plaza, que ya no existe: tiene que plantar cercos (con carros que traigan su coste), alimentarlos (y ampliar su almacén), presentarse al asalto, elegir el fin, fijar su hora de asalto, salir contra los cercos que sufra y reparar brechas.
- **AdminClient.** Ver los cercos, la hora de asalto de cada Facción y las brechas; la orden de administración `abrir_asalto` abre un asalto sin esperar la cita.
- **Batch militar.** Comprobar que sus bots asedian por cerco y calibrar las cifras de `CERCO`.

## 82. Séquito: lo que queda fuera del motor

El motor del Séquito se implementó entero el 2026-12-02 (canon: Doc 7.8; reglas: `Mechanics/Mercenarios_Por_Contrato.md` §3.4 a §3.7, §6.7, §8.4 y §8.5, `Diplomacia_Facciones.md` y `Combate.md` §3.1). Queda en otros frentes:

- **Conducta del mercenario.** Hecha en el motor el 2026-12-03 (entrada 85, `Mechanics/Mercenarios_Por_Contrato.md` §6.8): el motor cumple las órdenes del comandante, vuelve al campamento y se recupera. Ya no hay «cerebro de bots» de mercenarios.
- **Conquest.** Cada mercenario es un héroe bot completo en la batalla. El jugador le da objetivos, no controla su cuerpo ni sus tropas: Seguir, Mantener posición, Atacar, Proteger y Reagruparse, a uno, a varios o a todo el Séquito. Si el comandante cae o se desconecta, la IA sigue hasta el final. El ticket ya dice el comandante de cada mercenario (`comandante_id`) y lleva al bando con humanos en el orden de entrada: la cola de Conquest ha de coger los primeros.
- **Interfaces.** La pantalla del Séquito (Mando, plazas, integrantes, origen, lealtad, equipo, tropas, vencimiento, renovación, propuestas) y la de permanentes de la Facción (límite, pool, propuestas, asignaciones), en el cliente y en Unity.

**Fuera de ese desarrollo** (decisión del autor, 2026-12-02): temporadas, compañías independientes, mercenarios humanos, varios contratos a la vez, subcontratar, salarios diarios, inventario colectivo, especializaciones de Mando, prestar escuadras al mercenario, y el cerco (entrada 81), incluido su reparto de plazas de asedio, que partirá del orden de entrada en batalla.

**Riesgos anotados, sin medir:**

- **Campo abierto de un humano por bando.** Con tope de 5 y prioridad humana, dos comandantes completos que se cruzan juegan 1 humano y 4 bots contra lo mismo.
- **El Liderazgo no se toca.** El Séquito multiplica por cinco la tropa que mueve un jugador; el único freno es la tarifa. A medir con el batch.
- **Defensa mientras se duerme.** Los destacados siguen con el comandante desconectado; lo frena el cupo de guarnición.
- **Escala.** Una Facción de 100 jugadores llega a 400 personales y 50 permanentes, y cada mercenario es un héroe que el motor mueve. No está medido cuánto cuesta.
- **Oferta de mercenarios.** El motor ofrece 3 por campamento más 1 por jugador humano nacido en él (tope 100); no está medido si basta.
- **El descuento de lealtad** se aplica sobre la tarifa en oro entero, hacia arriba: en un mercenario barato no se nota. A calibrar.

## 85. Mercenarios del motor: lo que queda fuera (2026-12-03)

Los mercenarios los crea y mueve el motor (`Mechanics/Mercenarios_Por_Contrato.md`, entrada 85; Doc 7). Ninguna cuenta se ofrece como mercenario y el proceso de bots mercenarios desaparece. Queda fuera del motor:

- **Cliente y Unity.** Quitar del cliente cualquier pantalla o llamada de ofrecerse o retirar la oferta, la mochila, el almacén y la paga del mercenario, y los rangos 4 y 5 de objetos; mostrar la consigna del comandante (`Heroe.consigna`), la elección de pieza al acabar el contrato (`Heroe.elecciones_pieza`) y los premios de tropa.
- **Conquest.** Igual que en la sección «82»: órdenes tácticas al Séquito en la batalla.

## 86. Comida y logística v2.1: lo que queda fuera del motor (2026-12-05)

El motor ya lo tiene todo (`Mechanics/Economia_Construccion.md` §9.2, `Comercio_Caravanas.md` §12, `Movimiento_Ejercitos.md` §6): la comida ÷10, las políticas alimentarias con su enfriamiento, los estados alimentarios, la nutrición con sus efectos en talleres y recaudación, la mortalidad y la recuperación a 40, los víveres de campaña ÷10, el acarreo por volumen o tiempo y la retirada del Sacerdote. Queda:

- **Cliente de jugador (TypeScript).** El selector de políticas alimentarias (la orden `elegir_politica_alimentaria`, 233, con su enfriamiento y el rechazo `economia.politica_alimentaria_en_enfriamiento`), la barra de nutrición con su estado y su tramo, y el panel de comida; las tendencias por alimento y la autonomía estimada (sin ingresos y con el balance local); y pintar los campos 65 a 76 de `Asentamiento`. Quitar el Sacerdote de todo lo que lo nombre.
- **Contrato.** `consumptionTotal` y `satietyMultiplier` del diseño no están en `Asentamiento`: hoy el cliente tiene `comida_poblacion`, `necesidad_poblacion` y `saciedad` (59 a 63), y decide si le bastan o si se piden.
- **BotsBrain y AdminClient.** Sin el cargo de Sacerdote (ni su Racionamiento ni su Culto a la Fertilidad).
- **Conquest.** Si lee los cargos de la plaza, el campo `sacerdote_id` ya no existe (reservado en `Cargos`).
- **Auditoría de precios base y de los requisitos de ascenso** (incluidos los 1000 de cada bien de lujo del nivel 5): evaluar con la comida ÷10 y proponer aparte si hay desbalance; no se cambió nada en esta tanda.

## 88. Umbral por plaza de cada tecnología (punto 2 del playtest del 2026-12-07)

El umbral por plaza de las tecnologías (hoy `porPlaza × N` con todas las plazas vivas, bots incluidos) pasará a ser distinto para cada tecnología: está diseñado en la entrada 100. Lo demás del playtest se implementó en el motor y en el cliente el 2026-12-07 (entrada 87, borrada); fuera del motor solo queda que BotsBrain y el AdminClient sepan que renombrar una plaza o un pueblo es del Gobernador (`renombrar_asentamiento`, `renombrar_pueblo`).

## 90. Comercio y caravanas: lo que queda fuera del motor (2026-12-11)

El motor ya lo tiene todo (`Mechanics/Comercio_Caravanas.md` §5.3b, §5.6, §5.8.8, §5.8.10, §8 y §10; `Mechanics/Diplomacia_Facciones.md` §5.10): órdenes de mercado que **apartan** lo que prometen en el espacio de comercio del Mercado, una activa por recurso y sentido y el estado `cancelada`; carros libres (quitar, asignar, destruir) y disolver caravanas vacías; `PrepararCaravana` solo a plazas de la misma Facción; el acuerdo comercial entre Facciones; encargos y toma a distancia contra las órdenes reales, con revalidación al llegar y cancelación con vuelta. El cliente de jugador (TypeScript) está hecho aparte. **Pide partida nueva** (foto `BAN77`; las anteriores no se leen). Queda:

- **Conquest.** Las órdenes ahora apartan y hay una por recurso y sentido (`orden.repetida`, `orden.sin_oro`, `orden.sin_espacio`, `orden.recurso_oro`, `orden.precio_no_positivo`; estado `ORDEN_CANCELADA`; `OrdenMercado.apartado`; `Asentamiento.espacio_comercio_usado` y `_total`, 80 y 81, y desde el contrato 0.56.0 `espacio_comercio_oro_usado`, 83: dos espacios espejo, mercancía y oro); `PrepararCaravana` solo a la misma Facción (`caravana.destino_de_otra_faccion`); tomar a distancia con acuerdo comercial (ya no con el informe de órdenes, que queda solo para ver); el acuerdo comercial (`proponer_acuerdo_comercial` y `romper_acuerdo_comercial`, órdenes 244 y 245; `Faccion.acuerdos_comerciales`, 28; `RELACION_COMERCIO` en la propuesta; los hechos `diplomacia.acuerdo_roto` y `comercio.encargo_cancelado`) y los carros libres (`Asentamiento.carros_libres`, 82; órdenes 240 a 243) en sus interfaces.
- **BotsBrain.** Lo mismo en las decisiones de los bots: no repetir una orden del mismo recurso y sentido, contar con que lo apartado no está en el almacén, no mandar caravanas simples a plazas ajenas ni encargos a plazas sin acuerdo u orden que sirva, y firmar acuerdos comerciales.
- **AdminClient.** Mostrar el espacio de comercio, los carros libres, los acuerdos comerciales y el estado `cancelada`, y las seis órdenes nuevas.

## 91. Botín, alijos, misiones editables, volver a la base y mejoras en cola: lo que queda fuera del motor (2026-12-11)

El motor ya lo tiene todo: el botín de los bandidos (monedas siempre; recursos y objetos solo en las 8 primeras destrucciones de la ventana de 24 h; el anillo de mercenarios paga las monedas también a quien tiene plaza; planos por tier), los alijos de 1 de trigo convertidos en 100 monedas, el radio de los campamentos de bandidos a 1,29, los víveres ×2 en marcha, H1 con 25 de milicia de lanceros, las misiones únicas editables (`fijar_misiones_unicas`, `GET /v1/admin/misiones/unicas`), «volver a la base» (`volver_a_base`) y las mejoras de edificio en la cola de construcciones (`Mechanics/Combate.md` §7.2, `Generacion_Del_Mundo.md` §12 y §13, `Objetos_Del_Heroe.md` §3.7, `Movimiento_Ejercitos.md` §6.3, `Misiones.md` §6.1, `Presencia_Y_Convocatoria.md` §4.4, `Economia_Construccion.md` §6.4 y §7). Pide **partida nueva** (foto `BAN78`: no hay migración). Queda fuera:

- **AdminClient.** Una pantalla para leer (`GET /v1/admin/misiones/unicas`) y fijar (`fijar_misiones_unicas`) las misiones únicas: editar el contenido de las existentes, crear nuevas con `titulo` y `texto` opcionales, y no poder borrar ni cambiar de dueño (rechazos `mision.unicas_invalidas`, `mision.unicas_falta`, `mision.unicas_cambia_de_dueno`).
- **Conquest.** El botón de volver a la base en la barra de los víveres, con confirmación (`volver_a_base`; el instante desde el que se puede, `Heroe.volver_a_base_desde_ms`; rechazos `heroe.volver_base_enfriamiento` y `heroe.volver_base_perseguido`); la cola de construcciones con las mejoras dentro (`Edificio.mejora_en_cola`, el nivel objetivo, con su prioridad; mover y quitar como un edificio, y el rechazo `obra.sin_cuadrilla` ya no existe); los alijos de monedas (`Alijo.monedas` y `AlijoAbierto.monedas`, con `recurso` vacío); las recompensas de objeto y de tropa de las misiones y el `titulo` y el `texto` opcionales de `Mision`; y el radio de los campamentos de bandidos (1,29 en `TAMANOS_MAPA`).
- **BotsBrain.** Las mejoras de edificio ya no arrancan al momento: entran en la cola y esperan cuadrilla (las manuales con la banda 900, las automáticas con la 500); el consumo de víveres en marcha es el doble (y la parada, el mismo); y el botín de bandidos cambia (monedas siempre, el resto solo en las 8 primeras de la ventana).
- **Cliente web.** Hecho aparte.
- **Aviso de código.** `crates/batch/src/simmil/tec.rs` (~485) usa `activo() && mejora.is_none()` como «sin mejora» y no ve `mejora_en_cola`: una mejora en cola cuenta como «sin mejora» en la simulación.

## 93. Grupos, amigos y chat: lo que queda fuera del motor (2026-12-16)

El motor ya lo tiene todo (`Mechanics/Grupos_Y_Chat.md`, contrato 0.76.0, foto `BAN90`): el grupo de hasta 5 héroes, amigos y bloqueados, y la centralita del chat. Queda fuera del motor:

- **Cliente de jugador (TypeScript).** El chat (una pestaña por canal y los privados; los últimos 100 mensajes por canal en el `localStorage`, que se borran al cerrar sesión y al entrar con otra cuenta; clic en un nombre para privado, invitar, pedir entrar, pedir amistad o bloquear; Mayús+clic para la tarjeta), los paneles del grupo, de amigos y de bloqueados, y tolerar `Revocado` y `Foto` del ámbito `VISTA` al entrar o salir de un grupo y los rechazos nuevos.
- **Conquest.** Lo mismo, cuando toque.
- **AdminClient.** Ver los grupos en `ADMIN` (y lo social, si se quiere). El chat no: no se guarda.
- **BotsBrain.** Nada (los bots quedan fuera de todo esto), salvo regenerar el contrato.
- **Moderación** (capa aparte, por decidir y pendiente): denunciar (solo podría llevar lo que el denunciante tiene en pantalla, porque nada se guarda), silenciar o expulsar una cuenta desde la administración y un filtro de palabras.

## 95. Redundancia de servidores de batalla (2026-12-20)

Diseño cerrado con el autor, sin implementar: [`Disenos_Por_Implementar/Redundancia_De_Batallas.md`](Disenos_Por_Implementar/Redundancia_De_Batallas.md). Varios servidores de batalla a la vez: si cae uno, sus batallas pasan a otro desde el principio; si caen todos, la partida se guarda y se cierra de forma ordenada.

## 98. El cerco, segunda parte (2026-12-23)

Diseño cerrado con el autor, sin implementar: [`Disenos_Por_Implementar/Cerco_Arrasar_Y_Tablon.md`](Disenos_Por_Implementar/Cerco_Arrasar_Y_Tablon.md). Arrasar sustituye a saquear, quien pierde su ciudad tiene 7 días para reconquistarla con ventaja, la espera del turno suma sin tope, el campamento tiene tablón de encargos y clasificación, y atacar a un jugador neutral deja de declarar la guerra. Es la primera tanda del rediseño del 2026-12-23. **Pide partida nueva.**

## 99. Fronteras según el terreno y visión desde lo construido (2026-12-23)

Diseño cerrado con el autor, sin implementar: [`Disenos_Por_Implementar/Fronteras_Y_Vision.md`](Disenos_Por_Implementar/Fronteras_Y_Vision.md). La tierra es de quien mejor llega por el terreno, las ciudades de una Facción se la reparten, las avanzadas muerden tierra ajena sin guerra, los pueblos y aldeas sujetan la suya, y la visión sale de lo construido en vez de toda la zona. **Pide partida nueva.** Paridad pendiente: `zona.avanzada_rival`.

## 100. Umbrales de tecnología por ciudad activa (2026-12-23)

Diseño cerrado con el autor, sin implementar: [`Disenos_Por_Implementar/Umbrales_De_Tecnologia.md`](Disenos_Por_Implementar/Umbrales_De_Tecnologia.md). Cuentan solo las ciudades con alguien conectado en los últimos 7 días, la cifra se fija al empezar cada Era y desde ahí solo baja, y los logros «a la vez» piden una de cada cuatro. Trae las cifras de las 37 y resuelve el umbral de la entrada 88. **Pide partida nueva.**

## 101. Ciudad abandonada y relevo de cargos (2026-12-23)

Diseño cerrado con el autor, sin implementar: [`Disenos_Por_Implementar/Ciudad_Abandonada_Y_Relevo.md`](Disenos_Por_Implementar/Ciudad_Abandonada_Y_Relevo.md). A los 5 días sin conectarse, el Gobernador pierde el cargo; a los 10 sin nadie de la Facción, la ciudad pierde un nivel al día hasta quedar en ruinas; y una tomada por los rebeldes cae a los 7. **Pide partida nueva.**

## 102. Rangos de Facción y puerta abierta (2026-12-23)

Diseño cerrado con el autor, sin implementar: [`Disenos_Por_Implementar/Rangos_Y_Puerta_Abierta.md`](Disenos_Por_Implementar/Rangos_Y_Puerta_Abierta.md). El Recluta vive, trabaja y pelea, pero no saca recursos del almacén ni empieza una guerra, y lo es hasta que un cargo lo asciende. Con eso, una Facción puede dejar la puerta abierta. **Pide partida nueva.**

## 103. Encargos, Participación y crónica (2026-12-23)

Diseño cerrado con el autor, sin implementar: [`Disenos_Por_Implementar/Encargos_Y_Participacion.md`](Disenos_Por_Implementar/Encargos_Y_Participacion.md). Quien tiene un cargo cuelga encargos concretos en el tablón cuando los necesita, y sustituyen a las misiones recurrentes. La guarnición da Participación y la crónica destaca a quien más aporta. Recoge la idea 52, «misiones que un humano coloca para otros humanos». **Pide partida nueva.**

## 104. Experiencia por rival y medallas de tiempo (2026-12-23)

Diseño cerrado con el autor, sin implementar: [`Disenos_Por_Implementar/Experiencia_Y_Medallas.md`](Disenos_Por_Implementar/Experiencia_Y_Medallas.md). Ganar a bandidos da de 3 a 12 según su nivel, ganar a jugadores 12 y perder 1. La medalla de héroe da más experiencia de batalla durante dos horas. **Pide partida nueva.**

## 105. Decisiones permanentes de la ciudad (2026-12-23)

Diseño cerrado con el autor, sin implementar: [`Disenos_Por_Implementar/Decisiones_De_La_Ciudad.md`](Disenos_Por_Implementar/Decisiones_De_La_Ciudad.md). El Gobernador elige una al llegar a cada nivel, y cada opción da algo fuerte y cobra algo que también duele. **Pide partida nueva.**

## 106. Pagar una orden con lo que la ciudad busca (2026-12-23)

Diseño cerrado con el autor, sin implementar: [`Disenos_Por_Implementar/Pagar_Con_Ordenes.md`](Disenos_Por_Implementar/Pagar_Con_Ordenes.md). El precio de cada orden pone la equivalencia en oro y no se mueve oro. Las órdenes duran tres días, hay órdenes «a cambio» para una ciudad sin oro, y el trueque se quita. **Pide partida nueva.**

## 107. Tutorial con dos caminos y tablón del campamento (2026-12-23)

Diseño cerrado con el autor, sin implementar: [`Disenos_Por_Implementar/Tutorial_Elige_Casa.md`](Disenos_Por_Implementar/Tutorial_Elige_Casa.md). Seis capítulos cortos; en el tercero se elige entre unirse a una Facción y fundar la propia. El campamento enseña las Facciones que buscan gente. **Pide partida nueva.**

# Encargo: fronteras según el terreno y visión desde lo construido, en el motor

Manda `Docs/Disenos_Por_Implementar/Fronteras_Y_Vision.md` (cerrado por Víctor). Este encargo dice cómo se reparte y qué se ha decidido por debajo. Si algo de aquí contradice al diseño, manda el diseño y me lo dices.

**Objetivo de Víctor:** que el mapa enseñe quién domina cada sitio; que la línea siga ríos y sierras; que avance y retroceda con lo que cada uno construye; que las provincias de una misma Facción se distingan; y que vigilar la tierra dependa de lo que construyes.

**Está hecho cuando** las doce pruebas del §9 del diseño existen con nombre propio y pasan, la suite entera pasa y no queda nada de la regla de los discos.

**Fuera de este PR:** cliente, Conquest, BotsBrain, la «ciudad abandonada 10 días» (entrada 101, no existe en el motor; la ciudad **tomada** sí existe y entra), y cualquier otra cosa del rediseño. Pide partida nueva: no hay migración de fotos.

## 1. Cómo se trabaja

- Orquestador: la sesión del PC. Reparte, integra, sube versiones, pasa lint y suite. Subagentes: `model: "sonnet"` (comprobado que es Sonnet 5.6), esfuerzo **medio**, uno por línea, cada uno en su worktree de `C:\Users\VRINO\Desarrollo\fronteras\<línea>` y su rama local `fronteras/<línea>`. Cierra a cada agente cuando entregue.
- Rama integrada: la asignada a la sesión del PC. Súbela al acabar cada ola y avisa con un mensaje corto; yo reviso desde la nube mientras seguís. **No esperes mi visto bueno para pasar a la ola siguiente**, salvo que te lo diga.
- Este fichero y `fronteras-material/` se leen con `git show origin/claude/project-thread-nwl3wo:<ruta>` o con un worktree de solo lectura. **No entran en la rama integrada.**
- Reglas de cada agente:
  - Lee `CLAUDE.md`, `.claude/skills/ponytail/SKILL.md` (full) y `Docs/Coordinacion/09_Lint_Propio.md`. El cambio más pequeño que resuelve entera su línea.
  - Ni un comentario nuevo salvo `// shortcut: <límite>, <cuándo mejorarlo>`. Ni `#[allow]`, ni `todo!()`, ni funciones «por si acaso».
  - Lo que su cambio deja sin uso se borra en el mismo commit. Lo muerto ajeno se señala.
  - Reglas en enteros: nada de coma flotante, reloj propio ni `HashMap` cuyo orden importe. Las cifras salen de los bloques de parámetros.
  - Cada regla nueva lleva una prueba que falla si se rompe (compruébalo rompiéndola). Al adaptar una prueba vieja, conserva lo que vigilaba: no aflojes un `assert` para que pase, y no borres una prueba sin decir por qué en el informe.
  - Solo toca los ficheros de su línea. Si necesita otro, lo dice.
  - No sube versiones, no toca `Cargo.lock` (salvo que quite una dependencia), `lint-base.json` ni la prosa de `Docs/` (sí los bloques `<!-- parametros -->` que su línea nombre).
  - Solo `cargo test -p <crate>` con filtro. La suite la pasa el orquestador. El mundo acordado tiene que estar en su copia: sin él las pruebas del mundo real se omiten en silencio.
  - Un fallo que se repite se busca hasta la causa; tras tres intentos, al informe.
  - Informe: qué hizo por fichero, pruebas nuevas y resultado literal, qué borró, pruebas viejas cambiadas y por qué, decisiones que tomó sin estar escritas, firmas públicas nuevas, commit.

## 2. Decisiones técnicas (ya tomadas)

### 2.1 La celda y el terreno
- La tierra se reparte en celdas de **1 u**. Celda de un punto: `div_euclid(1000)` en cada eje.
- **Fricción** por celda, `u16` en centésimas, tope 65534, 65535 = agua: `coste³ + 1,2 × bosque + 30 si la pisa un río`, mínimo 1,00. `coste` (milésimas), `bosque` (0-255) y agua salen de las capas del mundo, que van a 4 u: se interpolan en bilineal al centro de la celda con pesos enteros (los desplazamientos son octavos de celda); agua si la interpolación pasa de la mitad. Donde `coste` es 0 (no transitable) se usa el de la celda con coste más cercana. Ríos: trazo de cada tramo con grosor de dos celdas en diagonal, como `fronteras-material/reglas.js` y el prototipo, para que no se cuele nadie por la esquina. Todos los ríos suman 30, navegables o no.
- Se calcula una vez al cargar el mundo, en `Geografia` (unos 5,3 M de celdas, ~11 MB, compartida por `Arc` entre el hilo principal y los repartidores).
- Sin mundo cargado (`mundo: None` en algunas pruebas): llanura uniforme de coste 1 sin agua.

### 2.2 El campo de un sitio
- Dijkstra desde la celda del sitio, 8 vecinos, paso `(a+b)×12` en recto y `(a+b)×17` en diagonal, enteros. Desempate por (coste, y, x). El agua no se pasa.
- Se corta al asentar `⌊π·r²⌋+1` celdas. Para una ciudad, `r` = el techo del nivel 5 (90 u), así no se rehace al crecer; para una construcción, su empuje.
- **Alcance** con radio `r` = coste de la celda número `⌊π·r²⌋` en orden (la última si no hay tantas; mínimo 1). **Proporción** = coste/alcance; se comparan en cruz con `u64`/`u128`, sin dividir.
- El campo solo depende del terreno, el sitio y `r`: vive en un `Arc` fuera de la foto y se suelta cuando desaparece la pieza.

### 2.3 El reparto (función pura de lo que hay en pie)
Piezas de una plaza: la ciudad y cada pueblo, aldea y avanzada (también marcados, en obra o en ruinas). Cada una: celda, Facción, plaza, radio que guarda (15 o 4), y si funciona, su campo y su alcance.
1. En cada celda gana la proporción más baja de todas las piezas que funcionan y llegan (≤ 1): esa es la Facción. Empate entre Facciones: la de número menor.
2. Provincia: entre las **ciudades** de esa Facción que llegan a la celda (≤ 1), la de proporción más baja. Si no llega ninguna, la plaza de la construcción que ganó la celda. Empate: la plaza de posición (y, x) menor, nunca por id.
3. Sitios guardados, por encima de lo anterior: primero las 15 u de cada ciudad; fuera de ellas, las 4 u de cada construcción; donde se pisan dos, la más cercana, y a igual distancia la de posición menor. Esto resuelve una contradicción del diseño (§2.1 «el más cercano» frente a §5 «una ciudad nunca pierde sus 15 u») a favor del §5.
4. El agua no es de nadie.
5. Tierra suelta: un trozo (4 vecinos) de la tierra de una Facción sin ninguna pieza suya dentro no es de nadie.
6. Bolsa: un trozo sin dueño, de tierra, de **menos de 160** celdas, es de la provincia con más celdas a dos pasos o menos; empate, posición menor. Si nadie la rodea, sigue sin dueño.

Una ciudad **tomada** no funciona, y ninguna de sus construcciones tampoco: 15 u y 4 u. Avanzadas huérfanas (sin plaza): no son pieza.

### 2.4 Rehacer solo lo que toca
- `Tierra` guarda el resultado en teselas dispersas (por ejemplo 64×64 con `Arc`, copia al escribir) para no reservar el mundo entero en cada repartidor.
- Al cambiar las piezas de una plaza: las celdas afectadas son las del alcance y el sitio viejos y nuevos. Se rehace ahí el paso 1-4 con las piezas cuya caja las toque; después el 5 y el 6 en los trozos tocados (un cambio puede soltar o volver a unir tierra lejos: hay que seguir el trozo entero).
- **Prueba obligatoria** (la que vigila todo): cientos de cambios al azar con semilla (poner, quitar, subir de etapa, crecer, dejar de funcionar, cambiar de Facción) sobre `sierra` y `llano`; tras cada uno, lo rehecho por partes es idéntico, celda a celda, a calcularlo entero desde cero, y no depende del orden en que se pusieron las piezas.
- **Contraste con el prototipo**: con la fricción y el caso de `fronteras-material/{sierra,llano}` (formato en `reglas.js`; `esperado.i8` = índice de plaza o −1) coincide la Facción en ≥ 99,5 % de las celdas. Es una comprobación del agente, no una prueba del repo.

### 2.5 El contorno
- Se sigue el borde entre celdas (4 vecinos) y cada vértice es el **punto medio** del lado, en milésimas; se quitan los alineados. Mismo sentido que hoy (exteriores antihorarios, huecos horarios). Dos provincias vecinas comparten los mismos puntos. Se calcula al cambiar la tierra y se guarda (`Arc`) por plaza; el de la Facción sale del mismo código con la condición «es de la Facción».
- `i_overlay`, `Disco`, `segmentosPoligono` y `pasoFusionContorno` desaparecen.

### 2.6 En el núcleo
- `Nucleo.tierra`, derivada: fuera de la foto y del hash, se rehace al cargar **antes** de `rehacer_ojos`, y se copia en `replica()`.
- `actualizar_tierra(t)`: mira las plazas, pueblos y avanzadas de `tr.tocados`, saca sus piezas del estado, compara con las que tiene `Tierra` y solo si cambian rehace. Se llama en `cerrar_version` antes que las demás marcas, y además donde la misma orden o el mismo suceso necesita ya la tierra nueva (fundar, agrandar, conquistar, arruinar). Es repetible sin efecto.
- Toda plaza cuya tierra cambia queda tocada (`Clase::Asentamiento`). La huella de auditoría de una plaza deja `vecinas` y usa su contorno.
- `estado.contactos` queda solo como «parejas ya anunciadas»: `zona.frontera` sale la primera vez que se tocan las tierras de dos plazas de Facciones distintas, con el punto en el borde común. Se borra con la plaza, como hoy.
- `Asentamiento.radio` se queda: es la cantidad de tierra de la base (π·r²), y solo crece. Donde hoy se usa para **buscar** (nodos, parcelas, minerales) hace falta `tierra` para saber hasta dónde llega la provincia en línea recta desde la ciudad.
- API que usan las demás líneas (nombres orientativos; L1 fija las firmas): `dueno_de(p) -> Option<u64>`, `faccion_del_suelo`, `en_zona(id, p)`, `lazos_zona(id)`, `radio_que_cubre(id)`, `base_llega(id, p, r)` (sin rivales, §2.3 y §2.4 del diseño), `alcanzaria(p, r, faccion)` (qué Facciones perderían tierra con un empuje supuesto), `supuesta(p, r, faccion)` (viabilidad de fundar), `a_menos_de(p, d)`.

### 2.7 Parámetros, contrato, foto (los pone CIMIENTOS, nadie más toca `proto/`)
- `ZONA_INFLUENCIA`: se añaden `terreno {exponenteCoste 3, bosque 1.2, rio 30}`, `nucleoCiudad 15`, `sitio 4`, `empuje {pueblo 8, aldea 10, atalaya 12, fuerte 18, ciudadela 24}`, `bolsaMaxima 160`, `separacionAjena 8`.
- `VISION` (en sus dos copias idénticas): `ciudad 20`, `pueblo 12`, `avanzada {atalaya 24, fuerte 30, ciudadela 36}`; `margenAsentamiento` se quita si nadie lo lee.
- Saqueo: `saqueoSinSujetarMinutos 720`, en el bloque de Combate donde estén las reglas del saqueo de pueblos.
- Proto: `FichaConocida`: `reserved 7` y `repeated ContornoZona zona = 10`; `Pueblo.sin_sujetar_hasta_ms = 27` (optional int64). Comentarios de `radio_potencial` (es cantidad de tierra) y `Avanzada.radio_vision` (según la etapa).
- Estado: `Pueblo.saqueado_hasta: Option<Instante>`; `DatosSitio.radio` pasa a `zona` (contorno visto, `Arc`; en la foto, en diferencias para que no pese). Foto **BAN97**. Suceso nuevo `SucesoCombate::FinDeSaqueo = 13`.
- Hecho nuevo: `zona.avanzada_rival` (facciones: la avisada; punto: la obra; datos: avanzada, faccion, etapa).
- Rechazos nuevos: `avanzada.fuera_de_la_base` y `avanzada.cerca_de_lo_ajeno`.

## 3. Olas y líneas

### Ola 1 (a la vez: C y L1; L2 en cuanto C esté integrada)

**C · Cimientos** (corta, sin cambio de geometría). Todo el §2.7: parámetros y su carga (`ReglasTerritorio`, `ReglasVision`, combate), proto y contrato, foto. El saqueo completo: al ganar un saqueo a un pueblo o aldea queda `saqueado_hasta = t + 12 h`, se programa `FinDeSaqueo`, al vencer vuelve a `None` y se toca el pueblo; un segundo saqueo alarga el plazo; `Pueblo::funciona()` = activo, sin ocupar por rebeldes y sin saqueo vigente; una mejora en curso no la para. `DatosSitio.zona` con el `lazos_zona` de hoy. Los ojos siguen viendo lo mismo que hoy (`avanzada` = la de su etapa la aplica L2). Verificación: suite entera en verde.

**L1 · La tierra** (el camino crítico). Ficheros: `crates/territorio/**`, `nucleo/zonas.rs`, `nucleo/tierra.rs` nuevo, el enganche en `nucleo.rs`, y el cambio mecánico de quien usaba `Disco` (`economia.rs`, `construccion.rs`, `viaje.rs`, `uniones.rs`, `auditoria.rs`, `tecnologias.rs`, `pueblos.rs`, `proyeccion/vista.rs`, `batch`).
1. Crate `territorio`: fricción, campo, `Tierra`, contorno y sus pruebas (§2.1 a §2.5). `validar` de fundación deja de pedir discos.
2. **Medir antes de seguir**, en release y en el PC, con el mundo acordado y 134 ciudades de nivel 5 colocadas con las reglas de fundar, 12 Facciones, 6 pueblos o aldeas y 5 avanzadas cada una: tiempo de un campo de ciudad y de avanzada; de un cambio (ciudad que crece, fuerte que se termina, fuerte que cae): mediana, p99 y máximo; de calcularlo todo al cargar; memoria del principal y de cada repartidor; puntos y bytes por contorno, hoy y con el cambio. **Topes:** cambio ≤ 3 ms de mediana y ≤ 10 ms de p99; carga ≤ 2 s; ≤ 60 MB el principal y ≤ 15 MB cada repartidor. Víctor ha decidido (24-12, 00:29) que si sale caro **se abarate sin cambiar sus reglas y se siga**: por orden, cajas más ajustadas, no rehacer lo que no compite, campos en paralelo, y solo al final celdas de 2 u. Mándame la tabla en cuanto la tengas.
3. Núcleo: §2.6, con las funciones públicas de hoy sobre la tierra nueva.
4. Lista de pruebas que fallan por la regla nueva, repartida por las líneas de la ola 2. No las adapta L1 salvo `tests/territorio.rs` y `tests/columnas/territorio.rs`.

**L2 · Los ojos.** Ficheros: `crates/vision/**`, `espacial.rs`, `nucleo/exploracion.rs`, la parte de ojos de `proyeccion/vista.rs`, `radio_vision` en `proyeccion/{vista,propios}.rs`.
- **Una sola función** dice qué mira una plaza: ciudad 20 si no está tomada; pueblos y aldeas 12 y avanzadas 24/30/36 si funcionan y la ciudad no está tomada. La usan `GeneradorVision`, `Mirada` y `fijos_de`. La ciudad deja de usar su radio. En `explorar`, los pueblos entran ya como ojos fijos (hoy se filtran).
- La caravana grande se ve a 60 u desde ciudades, avanzadas, columnas y Miradas, **no** desde pueblos ni aldeas: en el muestreo y en la vista, tramo incluido.
- Rejilla de ojos en `Mirada::ve` y en `tramo_visible`, idéntica a mirar uno a uno (prueba al azar con semilla) y con su coste medido antes y después en `tests/coste_niebla.rs` o como se mida hoy.
- Aliados, señor y vasallo comparten los ojos de pueblos y aldeas.

### Ola 2 (a la vez, sobre la ola 1 integrada)

**L3 · Dónde se pone cada cosa.** `nucleo/pueblos.rs`, `nucleo/avanzadas.rs`, `viabilidad`/`validar_fundacion` de `zonas.rs`. Pruebas: `pueblos`, `avanzadas`, `fundacion`, `fundar_mudanza`, `asentamientos`, `misiones*`, `heroes`, `urbanismo`.
- Aldea (§2.4): la tierra que la ciudad gana entre el techo del nivel anterior y el del suyo, por proporción de la base sin rivales, además de ser tierra suya ahora. Mismo rechazo `pueblo.fuera_de_su_anillo`, con un mensaje que diga el nivel y no unidades («La 3.ª aldea va en la tierra que la ciudad gana en el nivel 2»). `sitio_de_aldea` busca por toda la provincia.
- Avanzada (§2.3): tierra de su ciudad, donde llegaría la base **actual** de su ciudad sin rivales, y a 8 u o más de cualquier ciudad, pueblo, aldea o avanzada de otra Facción, terminada o no.
- Aviso (§2.5): al empezar (no al mejorar) una avanzada cuyo empuje de atalaya alcanzaría tierra de otra Facción, `zona.avanzada_rival` a cada Facción que la perdería **si alguno de sus ojos ve la obra** (los que cuentan para su vista, aliados incluidos).
- Fundar: además de lo de hoy, a 19 u o más de toda construcción de otra Facción (15 de la ciudad más 4 del sitio), porque si no la ciudad nueva pisaría su sitio; rechazo `fundacion.dentro_de_zona`. La viabilidad cuenta parcelas y piedra en la tierra que la ciudad tendría de verdad, con los vecinos de ahora. Mide lo que cuesta `viabilidad`: la piden mucho los clientes y las pruebas.

**L4 · Lo que pasa en la tierra.** `nucleo/bandidos.rs`, `combates.rs`, `viaje.rs`, `uniones.rs`, `construccion.rs`, `economia.rs`, `tecnologias.rs`, `experiencia.rs`, `conquistas.rs`, `tomada.rs`. Pruebas: `combate`, `columnas`, `caravanas`, `comercio`, `encargos`, `encuentros`, `llamar_caravana`, `orden_publico`, `orden_tomada`, `murallas*`, `batallas`, `molino`, `recetas`, `consumo`.
- Bandidos de fuera lejos de la tierra de una ciudad (con el margen de hoy), los de descontento dentro de la suya: `sitio_de_descontento` ha de encontrar sitio en provincias alargadas. El radio sin bandidos de las avanzadas (5/7/10) no cambia y sigue valiendo para las caravanas de cualquier Facción.
- El hecho de un campamento de **descontento** (`bandidos.campamento_aparece` y `..._disperso`) lleva el punto solo si algún ojo de la dueña lo ve; el hecho sale siempre.
- Paso de caravanas por tierra ajena, repostaje, factor de zona en los asaltos, yacimiento en territorio y fertilidad, sobre la tierra nueva. Parcela en uso fuera de la tierra: la Leñera la conserva.
- Conquista: la provincia entera pasa y sus construcciones empujan para la nueva. Tomada y retomada: §9 del diseño. Ruina: se suelta todo.

**L5 · Lo que se sabe.** `memoria.rs`, `exploracion.rs` (tras L2), `proyeccion/**`, `sesiones/**`, `nucleo/taberna.rs`, `inspecciones.rs`. Pruebas: `niebla`, `vista`, `propios`, `interior`, `ambitos`, `cambios`, `eventos`, `admin`, `coste_niebla`, `espacial`, `taberna*`, `entrar`, y los crates `servidor` y `servicio`.
- La ficha recordada de una ciudad lleva el contorno que se vio, no el de ahora. La tierra propia queda explorada en cuanto es tuya, y se construye en ella sin verla.
- Una columna ajena dentro de tu provincia y fuera de todo ojo **no viaja** a tu cliente, por ningún camino (vista, hechos, directorio, ámbitos).
- El contorno solo viaja cuando cambia. Mide los bytes por minuto de una partida con actividad antes y después; si suben más de un 15 %, dilo.

**L6 · Simulaciones.** `crates/batch/**`, `crates/informe` si hace falta. Métricas sobre la tierra nueva (tierra por plaza frente a π·r², contactos, nodos por ciudad) y dos comprobaciones que ponen la corrida en rojo: una construcción en suelo de otra Facción y una ciudad que pierde alguna de sus 15 u. Las seis simulaciones, dos veces cada una: idénticas entre sí. Tabla de antes y después, y cuánto más tarda cada una.

### Integración
Ola a ola, en el orden C, L1, L2, L3, L4, L5, L6. Después: versiones de cada crate cambiado una sola vez (contrato, territorio, vision, asentamiento, combate, militar, nucleo, batch…), `/ponytail-review` del conjunto y sus arreglos, lint (con `--bajar-base` si bajan cuentas) y la suite.

### Ola 3 · Docs, en paralelo
Con `fronteras-material/REVISION-DOCS.md` de plantilla. `Docs/Mechanics/` y `Docs/Game/` describen **solo lo implementado**; se quita todo resto de la regla vieja («las zonas nunca se encogen», «una avanzada no genera zona», solape de ciudades propias, «la plaza ve solo su zona», anillos por distancia, `segmentosPoligono`, visión de 24 u fija). Cuatro agentes: (a) `Economia_Construccion`, `Fundacion_Y_Refundacion`, `Trazado_Urbano`, `Game/1` y `Game/4`; (b) `Niebla_De_Guerra`, `Movimiento_Ejercitos`, `Proyecciones_Y_Autorizacion`, `Reloj_Y_Eventos`, `Comandos_Parametros` y el catálogo de rechazos; (c) `Combate`, `Orden_Publico`, `Comercio_Caravanas`, `Cerco`, `Tecnologia_Aedas`, `Misiones*`, `Game/3`, `Game/5` y `Game/6`; (d) contraste final código ↔ diseño, regla por regla, con fichero y prueba. Al final, según `Docs/Disenos_Por_Implementar/README.md`: el documento del diseño se borra (lo que queda fuera, a `Mecanicas a desarrollar.md`: cliente, BotsBrain, Conquest, ciudad abandonada en 101, y calibrar nodos en `Mecanicas a balancear.md`) y se repasan los enlaces que apuntaban a él.

## 4. Límites
- Solo worktrees nuevos dentro de `C:\Users\VRINO\Desarrollo\fronteras\`. No toques la copia principal de Víctor, sus otros worktrees, sus partidas, sus procesos ni los puertos 3999, 4000, 5173, 5174, 5176, 5180, 5184, 7878 y 8790. Hay otros trabajos esta noche en el mismo PC: compila con `-j` a la mitad de los núcleos si va cargado y vigila el disco (quita `debuginfo` o comparte lo que puedas; borra solo targets tuyos).
- Sin PR, sin fusionar, sin tocar main, sin desplegar, sin instalar programas.
- Ante una duda que no bloquea: la opción más conservadora, y apúntala en «decisiones» para que Víctor las vea. Nada de lo que decida la sesión amplía el diseño.

## 5. Avisos que espero
1. C integrada con la suite en verde. 2. La tabla de coste de L1. 3. Ola 1 integrada y subida. 4. Ola 2 integrada y subida, suite en verde. 5. Ola 3 y final: resumen por línea, decisiones, medidas, pruebas viejas cambiadas o quitadas y por qué, y qué rompe para el cliente, BotsBrain y Conquest. También cualquier cosa que os pare más de 20 minutos.

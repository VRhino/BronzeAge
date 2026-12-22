# Encargo: implementar el cerco en el motor

Orden del autor (Víctor, 2026-12-22): implementar el cerco entero con la metodología de trabajos grandes, con subagentes Sonnet 5.6 en esfuerzo medio y todo lo que se pueda en paralelo.

- **Diseño cerrado:** `Docs/Disenos_Por_Implementar/Cerco.md`. Léelo entero antes que nada: sus reglas y cifras las aprobó el autor. No se cambian ni se amplían.
- **Este fichero** dice cómo se reparte y fija las decisiones técnicas (§3), que mandan donde el diseño calla. Es temporal: no entra en la rama final.
- **Alcance:** solo el motor (este repo), con sus bots de prueba (`crates/batch`). Fuera: cliente TS, BotsBrain, Conquest y las batallas del navegador.
- **Resultado:** UNA rama tuya `claude/project-thread-cerco`, sacada de `origin/main` (`1048ff02`), con la suite entera en verde. No abras PR, no fusiones, no despliegues.

## 1. Para el orquestador (la sesión del PC)

### Cómo trabajas
1. `git fetch origin`. Crea `C:\Users\VRINO\Desarrollo\cerco\base` como worktree nuevo desde `origin/main`, rama `claude/project-thread-cerco`. Copia dentro el mundo acordado (`generador/salida/mundo/mundo-c52c4bc4*.bin`; comprueba el hash contra `generador/mundo-acordado.json`). Sin él las pruebas del mundo real se omiten en silencio.
2. **Ola 0, BASE** (§4): un solo agente. La revisas tú línea a línea, pasas `cargo test -p` de los crates tocados y haces commit. Nada empieza antes.
3. **Ola 1, seis líneas a la vez** (§5): un worktree y una rama local por línea (`C:\Users\VRINO\Desarrollo\cerco\l1` … `l6`), sacados del commit de la BASE, cada uno con su copia del mundo.
4. **Integración 1**, de una en una y en este orden: L2, L1, L4, L5, L3, L6. Tras cada una, compila y pasa las pruebas de `cerco`. Los choques los resuelves tú, no un agente.
5. **Ola 2, cinco líneas a la vez** (§6): bots de prueba y migración de las pruebas viejas, desde el commit integrado.
6. **Integración 2** + versiones de los crates + catálogo de rechazos + bloques `<!-- eventos -->` + `node scripts/lint.mjs` + `/ponytail-review` del conjunto (arreglas lo que salga) + `node scripts/suite.mjs` entera.
7. **Ola 3, revisión de docs en paralelo** (§7). Integras y repites solo lo que haga falta (lint, y las pruebas que lean docs).
8. Sube la rama y da el informe (§8).

### Los subagentes
- `model: "sonnet"`, comprobando que es **Sonnet 5.6**, y esfuerzo **medium**. Todos los de una ola se lanzan en el mismo mensaje.
- A cada uno le pasas: la ruta de su worktree, §2 y §3 de este fichero enteros, su apartado y la ruta del diseño. No le resumas las reglas: que las lea.
- No te fíes de su informe: lee el diff de cada uno contra el diseño antes de integrarlo, y comprueba que cada prueba nueva falla si se rompe la regla (rompe dos o tres al azar por línea).

### Límites
- No toques la copia principal de trabajo de Víctor, sus procesos, sus puertos (3999, 4000, 5173, 5174, 5176, 7878, 8790) ni sus partidas. Todo va dentro de `C:\Users\VRINO\Desarrollo\cerco\`.
- Si algo del diseño es ambiguo y no bloquea: lo más conservador, y lo apuntas para el informe. No preguntes a Víctor directamente.
- La suite entera, una vez por integración. Si falla, repites solo lo que falló.
- Avísame al terminar la BASE, al terminar la ola 1 integrada y al final.

## 2. Reglas de la casa (para todos los agentes)

- Lee `CLAUDE.md` y `.claude/skills/ponytail/SKILL.md` (nivel full). El cambio más pequeño que resuelve entero tu bloque.
- **Ni un comentario nuevo**, salvo `// shortcut: <el límite>, <cuándo mejorarlo>`. Las decisiones van en los docs, no en el código.
- **Tolerancia cero al código muerto:** lo que tu cambio deja sin uso se borra en el mismo commit, tras comprobarlo con grep. Lo muerto ajeno se señala, no se borra. Sin `#[allow(...)]`, sin `todo!()`, sin funciones «por si acaso».
- Nombres en español. Enteros siempre (milésimas `Mil`, factores en ppm; `mil`, `ppm`, `por`), sin coma flotante en reglas. Las cifras salen del bloque `CERCO` de `Docs/Mechanics/Cerco.md`, nunca de constantes sueltas.
- Cada regla lleva una prueba que falla si se rompe. Las pruebas de tu línea van en `crates/nucleo/src/nucleo/cerco/pruebas_<línea>.rs` o junto a la función pura que prueban.
- Azar solo con el generador con semilla del estado. Sin citas nuevas en la cola: todo cuelga del paso de minuto de la plaza (§3.2).
- Números de proto, códigos, hechos y rechazos: solo los de este fichero. Si te falta uno, lo dices en el informe.
- No subas versiones, no toques `lint-base.json`, `Cargo.lock`, `Docs/Coordinacion/07_Catalogo_de_Rechazos.md` ni los bloques `<!-- eventos -->`: lo hace el orquestador. Por eso `cargo test -p nucleo --test catalogo` puede fallarte por tus hechos y rechazos nuevos; dilo y sigue.
- `cargo test -p <crate> [filtro]`. Nunca `cargo test --workspace` ni la suite.
- Toca solo los ficheros de tu línea y, en los compartidos, solo tus líneas, sin reordenar ni reformatear lo de al lado.
- Partida nueva: no hay migración de fotos.
- Commits en tu rama, mensaje en español. Sin push. Sin subagentes.
- **Informe:** qué hiciste por fichero, pruebas añadidas y salida literal, qué borraste, decisiones que tomaste fuera del diseño y hash del commit.

## 3. Decisiones técnicas (valen para todos)

### 3.1 Estado
`crates/nucleo/src/estado_cercos.rs` (y su `codec_cercos.rs`), en `Estado.cercos`:

```rust
pub struct EstadoCercos {
    pub cercos: BTreeMap<u64, Cerco>,
    pub plazas: BTreeMap<u64, PlazaCercada>,          // brechas y descanso; sin fila si no tiene nada
    pub vetos: BTreeMap<(u32, u64), Instante>,         // (facción, plaza) → no puede cercarla hasta
    pub horas: BTreeMap<u32, HoraDeAsalto>,            // sin fila = la hora de partida
    pub dias_cerrados: BTreeMap<u32, i64>,             // facción defensora → último día local con el turno cerrado
}
pub struct Cerco {
    pub id: u64, pub plaza: u64, pub atacante: u32, pub defensor: u32, pub lider: u64, pub posicion: Punto,
    pub plantado_en: Instante,      // para «cambió de Facción después»
    pub desde: Instante,            // desde cuándo cuentan las 48 h (se reinicia si cambia el dueño)
    pub hora: u8,                   // la del defensor al plantar; no la mueve un cambio posterior
    pub primera_hora: Instante,     // primera hora de asalto que le toca
    pub pagado: Costo,              // lo que costó plantar
    pub dotacion: (i64, usize),     // soldados y héroes con los que se plantó
    pub almacen: BTreeMap<Recurso, Mil>,
    pub sin_viveres_desde: Option<Instante>,
    pub ultima_salida_ganada: Option<Instante>,
    pub cita: Option<Cita>,         // turno cerrado: Cita { en, fase: u8, fases: u8, peso: i64 }
    pub batalla: Option<u64>,       // el asalto en curso
    pub eleccion: Option<Eleccion>, // Eleccion { hasta, columnas: Vec<u64>, lucharon: Vec<(u64, Vec<u64>)> }
}
pub struct PlazaCercada { pub brechas: Vec<Brecha>, pub siguiente_brecha: u32, pub ultima_brecha_en: Option<Instante>, pub descanso: Option<Descanso> }
pub struct Brecha { pub id: u32, pub recinto: u32, pub desde: u32, pub celdas: u32, pub abierta_en: Instante, pub cierra_en: Option<Instante> }
pub struct Descanso { pub hasta: Instante, pub peso: i64 }
pub struct HoraDeAsalto { pub hora: u8, pub cambio: Option<(u8, Instante)> }
```
Además `Estado.desfase_local: i64` (§3.3). Foto **BAN95**.

### 3.2 El paso de minuto lo mueve todo
Como el levantamiento (`levantamiento.rs`), sin eventos nuevos en la cola. `minuto_de_plaza` llama a `sincronizar_cercos(plaza, t)` justo antes de `sincronizar_levantamiento`, y esta, en orden:

1. `reconciliar_cercos` (L5): dueño distinto del `defensor`, atacante desaparecido, o atacante y defensor que ya no están en guerra (paz, alianza, vasallaje) → levantar sin castigo.
2. `alimentar_cercos` (L1).
3. `mirar_brechas` (L4).
4. `cerrar_turno(defensor)` (L2).
5. `mirar_asaltos` (L3): abre la convocatoria 10 min antes de la cita.
6. `mirar_elecciones` (L5).

El asalto empieza a la hora exacta porque la convocatoria se abre con `convocatoria_hasta = cita.en`.

### 3.3 La hora
Hoy el instante 0 del mundo es el arranque de la partida, no una hora real, y el reloj se para con el servidor. Por eso:
- `Estado.desfase_local`: lo que se suma a un instante para tener la **hora de Madrid** en ms. `hora_local(t)` y `dia_local(t)` salen de ahí. Sin servidor (pruebas, batch) vale 0.
- El servidor manda `Comando::AjustarHora { desfase }` (`Administracion`, va al diario como las demás) al arrancar y cada minuto, solo si el desfase real difiere 1 min o más del guardado y el reloj va a ×1 y sin pausa. Madrid = UTC+1, y UTC+2 desde el último domingo de marzo a la 01:00 UTC hasta el último de octubre a la 01:00 UTC: función pura con prueba, sin dependencia nueva.
- Al ajustar, toda `primera_hora` y toda `cita.en` conserva su **hora de reloj**: `nuevo = viejo + desfase_viejo − desfase_nuevo`; si cae a menos de 1 h, pasa a la misma hora del día siguiente (y al otro si ese día ya tiene asalto del mismo defensor). No toca un asalto ya convocado.

### 3.4 El campamento es un lugar
`Ubicacion::Cerco(u64)`, `Contenedor::Cerco(u64)`, `Clase::Cerco`, `ids::cerco` = `cerco-N`. Se entra y se sale por `dentro.rs` (`Sitio`), como en una avanzada. Entran la Facción atacante y, si su Rey admite otras en ataques, quien puede unirse a ellos (las mismas reglas que `union.rs`). La puerta es `posicion`.
- **Coste y depósitos:** salen del carro de la columna y de sus caravanas adjuntas (`material_de_columna`, `quitar_de_columna`).
- **Almacén:** sin tope.
- **Consumo:** 4 × `racion_columna(Estacionada)` de la tropa y los héroes que hay (guarnición + columnas de quienes están dentro), con un **mínimo**: la `dotacion` con la que se plantó. Así no se deja vacío para que no coma. Se paga de su trigo cada minuto.
- **Sin víveres:** la tropa que hay pierde ración y deserta con las reglas de siempre.
- **Recuperar tras levantarlo:** lo que quepa en los carros de la columna de quien da la orden (y sus adjuntas); el resto se pierde.

### 3.5 La batalla del asalto
- `Contexto::Asedio { asentamiento, cerco, fase: FaseDeAsalto, con_muralla: bool, puerta_abierta: bool }`, con `FaseDeAsalto::{Unica, Murallas, Interior}`. Duración: `Unica` 30 min sin muralla y 45 con ella (cualquier recinto con celdas levantadas); `Murallas` e `Interior`, 45. Capacidad de asedio (15).
- Al abrir no hay héroes en ningún bando: se unen con `UnirseABatalla`, el atacante desde **dentro del campamento** y el defensor desde dentro de la ciudad. La guarnición de la ciudad entra sola como hoy; la del campamento no asalta.
- **Con números** (sin servidores): a la hora citada atacan todos los héroes de dentro del campamento que puedan combatir, hasta 15, sin tener que unirse.
- Nadie en el ataque a la hora → no presentado.
- **Batalla que vence sin haber empezado** (ningún servidor la cogió) → se resuelve con números en ese momento. Una en curso que se agota → gana el defensor. Empate → gana el defensor.
- Fases de nivel 5: se fijan al cerrar el turno y reservan el día siguiente.
- Quien dejó una Facción después de `plantado_en` (`Facciones::salidas`) no entra en ningún bando, tampoco con números.
- «Jugado de verdad»: 5 héroes que no sean mercenarios en el ataque **y** (10 min de batalla o ganar). Con números bastan los 5.

### 3.6 Turno
Cada paso de minuto mira el día local `d` de `t + 24 h`. Si `d > dias_cerrados[defensor]`, hay algún cerco contra ese defensor con `primera_hora ≤` su hora en `d`, y ya se está a 24 h o menos de la más temprana, se cierra ese día: gana el de mayor peso de turno entre los que pueden; empate, el que plantó antes. Quedan fuera los cercos con cita o elección, los que frena el descanso y los de una plaza protegida a esa hora. `dias_cerrados = d`, o `d + 1` si son dos fases. Se marca aunque nadie pueda.
- `peso = prestigio × (1 + reputación/200)` en milésimas; `peso de turno = peso × (1 + 0,25 × días enteros desde primera_hora)`, tope ×2.
- Lazo roto con el defensor hace menos de 7 días: detrás de todos. Vale para una alianza rota por él, un vasallaje del que se rebeló y uno que él soltó. `rota_por`/`rota_en` ya existen; falta rellenarlas en los vasallajes.

### 3.7 Lo que se bloquea
- `asalto_inminente(plaza, t)`: desde 1 h antes de una cita hasta que se abre. No se ataca el campamento, no se retoma ni se sofoca, y un levantamiento ya convocado espera a que acabe.
- Con una elección pendiente, la ciudad y el campamento quedan bloqueados como si estuvieran en batalla (entran en `bloqueos()`): si no, el perdedor vaciaría el almacén en esos 10 minutos.

### 3.8 Atacar una ciudad
`Atacar` contra `ObjetivoAtaque::Asentamiento` se rechaza siempre con `cerco.hace_falta`. La variante sigue porque la usa `RecuperarEstructura` (la retoma). En `OrdenAtacar.Objetivo`, `asentamiento_id = 4` pasa a `reserved` y entra `cerco_id = 7`.

### 3.9 Orden de administración `AbrirAsalto`
`Comando::AbrirAsalto { heroe, asentamiento }`: planta el cerco con el ejército de ese héroe, sin prestigio, coste ni veto, mete a todos en el campamento y cita el asalto a `t + 10 min` (convocatoria ya abierta). Mantiene los demás rechazos de plantar. Sirve para probar en vivo y para las pruebas. En `sesiones/ordenes.rs` va con las de administración: `abrir_asalto`.

### 3.10 Contrato
`proto/bronzeage/v1/`:
- `orders.proto`, cuerpo de `Orden`: `plantar_cerco = 276` (`heroe_id`, `asentamiento_id`, `optional bool declara_guerra`), `levantar_cerco = 277` (`heroe_id`, `cerco_id`), `entrar_en_cerco = 278`, `salir_de_cerco = 279` (`cerco_id`, `heroe_id`), `guarnecer_cerco = 280`, `retirar_de_cerco = 281` (`heroe_id`, `cerco_id`, `repeated escuadron_ids`), `depositar_en_cerco = 282` (`ejercito_id`, `cerco_id`, `recurso`, `cantidad`), `fijar_hora_de_asalto = 283` (`heroe_id`, `faccion_id`, `uint32 hora`), `elegir_fin_de_cerco = 284` (`heroe_id`, `cerco_id`, `FinDeAsalto fin`, `optional string tributo_recurso`, `optional sint64 tributo_por_minuto`), `reparar_brecha = 285` (`asentamiento_id`, `string cargo`, `uint32 brecha`).
  `enum FinDeAsalto { FIN_NO_ESPECIFICADO = 0; FIN_QUEDARSELA = 1; FIN_SAQUEARLA = 2; FIN_VASALLA = 3; }`
  `OrdenRepostar` dentro del campamento se traduce a `RepostarEnCerco`, como con las avanzadas.
- `common.proto`: `TipoEntidad.CERCO = 38`.
- `session.proto`: `Entidad.cerco = 35`.
- `entities.proto`: `UbicacionHeroe.cerco_id = 8`; `ContenedorEscuadron.cerco_id = 8`; `Cerco` (abajo); `Asentamiento`: `repeated Brecha brechas`, `optional DescansoDeAsalto descanso_de_asalto`; `Faccion` y `FaccionDelDirectorio`: `uint32 hora_de_asalto`, `optional uint32 hora_de_asalto_nueva`, `optional int64 hora_nueva_en_ms` (siguientes números libres de cada mensaje).
```
message Cerco {
  string id = 1; uint64 version = 2; string asentamiento_id = 3;
  string faccion_atacante_id = 4; string faccion_defensora_id = 5; string lider_id = 6;
  Punto posicion = 7; int64 plantado_en_ms = 8; uint32 hora = 9; int64 primera_hora_ms = 10;
  optional CitaDeAsalto cita = 11;            // en_ms, fase, fases, peso
  sint64 peso = 12; sint64 peso_de_turno = 13; bool lazo_roto = 14;
  optional int64 eleccion_hasta_ms = 15;
  optional int64 sin_salidas_hasta_ms = 16;
  optional string batalla_id = 17;
  // Solo para la Facción atacante y quien está dentro:
  Cantidades almacen = 18; sint64 consumo_por_minuto = 19; optional int64 sin_viveres_desde_ms = 20;
  repeated string guarnicion_ids = 21;
}
```
- `battle.proto`: `ContextoAsedio`: `cerco_id = 2`, `FaseDeAsalto fase = 3`, `bool con_muralla = 4`, `bool puerta_abierta = 5`; `ContextoCerco { cerco_id = 1; asentamiento_id = 2; Punto punto = 3; }` como `cerco = 12` en `ContextoEstrategico`; `RecintoEnBatalla.brechas = 4` (`repeated TramoDeBrecha { uint32 desde = 1; uint32 celdas = 2; }`).
- Contexto 11 en `numero_de_contexto` para la salida contra el campamento.

### 3.11 Nombres
**Rechazos** (`comando/rechazos.rs`): `cerco.desconocido`, `cerco.hace_falta`, `cerco.solo_rey_o_general`, `cerco.sin_prestigio`, `cerco.amigos`, `cerco.ya_la_cercas`, `cerco.derrota_reciente`, `cerco.sin_materiales`, `cerco.faccion_ajena`, `cerco.fuera_de_la_puerta`, `cerco.nada_que_depositar`, `cerco.no_estas_dentro`, `cerco.salida_reciente`, `cerco.asalto_inminente`, `cerco.en_asalto`, `cerco.hora_invalida`, `cerco.sin_eleccion`, `cerco.no_eliges_tu`, `cerco.vasallaje_imposible`, `cerco.tributo_excesivo`, `cerco.brecha_desconocida`, `cerco.brecha_en_obra`, `cerco.capital_cercada`, `cerco.recien_llegado`, `cerco.sin_rebelion_aun`. Se reutilizan los que ya hay cuando dicen lo mismo (`COMBATE_SOLO_UN_EJERCITO`, `COMBATE_PLAZA_PROTEGIDA`, `COMBATE_PLAZA_PROPIA`, `COMBATE_SIN_FACCION`, `COMBATE_SIN_ATACANTES`, `GUERRA_CONFIRMAR`, `CANTIDAD_NO_POSITIVA`).
**Hechos:** `cerco.plantado`, `cerco.acabado` (con `motivo`), `cerco.turno_cerrado`, `cerco.hora_cambiada`, `cerco.sin_viveres`, `cerco.brecha_abierta`, `cerco.brecha_en_obra`, `cerco.brecha_cerrada`, `cerco.salida`, `cerco.asalto_convocado`, `cerco.fase_ganada`, `cerco.eleccion`, `cerco.saqueo`, `cerco.vasallaje`, `cerco.cambia_de_defensor`. Entrar y salir usan los de los demás lugares con su clave `cerco`.
**Motivos de `cerco.acabado`:** 0 retirada, 1 sin castigo (paz, lazo nuevo, dueño amigo, plaza perdida), 2 hambre, 3 asalto perdido, 4 no presentado, 5 quedársela, 6 saquearla, 7 vasalla.

## 4. Ola 0: BASE (un agente)

Deja compilando y en verde todo lo compartido, para que las líneas no se pisen.
1. `Docs/Mechanics/Cerco.md` nuevo, corto, con el bloque `<!-- parametros:CERCO -->` (todas las cifras de §12 del diseño, y el mínimo de 1 h de bloqueo, los 10 min de convocatoria y los 10 de elección) y un bloque `<!-- eventos -->`. Se carga en `crates/combate/src/cerco.rs` como `ReglasCerco` (`combate::Reglas.cerco`) y entra en `texto_de_parametros`. Las duraciones 30/45 salen de aquí.
2. En ese fichero, puras y con prueba: `hora_local`, `dia_local`, `instante_de(dia, hora, desfase)` y `primera_hora(desde, hora, desfase)`.
3. El estado de §3.1 con su codec, BAN95, y la prueba de ida y vuelta de la foto con un cerco completo.
4. Las variantes de §3.4, §3.5 y §3.8 en sus enums, con todos los `match` del compilador resueltos con el comportamiento de la avanzada donde no se diga otra cosa.
5. Los comandos (`PlantarCerco`, `LevantarCerco`, `EntrarEnCerco`, `SalirDeCerco`, `GuarnecerCerco`, `RetirarDeCerco`, `DepositarEnCerco`, `RepostarEnCerco`, `FijarHoraDeAsalto`, `ElegirFinDeCerco`, `RepararBrecha`, `AbrirAsalto`, `AjustarHora`), con su codec, `autoriza`, `implicados`, `guardas` de mercenarios, traducción de `sesiones/ordenes.rs` y sus pruebas; los rechazos; el proto entero de §3.10.
6. `crates/nucleo/src/nucleo/cerco.rs` con `ejecutar_cerco`, `sincronizar_cercos`, `cerco`, `cercos_de(plaza)`, `cercos_contra(faccion)`, `cerco_o_rechazo`, `cerco_mut` (toca `Clase::Cerco`), `asalto_inminente`, **`poner_cerco`** (lo inserta en el estado, en la rejilla y emite `cerco.plantado`) y **`desmontar_cerco(t, id, motivo) -> Cerco`** (saca a los héroes a la puerta, devuelve la guarnición a sus dueños como `liberar_guarnicion_de_jugadores`, lo quita y emite `cerco.acabado`); y entrar y salir (`dentro.rs`).
7. Un fichero por línea en `nucleo/cerco/` (`plantar.rs`, `campamento.rs`, `turno.rs`, `asalto.rs`, `brechas.rs`, `salidas.rs`, `finales.rs`) con las funciones de §3.2 y las de abajo, con su firma y el cuerpo mínimo que compila (no hacer nada, o rechazar con `cerco.desconocido`). Cada línea rellena el suyo y no deja ningún cuerpo mínimo.
   - L2: `peso_de(faccion, t) -> i64`, `peso_de_turno(&Cerco, en) -> i64`, `lazo_roto(atacante, defensor, t) -> bool`, `orden_de_turno(plaza, t) -> Vec<u64>`, `dar_descanso(plaza, peso, t)`, `hora_de(faccion, t) -> u8`.
   - L4: `brechas_abiertas(plaza) -> Vec<Brecha>`, `puerta_abierta(plaza) -> bool`.
   - L5: `abrir_eleccion(t, cerco, columnas, lucharon)`, `perder_asalto(t, cerco, presentado: bool, jugado: bool)`.
8. Un andamio de pruebas en `nucleo/cerco/pruebas.rs`: mundo pequeño, dos Facciones con ciudad, prestigio y ejército, y `con_cerco(...)`.

`Atacar` contra una ciudad sigue funcionando en la BASE (con los campos nuevos de `Contexto::Asedio` en su valor neutro) para que las pruebas viejas pasen; lo retira L3.

**Hecha cuando:** `cargo test -p combate -p militar -p politica -p contrato -p nucleo` y `cargo build --workspace --tests` en verde, salvo `catalogo`.

## 5. Ola 1: seis líneas en paralelo

### L1. Plantar y el campamento (`plantar.rs`, `campamento.rs`)
- `PlantarCerco` con los seis rechazos de §3 del diseño y `guerra.confirmar` como al atacar; cobra, declara la guerra (con su arrastre), mete al ejército entero en el campamento y guarda `dotacion`. `hora` = la del defensor en ese momento.
- `LevantarCerco`: el Rey, un General de la Facción o el Líder que lo plantó, dentro o a la puerta con su columna. Sin cita: recupera la mitad de lo pagado y el almacén (§3.4). Con cita: `perder_asalto(presentado: false)`. En batalla o elección se rechaza.
- `GuarnecerCerco`, `RetirarDeCerco`, `DepositarEnCerco`, `RepostarEnCerco`.
- `alimentar_cercos`: consumo, `sin_viveres_desde` (y `cerco.sin_viveres` una vez), ración y deserción, y el que ya pasó su `primera_hora`, sin cita y 24 h sin víveres se levanta (motivo 2, sin castigo ni devolución).
- **Prueba:** cada rechazo; las cifras de §5 del diseño (190 de comida al día por un héroe con 85 soldados; 2.860 con quince); vaciar el campamento no baja del mínimo; retirarse antes y después del cierre.

### L2. El turno y la hora (`turno.rs`, `combate/src/cerco.rs`, `politica`, `servidor`/`servicio`)
- §3.6 entero, como función pura en `combate/src/cerco.rs` y su paso en `turno.rs`. `dar_descanso`.
- `FijarHoraDeAsalto`: solo el Rey; 18 a 23; vale a los 7 días; pedir la vigente cancela el cambio pendiente.
- Vasallajes con `rota_por`/`rota_en` (soltar y rebelión) y `Relaciones::lazo_roto_por(atacante, defensor, desde)`.
- §3.3 entero: el servidor, `AjustarHora` y la recita.
- **Prueba:** el ejemplo de §6 del diseño con sus cifras (462, 180, 315, 282 y «no pueden plantar»); un asalto al día por Facción con dos ciudades cercadas; el descanso frena a quien pesa igual y no a quien pesa más; esperar no salta el descanso; empate; nivel 5 reserva el día siguiente; cambio de hora de verano; servidor parado 5 h a la hora del asalto.

### L3. El asalto (`asalto.rs`, `batallas.rs`, `combates.rs`, `combate/src/{ciclo,union,asedio}.rs`)
- `mirar_asaltos`, la apertura con convocatoria de 10 min, unirse desde el campamento y desde la ciudad, duraciones, fases, números, no presentado, vencer, y el reparto del resultado: ganada `Murallas` → cita de `Interior` al día siguiente a la misma hora; ganada la última → `abrir_eleccion`; lo demás → `perder_asalto`.
- **Retira la conquista directa:** `consecuencias_de_batalla` y `resolver_asedio_con_numeros` ya no conquistan ni saquean al ganar; de eso se encarga la elección. La bandera del Tesoro (oro sin ganar la batalla) sigue igual.
- Una ciudad tomada por rebeldes se asalta igual; su dueño puede retomarla mientras tanto.
- Retira `atacar_plaza` y lo que quede muerto (§3.8). `AbrirAsalto` (§3.9).
- Helper de pruebas en `crates/nucleo/tests/comun/cerco.rs`: `asaltar(n, cuenta, heroe, plaza) -> u64` (abre con `AbrirAsalto`, une a los del campamento y devuelve la batalla) y `conquistar(...)` (lo juega y deja pasar la elección hasta quedársela). Lo usará la ola 2.
- **Prueba:** convocatoria y hora exacta; 30 y 45 min; quien está fuera del campamento no ataca; quien cambió de Facción no entra en ningún bando; nadie se presenta; servidor que no llega; nivel 5 en dos días; con números, el resultado con y sin brechas.
- Las pruebas viejas que atacan ciudades te fallarán: déjalas, son la ola 2. Da en el informe la lista exacta.

### L4. Brechas, salidas y lo que corta el cerco (`brechas.rs`, `salidas.rs`, `murallas.rs`, `levantamiento.rs`, `pueblos.rs`)
- `mirar_brechas`: una cada 24 h por ciudad en total, desde 24 h después de `desde`, máximo 3 abiertas. La abre el primero de `orden_de_turno` que tenga 200 de madera, víveres y ninguna salida perdida en 24 h. 4 celdas de muro seguidas (sin puertas) y levantadas del recinto de referencia, elegidas con el generador; si no hay sitio, no se abre ni se cobra. También termina las reparaciones.
- `RepararBrecha`: el Gobernador o el Maestro de Obras, paga las celdas a su precio (`coste_de_celda`); 24 h con cerco puesto; sin él, lo que tardan esas celdas en levantarse. Las brechas no se cierran solas.
- Una brecha abierta resta sus celdas en `multiplicador_de_plaza`; `puerta_abierta` cuenta con números como una brecha más. Van al ticket (`RecintoCongelado`).
- **Salida:** `Atacar` contra `ObjetivoAtaque::Cerco`: un ejército enemigo de la Facción atacante, con guerra; rechazos `cerco.salida_reciente` y `cerco.asalto_inminente`. Batalla `Contexto::Cerco`, 15 por bando y 30 min, como la de una avanzada; con números, al momento. Si gana, se lleva hasta el 30 % de los víveres (lo que quepa) y no hay brecha en 24 h; el campamento sigue en pie y nadie sale de él. Sin nadie que defienda, gana sin batalla.
- Con cerco puesto: `salir_acarreo` no manda carros, no se convoca levantamiento, y uno convocado antes sigue (salvo `asalto_inminente`).
- **Prueba:** la tabla «lo que consigue cada defensa» de §5 (sin hacer nada, dos o tres; reparando, la última; ganando salidas, ninguna); diez cercos, una brecha al día; cada tope; el levantamiento frenado y el convocado antes.

### L5. Los finales (`finales.rs`, `conquistas.rs`, `diplomacia.rs`, `traslado.rs`, `experiencia.rs`, `comercio/src/reputacion.rs`)
- `abrir_eleccion` y `ElegirFinDeCerco`: elige el Rey, o el Líder que lo plantó si el Rey no está conectado. A los 10 min sin respuesta, quedársela.
- **Quedársela:** `conquistar_plaza` como hoy, con `saquear_oro` y su reparto; el almacén del campamento pasa a la ciudad (lo que quepa). Aquí van los avances de conquista que antes contaba la batalla.
- **Saquearla:** `saquear_oro` y, de cada otro recurso, lo que pase de la mitad de su capacidad y quepa en los carros. Descanso de 3 días siempre.
- **Vasalla:** acaba la guerra entre las dos y nace el vasallaje con el tributo elegido, hasta el 10 % de lo que las ciudades de la vasalla producen al minuto de ese recurso; `RelacionPolitica.sin_rebelion_hasta` (7 días). No si ya es vasalla de otra. Descanso solo si se jugó de verdad.
- `perder_asalto`: la mitad del almacén al defensor hasta donde quepa y el resto se pierde; veto de 7 días; descanso si se jugó de verdad; si no se presentó, −25 de reputación (`Suceso::NoPresentarseAlAsalto`, cifra en `CERCO`) y sin descanso.
- `reconciliar_cercos` y los demás cercos de una ciudad que cambia de dueño (conquista, anexión, fusión): los amigos del nuevo se levantan sin castigo; los demás siguen contra él, con guerra declarada si no la había, `desde = t`, su hora y `primera_hora` nuevas, sin cita y con la espera a cero. Si el que cambia es el atacante (anexión, fusión), el cerco pasa a la Facción que queda.
- Una ciudad en ruinas levanta sus cercos sin castigo. No se designa otra capital con una ciudad cercada. `bloqueos()` con la elección (§3.7).
- **Prueba:** los tres finales y el silencio; el perdedor no vacía el almacén mientras se elige; dejarse conquistar por un amigo no levanta los cercos de los demás; paz a mitad de cerco; cada castigo.

### L6. Lo que se ve (`proyeccion/`, `sesiones/ambitos.rs`, crónica)
- La entidad `Cerco`: a las dos Facciones en `FACCION`; en `VISTA`, a quien ve el campamento o la ciudad. El almacén, el consumo y la guarnición, solo al atacante y a quien está dentro. Pesos, cita y hora, públicos.
- `Asentamiento.brechas` y `descanso_de_asalto` a quien ve la ciudad; la hora de asalto en `Faccion` y en el directorio; el héroe y sus escuadras dentro del campamento; el contexto y las brechas en el ticket.
- Versiones, audiencia y quita (`Clase::Cerco`), con la prueba de réplicas y la de auditoría de toques al día. Las líneas de crónica de los hechos de §3.11: avisan a las dos Facciones `plantado`, `turno_cerrado`, `asalto_convocado`, `brecha_abierta`, `eleccion` y `acabado`.
- **Prueba:** un tercero no ve el almacén; quien no ve la ciudad ni es parte no recibe el cerco; desaparece al acabar.

## 6. Ola 2: cinco líneas en paralelo

- **L7. Batch militar** (`crates/batch`): los bots dejan de atacar ciudades y plantan cercos: juntan los materiales, plantan, abastecen, se quedan dentro para el asalto, eligen quedársela; los defensores vuelven a su ciudad antes de la hora, reparan brechas y salen contra el campamento cuando pueden. Sus métricas pasan de asedios a cercos: plantados, asaltos, conquistas, no presentados, hambre. Compara 30 días con lo de antes y da los números.
- **L8.** Pruebas de `tests/batallas.rs` y `tests/batalla_unity.rs`.
- **L9.** `tests/combate.rs`, `tests/murallas_asedio.rs` y `tests/prestigio.rs`.
- **L10.** Los `mercenarios_*`, `sequito_*`, `padron`, `participacion` y `misiones_una_a_una`.
- **L11.** El resto (`pueblos`, `avanzadas`, `caravanas`, `entrar`, `fundacion`, `anexion_fusion`, `orden_*`, `diplomacia`, `comercio`, `encargos_caidas`, `aedas_residentes`, `ordenes_mundo`) y las internas de `rebeldes` y `levantamiento`.

En L8 a L11: cada prueba **sigue probando lo mismo que probaba**, entrando por `comun::cerco`. No se borra, no se ignora ni se afloja ninguna; si una regla ya no existe (asediar con un clic), se cambia por la que la sustituye y se dice en el informe, una por una.

## 7. Ola 3: docs y revisión (en paralelo, antes de subir)

Cada agente revisa un área contra el código y la arregla. No toca `crates/` ni nada dentro de un bloque `<!-- parametros:... -->`, y no escribe ese texto en prosa.
1. `Docs/Mechanics/Cerco.md` entero (reglas, cifras, rechazos, pruebas citadas) y `Combate.md`.
2. `Orden_Publico.md`, `Murallas.md` y `Reloj_Y_Eventos.md` (la hora de Madrid).
3. `Diplomacia_Facciones.md`, `Batalla_Unity_Ciclo.md`, `Proyecciones_Y_Autorizacion.md` y las avanzadas, pueblos y caravanas que citen el asedio.
4. El canon (`Docs/Game/`): el capítulo de guerra y el «Attack Timer» de 5.6. Si contradice a Mechanics, gana Mechanics.
5. El diseño contra el código, regla a regla (§2 a §13 de `Cerco.md`): una tabla con cada regla, fichero y línea, y la prueba que la cubre. No arregla: informa.

Al final se borra `Docs/Disenos_Por_Implementar/Cerco.md` con su línea del README, y en la entrada 81 de `Docs/Mecanicas a desarrollar.md` se quita lo implantado y **se conservan** las ciudades fundables de 1 a 10 y arrasar pueblos y avanzadas. Lo que queda para el cliente, BotsBrain, Conquest y el navegador se apunta donde el repo lleva esos pendientes.

## 8. Informe final

- Rama y commit; salida literal del lint y del `FIN:` de la suite; versiones de los crates.
- La tabla de §7.5.
- Decisiones tomadas fuera del diseño, una por línea, marcando las que cambian algo para el jugador.
- Pruebas viejas cuyo sentido cambió.
- Los números del batch.
- Lo que no quedó hecho, sin adornos.

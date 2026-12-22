# Fase 7 · línea d · Decisiones del autor

Rama `fase7/d` sobre 4b667d77. Sin cambios en el árbol ni en el índice.

## 1. Qué se comprobó

- Acuerdos de `Decisiones.md`, `Consolidacion.md` y la tabla de decisiones de `Criba_de_Casos.md`: 53 filas (tabla abajo).
  - 40 cumplidas, 4 cumplidas sin prueba, 4 cumplidas sin documentar, 2 no cumplidas, 3 pendientes a propósito.
- `shortcut:` del código: 55 (53 en `crates/`, 1 en `scripts/suite.mjs`, 1 con la marca vieja `ponytail:` en `generador/src/artefacto.ts:131`). Las dos líneas de `nucleo/tests/frontera_mercenarios.rs` son código, no atajos.
- `cargo test --no-fail-fast` en base, batch, persistencia, rutas, encuentros, vision, territorio, comercio, politica, militar, mercenarios, combate, contrato, acceso, asentamiento, servidor, servicio, lanzador, nucleo y mundo: 3.010 pasan, 0 fallan, 40 ignoradas, 0 «se omite».

## 2. FALLOS

### F1 · CON-03 / CON-R2 «Deduplicar máscaras»: no aplicado (leve)
`crates/contrato/src/parcial.rs`, `aplicar`. Con un campo repetido en la máscara, la primera pasada consume el dato y la segunda borra el campo.
Entrada: héroe nivel 1 v1; delta nivel 2 v2 con `campos = ["version","nivel","nivel"]`. Hoy: nivel 0, versión 2. Esperado: nivel 2. Decisión: `Decisiones.md`, CON-R2, y `Criba_de_Casos.md`, CON-03 («deduplicar al aplicar: barata»).
Alcance: el emisor ya deduplica (`envio`), no ocurre en tráfico normal; `aplicar` la usa el cliente de referencia (`contrato::almacen`).
Reproductora (ejecutada, falla: `left (0, 2) right (2, 2)`), en `crates/contrato/tests/`:
```rust
use contrato::v1::{entidad::Cuerpo, Heroe};

#[test]
fn con_03_un_campo_repetido_en_la_mascara_no_borra_el_valor() {
    let mut d = Cuerpo::Heroe(Heroe { id: "a".into(), nivel: 1, version: 1, ..Default::default() });
    let n = Cuerpo::Heroe(Heroe { id: "a".into(), nivel: 2, version: 2, ..Default::default() });
    assert!(contrato::parcial::aplicar(&mut d, &n, &["version".into(), "nivel".into(), "nivel".into()]));
    let Cuerpo::Heroe(h) = d else { panic!() };
    assert_eq!((h.nivel, h.version), (2, 2));
}
```

### F2 · MUN-01 «validación básica en servidor»: no aplicada (leve)
`crates/mundo/src/validar.rs`, `parcelas`: solo mira que el bosque exista, que haya centro y la separación. No mira límites del mapa ni densidad > 0.
Entrada: artefacto válido con la parcela 0 en (-1, 300000), o con `densidad_milesimas = 0`. Hoy: carga. Esperado: se rechaza. Decisión: «exigir referencia existente, centro dentro de los límites y densidad positiva, sin imponer el círculo» (`Plan_de_Pruebas.md`, cierre de MUN-01).
Además: `Docs/Coordinacion/06_Contrato_de_Mundo.md` §3 dice que el servidor comprueba «parcelas dentro de su masa», y no lo hace (no lo he tocado: no es Mechanics ni Game). La parte del generador se cumple por construcción (`generador/src/parcelas.ts`, `generarParcelas`), pero su prueba de auditoría «MUN-01 asigna cada parcela a las celdas de su propia masa irregular» no está en main.
Alcance: solo un artefacto manipulado o un generador roto; el mundo acordado no se ve afectado por construcción.
Reproductora (ejecutada, fallan las dos), al final de `crates/mundo/tests/carga/auditoria.rs`:
```rust
#[test]
fn mun_01_parcela_fuera_del_mapa() {
    assert!(cargar_con(|a| a.parcelas[0].centro = punto(-1, 300_000)).is_err());
}

#[test]
fn mun_01_parcela_sin_densidad() {
    assert!(cargar_con(|a| a.parcelas[0].densidad_milesimas = 0).is_err());
}
```
(El original miraba la densidad en el raster `densidad_bosque`, no en el campo de la parcela; al arreglar hay que elegir cuál manda.)

## Atajos (`shortcut:`)

- **Condición ya cumplida (2):** `nucleo/src/codec_batallas.rs:94` y `:120` («darles campos propios en la próxima subida de formato de la foto»). Nacieron el 2026-12-11 con BAN78 («subir a BAN79»); la foto va por BAN93 y no se hizo.
- `nucleo/src/estado.rs:101` (quitar la lectura de BAN92): aún vigente, toca en la próxima subida.
- Los otros 52 describen lo que hace el código y no veo su condición cumplida (las de «si se nota / si pesa» no se han medido aquí; las de NUC-19 a 23 y SRV-07 las midió #142 y se conservan).
- Visto de paso, no es atajo: `comercio::Caravana::de_campamento` no se pone a `true` en ningún código de producción (solo pruebas y códec).

## Tabla de acuerdos

C = cumplida · SP = cumplida sin prueba · SD = cumplida sin documentar · NO · PP = pendiente a propósito. M = `Docs/Mechanics/`.

| Acuerdo | Código | Prueba | Dónde lo dice | Estado |
|---|---|---|---|---|
| BCH-02 analizar la corrida actual, sin `--decisiones`, histórico conservado | batch/src/main.rs `opciones`; `crates/batch/decisiones/*.json` | bch_02 | no documentado | SD |
| BCH-11 anomalías: éxito normal, fallo estricto; errores fallan siempre | batch/src/main.rs `veredicto`, `main` | bch_11 | solo el texto de uso | SD |
| BASE-07 manda el último vértice del mismo instante | base/src/lib.rs `Plan::posicion_en` | base_07 (2) | M/Movimiento §4 no dice el caso | SD |
| BASE-12 no sortear sobre vacío; rechazar cero antes de avanzar el azar | base/src/lib.rs (generador) | base_12 | interno | C |
| PER-01 reconstrucción automática con registro completo | persistencia `abrir_y_recuperar` | per_01_* (persistencia y servicio) | Arquitectura/13 «Arranque» | C |
| PER-02 sin historia tras perder la foto: solo consulta | nucleo.rs `abrir_partida`; servicio/src/lib.rs | per_01_servicio_solo_consulta, per_02_* | M/Proyecciones; Arquitectura/13 | C |
| PER-03 cualquier daño del registro bloquea | persistencia/src/registro.rs | per_03_* | Arquitectura/13 | C |
| MUN-01 conservar parcelas; exacta al generar, básica en servidor | mundo/src/validar.rs `parcelas` | ninguna | Coordinacion/06 §3 (dice de más) | **NO** (F2) |
| RUT-02/03 enlaces directos y enganches pagan el terreno | rutas/src/busqueda.rs `coste_recto` | rut_02, rut_03 | M/Movimiento §4.3 | C |
| RUT-24 rodear plazas; cruzar solo como último recurso | rutas/src/busqueda.rs `buscar` (`cerrado`) | rut_24 | M/Movimiento §4.3; Game/5 | C |
| ENC-12 punto aislado = quieto hasta otro plan | encuentros `posicion`, rejilla.rs | enc_12 (3) | M/Reloj_Y_Eventos | C |
| VIS-01 primer contacto por toda la visión de Facción, sin la de grupo | nucleo/src/espacial.rs `muestrear` | vis_01_* (taberna.rs, grupos.rs) | M/Niebla §3 | C |
| TER-01 línea neutral transitable, sin repostaje ni fundación | territorio/src/zona.rs `en_zona` | ter_01*, ter_03 | M/Economia §3.1 | C |
| TER-02 recortar solo la intersección | territorio/src/zona.rs `zona`, `mordisco` | ter_02 | M/Economia §3.1 | C |
| TER-03 el orden de creación no decide | zona.rs `de_mi_lado` | ter_01_03 (invertir altas) | M/Economia §3.1 | C |
| COM-04 cumplimiento y reputación por lo que llega; excedente perdido | nucleo/mercado.rs `liquidar_entrega` | com_04; prestigio.rs | M/Comercio §4.4; Game/3 | C |
| COM-05 solo lo almacenado cuenta para comisión, flujo neto y Camino Real | nucleo/mercado.rs `liquidar_entrega`, `acunable_entre_facciones` | com_04, el_flujo_neto_no_acuna… | M/Comercio §4.4 | C |
| COM-04/05 experiencia fija una vez por cumplimiento entre Facciones | nucleo/mercado.rs | comercio.rs (trueque_cumplido), prestigio.rs | M/Comercio §4.6 | C |
| POL-02 revalidar rey o embajador al aceptar | politica/propuestas.rs `responder_anexion` | pol_02_* | M/Diplomacia | C |
| MIL-01 parte entera para quien sale más lo que no cabe | militar/columna.rs `separarse` | mil_01 (2) | M/Movimiento §6 | C |
| MER-01 general antes que gobernador | mercenarios/contrato.rs `puesto_para_firmar` | mer_01 | M/Mercenarios §3 | C |
| MER-07 niveles por encima de 255 | nucleo/contratos (valor del mercenario) | mer_07 | M/Mercenarios §5 | C |
| BAT-03 experiencia solo con ≥1 desplegado | combate/resultado.rs `efectos_del_resultado` | bat_03 (combate y núcleo) | M/Batalla_Unity §9; Game/5 | C |
| BAT-04 sin heridas para ausentes | nucleo/batallas.rs (`participo`) | bat_04 | M/Batalla_Unity §9; Game/5 | C |
| CON-R2 deduplicar máscaras | contrato/parcial.rs `aplicar` | ninguna | — | **NO** (F1) |
| CON-R2 validar la niebla completa | contrato/niebla.rs `aplicar_niebla` | con_08 (2) | Coordinacion/05 §5 | C |
| CON-R2 ante fallo pedir foto; verificar identidad; medir antes de optimizar | contrato/almacen.rs `aplicar` devuelve false | con_08_rechazar…, con_09 | Coordinacion/05 no dice qué hace el cliente al rechazar | SD |
| ACC-R2 preservar ilegibles y detener (Windows y Linux) | acceso/src/lib.rs `abrir` | acc_01_* | M/Proyecciones «Apertura de cuentas» | C |
| ACC-R2 avisar de invitaciones temporales (ACC-05) | admin web (otro repo), src/ui/pestanas/mundo.ts | ninguna | Coordinacion/08 | SP |
| ACC-R2 límite tras un minuto; datos dañados aparte; 429 claro | acceso `entrar_desde`, `ErrorLogin::Interno`; servidor/http.rs | acceso.rs (FRENO_MS, Interno), `razon(429)` | M/Proyecciones | C |
| SRV-02 validar antes de sustituir sesión | servidor/sesion.rs | srv_02 | Coordinacion/05 | C |
| SRV-04 desconexión normal de 2:30 sin sesiones | servidor/sesion.rs | srv_04 | M/Presencia §4; Coordinacion/05 | C |
| ACC-07 token revocado: cerrar sus conexiones, no las demás | acceso `revocacion` | acc_07 | M/Proyecciones | C |
| SRV-01/03 acotar esperas y cerrar sesiones lentas | servidor/sesion.rs | srv_01_*, srv_03 | Coordinacion/05 | C |
| NUC-01/02 identidad validada antes de repetir órdenes | nucleo.rs `abrir_partida` | nuc_01_*, tec_08_nuc_02_* | Arquitectura/13 BAN92 | C |
| NUC-03/04 confirmar escritura en respaldo y apagado | nucleo.rs `respaldar`, `apagar` | nuc_03, nuc_04, svc_02_* | Arquitectura/13 «Guardado y cierre» | C |
| NUC-05 cerrar el salto de reloj con el instante alcanzado | nucleo.rs (avance) | nuc_05 | Arquitectura/13 «Saltos del reloj» | C |
| NUC-06/35 clave vacía rechazada; reintento devuelve referencias | sesiones/ordenes.rs | nuc_06, nuc_35_* | Coordinacion/05 | C |
| NUC-07/08 aislar y reconstruir el repartidor | nucleo/sesiones.rs | nuc_07, nuc_08 | Arquitectura/13 «Saturación del reparto» | C |
| NUC-18 conservar evidencia, no corregir | rama de auditoría | (fuera de main) | Criba | PP |
| NUC-36 rechazar si la versión superó la esperada | nucleo.rs | idempotencia_version_esperada_y_autorizacion | Coordinacion/05 | C |
| LOCAL-03/ASE-05/06 fracciones que caben; perder solo el exceso, sin aviso | asentamiento/almacen.rs `ajustar`, `ampliar` | almacen.rs (capacidad baja); ase_05/06 no están en main | M/Economia §4 | SP (la fracción) |
| R33/R34 Desechar (cantidad o todo, confirmar, sin compensación, autoridad, batalla) | nucleo/a_mano.rs `desechar` | desechar_* (a_mano.rs) | M/Comercio §5; Game/3; Coordinacion/05 | C |
| LOCAL-02/COM-01/02 caravanas con resto fuera del reparto; manual las exige vacías | comercio/reparto.rs, caravana.rs `preparar` | com_01*, com_02* | M/Comercio §4.3 | C |
| COM-07 cancelar devuelve lo que cabe y deja el resto | comercio/caravana.rs `cancelar` | com_07 | M/Comercio §5 | C |
| R33 vaciar una caravana no traslada escolta al instante | comercio/caravana.rs `enviar_al_origen` | enviar_al_origen_vacia_es_instantaneo_y_con_carga_viaja | M/Comercio §5 | C |
| VIS-02/03 salto artificial como extremo; la vuelta real no explora | nucleo/salidas.rs (VolverABase) | vis_02 (entrar.rs), r46_vision | M/Movimiento §2 | C |
| SVC-04/D-249 relieve con identidad; ausente o distinto bloquea | servicio/src/lib.rs; nucleo.rs | svc_04, nuc_01_identidad_y_relieve | Arquitectura/13 «Relieve» | C |
| SVC-01/03 respaldo conserva identidad y corte coherente | servicio/admin.rs `respaldar` | svc_01_09, svc_03_* | M/Proyecciones «Respaldo en caliente» | C |
| D-233 carros capturados sin plaza: aplazado | nucleo/batallas.rs `enganchar_robadas` (con shortcut) | — | Consolidacion §6 | PP |
| LAN-R2 varios servidores de batalla (aplazado; el modo de batalla ya va en la identidad) | — | — | Disenos_Por_Implementar/Redundancia | PP |
| D-222 a 224 sin huecos de crónica; no escribir tras perder el registro; avisar | nucleo.rs `hilo_de_persistencia` | per_dt02, cronica.rs; el aviso por consola sin prueba | Arquitectura/13 «La crónica» | SP |
| R36 documentar el impacto de Desechar en cliente TS, Conquest y bots | — | no aplica | Coordinacion/05 (0.78.0) | SP |

Fuera de la tabla por ser de proceso (ramas, PR, reutilización, reducción de comentarios) o por no ser acuerdos (propuestas D-225 en adelante sin aprobar).

## 3. Dudas para el autor

- Cuando a un jugador le llega un cambio de niebla que su cliente no puede aplicar, se acordó «pedir la imagen entera». Hoy no hay forma de pedirla: el cliente tiene que desconectarse y volver a entrar. ¿Vale así (y se escribe) o quieres que pueda pedirla sin salir?

## 4. Sin comprobar

- Los clientes (admin web, cliente TS, Conquest, bots) no se han ejecutado; del admin web solo se leyó el texto del aviso.
- Los atajos con condición de rendimiento no se han medido.
- D-001 a D-221 no tienen texto en el inventario.

## 5. Commits y pruebas

Ningún commit propuesto: no hay cambios (ninguna contradicción en Mechanics ni Game que corregir). Pruebas: 3.010 / 0 / 40 ignoradas. Las tres reproductoras se ejecutaron en ficheros temporales ya retirados; copias en `C:\Users\VRINO\Desarrollo\f7\tmp-d\`.

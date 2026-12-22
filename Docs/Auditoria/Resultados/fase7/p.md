# Fase 7 · línea p · caídas y recuperación del binario `servicio`

Binario release de `servicio` 0.18.2 (núcleo 0.127.2), origin/main 4b667d77, mundo acordado c52c4bc4 con relieve, puertos 4710-4719. Guion: `informes\p\zz_f7p.rs` (se copia a `crates/servicio/tests/`); registros `informes\p\e1.log`, `e2.log`, `e3.log`, `e7.log`.

## 1. Comprobado

- **Matar a la fuerza (20 veces, de 74 ms a 3 s de órdenes; 3 a media parada con `parar`; 4 además durante el arranque).** Última vuelta: 4.784 órdenes enviadas, 2.118 órdenes confirmadas + 54 héroes (cuenta nueva y alta), 2.298 en el registro. En las 20: ninguna confirmada falta, ninguna está dos veces, sin huecos; 1.753 reenvíos de confirmadas contestaron DUPLICADA con lo mismo creado y ninguno se volvió a aplicar (383 contestaron RECHAZADA: FALLO 1). Cuentas y sesiones confirmadas siguen valiendo. Abrir con foto y reproducir el registro entero dan la misma versión, instante y huella.
- **Daños (41 arranques).** Registro cortado, basura al final, byte cambiado en cuerpo, longitud, CRC y último byte: no arranca (código 1) y no toca ni un fichero. Registro sin su última entrada entera: arranca, la foto la tiene. Última foto dañada (datos, cabecera, instante, vacía), todas dañadas, fotos ausentes: reconstruye con la misma huella y avisa. Foto dañada sin registro: solo consulta. Sin estado recuperable: no arranca. Otra semilla, otro modo de batalla, `partida.id` distinto o vacío, relieve ausente, cambiado o corrupto: bloquea con explicación, con foto y solo con registro; corregido el relieve, arranca. Partida nacida sin relieve: bloquea si aparece. Otro mundo: con el binario, el artefacto viejo disponible no pasa la validación; con la biblioteca (otro hash sobre la misma carpeta) se niega, con foto y sin ella. Respaldo con `respaldo.json` roto o ausente: sale `danado`; registro o `cuentas.jsonl` dañado: no arranca; foto dañada: se reconstruye igual.
- **Respaldo en caliente (3, en plena actividad).** Restaurado en carpeta vacía arranca con la versión e instante de `respaldo.json`, contiene todo lo confirmado antes de pedirlo, su huella es la del original cortado en ese punto y se sigue jugando (63 a 88 órdenes más; foto = registro). Su foto puede ir hasta 9,6 s de mundo por delante de la última entrada del registro (el latido es de 10 s): reproduciendo sin foto hay que avanzar hasta ese instante; avanzando, huella idéntica. No es pérdida de órdenes.
- **Dos servidores** sobre la misma carpeta (otro puerto y el mismo): el segundo sale con código 1, «otro proceso tiene abierta la carpeta», sin cambiar ningún fichero; el primero sigue.
- **Apagado normal con órdenes en cola:** sale bien en 0,2 s, 252 confirmadas presentes, el instante del mensaje final es el de la foto y foto = registro entero.

## 2. FALLOS

### FALLO 1 · Reenviar una orden ya confirmada puede contestar RECHAZADA

No depende de caídas. `sesiones.rs`, `orden()`: traduce la orden contra el estado de ahora (`ordenes::traducir`) antes de que `aplicar_interno` mire si el `peticion_id` ya se vio. Si el héroe ya no va en columna, la traducción rechaza.

- Entrada: héroe sale del campamento; `marchar_a` con `peticion_id` «s1-3» (ACEPTADA); vuelve y entra en el campamento; reenvía «s1-3».
- Hoy: `OrdenRechazada`, `heroe.sin_columna`, sin `creadas`.
- Esperado: `ORDEN_DUPLICADA` con la versión y `creadas` originales (`Docs/Coordinacion/05_Contrato_de_Sesion.md`, «Duplicadas»: «incluso al reconectar o recuperar»).
- Efecto: tras un corte, el cliente que reintenta cree que su orden no entró, aunque sí entró. No se aplica dos veces.
- Arreglo probable (no hecho): consultar `estado.visto(actor, peticion_id)` antes de traducir. Mismo patrón posible en los mensajes del servidor de batalla (`traducir_batalla`), sin probar.

Prueba (pegar al final de `crates/servicio/tests/servicio.rs`; falla hoy, comprobado):

```rust
#[tokio::test(flavor = "multi_thread")]
async fn reenviar_una_orden_confirmada_contesta_duplicada_aunque_el_heroe_ya_no_vaya_en_columna() {
    let Some(f) = mundo_real() else { return eprintln!("sin artefacto de mundo real: se omite") };
    let datos = tempfile::tempdir().unwrap();
    let a = servicio::arranque_de(&f, 42).unwrap();
    let relieve = servicio::relieve_junto_a(&f, &a.arranque).unwrap();
    let (s, _) = servicio::arrancar(a.arranque, Some(a.bytes), relieve, datos.path(), libre(), acceso()).await.unwrap();
    let token = token_de_bot(s.direccion, "bot-1", true).await;
    let mut bot = ClienteDeEjemplo::entrar(s.direccion, hola(&token, TipoCliente::ClienteBot), Almacen::default()).await;
    let camps = bot.bienvenida.campamentos_para_elegir.clone();
    let camp = camps[0].campamento_id.clone();
    let r = bot.aceptada(O::CrearHeroe(pb::OrdenCrearHeroe { display_name: "Bot 1".into(), campamento_id: camp.clone(), class_definition_id: "dagas".into(), ..Default::default() })).await;
    let heroe = r.creadas.iter().find(|c| c.entidad == TipoEntidad::Heroe as i32).unwrap().id.clone();
    bot.aceptada(O::SalirDelCampamento(pb::OrdenSalirDelCampamento { campamento_id: camp.clone(), heroe_id: heroe.clone(), ..Default::default() })).await;
    let marcha = |p: Option<pb::Punto>| O::MarcharA(pb::OrdenMarcharA { heroe_id: heroe.clone(), objetivo: Some(pb::orden_marchar_a::Objetivo { tipo: Some(pb::orden_marchar_a::objetivo::Tipo::Punto(p.unwrap())) }) });
    let primera = marcha(camps[1].posicion);
    let id = format!("{}-{}", bot.bienvenida.sesion_id, 3);
    bot.aceptada(primera.clone()).await;
    bot.aceptada(marcha(camps[0].posicion)).await;
    bot.aceptada(O::EntrarEnCampamento(pb::OrdenEntrarEnCampamento { campamento_id: camp, heroe_id: heroe.clone() })).await;
    bot.sesion.enviar(mc::Cuerpo::Orden(pb::Orden { peticion_id: id, cuerpo: Some(primera), ..Default::default() })).await;
    let r = loop {
        if let Some(ms::Cuerpo::Resultado(r)) = bot.sesion.esperar().await.cuerpo {
            break r;
        }
    };
    assert_eq!(r.resultado, pb::Resultado::OrdenDuplicada as i32, "{r:?}");
    s.parar().await.unwrap();
}
```

## 3. Dudas para el autor

1. **Si desaparecen todos los datos del mundo pero quedan las cuentas**, el servidor empieza una partida nueva sin avisar, con el mismo identificador de partida. Comprobado borrando fotos y registro, y borrando la carpeta `mundo` entera: arranca «versión 0, partida nueva; 31 cuentas». Los jugadores entran sin héroe. ¿Debe negarse a arrancar hasta que alguien lo confirme? (Por lo que dice el código, además se vaciaría la crónica que quedase; no probado.)
2. **Volver a arrancar tras una caída tarda cada vez más.** Se rehacen las órdenes desde la última foto, unos 13 ms cada una en este PC: con unas 2.000, 18-28 s (46 s con el PC ocupado). La foto automática es cada 10.000 entradas, así que el peor caso ronda los 2 minutos o más (estimado, no medido). ¿Vale así o se quiere una foto más a menudo?
3. **Restaurar una copia sin la carpeta de cuentas** arranca con el mundo, cero cuentas y un código de administrador nuevo; los héroes quedan sin dueño. ¿Debe negarse?

## 4. No comprobado

- Corte de luz (el `shortcut:` de los 50 ms sin `fsync` sigue; matar el proceso no lo ejercita). En 20 muertes no salió ninguna entrada a medias.
- Más de un segmento de registro (64 MiB) y compactación; la foto automática de cada 10.000 entradas (máximo visto: unas 2.300 órdenes); matar a mitad de un respaldo.
- Huella de reglas distinta (necesita otro binario) y otro mundo válido con el binario.
- Batallas en curso, modo Unity, Linux.
- La carga fue sobre todo de marchas, entradas y salidas del campamento, altas y reloj; no de economía, comercio ni política.

## 5. Commits y pruebas

- Sin commits y nada en el índice: el worktree `f7\p` queda limpio. No falta ninguna prueba que añadir salvo la del FALLO 1, que va con su arreglo (commit sugerido entonces: `F7 p: el reenvío de una orden confirmada contesta duplicada`, en `crates/nucleo/src/sesiones.rs` y `crates/servicio/tests/servicio.rs`).
- Guion: e1, e2, e3 (incluye apagado y dos servidores), e8 en verde; e7 y la reproductora en rojo (FALLO 1).

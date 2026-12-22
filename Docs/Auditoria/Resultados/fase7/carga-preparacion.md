# Línea carga: preparación (sin medir)

Copia aparte: `f7\carga-bots` (ficheros de git de BronceAgeBotsBrain a117fad, sin tocar la suya), con `contrato` apuntando a `f7\carga-main` (origin/main 4b667d77, contrato 0.80.1).

## ¿Compila? No: 19 errores, por dos cambios del contrato que BotsBrain no ha seguido

1. **Préstamo de tropa retirado** (aa56fa12, 2026-12-16: «el héroe nace con las tres levas, se retira el préstamo de tropa y el campamento repone levas»). Ya no existen `OrdenPedirPrestamo`, `OrdenReponerPrestamo` ni `Escuadron.prestada_por_campamento_id`. Toca `cerebro.rs:1093-1103`, `plaza.rs:1115, 1329, 3663`, `puerto.rs:433`. No basta con borrar: el cerebro tiene que dejar de pedir leva (ya la trae) y, si hace falta, usar la reposición del campamento.
2. **Zona de la plaza como contornos** (5d92eb4e, TER-02, contrato 0.80.0): `Asentamiento.zona` es ahora `repeated ContornoZona { repeated Punto puntos }`, con bordes exteriores antihorarios y huecos horarios. `plaza.rs:820-832` (`en_zona`) lo trataba como un solo polígono de puntos: hay que recorrer todos los contornos con la regla par-impar (los huecos restan solos).

Cambio pequeño en código: unos 40-60 líneas en `cerebro.rs`, `plaza.rs` y `puerto.rs`, más ajustar las pruebas del crate. Es un cambio en el repo de bots, no en el motor.

## Para levantar 2.000 bots contra un servidor propio

- Servidor: `servicio` de `f7\carga-main` en release, con carpeta de datos propia (`f7\carga-datos`), puerto propio (p. ej. 4730) y mundo acordado c52c4bc4 copiado.
- Bots: `cargo run --release` de `f7\carga-bots` con `BOTS_SERVIDOR=127.0.0.1:4730`, `CODIGO_REGISTRO_BOTS=<el del servidor>`, `BOTS_TOTAL=2000`, `BOTS_HORARIO=siempre` (todos conectados a la vez), `BOTS_DIAS_LLEGADA` corto o 0 para que la carga entre ya, `BOTS_ALTAS_SIMULTANEAS` (16 por defecto: con 2.000 altas tarda; subirlo a 64-128 si el registro aguanta), `BOTS_REGISTRO` en la carpeta de la medida.
- Un solo proceso de bots abre 2.000 WebSockets: comprobar el límite de puertos efímeros de Windows (por defecto ~16.000, de sobra) y que el runtime de tokio no sea el cuello de botella (medir su CPU aparte de la del servidor).
- Qué medir (SVC-07, RUT-22, NUC-24): latencia de orden a respuesta (p50/p95/p99), CPU y memoria del servidor, tamaño y ritmo del registro, tiempo de foto y de arranque con 2.000 cuentas, y que no haya desconexiones ni órdenes perdidas.
- Alternativa sin tocar BotsBrain: un generador de carga mínimo con el contrato de main (alta, login, WS y órdenes simples). Mide el servidor, pero no el juego real de los bots.

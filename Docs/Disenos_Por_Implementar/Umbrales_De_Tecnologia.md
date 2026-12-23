# Umbrales de tecnología por ciudad activa

> **Diseño cerrado con el autor el 2026-12-23. Sin implementar** (vive en `Docs/Disenos_Por_Implementar/` hasta que se implemente; ver su README). Entrada 100 de `Docs/Mecanicas a desarrollar.md`; responde a la 88. Lo marcado **(propuesto)** es de quien lo escribe, para que las piezas encajen, y falta que el autor lo mire. Las cifras están aprobadas para empezar y se ajustan con los datos de la próxima prueba; no hay bloque `parametros` hasta implementarlo.

Un mundo de 12 ciudades debe poder abrir las mismas tecnologías que uno de 60, y en las mismas semanas. Hoy hay dos errores ([`Tecnologia_Aedas.md`](../Mechanics/Tecnologia_Aedas.md) §2): 23 umbrales no miran el tamaño del mundo, y los otros 14 suben con cada ciudad nueva, también con las abandonadas, así que la meta se aleja mientras se persigue.

## 1. La regla

- Cuentan las **ciudades activas**: las que tuvieron a alguien conectado en los últimos 7 días. «Alguien» es un residente suyo **(propuesto)**.
- La cifra se **fija al empezar cada Era**, para las tecnologías de esa Era. En la primera, al tercer día de la partida.
- Desde ahí **solo baja**, si hay menos ciudades activas que al fijarla. Nunca sube.
- Los logros que piden ciudades de un nivel **a la vez** piden una de cada cuatro activas, con 2 como mínimo y 12 como máximo. Se redondea hacia abajo **(propuesto)**.
- Las hazañas únicas del mundo entero siguen con su cifra fija.

Detalles **(propuestos)**:

- Una cifra con decimales se redondea hacia arriba, y con cero ciudades activas se cuenta una.
- Los contadores suman desde el principio de la partida, como hoy, pero un logro no se cumple antes de que se fije su cifra.
- Lo cumplido queda cumplido, como hoy. Los logros pendientes de una Era que acabó por plazo conservan la cifra de su Era.

Así queda Armamento palacial, que hoy pide 12 ciudades de nivel 2 sea cual sea el mundo:

| Ciudades activas | Pide |
|---|---|
| 8 | 2 |
| 12 | 3 |
| 24 | 6 |
| 48 o más | 12 |

## 2. Las cifras

| Grupo | Cuántas | Qué cambia |
|---|---|---|
| Cifra fija que pasa a ser por ciudad | 17 | La cifra (en negrita) y la forma de contar |
| «A la vez» | 2 | Una de cada cuatro ciudades activas |
| Ya eran por ciudad | 14 | La misma cifra, contando solo las activas |
| Hazañas únicas | 4 | Nada |

N son hoy las plazas vivas del mundo.

| Era | Tecnología | Contador | Hoy | Por ciudad activa | Con 12 |
|---|---|---|---|---|---|
| I | Metalurgia del cobre | `extraido.cobre` | 1.000 × N | 1.000 | 12.000 |
| I | Aleación del bronce | `extraido.cobre` y `extraido.estano` | 2.000 × N y 1.000 × N | 2.000 y 1.000 | 24.000 y 12.000 |
| I | Escudos ligeros | `bandidos.campamentosDestruidos` | 20 × N | 20 | 240 |
| I | Armamento palacial | `plazasEnNivel.2` | 12 | una de cada cuatro | 3 |
| I | Arquería palacial | `batallas.libradas` | 100 | **40** | 480 |
| I | Cría caballar | `animales.comprados` | 5 × N | 5 | 60 |
| I | Carros de guerra | `batallas.campoAbierto` | 69 | **3** | 36 |
| I | Cantería | `extraido.piedra` | 11.000.000 | **150.000** | 1.800.000 |
| II | Bronce de calidad militar | `fabricado.equipoBronce` | 5.900 | **100** | 1.200 |
| II | Forja del hierro temprana | `caravanas.destruidasOCapturadas` | 11.000 | **2** | 24 |
| II | Panoplia de bronce | `reclutados.escuadrones` | 1.200 | **20** | 240 |
| II | Disciplina de formación | `asedios.resistidosEnCombate` | 140 | **1** | 12 |
| II | Arco compuesto | `reclutados.arqueros` | 350 | **20** | 240 |
| II | Equitación militar | `reclutados.caballeria` | 1.800 | **40** | 480 |
| II | Carpintería militar | `conquistas.conMurallaCompleta` | 1 | fija | 1 |
| III | Instituciones cívicas | `plazasEnNivel.3` | 12 | una de cada cuatro | 3 |
| III | Ciudadanía militar | `asedios.resistidosConResidentes` | 158 | **1,5** | 18 |
| III | Falange hoplita | `batallas.conHoplitas` | 10 | **3** | 36 |
| III | Pantalla de escaramuzadores | `reclutados.escaramuzadores_jabalina` | 1.240 | **20** | 240 |
| III | Arquería especializada | `reclutados.arqueros_compuesto` | 120 | **10** | 120 |
| III | Forja del hierro estandarizada | `extraido.hierro` | 1.380.000 | **20.000** | 240.000 |
| III | Bronce laminado | `fabricado.armaduraBronce` | 200 | **20** | 240 |
| III | Caballería organizada | `reclutados.jinetes_asirios` | 1.700 | **40** | 480 |
| III | Trabajos de asedio | `asedios.contraMurallaCompleta` | 10 | **0,5** | 6 |
| IV | Ejército permanente | `escuadras.veteranas` | 2 × N | 2 | 24 |
| IV | Cuerpo de oficiales | `batallas.conTresHeroes` | 1 × N | 1 | 12 |
| IV | Logística de campaña | `caminos.compartidos` | 1 | fija | 1 |
| IV | Infantería profesional | `batallas.ganadasEnInferioridad` | 1 × N | 1 | 12 |
| IV | Hostigadores profesionales | `escuadras.eliteDestruidas` | 2 × N | 2 | 24 |
| IV | Carga de caballería | `batallas.campoAbiertoConCaballeria` | 1 × N | 1 | 12 |
| IV | Camino Real | `comercio.entreFacciones` | 40.000 × N | 40.000 | 480.000 |
| V | Reforma macedónica | `batallas.armasCombinadas` | 1 × N | 1 | 12 |
| V | Falange de sarisas | `batallas.contraCoalicion` | 3 | fija | 3 |
| V | Cuerpo de hipaspistas | `batallas.conRey` | 10 | fija | 10 |
| V | Formación en cuña | `persecuciones.deCaballeria` | 2 × N | 2 | 24 |
| V | Compañeros reales | `batallas.campoAbiertoConCaballeriaElite` | 1 × N | 1 | 12 |
| V | Acero templado | `fabricado.armaHierroCalidad` | 20 × N | 20 | 240 |

## 3. De dónde salen

Cada cifra busca que la tecnología llegue en la semana que su Era ya tenía asignada. Solo hay tres ritmos medidos, todos con bots y por ciudad: 2,7 campamentos de bandidos al día, 12.000 de piedra al día y un asedio resistido cada dos meses. Las demás son estimaciones para una ciudad de unas cinco personas activas; las de tropa equivalen a una o dos escuadras completas.

- **La que más puede fallar** es Arquería palacial: las batallas contra bandidos también cuentan, y una persona puede jugar ocho al día.
- **Con las fronteras nuevas** ([`Fronteras_Y_Vision.md`](Fronteras_Y_Vision.md) §6) cada ciudad llega a menos yacimientos, 4,2 en vez de 5,6 en su prototipo. Las siete que cuentan piedra, metal extraído o piezas de metal pueden tardar más: se miden otra vez cuando estén las dos cosas.

## 4. Qué cambia en el motor

- **N** deja de ser las plazas vivas de cada instante: pasa a ser las activas, fijadas por Era y con su baja. Va en la foto.
- **Última conexión** de cada héroe, la misma que pide [`Ciudad_Abandonada_Y_Relevo.md`](Ciudad_Abandonada_Y_Relevo.md).
- **`porPlaza`** admite 1,5 y 0,5, y hay una forma nueva para «una de cada cuatro».
- **Cita** para fijar la cifra: al tercer día y al empezar cada Era.
- **Contrato**: la cifra vigente de cada logro, que hoy se deduce de N. **Foto y partida nueva.**

## 5. Cómo se sabrá que está hecho

- Con 12 ciudades activas, cada tecnología pide lo de la última columna.
- Fundar 10 ciudades a mitad de Era no sube ninguna cifra. Que se abandonen 4, las baja.
- Una ciudad sin conexiones en 8 días no cuenta.
- En una simulación de 12 ciudades y en otra de 60, las tecnologías de la Era I salen en la misma semana.

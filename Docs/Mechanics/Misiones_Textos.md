# Textos de las misiones

> **Implementado el 2026-10-27** (decisión del autor: los textos los tiene el motor, no en la foto sino en un catálogo aparte que se envía en los datos de juego). Las reglas de las misiones están en [`Misiones.md`](Misiones.md).

## 1. Qué es

El catálogo de textos que el cliente enseña de cada misión: su **título**, una frase de **qué hacer**, una **explicación** más larga en texto libre (qué es eso, dónde se hace y qué cuenta; añadida el 2026-10-28, mecánica 59) y, para las barras de avance, el **nombre de cada contador**. Va en `GET /v1/datos`, en `documentos.Misiones_Textos.TEXTOS_MISIONES`.

- **No es regla.** No entra en la huella de las reglas (`ReglasEconomia::huella` solo lee `Misiones.md`) ni en la foto: cambiar un texto no rompe ninguna partida, solo cambia la versión de los datos de juego.
- **Está entero.** Cada misión del catálogo `MISIONES` tiene su título, su texto y su explicación, y cada contador que usa alguna condición tiene su nombre (lo vigila `nucleo::misiones::pruebas::cada_mision_y_cada_contador_tiene_su_texto`).
- **Sorpresa.** Que el catálogo viaje entero no quiere decir que el cliente lo enseñe: una misión no se muestra hasta que se activa (decisión del autor del 2026-10-27).

## 2. Catálogo

`misiones`: por id, `titulo`, `texto` y `explicacion`. `contadores`: por contador, el nombre que acompaña a la barra («3 / 5 tratos»).

<!-- parametros:TEXTOS_MISIONES -->
```json
{
  "misiones": {
    "H1": { "titulo": "Primeros pasos", "texto": "Sal al mundo desde tu plaza o tu campamento", "explicacion": "Tu héroe empieza dentro de su plaza o de su campamento. Sal al mapa: solo, con tu ejército o con una convocatoria que parte. Desde fuera se explora, se comercia y se combate." },
    "H3": { "titulo": "Hasta el final del camino", "texto": "Marcha y llega a tu destino", "explicacion": "Traza un camino en el mapa y deja que tu columna lo recorra hasta el final. Cuenta para todos los héroes que van en ella al llegar." },
    "H4": { "titulo": "Repostar", "texto": "Rellena los víveres de tu columna en una plaza, avanzada o campamento", "explicacion": "Una columna en marcha gasta víveres. Cuando estés en una plaza, una avanzada o un campamento, rellénalos antes de seguir. La ración gratuita de los campamentos no cuenta." },
    "H5": { "titulo": "Ciudadano", "texto": "Entra en una Facción", "explicacion": "Las Facciones agrupan a los héroes: comparten plazas, cargos y misiones. Pide entrar en una que ya exista o crea la tuya." },
    "H6": { "titulo": "Tu primera escuadra", "texto": "Recluta una escuadra nueva", "explicacion": "Recluta una escuadra nueva en una plaza o en un campamento. Reforzar una escuadra que ya tienes no cuenta." },
    "H7": { "titulo": "Un ejército de verdad", "texto": "Recluta 50 de infantería, 20 de tiro y 10 de caballería", "explicacion": "Cuenta los soldados que recluten tus escuadras desde que cumples «Tu primera escuadra». La infantería sale del Centro Urbano y del Barracón, el tiro de la Galería de tiro y la caballería de las Caballerizas." },
    "H8": { "titulo": "Juntos", "texto": "Únete a un ejército o a una convocatoria", "explicacion": "Los ejércitos se juntan para ser más fuertes. Únete a una convocatoria o a un ejército que ya esté en marcha, en el campo o desde la plaza." },
    "H9": { "titulo": "Bautismo de fuego", "texto": "Combate en una batalla", "explicacion": "Entra en combate, contra bandidos o contra otra Facción. Basta con que tus tropas combatan en una batalla, se gane o se pierda." },
    "H10": { "titulo": "Limpieza de caminos", "texto": "Destruye un campamento de bandidos", "explicacion": "Los campamentos de bandidos rondan los caminos y asaltan las caravanas. Ataca uno y destrúyelo. Cuenta para cada héroe que ataca y también para su Facción." },
    "H11": { "titulo": "Tesoro escondido", "texto": "Abre un alijo", "explicacion": "Por el mapa hay alijos escondidos con oro, madera, piedra o trigo (el de un poco de trigo da 100 monedas). Llega hasta uno y ábrelo." },
    "H12": { "titulo": "Manos a la obra", "texto": "Entrega materiales a la obra de un pueblo o una avanzada", "explicacion": "Los pueblos y las avanzadas se levantan con los materiales que traen los héroes. Lleva madera, piedra u otro material a una de esas obras y entrégalo." },
    "H13": { "titulo": "Forjar al héroe", "texto": "Reparte tus puntos de atributo", "explicacion": "Al subir, tu héroe gana puntos de atributo. Repártelos para hacerlo más fuerte en lo que prefieras." },
    "C1": { "titulo": "Tu primera batalla", "texto": "Gana a unos bandidos", "explicacion": "Sal con tu tropa, ataca un campamento de bandidos de nivel 1 y vence. El botín vuelve contigo en el carro." },
    "C2": { "titulo": "No vayas solo", "texto": "Gana a unos bandidos con un mercenario contratado", "explicacion": "Contrata a un mercenario en el campamento, o usa el vale que traes, llévalo contigo y vuelve a vencer: el botín se suma." },
    "C3U": { "titulo": "Elige casa", "texto": "Entra en una Facción y viaja a su ciudad", "explicacion": "Pide entrar en una Facción con la puerta abierta y entra en una de sus ciudades." },
    "C3F": { "titulo": "Elige casa", "texto": "Crea tu Facción y compra la Caravana de Fundación", "explicacion": "Crea tu Facción, reúne 116 de madera, 24 de piedra y 4 de trigo en el Fondo del campamento y compra la caravana. Con tu mercenario se tarda la mitad." },
    "C4U": { "titulo": "Tu ciudad come", "texto": "Deja trigo en el almacén de tu ciudad", "explicacion": "Lleva trigo y déjalo en el almacén: la plaza enseña cuánto come." },
    "C4F": { "titulo": "Tu ciudad come", "texto": "Funda, levanta una aldea y una cantera, y elige el trazado", "explicacion": "Funda tu plaza, levanta una aldea agrícola y un pueblo cantera, y toma la decisión de nivel 1: el trazado." },
    "C5U": { "titulo": "Tu primer encargo", "texto": "Coge un encargo del tablón y cóbralo", "explicacion": "Acepta un encargo del tablón de tu ciudad o de tu Facción, cúmplelo y cobra." },
    "C5F": { "titulo": "Tu primer encargo", "texto": "Cuelga un encargo para tu ciudad y cúmplelo", "explicacion": "Como Gobernador cuelga un encargo en el tablón de tu ciudad, acéptalo y cúmplelo." },
    "C6": { "titulo": "Ahí fuera hay gente", "texto": "Inspecciona una columna, escolta una caravana o pelea con otro jugador", "explicacion": "Basta con una de las tres." },
    "T1": { "titulo": "No vayas solo", "texto": "Gana a unos bandidos con un mercenario contratado", "explicacion": "Con botín tienes para fundar o para llegar con algo." },
    "T2": { "titulo": "Conoce una ciudad", "texto": "Llega a la puerta de una ciudad que admita gente", "explicacion": "Ve con tu columna hasta la ciudad de una Facción de jugadores con sitio: desde su puerta puedes unirte." },
    "T3": { "titulo": "Prepara tu caravana", "texto": "Reúne 116 de madera, 24 de piedra y 4 de trigo", "explicacion": "Cuenta lo que tienes en tu almacén, en tu carro y en tu aporte al Fondo." },
    "A1": { "titulo": "La aldea", "texto": "Funda una aldea agrícola", "explicacion": "Una aldea agrícola es un pueblo en un punto fértil cerca de la plaza que manda trigo en carro. Fúndala desde la plaza: se cumple mientras la plaza tenga alguna activa." },
    "A2": { "titulo": "Abrir el mercado", "texto": "Ten un Mercado activo", "explicacion": "El Mercado permite comerciar con otras plazas y Facciones. Construye uno y mantenlo activo." },
    "A3": { "titulo": "Primer barracón", "texto": "Ten un Barracón activo", "explicacion": "El Barracón recluta infantería. Construye uno y mantenlo activo." },
    "A4": { "titulo": "Crecer", "texto": "Sube la plaza a nivel 2", "explicacion": "La plaza sube de nivel cuando cumple sus requisitos de población y de edificios. Para el nivel 2 hace falta, entre otras cosas, la Granja a nivel 2 y una aldea agrícola." },
    "A5": { "titulo": "El primer pueblo", "texto": "Completa un pueblo", "explicacion": "Los pueblos extraen recursos del territorio. Elige un nodo, empieza la obra y llévale materiales hasta terminarla." },
    "A6": { "titulo": "Oficios", "texto": "Ten algún artesano", "explicacion": "Los artesanos aparecen cuando la plaza tiene su primer taller (Curtiduría, Armería, Fundición o Carpintería). Se cumple en cuanto haya alguno." },
    "A7": { "titulo": "Murallas", "texto": "Completa un recinto de la muralla", "explicacion": "La muralla se levanta por recintos alrededor de la plaza. Termina uno entero." },
    "A8": { "titulo": "Avanzada", "texto": "Completa una avanzada", "explicacion": "Una avanzada es un puesto lejos de la plaza que sirve de base y de repostaje. Funda una y termina su obra." },
    "A9": { "titulo": "Ciudad", "texto": "Sube la plaza a nivel 3", "explicacion": "Sube la plaza a nivel 3 cumpliendo sus requisitos de población y de edificios." },
    "A10": { "titulo": "Nobleza", "texto": "Ten algún noble", "explicacion": "Los nobles llegan cuando la plaza tiene un Palacio activo y suficientes residentes. Se cumple en cuanto haya alguno." },
    "A11": { "titulo": "Resistir", "texto": "Resiste un asedio", "explicacion": "Cuando un enemigo asedie la plaza, defiéndela y gana el combate." },
    "F1": { "titulo": "Una capital", "texto": "Funda la primera plaza de tu Facción", "explicacion": "La primera plaza de la Facción es su capital mientras el Rey no designe otra con Palacio. Fúndala con una Caravana de Fundación (o conquista una) y la Facción ya tiene capital." },
    "F2": { "titulo": "Repartir cargos", "texto": "Nombra un Embajador o un cargo local", "explicacion": "El Rey reparte el poder: nombra un Embajador de la Facción o un cargo local en una de sus plazas." },
    "F3": { "titulo": "Expansión", "texto": "Funda 2 plazas", "explicacion": "Entre todos los miembros, funda dos plazas nuevas para la Facción. Cuentan las que se funden desde que se activa la misión." },
    "F4": { "titulo": "Un reino", "texto": "Funda 5 plazas", "explicacion": "Sigue fundando: la cuenta de «Expansión» continúa hasta llegar a cinco plazas fundadas." },
    "F5": { "titulo": "Progreso", "texto": "Adopta una tecnología", "explicacion": "La Facción progresa adoptando tecnologías cuando cumple sus requisitos. Adopta una." },
    "F6": { "titulo": "Gobernar", "texto": "Toma la primera decisión de una ciudad", "explicacion": "Al llegar a cada nivel, el Gobernador decide para siempre algo de la ciudad: algo gana y algo paga. Toma la primera." },
    "F7": { "titulo": "Comercio", "texto": "Cierra un trato con otra Facción", "explicacion": "Compra o vende en el mercado de una plaza de otra Facción, en persona o con una caravana. Cuenta para las dos." },
    "F8": { "titulo": "Rutas comerciales", "texto": "Cierra 5 tratos", "explicacion": "Sigue comerciando hasta cerrar cinco tratos con otras Facciones." },
    "F9": { "titulo": "Aliados", "texto": "Acepta una alianza", "explicacion": "Las alianzas unen a dos Facciones contra los demás. Propón una o acepta una propuesta. Cuenta para las dos." },
    "F10": { "titulo": "Paz en la región", "texto": "Destruid 5 campamentos de bandidos", "explicacion": "Entre todos los miembros, destruid cinco campamentos de bandidos. Cada campamento destruido por un héroe de la Facción suma uno." },
    "F11": { "titulo": "Conquista", "texto": "Conquista una plaza", "explicacion": "Ataca y toma una plaza de otra Facción, en batalla de números o en Unity." },
    "F12": { "titulo": "Cantares", "texto": "Empieza una épica", "explicacion": "Las épicas son cantares que hacen famosa a la Facción. Empieza una." }
  },
  "contadores": {
    "ciudades_visitadas": "ciudades visitadas",
    "gente": "encuentros",
    "encargo_propio_cumplido": "encargos propios cumplidos",
    "encargos_cobrados": "encargos cobrados",
    "trigo_dejado": "trigo dejado",
    "bandidos_acompanado": "victorias con mercenario",
    "caravana_reunida": "materiales reunidos",
    "trazado_elegido": "trazado",
    "cantera_en_pie": "cantera",
    "aldea_en_pie": "aldea",
    "ciudad_fundada": "ciudad fundada",
    "caravana_de_fundacion": "caravana de fundación",
    "en_ciudad_propia": "en tu ciudad",
    "salidas": "salidas al mundo",
    "llegadas": "llegadas",
    "repostajes": "repostajes",
    "ciudadania": "ciudadanía",
    "escuadrones": "escuadras nuevas",
    "infanteria": "infantería",
    "tiro": "tiro",
    "caballeria": "caballería",
    "uniones": "uniones",
    "batallas": "batallas",
    "bandidos": "campamentos de bandidos",
    "alijos": "alijos",
    "entregas": "entregas",
    "atributos": "atributos repartidos",
    "mercado": "Mercado",
    "barracon": "Barracón",
    "nivel": "nivel",
    "pueblos": "pueblos",
    "artesanos": "artesanos",
    "nobles": "nobles",
    "recintos": "recintos",
    "avanzadas": "avanzadas",
    "asedios": "asedios resistidos",
    "aldeas": "aldeas",
    "capital": "capital",
    "cargos": "cargos",
    "fundaciones": "plazas fundadas",
    "tecnologias": "tecnologías",
    "decisiones": "decisiones",
    "tratos": "tratos",
    "aliados": "alianzas",
    "conquistas": "conquistas",
    "epicas": "épicas"
  }
}
```
<!-- /parametros -->

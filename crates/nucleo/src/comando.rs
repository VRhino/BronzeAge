//! Lo que entra al núcleo y lo que sale de él. Una [`Peticion`] aceptada es lo que se escribe en el registro: reproducidas
//! en orden, en sus instantes, reconstruyen el mismo mundo.

use crate::codec::{ErrorFormato, Escritor, Lector};
use crate::estado::Clase;
use crate::codec_economia::{cargo_a_u8, cargo_de_u8, recurso_a_u8, recurso_de_u8, tipo_a_u8, tipo_de_u8};
use crate::codec_comercio::{animal_a_u8, animal_de_u8, mas_escribir, mas_leer, modo_a_u8, modo_de_u8, parada_escribir, parada_leer, tipo_carro_a_u8, tipo_carro_de_u8};
use crate::codec_batallas::{asignacion_escribir, asignacion_leer, resultado_escribir, resultado_leer, salida_escribir, salida_leer, tokens_escribir, tokens_leer};
use crate::codec_columna::{politica_a_u8, politica_de_u8};
use crate::codec_contratos;
use crate::codec_politica::{sigilo_escribir, sigilo_leer};
use crate::codec_militar::{controlador_a_u8, controlador_de_u8, hueco_a_u8, hueco_de_u8, objetivo_escribir, objetivo_leer, relacion_a_u8, relacion_de_u8, residencia_escribir, residencia_leer, tropa_a_u8, tropa_de_u8, ubicacion_escribir, ubicacion_leer};
use crate::estado_militar::{Aspecto, Relacion};
pub use crate::memoria::{OrigenIntel, TipoInformeRegion, TipoRumor};
use crate::memoria::{tipo_informe_region_leer, tipo_rumor_leer};
use asentamiento::orden::Fiesta;
use asentamiento::poblacion::PoliticaAlimentaria;
use asentamiento::pueblos::Cultivo;
use asentamiento::{Cargo, Recurso, Tipo};
use base::{Instante, Mil, Punto};
use combate::ciclo::{Asignacion, SalidaBatalla, Token};
use combate::resolucion::Lado;
use combate::resultado::Resultado as ResultadoDeBatalla;
use comercio::caravana::{Animal, TipoCarro};
use comercio::encargo::{Modo, Parada};
use militar::catalogo::Tropa;
use militar::columna::Politica;
use militar::heroe::{Controlador, Residencia};
use militar::inspeccion::Objetivo;
use militar::presencia::Ubicacion;
use objetos::datos::Hueco;
use mercenarios::{Objetivo as ObjetivoMercenario, TipoOrden, Trabajo};
use politica::sigilo::Sigilo;
use politica::Grupos;

/// Lo que se puede atacar (`OrdenAtacar.Objetivo`, Combate §2): una columna, una caravana, un campamento de bandidos, una plaza, un pueblo extractor o
/// una avanzada.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjetivoAtaque {
    Ejercito(u64),
    Caravana(u64),
    Campamento(u64),
    Asentamiento(u64),
    Pueblo(u64),
    Avanzada(u64),
}

fn objetivo_de_ataque_escribir(w: &mut Escritor, o: &ObjetivoAtaque) {
    let (tag, id) = match *o {
        ObjetivoAtaque::Ejercito(x) => (0, x),
        ObjetivoAtaque::Caravana(x) => (1, x),
        ObjetivoAtaque::Campamento(x) => (2, x),
        ObjetivoAtaque::Asentamiento(x) => (3, x),
        ObjetivoAtaque::Pueblo(x) => (4, x),
        ObjetivoAtaque::Avanzada(x) => (5, x),
    };
    w.u8(tag);
    w.u64(id);
}

fn objetivo_de_ataque_leer(r: &mut Lector) -> Result<ObjetivoAtaque, ErrorFormato> {
    let (tag, id) = (r.u8()?, r.u64()?);
    Ok(match tag {
        0 => ObjetivoAtaque::Ejercito(id),
        1 => ObjetivoAtaque::Caravana(id),
        2 => ObjetivoAtaque::Campamento(id),
        3 => ObjetivoAtaque::Asentamiento(id),
        4 => ObjetivoAtaque::Pueblo(id),
        5 => ObjetivoAtaque::Avanzada(id),
        _ => return Err(ErrorFormato("objetivo de ataque desconocido")),
    })
}

/// Acción sobre el reloj de mundo (`OrdenControlarReloj`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccionReloj {
    Pausar,
    Reanudar,
    /// Segundos de mundo por segundo real × 1000.
    FijarFactor(u32),
    /// Adelanta el mundo hasta ese instante sin esperar (modo acelerado).
    AvanzarHasta(Instante),
}

/// El nombre más largo de un héroe, en caracteres (2026-10-27).
pub const NOMBRE_HEROE_MAX: usize = 24;

/// La `peticion_id` más larga, en bytes: se guarda para la idempotencia (`Reglas::limite_idempotencia` por actor), así que no puede crecer sin tope.
pub const PETICION_ID_MAX: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Comando {
    /// Alta de una columna con su héroe de campo (de la cuenta dada, sin residencia ni loadout), quieta en `posicion`. Andamiaje de administración para
    /// escenarios y pruebas: la columna nace como ejército de un participante con la velocidad fija dada (`Ejercito::velocidad_fija`); salir de verdad es
    /// `SalirAlMundo`, `MovilizarEjercito` y `SalirDelCampamento`. Solo administración.
    CrearEjercito { cuenta: String, faccion: u32, posicion: Punto, velocidad: Mil, viveres: Mil },
    /// Marcha desde la posición real al instante de la orden.
    MarcharA { ejercito: u64, destino: Punto },
    /// Cancela la marcha: la columna se queda donde está.
    Estacionar { ejercito: u64 },
    /// Pone o quita la marcha forzada de la columna (Movimiento_Ejercitos §2.3): sigue puesta hasta que se quita.
    MarchaForzada { ejercito: u64, activa: bool },
    /// Solo administración.
    Reloj(AccionReloj),
    /// Nivel de una Facción (fija su cap de fundación). Solo administración; lo sustituirá la experiencia de Facción.
    FijarNivelFaccion { faccion: u32, nivel: u32 },
    /// Engancha una Caravana de Fundación a la columna. Solo administración; lo sustituirán la compra en un campamento y el
    /// lanzamiento desde una plaza.
    DarCaravanaFundacion { ejercito: u64 },
    /// Funda una plaza donde está la columna, gastando su caravana (Doc 1.8).
    Fundar { ejercito: u64 },
    /// Un fundador que reside en una plaza contesta al aviso de la fundación pendiente de su columna si se muda a la plaza nueva (`mudarse`) o se queda donde reside (Víctor,
    /// 2026-12-11; código extendido 206, subcódigo 58; orden 250 del contrato). Quien no contesta en 60 s no se muda.
    ResponderMudanzaAlFundar { heroe: u64, mudarse: bool },
    /// El Líder cancela la fundación pendiente de su columna: no se funda ni se gasta nada (Víctor, 2026-12-11; código extendido 206, subcódigo 59; orden 251 del contrato).
    CancelarFundacionPendiente { heroe: u64 },
    /// Sube el nivel de una plaza (y con él el techo de su zona). Solo administración; lo sustituirá el ascenso.
    FijarNivelAsentamiento { asentamiento: u64, nivel: u32 },
    /// Un edificio completado agranda la zona de su plaza (`crecimiento_por_edificio`, hasta el techo del nivel). Solo
    /// administración; lo llamará la construcción.
    AgrandarZona { asentamiento: u64 },
    /// Una Leñera pide su parcela de bosque (Doc 1.9c). Solo administración; lo llamará la construcción.
    ReclamarParcela { asentamiento: u64 },
    /// Una Leñera destruida devuelve su parcela. Solo administración.
    SoltarParcela { asentamiento: u64, parcela: u32 },
    // ── Economía y construcción de una plaza (Economia_Construccion §13). Las puede dar la administración o quien sea propietario de
    //    alguna columna de la Facción de la plaza; los cargos (Gobernador, Maestro de Obras, Tesorero) los traerá el sistema de residentes. ──
    /// Encola un edificio (paga el coste completo al encolar). `creadas` lleva el id del edificio nuevo.
    AnadirEdificio { asentamiento: u64, tipo: Tipo },
    /// Saca de la cola un edificio que aún no empezó y devuelve su coste.
    QuitarDeCola { asentamiento: u64, edificio: u32 },
    /// Cancela la obra en curso de un edificio sin devolver nada (2026-11-06): el que se construye (o se reconstruye) desaparece y una
    /// mejora se abandona con el edificio en su nivel.
    CancelarConstruccion { asentamiento: u64, edificio: u32 },
    /// Sube o baja un puesto en la cola de obras.
    MoverEnCola { asentamiento: u64, edificio: u32, arriba: bool },
    /// Mejora un edificio activo al siguiente nivel interno.
    MejorarEdificio { asentamiento: u64, edificio: u32 },
    /// Compra el buey de un molino (tanda 69 §10): cobra el precio del buey de una caravana del almacén de la plaza y el molino produce el doble.
    AsignarBuey { asentamiento: u64, edificio: u32 },
    /// Elige la receta activa de un taller con varias recetas (`Tipo::de_una_receta`), por el recurso que produce (`insumo` es el nombre de la orden): cada uno trabaja una sola;
    /// la bodega y la prensa, además, dentro del tope de recetas distintas de la plaza (`TALLERES_DE_UNA_RECETA`, 2026-11-09).
    ElegirReceta { asentamiento: u64, edificio: u32, insumo: Recurso },
    /// Pausa o reanuda la auto-construcción (solo la detección de necesidades nuevas).
    AlternarAutoConstruccion { asentamiento: u64, pausada: bool },
    /// Para o reanuda una receta por el recurso que produce, en todos los talleres.
    AlternarReceta { asentamiento: u64, recurso: Recurso, pausada: bool },
    /// Pausa o reanuda el consumo de un bien de comida en la plaza (2026-11-10): con él pausado, ni la población ni la guarnición lo comen, y se puede guardar para venderlo. Solo los
    /// bienes de `BIENES_DE_CONSUMO` (nunca el trigo). El Gobernador o el Tesorero.
    PausarConsumo { asentamiento: u64, recurso: Recurso, pausado: bool },
    /// Elige la política alimentaria de la plaza (Economia_Construccion §9.2). Tras cada cambio hay que esperar el enfriamiento; la misma política es `SinCambios`. El Gobernador o el Tesorero.
    ElegirPoliticaAlimentaria { asentamiento: u64, politica: PoliticaAlimentaria },
    /// Celebra una fiesta en la plaza (Orden_Publico §11; código extendido 206, subcódigo 65; orden 257 del contrato): cobra su coste de una vez y suma al orden `duracion`.
    /// Una a la vez, con descanso después. El Gobernador o el Tesorero.
    CelebrarFiesta { asentamiento: u64, fiesta: Fiesta },
    /// Reserva manual del Tesorero para un recurso (milésimas; se recorta al máximo).
    CalibrarReserva { asentamiento: u64, recurso: Recurso, valor: Mil },
    /// Pide la subida al nivel siguiente (obra de ascenso).
    SolicitarAscenso { asentamiento: u64 },
    /// Activa una política con la duración por defecto, en el cargo indicado.
    ActivarPolitica { asentamiento: u64, politica: String, cargo: Cargo },
    // ── Comercio (Comercio_Caravanas §4-§5, §8). Las puede dar la administración o el propietario de alguna columna de la Facción de la plaza
    //    (en el trueque, la del lado al que le toca); los cargos, la residencia y la presencia vendrán del sistema de héroes y residentes. ──
    /// Propone un trueque de `a` a `b`: `lineas_a` salen de A, `lineas_b` de B. `creadas` lleva el id del acuerdo.
    ProponerTrueque { a: u64, b: u64, lineas_a: Vec<(Recurso, Mil)>, lineas_b: Vec<(Recurso, Mil)> },
    /// Acepta una propuesta (la plaza B): el plazo para cumplir se cuenta desde el sí.
    AceptarTrueque { acuerdo: u64 },
    /// Rechaza una propuesta (la plaza B).
    RechazarTrueque { acuerdo: u64 },
    /// La plaza que propuso un trueque lo retira antes de que lo acepten (2026-12-12).
    RetirarTrueque { acuerdo: u64 },
    /// «Recuperar» (Orden_Publico §8.4, 2026-12-13; código extendido 206, subcódigo 64; orden 256 del contrato): un héroe de la Facción dueña, con su columna junto al pueblo o la atalaya OCUPADOS (`objetivo`:
    /// solo `Pueblo` o `Avanzada`), abre la convocatoria de 30 s de la lucha contra los rebeldes. La cancela con `CancelarBatalla`.
    RecuperarEstructura { heroe: u64, objetivo: ObjetivoAtaque },
    /// Coloca una orden de compra o de venta en el mercado de la plaza. `precio` `None` = el de referencia. `creadas` lleva el id de la orden.
    ColocarOrdenMercado { asentamiento: u64, venta: bool, recurso: Recurso, cantidad: Mil, precio: Option<i64> },
    /// Retira una orden activa antes de su plazo (no figura en el documento de mecánicas: lo pidió el autor al encargar la fase 3B-1).
    CancelarOrdenMercado { orden: u64 },
    /// El Líder de la columna toma una orden en el mostrador de la plaza, con su columna en la puerta.
    ComerciarEnPlaza { ejercito: u64, orden: u64, cantidad: Mil },
    /// Crea un casco de caravana comercial en la plaza (Mercado activo, cooldown y cupo). `creadas` lleva el id de la caravana.
    CrearCaravana { asentamiento: u64 },
    /// Fabrica un carro (sin animal) y lo monta en la caravana, pagando del almacén de su origen.
    AnadirCarro { caravana: u64, tipo: TipoCarro },
    /// Compra un animal (oro del almacén del origen) para el carro `carro` de la caravana.
    AnadirAnimal { caravana: u64, carro: u32, animal: Animal },
    /// Pasa el carro `carro` (con su animal) de la caravana `de` a la caravana `a`, del mismo origen.
    MoverCarro { de: u64, a: u64, carro: u32 },
    /// Quita el carro `carro` de una caravana comercial disponible y sin carga: queda libre en su plaza (con su animal) y sigue contando en el cupo de carros.
    QuitarCarro { caravana: u64, carro: u32 },
    /// Monta en una caravana comercial disponible el carro libre `carro` (su índice en los libres de la plaza de la caravana).
    AsignarCarroLibre { caravana: u64, carro: u32 },
    /// Destruye el carro libre `carro` de la plaza, sin devolver nada.
    DestruirCarroLibre { asentamiento: u64, carro: u32 },
    /// Descarta una caravana comercial en el taller (2026-12-12): desaparece con sus carros y animales, sin devolver nada; su escolta queda libre y su cupo de caravanas, también.
    DisolverCaravana { caravana: u64 },
    /// Lleva al taller una caravana comercial disponible y en su origen, para armarla de nuevo (2026-12-12; código extendido 206, subcódigo 61; orden 253 del contrato).
    LlevarCaravanaAlTaller { caravana: u64 },
    /// Saca del taller una caravana (2026-12-12; código extendido 206, subcódigo 62; orden 254 del contrato): queda disponible; exige al menos un carro con su animal.
    TerminarCaravana { caravana: u64 },
    /// Pone o quita `reservadaManual` (fuera del reparto automático).
    ReservarCaravana { caravana: u64, reservada: bool },
    /// Le cambia el nombre a una caravana comercial (`renombrarCaravana`, 2026-11-02, pedido del autor): recortado; vacío, se queda sin nombre (se muestra su id); como mucho los
    /// caracteres del nombre de una plaza y sin mirar si otra se llama igual.
    RenombrarCaravana { caravana: u64, nombre: String },
    /// Lanza a mano una caravana: reserva la carga del almacén y queda `preparando` (o sale ya, con un solo carro y sin `salir_en`).
    /// `escolta`: el héroe que cede y sus escuadras, cedidas en el mismo lanzamiento como con `AsignarEscolta` (paridad P5, `escoltaEscuadronIds`).
    PrepararCaravana { caravana: u64, destino: u64, carga: Vec<(Recurso, Mil)>, salir_en: Option<Instante>, escolta: Option<(u64, Vec<u64>)> },
    /// Cancela una caravana `preparando`: la carga vuelve al almacén de su origen (topada por su capacidad).
    CancelarCaravana { caravana: u64 },
    /// Carga o descarga una caravana aparcada contra el almacén de la plaza que la hospeda.
    MoverCargaAparcada { caravana: u64, recurso: Recurso, cantidad: Mil, cargar: bool },
    /// Manda una caravana aparcada a su origen: vacía, al instante; con carga, viajando (vuelca lo que lleva al llegar).
    EnviarCaravanaAlOrigen { caravana: u64 },
    /// Entrega manual de una caravana adjunta a la columna, a la puerta de la plaza que recibe (§4.5).
    EntregarDeCaravana { ejercito: u64, caravana: u64, acuerdo: u64 },
    // ── Andamiaje de administración, provisional hasta que existan los sistemas que lo sustituyen. ──
    /// Añade recursos al almacén de una plaza (fuera del diseño: no es una fuente de juego). Solo administración.
    DarRecursos { asentamiento: u64, recurso: Recurso, cantidad: Mil },
    /// Añade al carro de una columna. Solo administración: es la fuente de carga de las columnas hasta que el botín del combate (fase 4D) cargue los carros;
    /// los jugadores cargan su carro al salir de un lugar.
    DarSuministro { ejercito: u64, recurso: Recurso, cantidad: Mil },
    /// Engancha una caravana `disponible` o `aparcada` a una columna de su Facción que está a la puerta de la plaza donde la caravana está
    /// (Movimiento_Ejercitos §9). La columna pasa a viajar a la velocidad de su elemento más lento y la caravana va con ella.
    AdjuntarCaravana { caravana: u64, ejercito: u64 },
    // ── Mercado de los campamentos de mercenarios (Comercio_Caravanas §9). `campamento` es el índice del artefacto de mundo; el héroe debe estar
    //    dentro del campamento o con su columna a la puerta. ──
    /// Compra `cantidad` (se sirven unidades enteras) de un bien. Un héroe residente compra con cupo diario y, por defecto, paga de su almacén personal y
    /// guarda allí la compra; uno visitante paga con el oro del carro que lleva, lleva la compra al carro y no compra trigo. `pagar_con` (2026-11-02) elige el
    /// lado: con `Carro`, también el residente paga con el carro que lleva y lo lleva a él (sin trigo, que no va al carro); `None` = el de siempre.
    ComprarEnCampamento { heroe: u64, campamento: u32, recurso: Recurso, cantidad: Mil, pagar_con: Option<PagarCon> },
    /// Llena los víveres del héroe (los de su columna, si va en una), gratis y sin gastar el stock del mercado.
    RepostarEnCampamento { heroe: u64, campamento: u32 },
    // ── Andamiaje de administración, provisional hasta el sistema político (residencia, ciudadanía y almacén personal) y el de columnas. ──
    /// Fija (o quita, con `None`) la residencia del héroe: una plaza o un campamento. Al mudarse suelta la guarnición.
    /// Solo administración; lo sustituirán `cambiarResidencia`, `residirEnCampamento` y la fundación.
    FijarResidencia { heroe: u64, residencia: Option<Residencia> },
    /// Añade al almacén personal de un héroe con residencia. Solo administración; lo sustituirá `guardarEnAlmacenPersonal` con las columnas.
    DarAlmacenPersonal { heroe: u64, recurso: Recurso, cantidad: Mil },
    // ── Pueblos extractores y obras de mapa (Economia_Construccion §14, Doc 4.2.2). Las puede dar la administración o el propietario de alguna
    //    columna de la Facción de la plaza madre (el Gobernador o el Maestro de Obras presentes vendrán del sistema de héroes y residentes); la
    //    entrega de materiales, el propietario de una columna de esa Facción a la puerta de la obra. ──
    /// Marca la obra de un pueblo extractor sobre un nodo de la zona de la plaza madre: queda «pendiente de materiales» y ocupa cupo. `creadas`
    /// lleva el id del pueblo.
    MarcarPueblo { asentamiento: u64, nodo: u32 },
    /// La columna entrega a la obra pendiente los materiales que lleva (su carro y sus caravanas adjuntas), con la columna a la puerta.
    EntregarMateriales { ejercito: u64, pueblo: u64 },
    /// Cancela la obra o destruye el pueblo a mano: libera el cupo y no recupera nada (ni lo entregado ni lo almacenado).
    DestruirPueblo { pueblo: u64 },
    /// Cancela la obra de un pueblo (2026-11-19, `cancelarObra` del contrato): la de levantarlo, como `DestruirPueblo`, o la subida de nivel de uno activo, que sigue en su nivel. No
    /// recupera nada de lo entregado. El Gobernador o el Maestro de Obras de la madre, dentro de ella, dentro del pueblo o con su columna a su puerta.
    CancelarObraDePueblo { pueblo: u64 },
    /// Compra en la plaza madre un carro de acarreo nuevo (carro + buey) para un pueblo que se quedó sin él.
    ReponerCarro { pueblo: u64 },
    /// Cambia el carro básico de acarreo de un pueblo por uno reforzado (800), pagando su coste de la madre; solo con Carpintería activa en ella y con el carro en casa.
    MejorarCarro { pueblo: u64 },
    /// Marca la obra de una aldea agrícola de `cultivo` en un punto de la zona de la plaza madre (§14.2; el cultivo, tanda 69 §12): queda «pendiente de
    /// materiales» y ocupa cupo. `creadas` lleva el id del pueblo.
    MarcarAldea { asentamiento: u64, punto: Punto, cultivo: Cultivo },
    /// Marca la subida de nivel de una aldea agrícola activa: otra obra de mapa pendiente de materiales, que se entregan con `EntregarMateriales`.
    MejorarAldea { pueblo: u64 },
    // ── Héroes y tropa (Heroe_Y_Tropa, Campamentos_Mercenarios §5-§6). Las da la cuenta del héroe o la administración; la cuenta solo manda en
    //    los suyos. Un héroe fuera del mundo solo puede conectarse. ──
    /// Crea el héroe de una cuenta dentro de un campamento de mercenarios, donde reside. `creadas` lleva su id. El controlador `Bot` solo lo
    /// pone la administración. `nombre`: el que eligió el jugador (ya validado: sin espacios a los lados, de 1 a [`NOMBRE_HEROE_MAX`] caracteres); sin él, «Héroe N».
    /// `clase`: una de `CLASES_HEROE` (Heroe_Y_Tropa §3); nace con su equipo inicial puesto. `aspecto`: el género y las piezas del avatar que eligió en Conquest
    /// (2026-11-13); cada pieza, vacía o con forma de id ([`Aspecto::pieza_valida`]).
    CrearHeroe { cuenta: String, campamento: u32, controlador: Controlador, nombre: Option<String>, clase: String, aspecto: Aspecto },
    /// Recluta tropa en una plaza (las 11 condiciones de `reclutarTropa`) o repone la escuadra que ya se tiene. `creadas` lleva el id de la
    /// escuadra si es nueva.
    ReclutarTropa { asentamiento: u64, heroe: u64, tropa: Tropa },
    /// Repone hasta completa una escuadra propia **cedida** (en la guarnición de una plaza, un pueblo, una aldea o una avanzada, o de escolta de una caravana), desde donde esté el héroe: paga de su
    /// almacén personal y toma la población de su residencia, como reclutar esa tropa allí, y los soldados aparecen al instante donde está la escuadra (playtest del 2026-12-07, §4; código 248).
    ReponerCedida { heroe: u64, escuadra: u64 },
    /// Recluta tropa en el campamento donde reside el héroe, con el oro de su almacén personal o el de su columna. `creadas` lleva el id de la
    /// escuadra si es nueva.
    ReclutarEnCampamento { heroe: u64, tropa: Tropa, pagar_con: PagarCon },
    /// Guarda un loadout (nuevo si `loadout` es `None`) o reescribe uno. `creadas` lleva el id del nuevo.
    GuardarLoadout { heroe: u64, loadout: Option<u64>, nombre: String, escuadras: Vec<u64>, activo: Option<bool> },
    BorrarLoadout { heroe: u64, loadout: u64 },
    /// Reparte puntos de atributo (cada punto suma 1). Todo o nada.
    RepartirPuntos { heroe: u64, fuerza: i64, destreza: i64, armadura: i64, vitalidad: i64 },
    /// Pone las escuadras pedidas primero, en ese orden: el orden en que entran en combate.
    OrdenarEscuadras { heroe: u64, escuadras: Vec<u64> },
    /// Elige la familia de formación de una escuadra propia, por su id de `FORMACIONES` (Heroe_Y_Tropa §10.4, 2026-11-11).
    ElegirFormacion { heroe: u64, escuadra: u64, formacion: String },
    /// Se pone la pieza de la casilla `casilla` de su mochila (Objetos_Del_Heroe §3.2); lo que estaba en el hueco va a la mochila. Dentro de una plaza, un pueblo o un
    /// campamento (D2).
    EquiparObjeto { heroe: u64, casilla: u32 },
    /// Se quita lo del hueco a la mochila (el arma no se quita), donde se puede equipar (D2).
    DesequiparObjeto { heroe: u64, hueco: Hueco },
    /// Pasa `cantidad` de la casilla `casilla` de su mochila a su almacén de objetos, dentro de su residencia (D22).
    GuardarObjeto { heroe: u64, casilla: u32, cantidad: u32 },
    /// Pasa `cantidad` de la casilla `casilla` de su almacén de objetos a su mochila, dentro de su residencia (D22).
    SacarObjeto { heroe: u64, casilla: u32, cantidad: u32 },
    /// Compra en la Armería de la plaza donde está dentro una pieza del catálogo `OBJETOS`, al 100 %, con sus monedas (D1, Objetos_Del_Heroe §3.3).
    ComprarObjeto { heroe: u64, objeto: String },
    /// Vende a la Armería de la plaza donde está dentro `cantidad` de la casilla `casilla` de su mochila, a `ventaPct` de la ficha (D1 y D18).
    VenderObjeto { heroe: u64, casilla: u32, cantidad: u32 },
    /// Forja una pieza en la Armería de la plaza donde está dentro, si su forja está abierta a su grupo (Heroe_Y_Tropa §4.6): el plano y los crisoles de su mochila; los
    /// materiales, en su residencia del almacén personal y lo que falte del carro, y en otra plaza del carro con el que entró; el impuesto, de sus monedas al fondo.
    ForjarObjeto { heroe: u64, objeto: String },
    /// Usa el consumible de la casilla `casilla` de su mochila, donde se puede equipar (D2); `escuadra`, la suya que recibe una medalla de tropa (Objetos_Del_Heroe §3.5).
    UsarObjeto { heroe: u64, casilla: u32, escuadra: Option<u64> },
    /// El Tesorero o el Gobernador de la plaza, residente y dentro, abre o cierra su forja a un grupo de fuera (aliados, neutrales o enemigos; nunca los Aedas) y le fija el
    /// recargo sobre el impuesto, uno de `OBJETOS.forja.recargosPct` (Heroe_Y_Tropa §4.6).
    ConfigurarForja { asentamiento: u64, grupo: politica::Grupo, abierta: bool, recargo_pct: u32 },
    /// Entrega una escuadra del campamento a la guarnición de la plaza donde reside el héroe, dentro de su cupo.
    AsignarGuarnicion { heroe: u64, escuadra: u64 },
    RetirarGuarnicion { heroe: u64, escuadra: u64 },
    /// Pasa trigo del carro a los víveres de la columna del héroe (nunca al revés): `min(pedido, trigo del carro, hueco)`.
    PasarAViveres { heroe: u64, cantidad: Mil },
    /// Cede escuadras del héroe (que reside en el origen) como escolta de una caravana parada en su origen.
    AsignarEscolta { caravana: u64, heroe: u64, escuadras: Vec<u64> },
    /// Retira la escolta que cedió el héroe (todas sus cedidas si `escuadras` es `None`).
    QuitarEscolta { caravana: u64, heroe: u64, escuadras: Option<Vec<u64>> },
    /// Quien arma la caravana, parada en su origen (`Disponible`, o `Esperando` con encargo), mete en ella a un mercenario presente en la plaza, de su Séquito o del pool que puede mandar: entra con su columna
    /// entera, fuera del mapa, sin gastar el cupo de Liderazgo de la escolta de tropas (Peticiones del playtest 2026-12-07, §7; código 163).
    AnadirMercenarioACaravana { heroe: u64, caravana: u64, mercenario: u64 },
    /// Quien lo puso (su comandante o quien firmó su contrato de plaza) saca a `mercenario` de la caravana: en el origen queda en la plaza; en ruta, en el mapa donde esté la caravana (código 166).
    QuitarMercenarioDeCaravana { heroe: u64, caravana: u64, mercenario: u64 },
    /// Lo da el motor al mercenario con la orden `guardar` de esa caravana: entra en ella desde la plaza de su origen o, en el mapa, a `radioEncuentro` (código 167; no es una orden de sesión).
    EntrarEnCaravana { heroe: u64, caravana: u64 },
    /// Pide salir del mundo: el evento de salida vence a `retardoDesconexionMs` (la caída del cliente; la manda el servidor al cerrarse el socket del jugador).
    Desconectarse { heroe: u64 },
    /// Cancela la salida pendiente o vuelve al mundo.
    Conectarse { heroe: u64 },
    /// Sale del mundo ya: quien cierra sesión desde el cliente no espera `retardoDesconexionMs` ni se aplaza aunque le persigan; en batalla, sale al acabarla
    /// (decisión del autor del 2026-11-02).
    CerrarSesion { heroe: u64 },
    // ── Andamiaje de administración, provisional hasta que existan los sistemas que lo sustituyen. ──
    /// Da a la Facción esas tecnologías (sustituye a las que tenía), además de las de arranque. Solo administración; lo sustituirá el sistema 6.
    FijarTecnologias { faccion: u32, tecnologias: Vec<String> },
    /// Fija la Facción de la que es ciudadano el héroe. Solo administración; la ciudadanía es del sistema político.
    FijarFaccionDeHeroe { heroe: u64, faccion: Option<u32> },
    /// Coloca al héroe en una plaza, un campamento o una columna (que no lleve ya a otro héroe). Solo administración; lo sustituirán
    /// `salirAlMundo`, `entrarEnAsentamiento`, `entrarEnCampamento` y `salirDelCampamento` con las columnas.
    ColocarHeroe { heroe: u64, ubicacion: Ubicacion },
    /// Hiere al héroe (`heridoMinutos`). Solo administración; lo hará el combate.
    HerirHeroe { heroe: u64 },
    // ── Columnas (Movimiento_Ejercitos, Presencia_Y_Convocatoria). Las da la cuenta del héroe o la administración; las que nombran un ejército las da
    //    su Líder o, donde se dice, cualquiera de sus participantes. Sale y entra el héroe con su columna: `creadas` lleva el id de la columna que nace. ──
    /// Sale a lo suyo desde su residencia (una plaza): columna personal quieta en la puerta, con las escuadras y la carga que elige (puede salir sin tropa).
    SalirAlMundo { asentamiento: u64, heroe: u64, escuadras: Vec<u64>, carga: Vec<(Recurso, Mil)> },
    /// Sale como ejército desde su residencia (al menos una escuadra), con la política de unión que fija y no cambia. `caravana_fundacion`: una Caravana de Fundación de su Facción que
    /// espera dentro de la plaza y se lleva al salir (Fundacion_Y_Refundacion §6.1); el héroe pasa a ser su titular.
    MovilizarEjercito { asentamiento: u64, heroe: u64, escuadras: Vec<u64>, carga: Vec<(Recurso, Mil)>, politica: Politica, caravana_fundacion: Option<u64> },
    /// Sale de un campamento de mercenarios: el residente elige tropa y carga de su almacén personal (y recibe la ración gratis) y se lleva el carro que
    /// trajo; el visitante sale con todo lo que entró (su columna). Con política distinta de `Rechazar` sale como ejército y puede llevarse una Caravana de Fundación de su Facción que espera
    /// en el campamento (`caravana_fundacion`, como en `MovilizarEjercito`).
    SalirDelCampamento { campamento: u32, heroe: u64, escuadras: Vec<u64>, carga: Vec<(Recurso, Mil)>, politica: Politica, caravana_fundacion: Option<u64> },
    /// Entra en una plaza, a cuya puerta está, con todo lo suyo (tropa, carro, víveres y caravanas adjuntas): si la plaza le abre su puerta según su relación (la
    /// misma Facción y los residentes, siempre). En su residencia la tropa vuelve al campamento y el carro se queda con él; de visita todo queda en su columna, dentro.
    EntrarEnAsentamiento { asentamiento: u64, heroe: u64 },
    /// Sale de una plaza ajena con todo lo que entró (su columna vuelve al mapa, en la puerta).
    SalirDeAsentamiento { asentamiento: u64, heroe: u64 },
    /// Un ejército, a la puerta de una plaza que le abre su puerta, entra con todo (caravanas adjuntas incluidas, sean de donde sean) y se desarma; cada héroe entra
    /// como lo haría solo. Solo su Líder.
    Guarnecer { asentamiento: u64, heroe: u64 },
    /// Entra en un campamento de mercenarios con todo lo suyo (solo, o el ejército entero desarmándose; solo su Líder).
    EntrarEnCampamento { campamento: u32, heroe: u64 },
    /// Se suma, desde su plaza, a un ejército que pasa por su puerta, con las escuadras y la carga que saca.
    UnirseAEjercito { asentamiento: u64, heroe: u64, ejercito: u64, escuadras: Vec<u64>, carga: Vec<(Recurso, Mil)> },
    /// Se une en campo con su columna personal a un ejército o a una formación (a ≤ `radioEncuentro`); con `Preguntar` deja una petición de 10 s.
    UnirseEnCampo { heroe: u64, ejercito: u64 },
    /// El Líder acepta o rechaza la petición de unión de `solicitante`.
    ResponderPeticionDeUnion { heroe: u64, ejercito: u64, solicitante: u64, aceptar: bool },
    /// Sale del ejército con lo suyo y nace como columna personal donde estaba. `creadas` lleva la columna.
    SepararseDelEjercito { heroe: u64 },
    /// El Líder cede el mando a otro participante.
    CederLiderazgo { heroe: u64, sucesor: u64 },
    /// Una columna personal sola organiza un ejército en campo: queda quieta esperando a ser tres.
    OrganizarEjercito { heroe: u64, politica: Politica },
    /// El Líder deshace su formación.
    CancelarFormacion { heroe: u64 },
    /// El Líder llena los víveres de la columna en la puerta de una plaza que le abre su almacén.
    Repostar { heroe: u64, asentamiento: u64 },
    /// Convoca un ejército dentro del lugar donde está. `creadas` lleva la convocatoria.
    ConvocarEjercito { heroe: u64, escuadras: Vec<u64>, carga: Vec<(Recurso, Mil)>, politica: Politica },
    UnirseAConvocatoria { heroe: u64, convocatoria: u64, escuadras: Vec<u64>, carga: Vec<(Recurso, Mil)> },
    ResponderPeticionDeConvocatoria { heroe: u64, convocatoria: u64, solicitante: u64, aceptar: bool },
    CambiarSeleccionDeConvocatoria { heroe: u64, escuadras: Vec<u64>, carga: Vec<(Recurso, Mil)> },
    SepararseDeConvocatoria { heroe: u64 },
    CancelarConvocatoria { heroe: u64 },
    /// El Líder parte con los que siguen dentro: todo o nada. `creadas` lleva el ejército.
    PartirConvocatoria { heroe: u64, caravana_fundacion: Option<u64> },
    // ── Encuentros, persecución e inspección (Movimiento_Ejercitos §7 y §12, fase 4C). ──
    /// El Líder de la columna sale en persecución de otra columna o de una caravana que **ve** (a ≤ el alcance de vista de su columna). `Objetivo::Asentamiento`
    /// no se persigue.
    Perseguir { heroe: u64, objetivo: Objetivo },
    /// Suelta la presa. La columna sigue su plan hasta donde estaba yendo y acampa.
    DejarDePerseguir { heroe: u64 },
    /// Mira de cerca (a ≤ `radioInspeccion`) una columna, una caravana o una plaza ajena: queda un informe en el héroe y el observado recibe aviso.
    Inspeccionar { heroe: u64, objetivo: Objetivo },
    /// Fija (o quita, con `None`) la relación entre dos Facciones. Solo administración; lo sustituirá el sistema político (5).
    FijarRelacion { a: u32, b: u32, relacion: Option<Relacion> },
    // ── Combate con números (Combate §2-§10, fase 4D). ──
    /// La columna del héroe (sano y a bordo) ataca lo que tiene delante, a ≤ `radioEncuentro`. Toda agresión entre Facciones exige guerra: sin ella la
    /// orden se rechaza, salvo con `declara_guerra`, que la declara (sin arrastre hasta el sistema político). Se resuelve con números: no hay batalla de Unity
    /// hasta la fase 4E. `creadas` va vacío.
    Atacar { heroe: u64, objetivo: ObjetivoAtaque, declara_guerra: bool },
    /// Coloca un campamento de bandidos de ese nivel (1 a 3) en el mapa, donde se pida. Solo administración; para escenarios y pruebas (los de verdad
    /// aparecen solos). `creadas` lleva su id.
    ColocarBandidos { posicion: Punto, nivel: u8 },
    /// Da al héroe una escuadra de `cantidad` soldados de esa tropa (nivel 1, la moral al máximo), sin pagar ni mirar el Liderazgo: en su columna si va a
    /// bordo y, si no, en su campamento. Solo administración; para escenarios y pruebas, igual que `CrearEjercito`. `creadas` lleva su id.
    DarEscuadra { heroe: u64, tropa: Tropa, cantidad: i64 },
    /// Da al héroe `cantidad` monedas (2026-11-16). Solo administración; para pruebas.
    DarMonedas { heroe: u64, cantidad: i64 },
    /// Añade `cantidad` monedas al fondo de la plaza (el del impuesto de su forja, el que paga contratos de mercenarios desde su Taberna; 2026-11-16). Solo administración; para pruebas.
    DarFondoMonedas { asentamiento: u64, cantidad: i64 },
    /// Coloca un Aeda en la plaza (2026-11-16): con `residente`, uno residente nuevo (el cupo de la plaza sigue mandando en su siguiente revisión); sin él, el itinerante más
    /// cercano para allí con su estancia entera (si no hay ninguno, nace uno). Solo administración; para pruebas. `creadas` lleva el número del Aeda.
    ColocarAeda { asentamiento: u64, residente: bool },
    // ── Batallas de Unity (Batalla_Unity_Ciclo, fase 4E). No hay orden para abrirlas: las abre `Atacar` cuando el proceso tiene servidores de batalla
    //    (`Reglas::batallas_en_unity`), sea cual sea quien combata (bot contra bot también). `batalla` es el id de la partida (`Batalla::id`); el contrato lo nombra con
    //    su UUID (`uuid_de_batalla`). ──
    /// Pone a un héroe como humano o como bot. Solo administración; para escenarios y pruebas: los héroes de `CrearEjercito` nacen bot.
    FijarControlador { heroe: u64, controlador: Controlador },
    /// La columna del héroe entra en una batalla activa, en el bando que le toca (`lado` solo es obligatorio en una persecución). No lleva candado de batalla.
    /// `escuadras` (2026-11-16): con qué entra quien defiende desde **dentro** (el residente de su plaza, de las de su campamento y dentro de su Liderazgo; el visitante, de las
    /// de su columna); vacía, con lo de siempre (su loadout activo o su columna entera). Desde fuera entra la columna entera y no se elige.
    UnirseABatalla { heroe: u64, batalla: u64, lado: Option<Lado>, escuadras: Vec<u64> },
    /// Quien la inició se echa atrás antes de que empiece la partida: nadie pierde nada. No lleva candado de batalla.
    CancelarBatalla { heroe: u64, batalla: u64 },
    /// El héroe se baja de la batalla antes de que empiece la partida (2026-11-16): sin castigo y con su columna tal cual; la batalla sigue para los demás y solo se cancela si no
    /// queda ningún humano o el atacante se queda sin héroes. No lleva candado de batalla.
    BajarseDeBatalla { heroe: u64, batalla: u64 },
    /// El héroe que ya combate en la batalla cambia sus escuadras elegidas antes de que empiece la partida (2026-11-16): las de la preparación de quien entró de oficio, como el
    /// residente que defiende su plaza. Mismas reglas que `UnirseABatalla.escuadras`; solo esta batalla, sin tocar el loadout. No lleva candado de batalla.
    ElegirEscuadrasDeBatalla { heroe: u64, batalla: u64, escuadras: Vec<u64> },
    // Lo que manda el servidor de batalla (§8): no es una orden de jugador sino un mensaje de Conquest con la credencial del servidor, y el actor de la petición
    // es `batalla-servidor:<id>` (`Peticion::de_servidor_de_batalla`). Repetir uno ya aplicado no cambia nada (`SinCambios`).
    RegistrarAsignacion { batalla: u64, asignacion: Asignacion },
    ConfirmarInicio { batalla: u64, intento: String, revision: u32 },
    RegistrarTokens { batalla: u64, intento: String, tokens: Vec<Token> },
    RegistrarSalida { batalla: u64, salida: SalidaBatalla },
    AplicarResultado { batalla: u64, resultado: ResultadoDeBatalla },
    // ── Avanzadas (Doc 5.17, Economia_Construccion §14.1, fase 4F). Las da el héroe (ciudadano de la Facción de la plaza madre) o la administración; la entrega
    //    y el depósito, el propietario de una columna de esa Facción a la puerta de la avanzada. `avanzada` es su id de mundo. ──
    /// Marca la atalaya de una avanzada nueva en `posicion`, con la columna del héroe en el sitio: queda «pendiente de materiales» y ocupa cupo. `creadas` lleva
    /// su id.
    ColocarAvanzada { asentamiento: u64, heroe: u64, posicion: Punto },
    /// La columna entrega a la obra de la avanzada (primera obra, mejora o reparación) los materiales que lleva, con la columna a su puerta.
    EntregarMaterialesAAvanzada { ejercito: u64, avanzada: u64 },
    /// Marca la mejora de una avanzada operativa a la etapa siguiente.
    MejorarAvanzada { heroe: u64, avanzada: u64 },
    /// Marca la reparación de unas ruinas de fuerte o ciudadela (también una ciudadela sin dueño, que pasa a la plaza que tiene ahora su zona).
    RepararAvanzada { heroe: u64, avanzada: u64 },
    /// Destruye la avanzada a mano (o cancela su primera obra) para reubicarla: no recupera nada. La ciudadela no.
    DestruirAvanzada { heroe: u64, avanzada: u64 },
    /// El Gobernador de la madre elige la tropa de la guarnición de serie para el escalón al que pertenece (2, 3 o 4), entre las que tiene la Facción.
    ElegirTropaDeAvanzada { heroe: u64, avanzada: u64, tropa: Tropa },
    /// Deja escuadras del héroe (residente de la madre, con su columna a la puerta) en la guarnición de jugadores de la avanzada, dentro de su cupo.
    GuarnecerAvanzada { heroe: u64, avanzada: u64, escuadras: Vec<u64> },
    /// Recoge de la guarnición de la avanzada escuadras del héroe, con su columna a la puerta.
    RetirarDeAvanzada { heroe: u64, avanzada: u64, escuadras: Vec<u64> },
    /// El Líder de la columna, a la puerta de una avanzada con almacén, llena sus víveres con el trigo del almacén.
    RepostarEnAvanzada { heroe: u64, avanzada: u64 },
    /// La columna, a la puerta de la avanzada, descarga `cantidad` de un recurso de su carro (y de sus caravanas adjuntas) en el almacén, hasta donde quepa.
    DepositarEnAvanzada { ejercito: u64, avanzada: u64, recurso: Recurso, cantidad: Mil },
    /// Cancela la mejora o la reparación de la avanzada, en marcha o pendiente de materiales: sin reembolso (lo entregado se pierde) y la avanzada sigue como estaba. La
    /// primera obra no se cancela así: se destruye la avanzada.
    CancelarObraDeAvanzada { heroe: u64, avanzada: u64 },
    // ── Entrar con todo (2026-10-22). El código 117 era `FijarAcceso`, la puerta por relación, alias de `FijarPuerta` desde 5E: retirado en 5H (5E-12); el registro ya no lo lee. ──
    /// El héroe vacía el carro que trajo a su residencia en su almacén personal, hasta donde quepa; lo que no cabe se queda en el carro.
    VaciarCarro { heroe: u64 },
    /// Descarta un recurso tras la confirmación del cliente. Sin cantidad descarta todo ese recurso.
    Desechar { heroe: u64, caravana: Option<u64>, recurso: Recurso, cantidad: Option<Mil> },
    /// Vuelve al instante dentro de su residencia (plaza o campamento de mercenarios) con su columna personal, sin ir a la puerta (Movimiento_Ejercitos, volver a la base).
    VolverABase { heroe: u64 },
    // ── Amigos y bloqueados (Grupos_Y_Chat §5; códigos extendidos 73 a 77; órdenes 265 a 269 del contrato). `heroe` es el de la cuenta que da la orden. ──
    /// Pide amistad al héroe de nombre `nombre`, esté o no en el mundo. Si él ya te la había pedido, queda hecha. Si te tiene bloqueado, se acepta igual y no llega (no se revela el bloqueo).
    PedirAmistad { heroe: u64, nombre: String },
    /// Acepta (`si`) o rechaza la solicitud de amistad que `de` te mandó.
    ResponderAmistad { heroe: u64, de: u64, si: bool },
    /// Deshace la amistad con `otro` y retira la solicitud que le hubieras mandado.
    QuitarAmistad { heroe: u64, otro: u64 },
    /// Bloquea al héroe de nombre `nombre`: rompe la amistad y quita las solicitudes entre los dos.
    Bloquear { heroe: u64, nombre: String },
    /// Quita el bloqueo a `otro`.
    Desbloquear { heroe: u64, otro: u64 },
    // ── Entrar en un pueblo extractor o en una avanzada (2026-10-22). ──
    /// Entra en un pueblo extractor, a su puerta y activo, si el acceso de su plaza madre se lo permite, con todo lo suyo (solo, o el ejército entero desarmándose; solo
    /// su Líder). Dentro defiende con la regla de relación. Fuera del mapa, come de sus víveres.
    EntrarEnPueblo { pueblo: u64, heroe: u64 },
    /// Sale de un pueblo extractor con todo lo que entró: su columna vuelve al mapa tal cual.
    SalirDePueblo { pueblo: u64, heroe: u64 },
    /// Entra en una avanzada operativa, como en un pueblo.
    EntrarEnAvanzada { avanzada: u64, heroe: u64 },
    /// Sale de una avanzada con todo lo que entró.
    SalirDeAvanzada { avanzada: u64, heroe: u64 },
    // ── Murallas (2026-10-22, segunda tanda; Murallas.md §4-§8). Comprometer y mejorar, el cargo que nombra la orden (Gobernador o Maestro de Obras); abandonar, el Gobernador (5E). ──
    /// Compromete un recinto de `nivel` (1 empalizada, 2 muro de piedra, 3 muralla con adarve): traza el anillo, lo congela y empieza a levantarlo celda a celda (comprometer es gratis; cada
    /// celda se paga al levantarla). Con recintos ya hechos es una **ampliación** (arrabal de 6 edificios extramuros y el anillo nuevo envuelve al exterior). `creadas` lleva el id del recinto.
    /// El cargo solo puede ser el Gobernador o el Maestro de Obras.
    ComprometerRecinto { asentamiento: u64, cargo: Cargo, nivel: u8 },
    /// Empieza a mejorar un recinto completo al nivel siguiente (el anillo en pie sigue defendiendo con su nivel de antes). Mismo cargo que comprometer.
    MejorarRecinto { asentamiento: u64, cargo: Cargo, recinto: u32 },
    /// Abandona un recinto que nunca se cerró: se borra entero, sin devolución. Lo da el Gobernador (Murallas §8).
    AbandonarRecinto { asentamiento: u64, recinto: u32 },
    // ── La intel de las tabernas (4H T3d; Niebla_De_Guerra §6). La da la cuenta del héroe, que tiene que estar dentro del lugar de la taberna: una plaza de su Facción (paga su almacén) o un
    //    campamento de mercenarios (paga él: su almacén personal si reside allí; si no, el carro de su columna). ──
    /// Compra una Mirada sobre `centro` para la Facción del héroe: ve (no explora) `INTEL.mirada.radio` alrededor durante `duracionMinutos`; `creadas` lleva su id.
    ComprarMirada { heroe: u64, origen: OrigenIntel, centro: Punto },
    /// Compra el Informe de la plaza ajena `asentamiento`, que la Facción tiene que conocer: la foto, fechada, de sus edificios, sus recintos y su defensa, que se guarda en la memoria de la Facción.
    ComprarInformePlaza { heroe: u64, origen: OrigenIntel, asentamiento: u64 },
    /// Compra en la taberna de la plaza `asentamiento` (de la Facción del héroe, que está dentro) el informe de `tipo` de la región del relieve donde está esa plaza (tanda 69 §7): las plazas de
    /// la región que no son de la Facción ni de una en guerra con ella, o las órdenes de mercado de esas plazas. Paga el almacén de la plaza.
    ComprarInformeRegion { heroe: u64, asentamiento: u64, tipo: TipoInformeRegion },
    /// Compra un rumor en la taberna de `origen` (2026-11-10): `VetasEstano` deja explorado, en la memoria de la Facción, el terreno de cada yacimiento de estaño de la región del relieve de
    /// la taberna. Quién compra y con qué oro, como una Mirada. No se cobra si la Facción ya los conoce todos.
    ComprarRumor { heroe: u64, origen: OrigenIntel, tipo: TipoRumor },
    // ── Almacén personal y caravanas a mano (5G-a, 2026-10-24; Movimiento_Ejercitos §3.3 y §9, Heroe_Y_Tropa §4.4). Los códigos empiezan en el 138: del 128 al 137 quedan para 5B. Todo en
    //    unidades enteras: lo que se mueve se redondea hacia abajo (C3b). ──
    /// Del carro al almacén personal del héroe, hasta su capacidad: dentro de su residencia, o el Líder con la columna a su puerta.
    GuardarEnAlmacenPersonal { heroe: u64, recurso: Recurso, cantidad: Mil },
    /// Del almacén personal al carro, hasta lo que cabe en él: dentro de su residencia, o el Líder con la columna a su puerta.
    SacarDelAlmacenPersonal { heroe: u64, recurso: Recurso, cantidad: Mil },
    /// Carga en una caravana adjunta, del almacén de una plaza de su Facción a cuya puerta está la columna, hasta lo que le cabe (sin reserva). Cualquier participante.
    CargarCaravana { ejercito: u64, caravana: u64, asentamiento: u64, recurso: Recurso, cantidad: Mil },
    /// En mundo abierto, el héroe reclama para su columna la Caravana de Fundación que vuelve sola a su origen (y su columna personal pasa a ser un ejército con `politica`).
    ReclamarCaravana { heroe: u64, caravana: u64, politica: Politica },
    /// Suelta la caravana adjunta dentro de la plaza en la que entró la columna: queda aparcada allí o, en su origen, vuelve a la flota. A la puerta o en mundo abierto, no.
    /// Hace lo que hacía `AparcarCaravana` (40), retirada el 2026-12-02.
    SoltarCaravana { ejercito: u64, caravana: u64, heroe: u64 },
    // ── Llamar a casa a una caravana comercial (2026-12-11, Movimiento_Ejercitos §9). Códigos 256 y 257, extendidos 56 y 57 (el byte de código se acabó en el 255). ──
    /// Un Gobernador, Tesorero o Maestro de Caravanas de la plaza de origen de la caravana comercial ordena que vuelva a casa (código 256, extendido 56). Aparcada en otra plaza, sale ya;
    /// adjunta a una columna, el Líder responde en 30 s (`ResponderLlamadaDeCaravana`) y, si es quien llama, se entrega sin preguntar.
    LlamarCaravanaACasa { heroe: u64, caravana: u64 },
    /// El Líder de la columna a la que va adjunta la caravana llamada la entrega (`entregar`) o sigue con ella (código 257, extendido 57). No contestar en 30 s es entregarla.
    ResponderLlamadaDeCaravana { heroe: u64, caravana: u64, entregar: bool },
    // ── Política: la Facción, la ciudadanía y la residencia (sistema 5, tanda 5B; Diplomacia_Facciones §3-§4). Las da la cuenta del héroe que las nombra (el de la cuenta, si la orden
    //    del contrato no lo nombra); responder solicitudes y nombrar Embajador, además, el Rey de la Facción; nombrar Rey, uno de sus ciudadanos (con Rey, solo él). ──
    /// Crea una Facción con el héroe como primer ciudadano y Rey (§3.1); sin sigilo recibe uno libre. Su columna, si va solo, toma la Facción. `creadas` lleva su id.
    CrearFaccion { heroe: u64, nombre: String, sigilo: Option<Sigilo> },
    /// Pide el ingreso en una Facción (§3.2): entra en su lista de solicitantes. Se puede pedir a varias a la vez.
    SolicitarIngreso { heroe: u64, faccion: u32 },
    /// El solicitante retira su solicitud de ingreso en esa Facción (decisión del autor, 2026-11-19); las que tenga en otras siguen.
    CancelarSolicitud { heroe: u64, faccion: u32 },
    /// El Rey (`heroe`) acepta o deniega la solicitud de `solicitante` (§3.2). Aceptada, es ciudadano y sus solicitudes en las demás caen.
    ResponderSolicitud { heroe: u64, faccion: u32, solicitante: u64, aceptar: bool },
    /// Deja su Facción, con la sucesión del trono (§3.3). No se deja yendo en un ejército (Q7). Si reside en una plaza, pasa al campamento de mercenarios más cercano.
    DejarFaccion { heroe: u64 },
    /// Nombra Rey a `designado`, ciudadano de la Facción (§3.4): sin Rey, cualquier ciudadano; con Rey, es un traspaso que solo hace él.
    AsignarRey { heroe: u64, faccion: u32, designado: u64 },
    /// El Rey nombra Embajador a `designado`, ciudadano de la Facción (puede ser él mismo).
    AsignarEmbajador { heroe: u64, faccion: u32, designado: u64 },
    /// Se muda a una plaza de su Facción (§4.2): deja la casa anterior y suelta la guarnición; su campamento se traslada con él. Con cooldown.
    CambiarResidencia { heroe: u64, asentamiento: u64 },
    /// Pasa a residir en un campamento de mercenarios (cualquier héroe, de cualquier Facción). Con cooldown.
    ResidirEnCampamento { heroe: u64, campamento: u32 },
    /// Deja la plaza donde reside y pasa al campamento de mercenarios más cercano a ella (5B-4). Con cooldown.
    DejarResidencia { heroe: u64 },
    // ── Política: la capital y el nombre de la plaza (sistema 5, tanda 5C; Diplomacia_Facciones §3.7, Fundacion_Y_Refundacion §8). ──
    /// El Rey (`heroe`) designa capital de su Facción una plaza propia con Palacio activo (§3.7): con cooldown mientras la designada siga en pie. La marca pasa a esa plaza.
    DesignarCapital { heroe: u64, faccion: u32, asentamiento: u64 },
    /// El Gobernador de la plaza le cambia el nombre (`renombrarAsentamiento`; hasta el 2026-12-07, cualquier residente): se recorta; vacío, la plaza se queda sin nombre (se muestra su id).
    RenombrarAsentamiento { heroe: u64, asentamiento: u64, nombre: String },
    /// El Gobernador de la plaza madre le cambia el nombre a un pueblo o aldea (2026-12-07), sin límite de veces; las mismas reglas de texto y de unicidad que la plaza.
    RenombrarPueblo { heroe: u64, pueblo: u64, nombre: String },
    // ── Política: las relaciones entre Facciones (sistema 5, tanda 5D; Diplomacia_Facciones §5). Códigos del 144 al 152 (del 153 al 157 son de 5G-b). ──
    /// La autoridad diplomática de `a` (Rey o Embajador) le propone a `b` una alianza o un vasallaje (`vasallaje`: `a` es la señora), con su tributo (recurso y milésimas por minuto;
    /// sin él, trigo a 0). Caduca a `RELACION_PROPUESTA.caducidadDias`. `creadas` lleva la propuesta.
    ProponerRelacion { heroe: u64, a: u32, b: u32, vasallaje: bool, tributo: Option<(Recurso, Mil)> },
    /// El Rey de la Facción `b` de la propuesta la acepta (revalida todo: nace la relación) o la rechaza.
    ResponderRelacion { heroe: u64, propuesta: u64, aceptar: bool },
    /// La autoridad diplomática de la Facción que propuso la retira mientras siga vigente.
    RetirarRelacion { heroe: u64, propuesta: u64 },
    /// La autoridad diplomática de `a` le declara la guerra a `b`, con el arrastre por vasallaje (§5.4). Sin relación activa entre las dos: a una aliada hay que romperle antes la alianza.
    DeclararGuerra { heroe: u64, a: u32, b: u32 },
    /// La autoridad diplomática de `faccion` ofrece la paz en la guerra `relacion`; cuando la ofrece la otra, se firma.
    ProponerPaz { heroe: u64, relacion: u64, faccion: u32 },
    /// La autoridad diplomática de `iniciador` rompe una alianza (cualquiera de las dos) o libera a su vasalla (solo la señora). Una guerra no se rompe.
    RomperRelacion { heroe: u64, relacion: u64, iniciador: u32 },
    /// La autoridad diplomática de `a` le propone a `b` un acuerdo comercial (subcódigo extendido 10; Diseño de comercio y caravanas §4): convive con la alianza y el vasallaje, no caduca
    /// y no se firma en guerra. Caduca la propuesta como la de relación; se contesta con `ResponderRelacion` y se retira con `RetirarRelacion`. `creadas` lleva la propuesta.
    ProponerAcuerdoComercial { heroe: u64, a: u32, b: u32 },
    /// La autoridad diplomática de `a` rompe su acuerdo comercial con `b` (subcódigo extendido 11), sin reputación.
    RomperAcuerdoComercial { heroe: u64, a: u32, b: u32 },
    /// La autoridad diplomática de la vasalla se rebela: el vasallaje se rompe y le declara la guerra a la señora, con el arrastre.
    RebelionVasallo { heroe: u64, relacion: u64 },
    /// El Rey admite (o no) a otras Facciones en los ataques de la suya (`admiteOtrasEnAtaques`).
    AdmitirOtrasFacciones { heroe: u64, faccion: u32, admitir: bool },
    /// El Gobernador o el Tesorero abre (o cierra) el almacén de la plaza a las columnas aliadas para repostar y cargar caravanas (`permiteReabastecerAliados`). Cerrar no es retroactivo.
    AlternarReabastecerAliados { asentamiento: u64, permitido: bool },
    // ── Refundación y Caravana de Fundación (sistema 5, tanda 5G-b; Fundacion_Y_Refundacion §4, §6 y §9). Las da la cuenta del héroe. Los códigos empiezan en el 153: del 143 al 152
    //    quedan para 5C. Todo en unidades enteras (C3b). ──
    /// Aporta al fondo de refundación de su Facción (sin plazas) en el campamento donde está: de su almacén personal (residiendo allí) o del carro: dentro, el que lleva (2026-11-02);
    /// con su columna a la puerta, el de ella (siendo su Líder).
    AportarARefundacion { heroe: u64, recurso: Recurso, cantidad: Mil, lado: LadoDelFondo },
    /// Retira lo que aportó al fondo del campamento donde está, a su almacén personal (residiendo allí) o al carro (el mismo que al aportar), hasta donde quepa.
    RetirarDeRefundacion { heroe: u64, recurso: Recurso, cantidad: Mil, lado: LadoDelFondo },
    /// Compra la Caravana de Fundación con el fondo de su Facción (sin plazas ni otra caravana) en el campamento donde está: nace parada en él, con el héroe de titular. `creadas` lleva su id.
    ComprarCaravanaDeRefundacion { heroe: u64 },
    /// Lanza una Caravana de Fundación desde la plaza donde reside y está (nivel 2, cooldown de caravanas, cupo del cap y su coste): nace parada en ella, con el héroe de titular. `creadas`
    /// lleva su id.
    LanzarCaravanaFundacion { heroe: u64, asentamiento: u64 },
    /// El titular desarma su Caravana de Fundación suelta, parada en su origen, y devuelve lo que costó (a la plaza, o al fondo a nombre de cada aportante).
    DesarmarCaravanaFundacion { heroe: u64, caravana: u64 },
    // ── Política: los cargos locales y la puerta (sistema 5, tanda 5E; Diplomacia_Facciones §3.4 y §4.3, Proyecciones §5.2). Códigos del 158 al 160 (5F tomó del 168 al 173 y dejó este hueco). ──
    /// Hace a `designado` titular de `cargo` en la plaza (sustituye al anterior). Al Gobernador lo designa el Rey de la Facción dueña, sin estar presente; a los otros cinco, el Gobernador,
    /// residente y dentro, y solo si ya hay Gobernador. El designado es ciudadano de la Facción dueña y reside en la plaza (Q4).
    AsignarCargoLocal { heroe: u64, asentamiento: u64, cargo: Cargo, designado: u64 },
    /// Cierra la puerta de la plaza a esos grupos y la abre a los demás (Q1): el Gobernador, residente y dentro, o el Rey de la Facción dueña, sin estar presente. Quien está dentro de la
    /// plaza, de sus pueblos o de sus avanzadas y ya no puede entrar sale al mapa con lo suyo.
    FijarPuerta { heroe: u64, asentamiento: u64, cerrada_a: Grupos },
    /// El Gobernador, residente y dentro, veta a `vetado` (o levanta su veto): no entra, aunque sea de la Facción. A un residente no se le veta. Vetar a quien está dentro le saca al mapa.
    VetarJugador { heroe: u64, asentamiento: u64, vetado: u64, vetar: bool },
    // ── Política: la anexión y la fusión (sistema 5, tanda 5F; Diplomacia_Facciones §6). Códigos del 168 al 173 (5E tomó del 158 al 160). Aceptar hace el traslado en el acto
    //    (`nucleo/traslado.rs`). ──
    /// La autoridad diplomática (Rey o Embajador) de `absorbente` le propone a `absorbida` absorberla (§6.1). Caduca a `ANEXION.caducidadDias`. `creadas` lleva la propuesta.
    ProponerAnexion { heroe: u64, absorbente: u32, absorbida: u32 },
    /// El Rey de la absorbida acepta (revalida todo y se hace el traslado de la absorbida a la absorbente) o rechaza.
    ResponderAnexion { heroe: u64, propuesta: u64, aceptar: bool },
    /// La autoridad diplomática de la absorbente retira su propuesta mientras siga vigente.
    RetirarAnexion { heroe: u64, propuesta: u64 },
    /// El Rey de `a` le propone a `b` disolverse las dos en una Facción nueva llamada `nombre` y con `rey` (el Rey de una de las dos) de Rey (§6.2). `creadas` lleva la propuesta.
    ProponerFusion { heroe: u64, a: u32, b: u32, nombre: String, rey: u64 },
    /// El Rey de `b` acepta (revalida, nace la Facción nueva y se trasladan las dos a ella: `creadas` la lleva) o rechaza.
    ResponderFusion { heroe: u64, propuesta: u64, aceptar: bool },
    /// El Rey de `a` retira su propuesta mientras siga vigente.
    RetirarFusion { heroe: u64, propuesta: u64 },
    // ── Los alijos (sistema 6, tanda 6F; Generacion_Del_Mundo §12). Código 174. ──
    /// El héroe (sin Facción o de una sin plazas) abre el alijo `alijo` (índice del artefacto) con su columna a `radioPuerta`: su oro, en unidades enteras, al carro de la columna (lo que no
    /// cabe se pierde), y queda abierto para él.
    AbrirAlijo { heroe: u64, alijo: u32 },
    /// Reclama la recompensa de una misión cumplida de un héroe, una plaza o una Facción (Misiones §4).
    ReclamarRecompensa { heroe: u64, dueno: crate::misiones::Dueno, mision: String },
    // ── Las misiones recurrentes y el tablón (mecánica 55, Misiones_Recurrentes). Códigos 185 a 187. ──
    /// El héroe (residente de la plaza o ciudadano de la Facción) acepta la misión individual `mision` del tablón de `dueno` (§3).
    AceptarMision { heroe: u64, dueno: crate::misiones::Dueno, mision: String },
    /// El Gobernador de la plaza o el Rey de la Facción elige qué sale en su tablón desde la próxima renovación semanal: hasta 7 diarias y hasta 7 semanales (§4).
    ElegirTablon { heroe: u64, dueno: crate::misiones::Dueno, diarias: Vec<String>, semanales: Vec<String> },
    /// Administración: fija el catálogo de las misiones recurrentes (§6), con el JSON entero en texto; vale desde la siguiente renovación.
    FijarCatalogoMisiones { catalogo: String },
    /// Administración: fija el catálogo de las misiones únicas (H, A y F), con el JSON entero en texto. No quita ninguna ni la cambia de dueño. Extendido 40.
    FijarMisionesUnicas { catalogo: String },
    // ── Dentro de un pueblo o una aldea (Economia_Construccion §14.0.1, decisiones del autor del 2026-10-29). Códigos 188 a 191. ──
    /// El héroe, dentro del pueblo y ciudadano de la Facción de su madre, deja escuadras de la columna con la que entró en la guarnición del pueblo, dentro de su cupo.
    GuarnecerPueblo { heroe: u64, pueblo: u64, escuadras: Vec<u64> },
    /// El héroe, dentro del pueblo, recoge escuadras suyas de la guarnición del pueblo a la columna con la que entró.
    RetirarDePueblo { heroe: u64, pueblo: u64, escuadras: Vec<u64> },
    /// El héroe, dentro del pueblo y ciudadano de la Facción de su madre, carga en el carro de su columna `cantidad` de un recurso del almacén local, hasta donde quepa.
    CargarDePueblo { heroe: u64, pueblo: u64, recurso: Recurso, cantidad: Mil },
    /// El héroe, dentro del pueblo y ciudadano de la Facción de su madre, deja en el almacén local `cantidad` de un recurso que el pueblo produce, del carro de su columna, hasta donde quepa.
    DejarEnPueblo { heroe: u64, pueblo: u64, recurso: Recurso, cantidad: Mil },
    // ── El carro frente al almacén de una plaza, desde dentro (pedido del autor del 2026-10-29; Movimiento_Ejercitos §9). Códigos 192 a 194. ──
    /// El héroe, dentro de la plaza y ciudadano de su Facción (resida o no), carga en su carro `cantidad` de un recurso del almacén, hasta donde quepa y sin bajar el trigo de su reserva.
    /// Si el Gobernador lo cerró, solo él.
    CargarDePlaza { heroe: u64, asentamiento: u64, recurso: Recurso, cantidad: Mil },
    /// El héroe, dentro de la plaza y de su Facción o de una aliada o vasalla, deja en el almacén `cantidad` de un recurso de su carro, hasta donde quepa.
    DejarEnPlaza { heroe: u64, asentamiento: u64, recurso: Recurso, cantidad: Mil },
    /// El Gobernador cierra (o abre) a los ciudadanos el sacar del almacén de la plaza al carro (`CargarDePlaza`). No toca repostar, las caravanas ni la salida.
    CerrarAlmacenACiudadanos { asentamiento: u64, cerrado: bool },
    /// El Gobernador o el General cierran (o abren) a los ciudadanos que no residen el reclutar escuadras nuevas en la plaza (2026-11-10): cerrado, solo reponen lo que ya tienen aquí.
    CerrarReclutamientoACiudadanos { asentamiento: u64, cerrado: bool },
    // ── Los encargos de las caravanas: rutas y envíos automáticos (2026-10-31; Comercio_Caravanas §5.8). Códigos 195 a 197. ──
    /// El Maestro de Caravanas, el Tesorero o el Gobernador del origen de la caravana, residente y dentro, le da un encargo de transporte: una ruta entre dos plazas de su Facción o un
    /// envío de una ida y vuelta a cualquier plaza, con lo que deja y recoge en cada punta.
    /// `mas`: las paradas después del destino (la ruta compuesta, 2026-11-23), cada una con su plaza.
    EncargarCaravana { caravana: u64, destino: u64, modo: Modo, salir_en: Option<Instante>, en_origen: Parada, en_destino: Parada, mas: Vec<(u64, Parada)> },
    /// Desde el Mercado de la plaza `asentamiento`, toma a distancia `cantidad` de la orden de mercado `orden` de una plaza de una Facción con la que comercia (acuerdo comercial, alianza o vasallaje; 2026-12-11): lanza
    /// un envío en una caravana libre de la plaza con un encargo de una línea con el precio de la orden como tope. Los mismos cargos que `EncargarCaravana`.
    TomarOrdenADistancia { asentamiento: u64, orden: u64, cantidad: Mil },
    /// Cambia el encargo de la caravana (el modo no cambia): vale para todo paso que aún no ha empezado; el destino solo cambia con la caravana esperando en su origen.
    CambiarEncargo { caravana: u64, destino: u64, salir_en: Option<Instante>, en_origen: Parada, en_destino: Parada, mas: Vec<(u64, Parada)> },
    /// Cancela el encargo de la caravana.
    CancelarEncargo { caravana: u64 },
    /// Detiene la ruta de la caravana (2026-11-04, código 212): acaba la ida y vuelta en curso comerciando como siempre y, al descargar en el origen, se queda sin encargo. Esperando en su
    /// origen termina ya.
    DetenerEncargo { caravana: u64 },
    // ── La tecnología (sistema 6, tanda 6C; Tecnologia_Aedas §4). Código 175. ──
    /// El Rey de `faccion`, presente en su capital efectiva, adopta la tecnología `tecnologia` (índice del catálogo) ya aparecida: la paga el almacén de la capital con la tarifa de su Era,
    /// al instante.
    AdoptarTecnologia { heroe: u64, faccion: u32, tecnologia: u8 },
    // ── Los Aedas itinerantes (sistema 6, tanda 6D; Tecnologia_Aedas §6.4). Código 176. ──
    /// El Rey de la Facción dueña de `asentamiento` o su Gobernador, presente en ella, compra al Aeda parado en la plaza la tecnología `tecnologia` (índice del catálogo): la paga el almacén de
    /// la plaza (el doble del oro de la tarifa de su Era) y le aparece a la Facción dueña sin pasar por su hito, nunca sin su logro.
    ComprarTecnologiaAeda { heroe: u64, asentamiento: u64, tecnologia: u8 },
    // ── Las épicas de los Aedas residentes (sistema 6, tanda 6E; Tecnologia_Aedas §7.2). Códigos 177 y 178 (el 176 es de 6D). ──
    /// El Aeda residente `aeda-r<aeda>` de la plaza empieza la épica de la tecnología `tecnologia` (índice del catálogo). La dirige el Rey de la dueña o el Gobernador de la plaza,
    /// presentes (`dirigeAedas`).
    EmpezarEpica { heroe: u64, asentamiento: u64, aeda: u32, tecnologia: u8 },
    /// El Aeda residente `aeda-r<aeda>` de la plaza abandona la épica que canta y pierde lo avanzado.
    AbandonarEpica { heroe: u64, asentamiento: u64, aeda: u32 },
    // ── Mercenarios por contrato (entrada 48, Mercenarios_Por_Contrato). Códigos 200 a 206 (el 198 y el 199 se retiraron el 2026-12-03). ──
    /// El Rey, el Embajador o un cargo local, en el campamento del mercenario, lo contrata para `trabajo` (sin objetivo desde el 2026-12-12): temporal con `plazo` días, o permanente (sin plazo)
    /// residiendo en la plaza `residencia` (§3 a §5). Paga con `pagar_con` (2026-11-03; código 210): el almacén personal, en el campamento donde reside, el carro que lleva o, desde la tanda 69, sus monedas (a la tarifa en monedas). Sin él, el
    /// carro de la columna que lleva y, dentro del campamento donde reside sin columna, el almacén personal.
    ContratarMercenario { heroe: u64, mercenario: u64, trabajo: Trabajo, plazo: Option<u8>, residencia: Option<u64>, pagar_con: Option<PagarCon> },
    /// Quien podría firmarlo hoy alarga `plazo` días el contrato temporal del mercenario, en persona y pagándolo como al contratar (§6.2; `pagar_con` desde el 2026-11-03, código 211).
    ProrrogarContrato { heroe: u64, mercenario: u64, plazo: u8, pagar_con: Option<PagarCon> },
    /// Un cargo de la Facción da la misma orden a entre 1 y 16 mercenarios con contrato (§6.1, decisión 23 del plan).
    OrdenarMercenario { heroe: u64, mercenarios: Vec<u64>, tipo: TipoOrden, objetivo: ObjetivoMercenario },
    /// Quien podría darles la orden vigente la termina a entre 1 y 16 mercenarios: el de plaza queda sin orden (disponible) y el del Séquito vuelve a su inicial (Mercenarios_Por_Contrato §6.3; código extendido
    /// 206, subcódigo 60; orden 252 del contrato).
    TerminarOrdenMercenario { heroe: u64, mercenarios: Vec<u64> },
    /// El Rey o el Embajador cambian a un permanente a otra plaza de la Facción, sin cooldown (§6.2).
    MudarMercenario { heroe: u64, mercenario: u64, plaza: u64 },
    /// El comandante fija el orden de su Séquito: su lista entera, sin repetidos, de la primera prioridad a la última (Mercenarios_Por_Contrato §3.4).
    PriorizarSequito { heroe: u64, mercenarios: Vec<u64> },
    /// Quien podría firmar el contrato lo acaba antes de tiempo (§6.2, §7).
    DespedirMercenario { heroe: u64, mercenario: u64 },
    /// Quien firmó un contrato ya acabado, o el Rey, lo valora bien o mal mientras dura el plazo de valoración (§8.2).
    ValorarMercenario { heroe: u64, mercenario: u64, buena: bool },
    /// Quien manda a `mercenario` (su comandante, o quien firmó su contrato de plaza) gasta uno de sus premios de tropa en una escuadra completa de `tropa`, entre las que se entrenan hoy en su plaza y hasta
    /// el escalón del rango del mercenario (§8.3; código 243).
    ElegirPremioDeTropa { heroe: u64, mercenario: u64, tropa: Tropa },
    /// El Rey o el Embajador proponen a `a`, un ciudadano jugador de la Facción, ceder a su Séquito un permanente del pool (Mercenarios_Por_Contrato §6.7; código 240). La propuesta dura 48 h.
    ProponerCesion { heroe: u64, mercenario: u64, a: u64 },
    /// El ciudadano a quien se propuso la cesión la acepta o la rechaza (código 241).
    ResponderCesion { heroe: u64, mercenario: u64, acepta: bool },
    /// El Rey o el Embajador revocan la cesión de un permanente, o su comandante lo devuelve: vuelve al pool (código 242).
    AcabarCesion { heroe: u64, mercenario: u64 },
    /// El comandante juramenta a un mercenario de su contrato personal (no a un cedido): con lealtad 100 y pagando una vez la tarifa de 30 días, el contrato no vence nunca (Mercenarios_Por_Contrato §3.5; código 244). Paga como `ProrrogarContrato`.
    Juramentar { heroe: u64, mercenario: u64, pagar_con: Option<PagarCon> },
    /// El comandante paga con sus monedas para dejar completas las escuadras propias de un mercenario de su Séquito, todas o solo `escuadra`, estando los dos dentro de su residencia (Mercenarios_Por_Contrato §3.6; código 247).
    ReponerMercenario { heroe: u64, mercenario: u64, escuadra: Option<u64> },
    /// El comandante enciende la renovación automática del contrato personal de `mercenario` con ese plazo en días, o la apaga sin él (Mercenarios_Por_Contrato §3.5; código 245).
    ConfigurarRenovacion { heroe: u64, mercenario: u64, plazo: Option<u8> },
    /// El comandante presta a un mercenario de su Séquito, juntos en una plaza, un pueblo o un campamento, la pieza de la casilla `casilla` de su mochila y fija ese hueco (Mercenarios_Por_Contrato §3.7; código 250).
    EquiparAMercenario { heroe: u64, mercenario: u64, casilla: u32 },
    /// El comandante elige el loadout de un mercenario de su Séquito entre las escuadras que éste ya tiene y lo fija (código 251).
    FijarLoadoutDeMercenario { heroe: u64, mercenario: u64, escuadras: Vec<u64> },
    /// El comandante suelta un hueco del equipo del mercenario: la pieza prestada vuelve a su mochila o a su consigna (código 252).
    SoltarEquipoDeMercenario { heroe: u64, mercenario: u64, hueco: Hueco },
    /// El comandante suelta el loadout del mercenario (código 253).
    SoltarLoadoutDeMercenario { heroe: u64, mercenario: u64 },
    /// El héroe pasa a su mochila la pieza de la casilla `casilla` de su consigna: lo prestado a un mercenario que no cupo en su mochila al volver (código 254, el último libre del byte: los 260–269 reservados no caben en él).
    RecogerDeLaConsigna { heroe: u64, casilla: u32 },
    /// El comandante añade al ejército que prepara (su convocatoria) a un miembro de su Séquito que está dentro de su lugar, aunque su orden no sea «Contigo»: pasa a tenerla y entra (código 161).
    AnadirAlEjercito { heroe: u64, mercenario: u64 },
    /// El comandante quita del ejército que prepara a un miembro de su Séquito: sale de la convocatoria y vuelve a su orden anterior (código 162).
    QuitarDelEjercito { heroe: u64, mercenario: u64 },
    /// Quien manda a un mercenario que acaba de completar un contrato elige, de las tres piezas que se le ofrecen, la del hueco `hueco`; las otras se descartan (Mercenarios_Por_Contrato §3.7; código 164).
    ElegirPiezaDeMercenario { heroe: u64, mercenario: u64, hueco: Hueco },
    /// Quien manda a un mercenario con contrato reparte puntos de atributo de los que ha ganado a su servicio, con las mismas reglas que `RepartirPuntos` (código 165).
    RepartirPuntosDeMercenario { heroe: u64, mercenario: u64, fuerza: i64, destreza: i64, armadura: i64, vitalidad: i64 },
    // ── El grupo (Grupos_Y_Chat §3; código extendido 206, subcódigos 66 a 72; órdenes 258 a 264 del contrato). El actor es el héroe de la cuenta. ──
    /// Invita al héroe de ese nombre, que tiene que estar en el mundo: el jefe de su grupo o, si no tiene, cualquiera (el grupo nace cuando el invitado acepta). Caduca a los 60 s.
    InvitarAGrupo { heroe: u64, nombre: String },
    /// El invitado acepta (`si`) o rechaza la invitación al grupo `grupo`.
    ResponderInvitacionGrupo { heroe: u64, grupo: u64, si: bool },
    /// Pide entrar en el grupo del héroe de ese nombre (un miembro); solo el jefe la contesta. Caduca a los 60 s.
    PedirEntrarEnGrupo { heroe: u64, nombre: String },
    /// El jefe acepta (`si`) o rechaza la solicitud de `solicitante`.
    ResponderSolicitudGrupo { heroe: u64, solicitante: u64, si: bool },
    /// Sale del grupo.
    SalirDelGrupo { heroe: u64 },
    /// El jefe echa a `miembro`.
    ExpulsarDelGrupo { heroe: u64, miembro: u64 },
    /// El jefe pasa el mando a `miembro`.
    PasarMandoDelGrupo { heroe: u64, miembro: u64 },
}

/// El prefijo del actor de los mensajes del servidor de batalla: `batalla-servidor:<id>` (§8).
pub const ACTOR_SERVIDOR_DE_BATALLA: &str = "batalla-servidor:";

/// Lo que un comando toca de las batallas: con qué hace chocar el candado (`Batalla_Unity_Ciclo` §5, `tocaLoBloqueado`).
#[derive(Default)]
pub(crate) struct Implicados {
    pub heroes: Vec<u64>,
    pub ejercitos: Vec<u64>,
    pub caravanas: Vec<u64>,
    pub asentamientos: Vec<u64>,
    pub pueblos: Vec<u64>,
    pub avanzadas: Vec<u64>,
    /// Campamentos de bandidos.
    pub campamentos: Vec<u64>,
}

/// Quién puede dar cada orden hoy (Proyecciones_Y_Autorizacion §5): la autorización provisional hasta el sistema político, que traerá los cargos, la residencia y los vetos. La
/// administración (`Peticion.admin`) puede con todas salvo las del canal del servidor de batalla. Cada orden comprueba la suya en su sitio, con el código `no_autorizado`
/// (la de administración, una sola vez en `Nucleo::ejecutar`); lo demás que exige (estar a la puerta, ser el Líder, el dinero...) son rechazos de dominio con su propio código.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Autoriza {
    /// Solo la administración: el andamiaje que sustituirán los sistemas 5 y 6, y el reloj.
    Administracion,
    /// Solo un servidor de batalla, por su credencial (`batalla-servidor:<id>`, `batalla.sin_credencial`): el canal de Unity.
    ServidorDeBatalla,
    /// La propia cuenta: crea su héroe, no el de otra ni un bot.
    SuCuenta,
    /// La cuenta del héroe que la nombra (o el de la cuenta, si la orden del contrato no lo nombra), con el héroe en el mundo (`heroe.fuera_del_mundo`).
    CuentaDelHeroe,
    /// La cuenta del héroe, aunque esté fuera del mundo.
    CuentaDelHeroeAunqueFuera,
    /// La cuenta del héroe, que además es el Rey de la Facción que nombra la orden (`responderSolicitud` sin excepción: tampoco si la Facción no existe).
    ReyDeLaFaccion,
    /// La cuenta del héroe, que además es ciudadano de la Facción que nombra la orden y, si tiene Rey, su Rey (`asignarRey`).
    CiudadanoDeLaFaccion,
    /// La cuenta del héroe, que además es el Gobernador de la plaza que nombra la orden (la madre, en un pueblo) y reside en ella, esté o no dentro (`renombrarAsentamiento`, `renombrarPueblo`).
    GobernadorDeLaPlaza,
    /// La cuenta del héroe, que además es ciudadano y Rey o Embajador de la Facción que actúa (`autoridadDiplomatica`, Diplomacia_Facciones §5.1): la que propone, declara, ofrece la paz,
    /// rompe o retira, y la vasalla que se rebela.
    AutoridadDiplomatica,
    /// La cuenta de un héroe titular de alguno de esos cargos en la plaza de la orden, que reside en ella y está dentro (`cargo(A, c)`, Proyecciones §4.3: «la ciudadanía habilita, la
    /// presencia ejerce»). La plaza es la que nombra la orden; de una caravana, su origen; de un trueque, la A al proponerlo y la B al contestarlo; de una orden de mercado, la suya; de un
    /// pueblo o una avanzada, su plaza madre. Sin héroe nombrado, vale cualquiera de los de la cuenta (la de un jugador tiene uno).
    Cargo(&'static [Cargo]),
    /// La cuenta de un héroe titular de alguno de esos cargos en la plaza de origen de la caravana de la orden y residente en ella, **esté donde esté** (sin estar dentro: lo comprueba la orden con
    /// `cargo_en_el_sitio`; `llamarCaravanaACasa`, 2026-12-11).
    CargoDondeSea(&'static [Cargo]),
    /// Lo mismo, con el cargo que nombra la orden (`params.cargo`): el cliente declara con qué cargo actúa; que ese cargo sirva para la acción lo mira la orden.
    CargoDeLaOrden,
    /// La cuenta de un héroe que reside en la plaza de la orden (de una caravana, su origen) y está dentro (`reside(A)`, Proyecciones §5.2.4).
    ResidenteDentro,
    /// La cuenta de un héroe que reside en el origen de la caravana y está dentro de la plaza donde está aparcada (`puedeOperarAparcada`).
    OperaAparcada,
    /// `asignarCargoLocal`: al Gobernador, el Rey de la Facción dueña sin presencia; a los demás, el Gobernador residente y dentro.
    AsignaCargoLocal,
    /// `fijarPuerta`: el Gobernador residente y dentro, o el Rey de la Facción dueña sin presencia.
    FijaPuerta,
    /// `compraIntel`: la cuenta del héroe; en una plaza, dentro de ella y Rey o Embajador de su Facción o su Gobernador (en un campamento lo mira la orden).
    CompraIntel,
    /// `comprarTecnologiaAeda`: la cuenta del héroe, dentro de la plaza y Rey de su Facción o su Gobernador.
    CompraTecnologiaAeda,
    /// `dirigeAedas`: la cuenta del héroe, dentro de la plaza y Rey de su Facción dueña, o su Gobernador (no exige residir; Proyecciones §4.3).
    DirigeAedas,
    /// La cuenta del Líder de la columna.
    LiderDeLaColumna,
    /// La cuenta de cualquier participante de la columna.
    ParticipanteDeLaColumna,
    /// `reclamarRecompensa`: la cuenta del héroe; la misión de un héroe, si es suya; la de una plaza, su Gobernador (o, sin Gobernador, un residente); la de una Facción, su Rey.
    ReclamaMision,
    /// `aceptarMision`: la cuenta del héroe, residente de la plaza o ciudadano de la Facción del tablón (lo mira la orden, con el cargo que pida la misión).
    AceptaMision,
    /// `elegirTablon`: la cuenta del héroe, Gobernador de la plaza o Rey de la Facción del tablón.
    EligeTablon,
}

impl Autoriza {
    /// ¿Es una de las clases de la matriz que miran una plaza (un cargo, residir y estar dentro, fijar la puerta, designar cargos)? Los escenarios de las pruebas y del batch que no miran
    /// quién da una orden la dan entonces como administración (decisión 9 del plan del sistema 5: el andamiaje de administración se queda para montar escenarios).
    pub fn es_de_plaza(self) -> bool {
        matches!(self, Autoriza::Cargo(_) | Autoriza::CargoDeLaOrden | Autoriza::ResidenteDentro | Autoriza::OperaAparcada | Autoriza::FijaPuerta | Autoriza::AsignaCargoLocal | Autoriza::DirigeAedas)
    }
}

/// Los cargos que piden las órdenes de plaza (Proyecciones §5.2.5).
const GOBERNADOR: &[Cargo] = &[Cargo::Gobernador];
const TESORERO: &[Cargo] = &[Cargo::Tesorero];
const GOBERNADOR_O_MAESTRO: &[Cargo] = &[Cargo::Gobernador, Cargo::MaestroObras];
const GOBERNADOR_O_TESORERO: &[Cargo] = &[Cargo::Gobernador, Cargo::Tesorero];
const GOBERNADOR_TESORERO_O_MAESTRO_CARAVANAS: &[Cargo] = &[Cargo::Gobernador, Cargo::Tesorero, Cargo::MaestroCaravanas];
const GOBERNADOR_O_GENERAL: &[Cargo] = &[Cargo::Gobernador, Cargo::General];

impl Comando {
    /// ¿Vale la orden con el héroe **a la puerta** de la plaza, a bordo de su columna, en vez de dentro? Las del mercado interno y la flota de la plaza propia (decisión del autor del
    /// 2026-11-10, para el Mercado desde la puerta): las órdenes de mercado, las de la flota que manda su origen (no las de una caravana aparcada) y los encargos. La matriz es la misma (residir
    /// y el cargo); solo cambia «estar dentro» por «dentro o a la puerta».
    pub fn vale_desde_la_puerta(&self) -> bool {
        matches!(
            self,
            Comando::ColocarOrdenMercado { .. }
                | Comando::CancelarOrdenMercado { .. }
                | Comando::CrearCaravana { .. }
                | Comando::AnadirCarro { .. }
                | Comando::AnadirAnimal { .. }
                | Comando::MoverCarro { .. }
                | Comando::QuitarCarro { .. }
                | Comando::AsignarCarroLibre { .. }
                | Comando::DestruirCarroLibre { .. }
                | Comando::DisolverCaravana { .. }
                | Comando::LlevarCaravanaAlTaller { .. }
                | Comando::TerminarCaravana { .. }
                | Comando::ReservarCaravana { .. }
                | Comando::RenombrarCaravana { .. }
                | Comando::PrepararCaravana { .. }
                | Comando::CancelarCaravana { .. }
                | Comando::EncargarCaravana { .. }
                | Comando::CambiarEncargo { .. }
                | Comando::CancelarEncargo { .. }
                | Comando::DetenerEncargo { .. }
                | Comando::TomarOrdenADistancia { .. }
        )
    }

    /// Quién puede dar la orden ([`Autoriza`]). Cada variante se nombra a propósito (sin `_`): una orden nueva no compila hasta decidirlo.
    pub fn autoriza(&self) -> Autoriza {
        use Autoriza::*;
        match self {
            Comando::CrearEjercito { .. }
            | Comando::Reloj(_)
            | Comando::FijarNivelFaccion { .. }
            | Comando::DarCaravanaFundacion { .. }
            | Comando::FijarNivelAsentamiento { .. }
            | Comando::AgrandarZona { .. }
            | Comando::ReclamarParcela { .. }
            | Comando::SoltarParcela { .. }
            | Comando::DarRecursos { .. }
            | Comando::DarSuministro { .. }
            | Comando::FijarResidencia { .. }
            | Comando::DarAlmacenPersonal { .. }
            | Comando::FijarTecnologias { .. }
            | Comando::FijarFaccionDeHeroe { .. }
            | Comando::ColocarHeroe { .. }
            | Comando::HerirHeroe { .. }
            | Comando::FijarRelacion { .. }
            | Comando::ColocarBandidos { .. }
            | Comando::DarEscuadra { .. }
            | Comando::DarMonedas { .. }
            | Comando::DarFondoMonedas { .. }
            | Comando::ColocarAeda { .. }
            | Comando::FijarControlador { .. }
            | Comando::FijarCatalogoMisiones { .. }
            | Comando::FijarMisionesUnicas { .. } => Administracion,
            Comando::RegistrarAsignacion { .. } | Comando::ConfirmarInicio { .. } | Comando::RegistrarTokens { .. } | Comando::RegistrarSalida { .. } | Comando::AplicarResultado { .. } => ServidorDeBatalla,
            Comando::CrearHeroe { .. } => SuCuenta,
            Comando::Conectarse { .. }
            | Comando::CancelarConvocatoria { .. }
            | Comando::PedirAmistad { .. }
            | Comando::ResponderAmistad { .. }
            | Comando::QuitarAmistad { .. }
            | Comando::Bloquear { .. }
            | Comando::Desbloquear { .. } => CuentaDelHeroeAunqueFuera,
            Comando::ReclutarTropa { .. }
            | Comando::ReclutarEnCampamento { .. }
            | Comando::GuardarLoadout { .. }
            | Comando::BorrarLoadout { .. }
            | Comando::RepartirPuntos { .. }
            | Comando::OrdenarEscuadras { .. }
            | Comando::ElegirFormacion { .. }
            | Comando::ReponerCedida { .. }
            | Comando::EquiparObjeto { .. }
            | Comando::DesequiparObjeto { .. }
            | Comando::GuardarObjeto { .. }
            | Comando::SacarObjeto { .. }
            | Comando::ComprarObjeto { .. }
            | Comando::VenderObjeto { .. }
            | Comando::ForjarObjeto { .. }
            | Comando::UsarObjeto { .. }
            | Comando::AsignarGuarnicion { .. }
            | Comando::RetirarGuarnicion { .. }
            | Comando::PasarAViveres { .. }
            | Comando::AsignarEscolta { .. }
            | Comando::QuitarEscolta { .. }
            | Comando::AnadirMercenarioACaravana { .. }
            | Comando::QuitarMercenarioDeCaravana { .. }
            | Comando::EntrarEnCaravana { .. }
            | Comando::Desconectarse { .. }
            | Comando::CerrarSesion { .. }
            | Comando::ComprarEnCampamento { .. }
            | Comando::RepostarEnCampamento { .. }
            | Comando::SalirAlMundo { .. }
            | Comando::MovilizarEjercito { .. }
            | Comando::SalirDelCampamento { .. }
            | Comando::EntrarEnAsentamiento { .. }
            | Comando::SalirDeAsentamiento { .. }
            | Comando::Guarnecer { .. }
            | Comando::EntrarEnCampamento { .. }
            | Comando::Desechar { caravana: None, .. }
            | Comando::VaciarCarro { .. }
            | Comando::VolverABase { .. }
            | Comando::EntrarEnPueblo { .. }
            | Comando::SalirDePueblo { .. }
            | Comando::EntrarEnAvanzada { .. }
            | Comando::SalirDeAvanzada { .. }
            | Comando::UnirseAEjercito { .. }
            | Comando::UnirseEnCampo { .. }
            | Comando::ResponderPeticionDeUnion { .. }
            | Comando::ResponderMudanzaAlFundar { .. }
            | Comando::CancelarFundacionPendiente { .. }
            | Comando::SepararseDelEjercito { .. }
            | Comando::CederLiderazgo { .. }
            | Comando::OrganizarEjercito { .. }
            | Comando::CancelarFormacion { .. }
            | Comando::Repostar { .. }
            | Comando::RepostarEnAvanzada { .. }
            | Comando::ConvocarEjercito { .. }
            | Comando::UnirseAConvocatoria { .. }
            | Comando::ResponderPeticionDeConvocatoria { .. }
            | Comando::CambiarSeleccionDeConvocatoria { .. }
            | Comando::SepararseDeConvocatoria { .. }
            | Comando::PartirConvocatoria { .. }
            | Comando::Perseguir { .. }
            | Comando::DejarDePerseguir { .. }
            | Comando::Inspeccionar { .. }
            | Comando::Atacar { .. }
            | Comando::UnirseABatalla { .. }
            | Comando::CancelarBatalla { .. }
            | Comando::BajarseDeBatalla { .. }
            | Comando::ElegirEscuadrasDeBatalla { .. }
            | Comando::GuarnecerAvanzada { .. }
            | Comando::RetirarDeAvanzada { .. }
            | Comando::GuardarEnAlmacenPersonal { .. }
            | Comando::SacarDelAlmacenPersonal { .. }
            | Comando::ReclamarCaravana { .. }
            | Comando::CrearFaccion { .. }
            | Comando::SolicitarIngreso { .. }
            | Comando::CancelarSolicitud { .. }
            | Comando::DejarFaccion { .. }
            | Comando::CambiarResidencia { .. }
            | Comando::ResidirEnCampamento { .. }
            | Comando::DejarResidencia { .. }
            | Comando::AportarARefundacion { .. }
            | Comando::RetirarDeRefundacion { .. }
            | Comando::ComprarCaravanaDeRefundacion { .. }
            | Comando::AbrirAlijo { .. }
            | Comando::LanzarCaravanaFundacion { .. }
            | Comando::DesarmarCaravanaFundacion { .. }
            | Comando::GuarnecerPueblo { .. }
            | Comando::RetirarDePueblo { .. }
            | Comando::CargarDePueblo { .. }
            | Comando::DejarEnPueblo { .. }
            | Comando::CargarDePlaza { .. }
            | Comando::DejarEnPlaza { .. }
            | Comando::ContratarMercenario { .. }
            | Comando::ProrrogarContrato { .. }
            | Comando::OrdenarMercenario { .. }
            | Comando::TerminarOrdenMercenario { .. }
            | Comando::MudarMercenario { .. }
            | Comando::PriorizarSequito { .. }
            | Comando::DespedirMercenario { .. }
            | Comando::ValorarMercenario { .. }
            | Comando::ProponerCesion { .. }
            | Comando::ResponderCesion { .. }
            | Comando::AcabarCesion { .. }
            | Comando::ConfigurarRenovacion { .. }
            | Comando::Juramentar { .. }
            | Comando::ReponerMercenario { .. }
            | Comando::EquiparAMercenario { .. }
            | Comando::FijarLoadoutDeMercenario { .. }
            | Comando::SoltarEquipoDeMercenario { .. }
            | Comando::SoltarLoadoutDeMercenario { .. }
            | Comando::RecogerDeLaConsigna { .. }
            | Comando::AnadirAlEjercito { .. }
            | Comando::QuitarDelEjercito { .. }
            | Comando::ElegirPremioDeTropa { .. }
            | Comando::ElegirPiezaDeMercenario { .. }
            | Comando::ResponderLlamadaDeCaravana { .. }
            | Comando::RepartirPuntosDeMercenario { .. }
            | Comando::InvitarAGrupo { .. }
            | Comando::ResponderInvitacionGrupo { .. }
            | Comando::PedirEntrarEnGrupo { .. }
            | Comando::ResponderSolicitudGrupo { .. }
            | Comando::SalirDelGrupo { .. }
            | Comando::ExpulsarDelGrupo { .. }
            | Comando::PasarMandoDelGrupo { .. }
            | Comando::RecuperarEstructura { .. } => CuentaDelHeroe,
            Comando::ResponderSolicitud { .. }
            | Comando::AsignarEmbajador { .. }
            | Comando::DesignarCapital { .. }
            | Comando::ResponderRelacion { .. }
            | Comando::AdmitirOtrasFacciones { .. }
            | Comando::ResponderAnexion { .. }
            | Comando::ProponerFusion { .. }
            | Comando::ResponderFusion { .. }
            | Comando::RetirarFusion { .. }
            | Comando::AdoptarTecnologia { .. } => ReyDeLaFaccion,
            Comando::ProponerRelacion { .. }
            | Comando::RetirarRelacion { .. }
            | Comando::DeclararGuerra { .. }
            | Comando::ProponerPaz { .. }
            | Comando::RomperRelacion { .. }
            | Comando::ProponerAcuerdoComercial { .. }
            | Comando::RomperAcuerdoComercial { .. }
            | Comando::RebelionVasallo { .. }
            | Comando::ProponerAnexion { .. }
            | Comando::RetirarAnexion { .. } => AutoridadDiplomatica,
            Comando::RenombrarAsentamiento { .. } | Comando::RenombrarPueblo { .. } => GobernadorDeLaPlaza,
            Comando::AsignarRey { .. } => CiudadanoDeLaFaccion,
            Comando::AnadirEdificio { .. }
            | Comando::QuitarDeCola { .. }
            | Comando::CancelarConstruccion { .. }
            | Comando::MoverEnCola { .. }
            | Comando::MejorarEdificio { .. }
            | Comando::AsignarBuey { .. }
            | Comando::ElegirReceta { .. }
            | Comando::AlternarAutoConstruccion { .. }
            | Comando::AlternarReceta { .. }
            | Comando::MarcarPueblo { .. }
            | Comando::DestruirPueblo { .. }
            | Comando::CancelarObraDePueblo { .. }
            | Comando::ReponerCarro { .. }
            | Comando::MejorarCarro { .. }
            | Comando::MarcarAldea { .. }
            | Comando::MejorarAldea { .. }
            | Comando::ColocarAvanzada { .. }
            | Comando::MejorarAvanzada { .. }
            | Comando::RepararAvanzada { .. }
            | Comando::DestruirAvanzada { .. }
            | Comando::CancelarObraDeAvanzada { .. } => Cargo(GOBERNADOR_O_MAESTRO),
            Comando::ActivarPolitica { .. } | Comando::ComprometerRecinto { .. } | Comando::MejorarRecinto { .. } => CargoDeLaOrden,
            Comando::SolicitarAscenso { .. } | Comando::AbandonarRecinto { .. } | Comando::ElegirTropaDeAvanzada { .. } | Comando::VetarJugador { .. } | Comando::CerrarAlmacenACiudadanos { .. } => Cargo(GOBERNADOR),
            Comando::CalibrarReserva { .. } => Cargo(TESORERO),
            // solo el héroe que lo propuso, aunque ya no tenga el cargo: lo mira la orden con `propuesto_por` (2026-12-12)
            Comando::RetirarTrueque { .. } => CuentaDelHeroe,
            Comando::ProponerTrueque { .. }
            | Comando::AceptarTrueque { .. }
            | Comando::RechazarTrueque { .. }
            | Comando::ColocarOrdenMercado { .. }
            | Comando::CancelarOrdenMercado { .. }
            | Comando::AlternarReabastecerAliados { .. }
            | Comando::ConfigurarForja { .. }
            | Comando::PausarConsumo { .. }
            | Comando::ElegirPoliticaAlimentaria { .. }
            | Comando::CelebrarFiesta { .. } => Cargo(GOBERNADOR_O_TESORERO),
            Comando::CerrarReclutamientoACiudadanos { .. } => Cargo(GOBERNADOR_O_GENERAL),
            Comando::EncargarCaravana { .. } | Comando::CambiarEncargo { .. } | Comando::CancelarEncargo { .. } | Comando::DetenerEncargo { .. } | Comando::TomarOrdenADistancia { .. } => Cargo(GOBERNADOR_TESORERO_O_MAESTRO_CARAVANAS),
            Comando::Desechar { caravana: Some(_), .. } | Comando::LlamarCaravanaACasa { .. } => CargoDondeSea(GOBERNADOR_TESORERO_O_MAESTRO_CARAVANAS),
            Comando::CrearCaravana { .. }
            | Comando::AnadirCarro { .. }
            | Comando::AnadirAnimal { .. }
            | Comando::MoverCarro { .. }
            | Comando::QuitarCarro { .. }
            | Comando::AsignarCarroLibre { .. }
            | Comando::DestruirCarroLibre { .. }
            | Comando::DisolverCaravana { .. }
            | Comando::LlevarCaravanaAlTaller { .. }
            | Comando::TerminarCaravana { .. }
            | Comando::ReservarCaravana { .. }
            | Comando::RenombrarCaravana { .. }
            | Comando::PrepararCaravana { .. }
            | Comando::CancelarCaravana { .. } => ResidenteDentro,
            Comando::MoverCargaAparcada { .. } | Comando::EnviarCaravanaAlOrigen { .. } => OperaAparcada,
            Comando::AsignarCargoLocal { .. } => AsignaCargoLocal,
            Comando::FijarPuerta { .. } => FijaPuerta,
            Comando::ComprarMirada { .. } | Comando::ComprarInformePlaza { .. } | Comando::ComprarInformeRegion { .. } | Comando::ComprarRumor { .. } => CompraIntel,
            Comando::ComprarTecnologiaAeda { .. } => CompraTecnologiaAeda,
            Comando::EmpezarEpica { .. } | Comando::AbandonarEpica { .. } => DirigeAedas,
            Comando::ReclamarRecompensa { .. } => ReclamaMision,
            Comando::AceptarMision { .. } => AceptaMision,
            Comando::ElegirTablon { .. } => EligeTablon,
            Comando::MarcharA { .. }
            | Comando::Estacionar { .. }
            | Comando::MarchaForzada { .. }
            | Comando::Fundar { .. }
            | Comando::ComerciarEnPlaza { .. }
            | Comando::AdjuntarCaravana { .. }
            | Comando::SoltarCaravana { .. } => LiderDeLaColumna,
            Comando::EntregarDeCaravana { .. }
            | Comando::EntregarMateriales { .. }
            | Comando::EntregarMaterialesAAvanzada { .. }
            | Comando::DepositarEnAvanzada { .. }
            | Comando::CargarCaravana { .. } => ParticipanteDeLaColumna,
        }
    }

    /// Qué entidad crea la orden, si crea alguna: es la clase de los ids de `Respuesta::creadas`.
    pub(crate) fn tipo_creado(&self) -> Option<TipoCreado> {
        use TipoCreado::*;
        Some(match self {
            Comando::CrearEjercito { .. } | Comando::SalirAlMundo { .. } | Comando::MovilizarEjercito { .. } | Comando::SalirDelCampamento { .. } | Comando::SepararseDelEjercito { .. } | Comando::PartirConvocatoria { .. } | Comando::Conectarse { .. } => Ejercito,
            Comando::Fundar { .. } => Asentamiento,
            Comando::ReclamarParcela { .. } => Parcela,
            Comando::AnadirEdificio { asentamiento, .. } => Edificio { plaza: *asentamiento },
            Comando::ComprometerRecinto { asentamiento, .. } => Recinto { plaza: *asentamiento },
            Comando::ProponerTrueque { .. } => Acuerdo,
            Comando::ColocarOrdenMercado { .. } => OrdenMercado,
            Comando::CrearCaravana { .. } | Comando::ComprarCaravanaDeRefundacion { .. } | Comando::LanzarCaravanaFundacion { .. } => Caravana,
            Comando::MarcarPueblo { .. } | Comando::MarcarAldea { .. } => Pueblo,
            Comando::ColocarAvanzada { .. } => Avanzada,
            Comando::CrearHeroe { .. } => Heroe,
            Comando::ReclutarTropa { .. }
            | Comando::ReclutarEnCampamento { .. }
            | Comando::DarEscuadra { .. }
            | Comando::ElegirPremioDeTropa { .. } => Escuadra,
            Comando::GuardarLoadout { .. } => Loadout,
            Comando::UnirseABatalla { batalla, .. } => Incorporacion { batalla: *batalla },
            Comando::ConvocarEjercito { .. } => Convocatoria,
            Comando::ColocarBandidos { .. } => CampamentoBandidos,
            Comando::ComprarMirada { .. } => Mirada,
            Comando::CrearFaccion { .. } => Faccion,
            Comando::ProponerRelacion { .. } | Comando::ProponerAcuerdoComercial { .. } | Comando::ProponerAnexion { .. } | Comando::ProponerFusion { .. } => Propuesta,
            Comando::ResponderFusion { .. } => Faccion,
            Comando::ColocarAeda { .. } => Aeda,
            _ => return None,
        })
    }

    /// ¿Lleva el candado de batalla? Todos los comandos salvo los que actúan sobre la propia batalla, conectarse, desconectarse y cerrar sesión (cerrar el cliente en
    /// plena batalla tiene que anotarse, y volver a conectarse anular esa petición, §5.1), los mensajes del servidor de batalla, que no pasan por el registro de
    /// comandos de jugador, y ordenar, despedir y valorar a un mercenario (Mercenarios_Por_Contrato §7: despedir a quien combate se acepta y el fin se aplaza) y priorizar el Séquito (no toca una batalla ya abierta).
    pub(crate) fn lleva_candado(&self) -> bool {
        !matches!(
            self,
            Comando::UnirseABatalla { .. }
                | Comando::CancelarBatalla { .. }
                | Comando::BajarseDeBatalla { .. }
                | Comando::ElegirEscuadrasDeBatalla { .. }
                | Comando::Conectarse { .. }
                | Comando::Desconectarse { .. }
                | Comando::CerrarSesion { .. }
                | Comando::OrdenarMercenario { .. }
                | Comando::TerminarOrdenMercenario { .. }
                | Comando::PriorizarSequito { .. }
                | Comando::DespedirMercenario { .. }
                | Comando::ValorarMercenario { .. }
                | Comando::ProponerCesion { .. }
                | Comando::ResponderCesion { .. }
                | Comando::AcabarCesion { .. }
                | Comando::ConfigurarRenovacion { .. }
                | Comando::RegistrarAsignacion { .. }
                | Comando::ConfirmarInicio { .. }
                | Comando::RegistrarTokens { .. }
                | Comando::RegistrarSalida { .. }
                | Comando::AplicarResultado { .. }
        )
    }

    /// ¿Es una orden de salir de un lugar al mapa? Es lo único que puede dar, durante un asedio, un saqueo o un ataque, quien está dentro y no se ha unido a la defensa
    /// (Entrar con todo, cuarta ronda): `SalirDeAsentamiento`, `SalirDePueblo`, `SalirDeAvanzada` y, para el residente de su propia plaza, que no sale con `SalirDeAsentamiento` sino
    /// eligiendo tropa y carga, `SalirAlMundo`. El candado no mira entonces el lugar ni que se esté dentro; sí que se combata.
    // `SalirAlMundo` del residente cuenta como salir del lugar (decisión del autor, quinta ronda, 2026-10-22): es su única salida. Lo que reservó la batalla (la guarnición con dueño) sigue
    // sin poder llevarse.
    pub(crate) fn es_salida_de_lugar(&self) -> bool {
        matches!(self, Comando::SalirDeAsentamiento { .. } | Comando::SalirDePueblo { .. } | Comando::SalirDeAvanzada { .. } | Comando::SalirAlMundo { .. })
    }

    /// Los héroes, columnas, caravanas, plazas, pueblos, avanzadas y campamentos de bandidos que nombra el comando. Cada variante se nombra a propósito (sin `_`): si se
    /// añade una orden, esto deja de compilar y obliga a decidir qué toca. `Perseguir` e `Inspeccionar` apuntan a una columna o a una caravana; las plazas
    /// que se inspeccionan o se atacan no se cuentan (la batalla de una plaza la rechaza `atacar`, y marchar hacia una asediada se puede, §5).
    pub(crate) fn implicados(&self) -> Implicados {
        let mut i = Implicados::default();
        match self {
            Comando::Perseguir { heroe, objetivo } | Comando::Inspeccionar { heroe, objetivo } => {
                i.heroes.push(*heroe);
                match *objetivo {
                    Objetivo::Ejercito(x) => i.ejercitos.push(x),
                    Objetivo::Caravana(x) => i.caravanas.push(x),
                    Objetivo::Asentamiento(_) => {}
                }
            }
            Comando::Atacar { heroe, objetivo, declara_guerra: _ } | Comando::RecuperarEstructura { heroe, objetivo } => {
                i.heroes.push(*heroe);
                match *objetivo {
                    ObjetivoAtaque::Ejercito(x) => i.ejercitos.push(x),
                    ObjetivoAtaque::Caravana(x) => i.caravanas.push(x),
                    ObjetivoAtaque::Campamento(x) => i.campamentos.push(x),
                    ObjetivoAtaque::Pueblo(x) => i.pueblos.push(x),
                    ObjetivoAtaque::Avanzada(x) => i.avanzadas.push(x),
                    ObjetivoAtaque::Asentamiento(_) => {}
                }
            }
            Comando::MarcharA { ejercito, .. } | Comando::Estacionar { ejercito } | Comando::MarchaForzada { ejercito, .. } | Comando::DarCaravanaFundacion { ejercito } | Comando::Fundar { ejercito } | Comando::DarSuministro { ejercito, .. } => i.ejercitos.push(*ejercito),
            Comando::ComerciarEnPlaza { ejercito, .. } => i.ejercitos.push(*ejercito),
            Comando::EntregarDeCaravana { ejercito, caravana, .. } | Comando::AdjuntarCaravana { caravana, ejercito } => {
                i.ejercitos.push(*ejercito);
                i.caravanas.push(*caravana);
            }
            Comando::EntregarMateriales { ejercito, pueblo } => {
                i.ejercitos.push(*ejercito);
                i.pueblos.push(*pueblo);
            }
            Comando::DestruirPueblo { pueblo } | Comando::CancelarObraDePueblo { pueblo } | Comando::ReponerCarro { pueblo } | Comando::MejorarCarro { pueblo } | Comando::MejorarAldea { pueblo } => i.pueblos.push(*pueblo),
            Comando::RenombrarPueblo { heroe, pueblo, .. } => {
                i.heroes.push(*heroe);
                i.pueblos.push(*pueblo);
            }
            Comando::EntrarEnPueblo { pueblo, heroe }
            | Comando::SalirDePueblo { pueblo, heroe }
            | Comando::GuarnecerPueblo { heroe, pueblo, .. }
            | Comando::RetirarDePueblo { heroe, pueblo, .. }
            | Comando::CargarDePueblo { heroe, pueblo, .. }
            | Comando::DejarEnPueblo { heroe, pueblo, .. } => {
                i.heroes.push(*heroe);
                i.pueblos.push(*pueblo);
            }
            Comando::CargarDePlaza { heroe, asentamiento, .. } | Comando::DejarEnPlaza { heroe, asentamiento, .. } => {
                i.heroes.push(*heroe);
                i.asentamientos.push(*asentamiento);
            }
            Comando::EntregarMaterialesAAvanzada { ejercito, avanzada } | Comando::DepositarEnAvanzada { ejercito, avanzada, .. } => {
                i.ejercitos.push(*ejercito);
                i.avanzadas.push(*avanzada);
            }
            Comando::ColocarAvanzada { asentamiento, heroe, .. } => {
                i.heroes.push(*heroe);
                i.asentamientos.push(*asentamiento);
            }
            Comando::MejorarAvanzada { heroe, avanzada }
            | Comando::RepararAvanzada { heroe, avanzada }
            | Comando::DestruirAvanzada { heroe, avanzada }
            | Comando::CancelarObraDeAvanzada { heroe, avanzada }
            | Comando::ElegirTropaDeAvanzada { heroe, avanzada, .. }
            | Comando::GuarnecerAvanzada { heroe, avanzada, .. }
            | Comando::RetirarDeAvanzada { heroe, avanzada, .. }
            | Comando::RepostarEnAvanzada { heroe, avanzada }
            | Comando::EntrarEnAvanzada { avanzada, heroe }
            | Comando::SalirDeAvanzada { avanzada, heroe } => {
                i.heroes.push(*heroe);
                i.avanzadas.push(*avanzada);
            }
            Comando::CargarCaravana { ejercito, caravana, asentamiento, .. } => {
                i.ejercitos.push(*ejercito);
                i.caravanas.push(*caravana);
                i.asentamientos.push(*asentamiento);
            }
            Comando::Desechar { heroe, caravana, .. } => {
                i.heroes.push(*heroe);
                i.caravanas.extend(*caravana);
            }
            Comando::ReclamarCaravana { heroe, caravana, .. } | Comando::LlamarCaravanaACasa { heroe, caravana } | Comando::ResponderLlamadaDeCaravana { heroe, caravana, .. } => {
                i.heroes.push(*heroe);
                i.caravanas.push(*caravana);
            }
            Comando::SoltarCaravana { ejercito, caravana, heroe } => {
                i.heroes.push(*heroe);
                i.ejercitos.push(*ejercito);
                i.caravanas.push(*caravana);
            }
            Comando::ComprarMirada { heroe, origen, .. } | Comando::ComprarInformePlaza { heroe, origen, .. } | Comando::ComprarRumor { heroe, origen, .. } => {
                i.heroes.push(*heroe);
                if let OrigenIntel::Plaza(a) = origen {
                    i.asentamientos.push(*a);
                }
            }
            Comando::ComprarInformeRegion { heroe, asentamiento, .. } => {
                i.heroes.push(*heroe);
                i.asentamientos.push(*asentamiento);
            }
            // Aceptar cambia la Facción del solicitante, y con ella la de su columna: no mientras combate.
            Comando::ResponderSolicitud { heroe, solicitante, .. } => i.heroes.extend([*heroe, *solicitante]),
            Comando::CambiarResidencia { heroe, asentamiento }
            | Comando::LanzarCaravanaFundacion { heroe, asentamiento }
            | Comando::DesignarCapital { heroe, asentamiento, .. }
            | Comando::RenombrarAsentamiento { heroe, asentamiento, .. } => {
                i.heroes.push(*heroe);
                i.asentamientos.push(*asentamiento);
            }
            Comando::DesarmarCaravanaFundacion { heroe, caravana } => {
                i.heroes.push(*heroe);
                i.caravanas.push(*caravana);
            }
            Comando::AnadirCarro { caravana, .. }
            | Comando::AnadirAnimal { caravana, .. }
            | Comando::QuitarCarro { caravana, .. }
            | Comando::AsignarCarroLibre { caravana, .. }
            | Comando::DisolverCaravana { caravana }
            | Comando::LlevarCaravanaAlTaller { caravana }
            | Comando::TerminarCaravana { caravana }
            | Comando::ReservarCaravana { caravana, .. }
            | Comando::RenombrarCaravana { caravana, .. }
            | Comando::CancelarCaravana { caravana }
            | Comando::MoverCargaAparcada { caravana, .. }
            | Comando::EnviarCaravanaAlOrigen { caravana } => i.caravanas.push(*caravana),
            Comando::PrepararCaravana { caravana, destino, escolta, .. } => {
                i.caravanas.push(*caravana);
                i.asentamientos.push(*destino);
                if let Some((heroe, _)) = escolta {
                    i.heroes.push(*heroe);
                }
            }
            // Las paradas extra también: como segunda parada no se pasa por una plaza asediada (hallazgo 51).
            Comando::EncargarCaravana { caravana, destino, mas, .. } | Comando::CambiarEncargo { caravana, destino, mas, .. } => {
                i.caravanas.push(*caravana);
                i.asentamientos.push(*destino);
                i.asentamientos.extend(mas.iter().map(|(plaza, _)| *plaza));
            }
            Comando::CancelarEncargo { caravana } | Comando::DetenerEncargo { caravana } => i.caravanas.push(*caravana),
            Comando::MoverCarro { de, a, .. } => i.caravanas.extend([*de, *a]),
            Comando::ProponerTrueque { a, b, .. } => i.asentamientos.extend([*a, *b]),
            Comando::FijarNivelAsentamiento { asentamiento, .. }
            | Comando::AgrandarZona { asentamiento }
            | Comando::ReclamarParcela { asentamiento }
            | Comando::SoltarParcela { asentamiento, .. }
            | Comando::AnadirEdificio { asentamiento, .. }
            | Comando::QuitarDeCola { asentamiento, .. }
            | Comando::CancelarConstruccion { asentamiento, .. }
            | Comando::MoverEnCola { asentamiento, .. }
            | Comando::MejorarEdificio { asentamiento, .. }
            | Comando::AsignarBuey { asentamiento, .. }
            | Comando::ElegirReceta { asentamiento, .. }
            | Comando::AlternarAutoConstruccion { asentamiento, .. }
            | Comando::AlternarReceta { asentamiento, .. }
            | Comando::PausarConsumo { asentamiento, .. }
            | Comando::ElegirPoliticaAlimentaria { asentamiento, .. }
            | Comando::CelebrarFiesta { asentamiento, .. }
            | Comando::CalibrarReserva { asentamiento, .. }
            | Comando::SolicitarAscenso { asentamiento }
            | Comando::ActivarPolitica { asentamiento, .. }
            | Comando::ComprometerRecinto { asentamiento, .. }
            | Comando::MejorarRecinto { asentamiento, .. }
            | Comando::AbandonarRecinto { asentamiento, .. }
            | Comando::ColocarOrdenMercado { asentamiento, .. }
            | Comando::TomarOrdenADistancia { asentamiento, .. }
            | Comando::CrearCaravana { asentamiento }
            | Comando::DestruirCarroLibre { asentamiento, .. }
            | Comando::DarRecursos { asentamiento, .. }
            | Comando::DarFondoMonedas { asentamiento, .. }
            | Comando::ColocarAeda { asentamiento, .. }
            | Comando::MarcarPueblo { asentamiento, .. }
            | Comando::MarcarAldea { asentamiento, .. } => i.asentamientos.push(*asentamiento),
            Comando::ReclutarTropa { asentamiento, heroe, .. }
            | Comando::EntrarEnAsentamiento { asentamiento, heroe }
            | Comando::SalirDeAsentamiento { asentamiento, heroe }
            | Comando::Guarnecer { asentamiento, heroe }
            | Comando::Repostar { heroe, asentamiento }
            | Comando::SalirAlMundo { asentamiento, heroe, .. }
            | Comando::MovilizarEjercito { asentamiento, heroe, .. } => {
                i.heroes.push(*heroe);
                i.asentamientos.push(*asentamiento);
            }
            Comando::UnirseAEjercito { asentamiento, heroe, ejercito, .. } => {
                i.heroes.push(*heroe);
                i.asentamientos.push(*asentamiento);
                i.ejercitos.push(*ejercito);
            }
            Comando::UnirseEnCampo { heroe, ejercito } => {
                i.heroes.push(*heroe);
                i.ejercitos.push(*ejercito);
            }
            // El solicitante y su columna también: aceptar la funde (hallazgo 43).
            Comando::ResponderPeticionDeUnion { heroe, ejercito, solicitante, .. } => {
                i.heroes.extend([*heroe, *solicitante]);
                i.ejercitos.push(*ejercito);
            }
            Comando::ResponderMudanzaAlFundar { heroe, .. } | Comando::CancelarFundacionPendiente { heroe } => i.heroes.push(*heroe),
            Comando::AsignarEscolta { caravana, heroe, .. } | Comando::QuitarEscolta { caravana, heroe, .. } | Comando::EntrarEnCaravana { heroe, caravana } => {
                i.heroes.push(*heroe);
                i.caravanas.push(*caravana);
            }
            Comando::AnadirMercenarioACaravana { heroe, caravana, mercenario } | Comando::QuitarMercenarioDeCaravana { heroe, caravana, mercenario } => {
                i.heroes.extend([*heroe, *mercenario]);
                i.caravanas.push(*caravana);
            }
            Comando::ComprarEnCampamento { heroe, .. }
            | Comando::RepostarEnCampamento { heroe, .. }
            | Comando::FijarResidencia { heroe, .. }
            | Comando::DarAlmacenPersonal { heroe, .. }
            | Comando::ReclutarEnCampamento { heroe, .. }
            | Comando::GuardarLoadout { heroe, .. }
            | Comando::BorrarLoadout { heroe, .. }
            | Comando::RepartirPuntos { heroe, .. }
            | Comando::OrdenarEscuadras { heroe, .. }
            | Comando::ElegirFormacion { heroe, .. }
            | Comando::ReponerCedida { heroe, .. }
            | Comando::EquiparObjeto { heroe, .. }
            | Comando::DesequiparObjeto { heroe, .. }
            | Comando::GuardarObjeto { heroe, .. }
            | Comando::SacarObjeto { heroe, .. }
            | Comando::ComprarObjeto { heroe, .. }
            | Comando::VenderObjeto { heroe, .. }
            | Comando::ForjarObjeto { heroe, .. }
            | Comando::UsarObjeto { heroe, .. }
            | Comando::AsignarGuarnicion { heroe, .. }
            | Comando::RetirarGuarnicion { heroe, .. }
            | Comando::PasarAViveres { heroe, .. }
            | Comando::Desconectarse { heroe }
            | Comando::CerrarSesion { heroe }
            | Comando::Conectarse { heroe }
            | Comando::VaciarCarro { heroe }
            | Comando::VolverABase { heroe }
            | Comando::InvitarAGrupo { heroe, .. }
            | Comando::ResponderInvitacionGrupo { heroe, .. }
            | Comando::PedirEntrarEnGrupo { heroe, .. }
            | Comando::ResponderSolicitudGrupo { heroe, .. }
            | Comando::SalirDelGrupo { heroe }
            | Comando::ExpulsarDelGrupo { heroe, .. }
            | Comando::PasarMandoDelGrupo { heroe, .. }
            | Comando::AbrirAlijo { heroe, .. }
            | Comando::ReclamarRecompensa { heroe, .. }
            | Comando::AceptarMision { heroe, .. }
            | Comando::ElegirTablon { heroe, .. }
            | Comando::GuardarEnAlmacenPersonal { heroe, .. }
            | Comando::SacarDelAlmacenPersonal { heroe, .. }
            | Comando::FijarFaccionDeHeroe { heroe, .. }
            | Comando::ColocarHeroe { heroe, .. }
            | Comando::HerirHeroe { heroe }
            | Comando::SalirDelCampamento { heroe, .. }
            | Comando::EntrarEnCampamento { heroe, .. }
            | Comando::SepararseDelEjercito { heroe }
            | Comando::CederLiderazgo { heroe, .. }
            | Comando::OrganizarEjercito { heroe, .. }
            | Comando::CancelarFormacion { heroe }
            | Comando::ConvocarEjercito { heroe, .. }
            | Comando::UnirseAConvocatoria { heroe, .. }
            | Comando::ResponderPeticionDeConvocatoria { heroe, .. }
            | Comando::CambiarSeleccionDeConvocatoria { heroe, .. }
            | Comando::SepararseDeConvocatoria { heroe }
            | Comando::CancelarConvocatoria { heroe }
            | Comando::PartirConvocatoria { heroe, .. }
            | Comando::DejarDePerseguir { heroe }
            | Comando::DarEscuadra { heroe, .. }
            | Comando::DarMonedas { heroe, .. }
            | Comando::FijarControlador { heroe, .. }
            | Comando::UnirseABatalla { heroe, .. }
            | Comando::CancelarBatalla { heroe, .. }
            | Comando::BajarseDeBatalla { heroe, .. }
            | Comando::ElegirEscuadrasDeBatalla { heroe, .. }
            | Comando::CrearFaccion { heroe, .. }
            | Comando::SolicitarIngreso { heroe, .. }
            | Comando::CancelarSolicitud { heroe, .. }
            | Comando::DejarFaccion { heroe }
            | Comando::AsignarRey { heroe, .. }
            | Comando::AsignarEmbajador { heroe, .. }
            | Comando::ResidirEnCampamento { heroe, .. }
            | Comando::DejarResidencia { heroe }
            | Comando::ProponerRelacion { heroe, .. }
            | Comando::ResponderRelacion { heroe, .. }
            | Comando::RetirarRelacion { heroe, .. }
            | Comando::DeclararGuerra { heroe, .. }
            | Comando::ProponerPaz { heroe, .. }
            | Comando::RomperRelacion { heroe, .. }
            | Comando::ProponerAcuerdoComercial { heroe, .. }
            | Comando::RomperAcuerdoComercial { heroe, .. }
            | Comando::RebelionVasallo { heroe, .. }
            | Comando::AdmitirOtrasFacciones { heroe, .. }
            | Comando::AportarARefundacion { heroe, .. }
            | Comando::RetirarDeRefundacion { heroe, .. }
            | Comando::ComprarCaravanaDeRefundacion { heroe }
            | Comando::ProponerAnexion { heroe, .. }
            | Comando::ResponderAnexion { heroe, .. }
            | Comando::RetirarAnexion { heroe, .. }
            | Comando::ProponerFusion { heroe, .. }
            | Comando::ResponderFusion { heroe, .. }
            | Comando::RetirarFusion { heroe, .. }
            | Comando::AdoptarTecnologia { heroe, .. }
            | Comando::ComprarTecnologiaAeda { heroe, .. }
            // Una épica no es una orden sobre la batalla: solo el héroe que la dirige lleva el candado.
            | Comando::EmpezarEpica { heroe, .. }
            | Comando::AbandonarEpica { heroe, .. } => i.heroes.push(*heroe),
            Comando::AlternarReabastecerAliados { asentamiento, .. }
            | Comando::CerrarAlmacenACiudadanos { asentamiento, .. }
            | Comando::CerrarReclutamientoACiudadanos { asentamiento, .. }
            | Comando::ConfigurarForja { asentamiento, .. } => {
                i.asentamientos.push(*asentamiento)
            }
            Comando::RecogerDeLaConsigna { heroe, .. } => i.heroes.push(*heroe),
            Comando::ProrrogarContrato { heroe, mercenario, .. }
            | Comando::DespedirMercenario { heroe, mercenario }
            | Comando::ValorarMercenario { heroe, mercenario, .. }
            | Comando::ProponerCesion { heroe, mercenario, .. }
            | Comando::ResponderCesion { heroe, mercenario, .. }
            | Comando::AcabarCesion { heroe, mercenario }
            | Comando::ConfigurarRenovacion { heroe, mercenario, .. }
            | Comando::ElegirPremioDeTropa { heroe, mercenario, .. }
            | Comando::Juramentar { heroe, mercenario, .. }
            | Comando::ReponerMercenario { heroe, mercenario, .. }
            | Comando::EquiparAMercenario { heroe, mercenario, .. }
            | Comando::FijarLoadoutDeMercenario { heroe, mercenario, .. }
            | Comando::SoltarEquipoDeMercenario { heroe, mercenario, .. }
            | Comando::SoltarLoadoutDeMercenario { heroe, mercenario }
            | Comando::AnadirAlEjercito { heroe, mercenario }
            | Comando::QuitarDelEjercito { heroe, mercenario }
            | Comando::ElegirPiezaDeMercenario { heroe, mercenario, .. }
            | Comando::RepartirPuntosDeMercenario { heroe, mercenario, .. } => i.heroes.extend([*heroe, *mercenario]),
            Comando::ContratarMercenario { heroe, mercenario, residencia, .. } => {
                i.heroes.extend([*heroe, *mercenario]);
                i.asentamientos.extend(*residencia);
            }
            Comando::MudarMercenario { heroe, mercenario, plaza } => {
                i.heroes.extend([*heroe, *mercenario]);
                i.asentamientos.push(*plaza);
            }
            Comando::OrdenarMercenario { heroe, mercenarios, .. } | Comando::TerminarOrdenMercenario { heroe, mercenarios } | Comando::PriorizarSequito { heroe, mercenarios } => {
                i.heroes.push(*heroe);
                i.heroes.extend(mercenarios);
            }
            // La puerta y los cargos de una plaza en batalla no se tocan: echar a quien combate dentro, o cambiar quién la gobierna, sería una orden sobre la batalla.
            Comando::AsignarCargoLocal { heroe, asentamiento, designado, .. } => {
                i.heroes.extend([*heroe, *designado]);
                i.asentamientos.push(*asentamiento);
            }
            Comando::FijarPuerta { heroe, asentamiento, .. } | Comando::VetarJugador { heroe, asentamiento, .. } => {
                i.heroes.push(*heroe);
                i.asentamientos.push(*asentamiento);
            }
            // Las órdenes de amigos y bloqueados no son sobre una batalla ni sobre el mapa: ningún héroe lleva su candado.
            Comando::PedirAmistad { .. } | Comando::ResponderAmistad { .. } | Comando::QuitarAmistad { .. } | Comando::Bloquear { .. } | Comando::Desbloquear { .. } => {}
            Comando::CrearEjercito { .. }
            | Comando::Reloj(_)
            | Comando::FijarCatalogoMisiones { .. }
            | Comando::FijarMisionesUnicas { .. }
            | Comando::FijarNivelFaccion { .. }
            | Comando::AceptarTrueque { .. }
            | Comando::RechazarTrueque { .. }
            | Comando::RetirarTrueque { .. }
            | Comando::CancelarOrdenMercado { .. }
            | Comando::CrearHeroe { .. }
            | Comando::FijarTecnologias { .. }
            | Comando::FijarRelacion { .. }
            | Comando::ColocarBandidos { .. }
            | Comando::RegistrarAsignacion { .. }
            | Comando::ConfirmarInicio { .. }
            | Comando::RegistrarTokens { .. }
            | Comando::RegistrarSalida { .. }
            | Comando::AplicarResultado { .. } => {}
        }
        i
    }
}

impl Comando {
    /// Las entidades que la orden nombra y su ejecución puede cambiar, para el registro de cambios: las de [`Comando::implicados`] (héroes, caravanas, pueblos y avanzadas;
    /// las columnas y las plazas las anota cada regla) y las que el candado de batalla no mira: trueques, órdenes de mercado y campamentos de mercenarios.
    pub(crate) fn nombradas(&self) -> Vec<(Clase, u64)> {
        let i = self.implicados();
        let mut v: Vec<(Clase, u64)> = [(Clase::Heroe, i.heroes), (Clase::Caravana, i.caravanas), (Clase::Pueblo, i.pueblos), (Clase::Avanzada, i.avanzadas)]
            .into_iter()
            .flat_map(|(clase, ids)| ids.into_iter().map(move |id| (clase, id)))
            .collect();
        match self {
            Comando::AceptarTrueque { acuerdo } | Comando::RechazarTrueque { acuerdo } | Comando::RetirarTrueque { acuerdo } | Comando::EntregarDeCaravana { acuerdo, .. } => v.push((Clase::Acuerdo, *acuerdo)),
            Comando::CancelarOrdenMercado { orden } | Comando::ComerciarEnPlaza { orden, .. } | Comando::TomarOrdenADistancia { orden, .. } => v.push((Clase::OrdenMercado, *orden)),
            Comando::ComprarEnCampamento { campamento, .. }
            | Comando::RepostarEnCampamento { campamento, .. }
            | Comando::EntrarEnCampamento { campamento, .. }
            | Comando::SalirDelCampamento { campamento, .. }
            | Comando::CrearHeroe { campamento, .. }
            | Comando::FijarResidencia { residencia: Some(Residencia::Campamento(campamento)), .. } => v.push((Clase::Campamento, u64::from(*campamento))),
            Comando::FijarNivelFaccion { faccion, .. } | Comando::FijarTecnologias { faccion, .. } | Comando::CrearEjercito { faccion, .. } => v.push((Clase::Faccion, u64::from(*faccion))),
            Comando::FijarRelacion { a, b, .. } | Comando::ProponerRelacion { a, b, .. } | Comando::DeclararGuerra { a, b, .. } | Comando::ProponerAcuerdoComercial { a, b, .. } | Comando::RomperAcuerdoComercial { a, b, .. } => v.extend([(Clase::Faccion, u64::from(*a)), (Clase::Faccion, u64::from(*b))]),
            Comando::AdmitirOtrasFacciones { faccion, .. } => v.push((Clase::Faccion, u64::from(*faccion))),
            Comando::ProponerAnexion { absorbente: a, absorbida: b, .. } | Comando::ProponerFusion { a, b, .. } => v.extend([(Clase::Faccion, u64::from(*a)), (Clase::Faccion, u64::from(*b))]),
            Comando::FijarFaccionDeHeroe { faccion: Some(faccion), .. }
            | Comando::SolicitarIngreso { faccion, .. }
            | Comando::CancelarSolicitud { faccion, .. }
            | Comando::ResponderSolicitud { faccion, .. }
            | Comando::AsignarRey { faccion, .. }
            | Comando::AsignarEmbajador { faccion, .. }
            | Comando::DesignarCapital { faccion, .. }
            | Comando::AdoptarTecnologia { faccion, .. } => v.push((Clase::Faccion, u64::from(*faccion))),
            Comando::ResidirEnCampamento { campamento, .. } => v.push((Clase::Campamento, u64::from(*campamento))),
            _ => {}
        }
        v
    }
}

/// De dónde sale el pago al reclutar, comprar o contratar en un campamento de mercenarios.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PagarCon {
    AlmacenPersonal,
    /// Del carro: al reclutar, el de la columna del héroe, a la puerta del campamento; al comprar y al pagar un contrato de mercenario, también el que lleva dentro (2026-11-02 y
    /// 2026-11-03).
    Carro,
    /// Las monedas del héroe (tanda 69): solo al contratar o prorrogar a un mercenario; en el campamento, reclutar y comprar no la admiten.
    Monedas,
    /// El almacén de la plaza donde está la taberna (tanda 69 §8): solo al contratar a un mercenario desde dentro de una plaza, sin ir a su campamento.
    AlmacenPlaza,
    /// El fondo de monedas de la plaza donde está la taberna, el del impuesto de su forja (Mercenarios_Por_Contrato §5.1): como [`PagarCon::AlmacenPlaza`], pero a la tarifa en monedas.
    FondoPlaza,
    /// El vale de contrato de 7 días de su mochila (Objetos_Del_Heroe §3.5): solo al firmar un contrato de mercenario de 7 días, que no cuesta nada.
    Vale,
}

/// De dónde sale o adónde va lo del fondo de refundación (Fundacion_Y_Refundacion §9.1, D39): el almacén personal (en el campamento donde se reside) o el carro (el que lleva dentro, o el
/// de su columna a la puerta).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LadoDelFondo {
    Almacen,
    Carro,
}

/// El grupo de fuera de `ConfigurarForja`, en el registro; los Aedas no forjan (Heroe_Y_Tropa §4.6).
fn grupo_de_forja_a_u8(g: politica::Grupo) -> u8 {
    match g {
        politica::Grupo::Neutrales => 0,
        politica::Grupo::Aliados => 1,
        politica::Grupo::Enemigos => 2,
        politica::Grupo::Aedas => unreachable!("`ConfigurarForja` no lleva a los Aedas: la traducción y el registro los rechazan"),
    }
}

fn grupo_de_forja_de_u8(i: u8) -> Result<politica::Grupo, ErrorFormato> {
    Ok(match i {
        0 => politica::Grupo::Neutrales,
        1 => politica::Grupo::Aliados,
        2 => politica::Grupo::Enemigos,
        _ => return Err(ErrorFormato("grupo de la forja desconocido")),
    })
}

fn pagar_con_de_u8(i: u8) -> Result<PagarCon, ErrorFormato> {
    match i {
        0 => Ok(PagarCon::AlmacenPersonal),
        1 => Ok(PagarCon::Carro),
        2 => Ok(PagarCon::Monedas),
        3 => Ok(PagarCon::AlmacenPlaza),
        4 => Ok(PagarCon::FondoPlaza),
        5 => Ok(PagarCon::Vale),
        _ => Err(ErrorFormato("forma de pago desconocida")),
    }
}

fn lado_a_u8(l: LadoDelFondo) -> u8 {
    match l {
        LadoDelFondo::Almacen => 0,
        LadoDelFondo::Carro => 1,
    }
}

fn lado_de_u8(i: u8) -> Result<LadoDelFondo, ErrorFormato> {
    match i {
        0 => Ok(LadoDelFondo::Almacen),
        1 => Ok(LadoDelFondo::Carro),
        _ => Err(ErrorFormato("lado del fondo desconocido")),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Peticion {
    /// Cliente que la manda; clave de la idempotencia junto con `peticion_id`.
    pub actor: String,
    pub admin: bool,
    pub peticion_id: String,
    pub version_esperada: Option<u64>,
    pub comando: Comando,
}

/// Una lista de `(recurso, cantidad)`: `n u64 · n × (recurso u8, cantidad i64)`.
fn lineas(w: &mut Escritor, v: &[(Recurso, Mil)]) {
    w.u64(v.len() as u64);
    for &(r, n) in v {
        w.u8(recurso_a_u8(r));
        w.i64(n);
    }
}

fn leer_lineas(r: &mut Lector) -> Result<Vec<(Recurso, Mil)>, ErrorFormato> {
    let mut v = Vec::new();
    for _ in 0..r.cuenta()? {
        v.push((recurso_de_u8(r.u8()?)?, r.i64()?));
    }
    Ok(v)
}

/// La taberna de una compra de intel: `0 · plaza u64` o `1 · campamento u32`.
fn origen_escribir(w: &mut Escritor, o: OrigenIntel) {
    match o {
        OrigenIntel::Plaza(a) => {
            w.u8(0);
            w.u64(a);
        }
        OrigenIntel::Campamento(c) => {
            w.u8(1);
            w.u32(c);
        }
    }
}

fn origen_leer(r: &mut Lector) -> Result<OrigenIntel, ErrorFormato> {
    Ok(match r.u8()? {
        0 => OrigenIntel::Plaza(r.u64()?),
        1 => OrigenIntel::Campamento(r.u32()?),
        _ => return Err(ErrorFormato("taberna de una compra de intel desconocida")),
    })
}

fn lista_u64(w: &mut Escritor, v: &[u64]) {
    w.u64(v.len() as u64);
    v.iter().for_each(|&x| w.u64(x));
}

fn leer_lista_u64(r: &mut Lector) -> Result<Vec<u64>, ErrorFormato> {
    (0..r.cuenta()?).map(|_| r.u64()).collect()
}

impl Peticion {
    pub fn nueva(actor: &str, peticion_id: &str, comando: Comando) -> Self {
        Self { actor: actor.into(), admin: false, peticion_id: peticion_id.into(), version_esperada: None, comando }
    }
    pub fn de_admin(mut self) -> Self {
        self.admin = true;
        self
    }
    /// Un mensaje del servidor de batalla `servidor` (su id en `SERVIDORES_BATALLA`): el actor es `batalla-servidor:<id>`, nunca la cuenta de un jugador.
    pub fn de_servidor_de_batalla(servidor: &str, peticion_id: &str, comando: Comando) -> Self {
        Self::nueva(&format!("{ACTOR_SERVIDOR_DE_BATALLA}{servidor}"), peticion_id, comando)
    }

    pub(crate) fn codificar(&self) -> Vec<u8> {
        let mut w = Escritor::default();
        w.texto(&self.actor);
        w.bool(self.admin);
        w.texto(&self.peticion_id);
        w.opt_u64(self.version_esperada);
        match &self.comando {
            Comando::CrearEjercito { cuenta, faccion, posicion, velocidad, viveres } => {
                w.u8(1);
                w.texto(cuenta);
                w.u32(*faccion);
                w.punto(*posicion);
                w.i64(*velocidad);
                w.i64(*viveres);
            }
            Comando::MarcharA { ejercito, destino } => {
                w.u8(2);
                w.u64(*ejercito);
                w.punto(*destino);
            }
            Comando::Estacionar { ejercito } => {
                w.u8(3);
                w.u64(*ejercito);
            }
            Comando::MarchaForzada { ejercito, activa } => {
                w.u8(181);
                w.u64(*ejercito);
                w.bool(*activa);
            }
            Comando::Reloj(a) => {
                w.u8(4);
                match a {
                    AccionReloj::Pausar => w.u8(0),
                    AccionReloj::Reanudar => w.u8(1),
                    AccionReloj::FijarFactor(f) => {
                        w.u8(2);
                        w.u32(*f);
                    }
                    AccionReloj::AvanzarHasta(t) => {
                        w.u8(3);
                        w.i64(*t);
                    }
                }
            }
            Comando::FijarNivelFaccion { faccion, nivel } => {
                w.u8(5);
                w.u32(*faccion);
                w.u32(*nivel);
            }
            Comando::DarCaravanaFundacion { ejercito } => {
                w.u8(6);
                w.u64(*ejercito);
            }
            Comando::Fundar { ejercito } => {
                w.u8(7);
                w.u64(*ejercito);
            }
            Comando::FijarNivelAsentamiento { asentamiento, nivel } => {
                w.u8(8);
                w.u64(*asentamiento);
                w.u32(*nivel);
            }
            Comando::AgrandarZona { asentamiento } => {
                w.u8(9);
                w.u64(*asentamiento);
            }
            Comando::ReclamarParcela { asentamiento } => {
                w.u8(10);
                w.u64(*asentamiento);
            }
            Comando::SoltarParcela { asentamiento, parcela } => {
                w.u8(11);
                w.u64(*asentamiento);
                w.u32(*parcela);
            }
            Comando::AnadirEdificio { asentamiento, tipo } => {
                w.u8(12);
                w.u64(*asentamiento);
                w.u8(tipo_a_u8(*tipo));
            }
            Comando::QuitarDeCola { asentamiento, edificio } => {
                w.u8(13);
                w.u64(*asentamiento);
                w.u32(*edificio);
            }
            Comando::CancelarConstruccion { asentamiento, edificio } => {
                w.u8(213);
                w.u64(*asentamiento);
                w.u32(*edificio);
            }
            Comando::AsignarBuey { asentamiento, edificio } => {
                w.u8(214);
                w.u64(*asentamiento);
                w.u32(*edificio);
            }
            Comando::ElegirReceta { asentamiento, edificio, insumo } => {
                w.u8(217);
                w.u64(*asentamiento);
                w.u32(*edificio);
                w.u8(recurso_a_u8(*insumo));
            }
            Comando::MoverEnCola { asentamiento, edificio, arriba } => {
                w.u8(14);
                w.u64(*asentamiento);
                w.u32(*edificio);
                w.bool(*arriba);
            }
            Comando::MejorarEdificio { asentamiento, edificio } => {
                w.u8(15);
                w.u64(*asentamiento);
                w.u32(*edificio);
            }
            Comando::AlternarAutoConstruccion { asentamiento, pausada } => {
                w.u8(16);
                w.u64(*asentamiento);
                w.bool(*pausada);
            }
            Comando::AlternarReceta { asentamiento, recurso, pausada } => {
                w.u8(17);
                w.u64(*asentamiento);
                w.u8(recurso_a_u8(*recurso));
                w.bool(*pausada);
            }
            Comando::CalibrarReserva { asentamiento, recurso, valor } => {
                w.u8(18);
                w.u64(*asentamiento);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*valor);
            }
            Comando::SolicitarAscenso { asentamiento } => {
                w.u8(19);
                w.u64(*asentamiento);
            }
            Comando::ActivarPolitica { asentamiento, politica, cargo } => {
                w.u8(20);
                w.u64(*asentamiento);
                w.texto(politica);
                w.u8(cargo_a_u8(*cargo));
            }
            Comando::ProponerTrueque { a, b, lineas_a, lineas_b } => {
                w.u8(21);
                w.u64(*a);
                w.u64(*b);
                lineas(&mut w, lineas_a);
                lineas(&mut w, lineas_b);
            }
            Comando::AceptarTrueque { acuerdo } => {
                w.u8(22);
                w.u64(*acuerdo);
            }
            Comando::RechazarTrueque { acuerdo } => {
                w.u8(23);
                w.u64(*acuerdo);
            }
            Comando::ColocarOrdenMercado { asentamiento, venta, recurso, cantidad, precio } => {
                w.u8(24);
                w.u64(*asentamiento);
                w.bool(*venta);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
                w.opt_i64(*precio);
            }
            Comando::CancelarOrdenMercado { orden } => {
                w.u8(25);
                w.u64(*orden);
            }
            Comando::ComerciarEnPlaza { ejercito, orden, cantidad } => {
                w.u8(26);
                w.u64(*ejercito);
                w.u64(*orden);
                w.i64(*cantidad);
            }
            Comando::CrearCaravana { asentamiento } => {
                w.u8(27);
                w.u64(*asentamiento);
            }
            Comando::AnadirCarro { caravana, tipo } => {
                w.u8(28);
                w.u64(*caravana);
                w.u8(tipo_carro_a_u8(*tipo));
            }
            Comando::AnadirAnimal { caravana, carro, animal } => {
                w.u8(29);
                w.u64(*caravana);
                w.u32(*carro);
                w.u8(animal_a_u8(*animal));
            }
            Comando::MoverCarro { de, a, carro } => {
                w.u8(30);
                w.u64(*de);
                w.u64(*a);
                w.u32(*carro);
            }
            Comando::QuitarCarro { caravana, carro } => {
                w.u8(EXTENDIDO);
                w.u8(0);
                w.u64(*caravana);
                w.u32(*carro);
            }
            Comando::AsignarCarroLibre { caravana, carro } => {
                w.u8(EXTENDIDO);
                w.u8(1);
                w.u64(*caravana);
                w.u32(*carro);
            }
            Comando::DestruirCarroLibre { asentamiento, carro } => {
                w.u8(EXTENDIDO);
                w.u8(2);
                w.u64(*asentamiento);
                w.u32(*carro);
            }
            Comando::DisolverCaravana { caravana } => {
                w.u8(EXTENDIDO);
                w.u8(3);
                w.u64(*caravana);
            }
            Comando::LlevarCaravanaAlTaller { caravana } => {
                w.u8(EXTENDIDO);
                w.u8(61);
                w.u64(*caravana);
            }
            Comando::TerminarCaravana { caravana } => {
                w.u8(EXTENDIDO);
                w.u8(62);
                w.u64(*caravana);
            }
            Comando::RetirarTrueque { acuerdo } => {
                w.u8(EXTENDIDO);
                w.u8(63);
                w.u64(*acuerdo);
            }
            Comando::RecuperarEstructura { heroe, objetivo } => {
                w.u8(EXTENDIDO);
                w.u8(64);
                w.u64(*heroe);
                objetivo_de_ataque_escribir(&mut w, objetivo);
            }
            Comando::ReservarCaravana { caravana, reservada } => {
                w.u8(31);
                w.u64(*caravana);
                w.bool(*reservada);
            }
            Comando::PrepararCaravana { caravana, destino, carga, salir_en, escolta } => {
                // Sin escolta, la etiqueta 32 de siempre; con ella, la 179 (lo mismo más el héroe y sus escuadras), para que los logs viejos sigan leyéndose.
                w.u8(if escolta.is_some() { 179 } else { 32 });
                w.u64(*caravana);
                w.u64(*destino);
                lineas(&mut w, carga);
                w.opt_i64(*salir_en);
                if let Some((heroe, escuadras)) = escolta {
                    w.u64(*heroe);
                    lista_u64(&mut w, escuadras);
                }
            }
            Comando::CancelarCaravana { caravana } => {
                w.u8(33);
                w.u64(*caravana);
            }
            Comando::MoverCargaAparcada { caravana, recurso, cantidad, cargar } => {
                w.u8(34);
                w.u64(*caravana);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
                w.bool(*cargar);
            }
            Comando::EnviarCaravanaAlOrigen { caravana } => {
                w.u8(35);
                w.u64(*caravana);
            }
            Comando::EntregarDeCaravana { ejercito, caravana, acuerdo } => {
                w.u8(36);
                w.u64(*ejercito);
                w.u64(*caravana);
                w.u64(*acuerdo);
            }
            Comando::DarRecursos { asentamiento, recurso, cantidad } => {
                w.u8(37);
                w.u64(*asentamiento);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
            }
            Comando::DarSuministro { ejercito, recurso, cantidad } => {
                w.u8(38);
                w.u64(*ejercito);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
            }
            Comando::AdjuntarCaravana { caravana, ejercito } => {
                w.u8(39);
                w.u64(*caravana);
                w.u64(*ejercito);
            }
            Comando::ComprarEnCampamento { heroe, campamento, recurso, cantidad, pagar_con } => {
                // Sin lado, el código de siempre (41); con lado, el 208 (2026-11-02), que lo añade al final.
                w.u8(if pagar_con.is_some() { 208 } else { 41 });
                w.u64(*heroe);
                w.u32(*campamento);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
                if let Some(pagar_con) = pagar_con {
                    w.u8(*pagar_con as u8);
                }
            }
            Comando::RepostarEnCampamento { heroe, campamento } => {
                w.u8(42);
                w.u64(*heroe);
                w.u32(*campamento);
            }
            Comando::FijarResidencia { heroe, residencia } => {
                w.u8(43);
                w.u64(*heroe);
                residencia_escribir(&mut w, residencia);
            }
            Comando::DarAlmacenPersonal { heroe, recurso, cantidad } => {
                w.u8(44);
                w.u64(*heroe);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
            }
            Comando::MarcarPueblo { asentamiento, nodo } => {
                w.u8(45);
                w.u64(*asentamiento);
                w.u32(*nodo);
            }
            Comando::EntregarMateriales { ejercito, pueblo } => {
                w.u8(46);
                w.u64(*ejercito);
                w.u64(*pueblo);
            }
            Comando::DestruirPueblo { pueblo } => {
                w.u8(47);
                w.u64(*pueblo);
            }
            Comando::CancelarObraDePueblo { pueblo } => {
                w.u8(237);
                w.u64(*pueblo);
            }
            Comando::ReponerCarro { pueblo } => {
                w.u8(48);
                w.u64(*pueblo);
            }
            Comando::MejorarCarro { pueblo } => {
                w.u8(246);
                w.u64(*pueblo);
            }
            Comando::CrearHeroe { cuenta, campamento, controlador, nombre, clase, aspecto } => {
                // Con nombre, la 180 (2026-10-27); sin él, la 49. Las dos llevan la clase desde el 2026-11-12 (BAN63) y el aspecto al final desde el 2026-11-13 (foto y registro nuevos, BAN64).
                w.u8(if nombre.is_some() { 180 } else { 49 });
                w.texto(cuenta);
                w.u32(*campamento);
                w.u8(controlador_a_u8(*controlador));
                if let Some(x) = nombre {
                    w.texto(x);
                }
                w.texto(clase);
                crate::codec_militar::aspecto_escribir(&mut w, aspecto);
            }
            Comando::ReclutarTropa { asentamiento, heroe, tropa } => {
                w.u8(50);
                w.u64(*asentamiento);
                w.u64(*heroe);
                w.u8(tropa_a_u8(*tropa));
            }
            Comando::ReclutarEnCampamento { heroe, tropa, pagar_con } => {
                w.u8(51);
                w.u64(*heroe);
                w.u8(tropa_a_u8(*tropa));
                w.u8(*pagar_con as u8);
            }
            Comando::GuardarLoadout { heroe, loadout, nombre, escuadras, activo } => {
                w.u8(54);
                w.u64(*heroe);
                w.opt_u64(*loadout);
                w.texto(nombre);
                lista_u64(&mut w, escuadras);
                w.u8(activo.map_or(2, u8::from));
            }
            Comando::BorrarLoadout { heroe, loadout } => {
                w.u8(55);
                w.u64(*heroe);
                w.u64(*loadout);
            }
            Comando::RepartirPuntos { heroe, fuerza, destreza, armadura, vitalidad } => {
                w.u8(56);
                w.u64(*heroe);
                [fuerza, destreza, armadura, vitalidad].into_iter().for_each(|&p| w.i64(p));
            }
            Comando::OrdenarEscuadras { heroe, escuadras } => {
                w.u8(57);
                w.u64(*heroe);
                lista_u64(&mut w, escuadras);
            }
            Comando::AsignarGuarnicion { heroe, escuadra } => {
                w.u8(58);
                w.u64(*heroe);
                w.u64(*escuadra);
            }
            Comando::RetirarGuarnicion { heroe, escuadra } => {
                w.u8(59);
                w.u64(*heroe);
                w.u64(*escuadra);
            }
            Comando::PasarAViveres { heroe, cantidad } => {
                w.u8(60);
                w.u64(*heroe);
                w.i64(*cantidad);
            }
            Comando::AsignarEscolta { caravana, heroe, escuadras } => {
                w.u8(61);
                w.u64(*caravana);
                w.u64(*heroe);
                lista_u64(&mut w, escuadras);
            }
            Comando::QuitarEscolta { caravana, heroe, escuadras } => {
                w.u8(62);
                w.u64(*caravana);
                w.u64(*heroe);
                w.bool(escuadras.is_some());
                lista_u64(&mut w, escuadras.as_deref().unwrap_or_default());
            }
            Comando::AnadirMercenarioACaravana { heroe, caravana, mercenario } => {
                w.u8(163);
                w.u64(*heroe);
                w.u64(*caravana);
                w.u64(*mercenario);
            }
            Comando::QuitarMercenarioDeCaravana { heroe, caravana, mercenario } => {
                w.u8(166);
                w.u64(*heroe);
                w.u64(*caravana);
                w.u64(*mercenario);
            }
            Comando::EntrarEnCaravana { heroe, caravana } => {
                w.u8(167);
                w.u64(*heroe);
                w.u64(*caravana);
            }
            Comando::Desconectarse { heroe } => {
                w.u8(63);
                w.u64(*heroe);
            }
            Comando::Conectarse { heroe } => {
                w.u8(64);
                w.u64(*heroe);
            }
            Comando::CerrarSesion { heroe } => {
                w.u8(207);
                w.u64(*heroe);
            }
            Comando::RenombrarCaravana { caravana, nombre } => {
                w.u8(209);
                w.u64(*caravana);
                w.texto(nombre);
            }
            Comando::ReponerCedida { heroe, escuadra } => {
                w.u8(248);
                w.u64(*heroe);
                w.u64(*escuadra);
            }
            Comando::ElegirFormacion { heroe, escuadra, formacion } => {
                w.u8(221);
                w.u64(*heroe);
                w.u64(*escuadra);
                w.texto(formacion);
            }
            Comando::EquiparObjeto { heroe, casilla } => {
                w.u8(222);
                w.u64(*heroe);
                w.u32(*casilla);
            }
            Comando::DesequiparObjeto { heroe, hueco } => {
                w.u8(223);
                w.u64(*heroe);
                w.u8(hueco_a_u8(*hueco));
            }
            Comando::GuardarObjeto { heroe, casilla, cantidad } => {
                w.u8(224);
                w.u64(*heroe);
                w.u32(*casilla);
                w.u32(*cantidad);
            }
            Comando::SacarObjeto { heroe, casilla, cantidad } => {
                w.u8(225);
                w.u64(*heroe);
                w.u32(*casilla);
                w.u32(*cantidad);
            }
            Comando::ComprarObjeto { heroe, objeto } => {
                w.u8(226);
                w.u64(*heroe);
                w.texto(objeto);
            }
            Comando::VenderObjeto { heroe, casilla, cantidad } => {
                w.u8(227);
                w.u64(*heroe);
                w.u32(*casilla);
                w.u32(*cantidad);
            }
            Comando::ForjarObjeto { heroe, objeto } => {
                w.u8(228);
                w.u64(*heroe);
                w.texto(objeto);
            }
            Comando::UsarObjeto { heroe, casilla, escuadra } => {
                w.u8(229);
                w.u64(*heroe);
                w.u32(*casilla);
                w.opt_u64(*escuadra);
            }
            Comando::ConfigurarForja { asentamiento, grupo, abierta, recargo_pct } => {
                w.u8(230);
                w.u64(*asentamiento);
                w.u8(grupo_de_forja_a_u8(*grupo));
                w.bool(*abierta);
                w.u32(*recargo_pct);
            }
            Comando::FijarTecnologias { faccion, tecnologias } => {
                w.u8(65);
                w.u32(*faccion);
                w.u64(tecnologias.len() as u64);
                tecnologias.iter().for_each(|t| w.texto(t));
            }
            Comando::FijarFaccionDeHeroe { heroe, faccion } => {
                w.u8(66);
                w.u64(*heroe);
                w.opt_u64(faccion.map(u64::from));
            }
            Comando::ColocarHeroe { heroe, ubicacion } => {
                w.u8(67);
                w.u64(*heroe);
                ubicacion_escribir(&mut w, ubicacion);
            }
            Comando::HerirHeroe { heroe } => {
                w.u8(68);
                w.u64(*heroe);
            }
            Comando::SalirAlMundo { asentamiento, heroe, escuadras, carga } => {
                w.u8(69);
                w.u64(*asentamiento);
                w.u64(*heroe);
                lista_u64(&mut w, escuadras);
                lineas(&mut w, carga);
            }
            Comando::MovilizarEjercito { asentamiento, heroe, escuadras, carga, politica, caravana_fundacion } => {
                w.u8(70);
                w.u64(*asentamiento);
                w.u64(*heroe);
                lista_u64(&mut w, escuadras);
                lineas(&mut w, carga);
                w.u8(politica_a_u8(*politica));
                w.opt_u64(*caravana_fundacion);
            }
            Comando::SalirDelCampamento { campamento, heroe, escuadras, carga, politica, caravana_fundacion } => {
                w.u8(71);
                w.u32(*campamento);
                w.u64(*heroe);
                lista_u64(&mut w, escuadras);
                lineas(&mut w, carga);
                w.u8(politica_a_u8(*politica));
                w.opt_u64(*caravana_fundacion);
            }
            Comando::EntrarEnAsentamiento { asentamiento, heroe } => {
                w.u8(72);
                w.u64(*asentamiento);
                w.u64(*heroe);
            }
            Comando::SalirDeAsentamiento { asentamiento, heroe } => {
                w.u8(73);
                w.u64(*asentamiento);
                w.u64(*heroe);
            }
            Comando::Guarnecer { asentamiento, heroe } => {
                w.u8(74);
                w.u64(*asentamiento);
                w.u64(*heroe);
            }
            Comando::EntrarEnCampamento { campamento, heroe } => {
                w.u8(75);
                w.u32(*campamento);
                w.u64(*heroe);
            }
            Comando::UnirseAEjercito { asentamiento, heroe, ejercito, escuadras, carga } => {
                w.u8(76);
                w.u64(*asentamiento);
                w.u64(*heroe);
                w.u64(*ejercito);
                lista_u64(&mut w, escuadras);
                lineas(&mut w, carga);
            }
            Comando::UnirseEnCampo { heroe, ejercito } => {
                w.u8(77);
                w.u64(*heroe);
                w.u64(*ejercito);
            }
            Comando::ResponderPeticionDeUnion { heroe, ejercito, solicitante, aceptar } => {
                w.u8(78);
                w.u64(*heroe);
                w.u64(*ejercito);
                w.u64(*solicitante);
                w.bool(*aceptar);
            }
            Comando::ResponderMudanzaAlFundar { heroe, mudarse } => {
                w.u8(EXTENDIDO);
                w.u8(58);
                w.u64(*heroe);
                w.bool(*mudarse);
            }
            Comando::CancelarFundacionPendiente { heroe } => {
                w.u8(EXTENDIDO);
                w.u8(59);
                w.u64(*heroe);
            }
            Comando::SepararseDelEjercito { heroe } => {
                w.u8(79);
                w.u64(*heroe);
            }
            Comando::CederLiderazgo { heroe, sucesor } => {
                w.u8(80);
                w.u64(*heroe);
                w.u64(*sucesor);
            }
            Comando::OrganizarEjercito { heroe, politica } => {
                w.u8(81);
                w.u64(*heroe);
                w.u8(politica_a_u8(*politica));
            }
            Comando::CancelarFormacion { heroe } => {
                w.u8(82);
                w.u64(*heroe);
            }
            Comando::Repostar { heroe, asentamiento } => {
                w.u8(83);
                w.u64(*heroe);
                w.u64(*asentamiento);
            }
            Comando::ConvocarEjercito { heroe, escuadras, carga, politica } => {
                w.u8(84);
                w.u64(*heroe);
                lista_u64(&mut w, escuadras);
                lineas(&mut w, carga);
                w.u8(politica_a_u8(*politica));
            }
            Comando::UnirseAConvocatoria { heroe, convocatoria, escuadras, carga } => {
                w.u8(85);
                w.u64(*heroe);
                w.u64(*convocatoria);
                lista_u64(&mut w, escuadras);
                lineas(&mut w, carga);
            }
            Comando::ResponderPeticionDeConvocatoria { heroe, convocatoria, solicitante, aceptar } => {
                w.u8(86);
                w.u64(*heroe);
                w.u64(*convocatoria);
                w.u64(*solicitante);
                w.bool(*aceptar);
            }
            Comando::CambiarSeleccionDeConvocatoria { heroe, escuadras, carga } => {
                w.u8(87);
                w.u64(*heroe);
                lista_u64(&mut w, escuadras);
                lineas(&mut w, carga);
            }
            Comando::SepararseDeConvocatoria { heroe } => {
                w.u8(88);
                w.u64(*heroe);
            }
            Comando::CancelarConvocatoria { heroe } => {
                w.u8(89);
                w.u64(*heroe);
            }
            Comando::PartirConvocatoria { heroe, caravana_fundacion } => {
                w.u8(90);
                w.u64(*heroe);
                w.opt_u64(*caravana_fundacion);
            }
            Comando::Perseguir { heroe, objetivo } => {
                w.u8(91);
                w.u64(*heroe);
                objetivo_escribir(&mut w, objetivo);
            }
            Comando::DejarDePerseguir { heroe } => {
                w.u8(92);
                w.u64(*heroe);
            }
            Comando::Inspeccionar { heroe, objetivo } => {
                w.u8(93);
                w.u64(*heroe);
                objetivo_escribir(&mut w, objetivo);
            }
            Comando::FijarRelacion { a, b, relacion } => {
                w.u8(94);
                w.u32(*a);
                w.u32(*b);
                w.bool(relacion.is_some());
                w.u8(relacion.map_or(0, relacion_a_u8));
            }
            Comando::Atacar { heroe, objetivo, declara_guerra } => {
                w.u8(95);
                w.u64(*heroe);
                objetivo_de_ataque_escribir(&mut w, objetivo);
                w.bool(*declara_guerra);
            }
            Comando::ColocarBandidos { posicion, nivel } => {
                w.u8(96);
                w.punto(*posicion);
                w.u8(*nivel);
            }
            Comando::DarEscuadra { heroe, tropa, cantidad } => {
                w.u8(97);
                w.u64(*heroe);
                w.u8(tropa_a_u8(*tropa));
                w.i64(*cantidad);
            }
            Comando::FijarControlador { heroe, controlador } => {
                w.u8(98);
                w.u64(*heroe);
                w.u8(controlador_a_u8(*controlador));
            }
            Comando::UnirseABatalla { heroe, batalla, lado, escuadras } => {
                // Sin escuadras elegidas, la 99 de siempre; con ellas, la 231 (2026-11-16), con la lista al final.
                w.u8(if escuadras.is_empty() { 99 } else { 231 });
                w.u64(*heroe);
                w.u64(*batalla);
                w.u8(match lado {
                    None => 0,
                    Some(Lado::Atacante) => 1,
                    Some(Lado::Defensor) => 2,
                });
                if !escuadras.is_empty() {
                    lista_u64(&mut w, escuadras);
                }
            }
            Comando::CancelarBatalla { heroe, batalla } => {
                w.u8(100);
                w.u64(*heroe);
                w.u64(*batalla);
            }
            Comando::BajarseDeBatalla { heroe, batalla } => {
                w.u8(232);
                w.u64(*heroe);
                w.u64(*batalla);
            }
            Comando::ElegirEscuadrasDeBatalla { heroe, batalla, escuadras } => {
                w.u8(236);
                w.u64(*heroe);
                w.u64(*batalla);
                lista_u64(&mut w, escuadras);
            }
            Comando::DarMonedas { heroe, cantidad } => {
                w.u8(233);
                w.u64(*heroe);
                w.i64(*cantidad);
            }
            Comando::DarFondoMonedas { asentamiento, cantidad } => {
                w.u8(234);
                w.u64(*asentamiento);
                w.i64(*cantidad);
            }
            Comando::ColocarAeda { asentamiento, residente } => {
                w.u8(235);
                w.u64(*asentamiento);
                w.bool(*residente);
            }
            Comando::RegistrarAsignacion { batalla, asignacion } => {
                w.u8(101);
                w.u64(*batalla);
                asignacion_escribir(&mut w, asignacion);
            }
            Comando::ConfirmarInicio { batalla, intento, revision } => {
                w.u8(102);
                w.u64(*batalla);
                w.texto(intento);
                w.u32(*revision);
            }
            Comando::RegistrarTokens { batalla, intento, tokens } => {
                w.u8(103);
                w.u64(*batalla);
                w.texto(intento);
                tokens_escribir(&mut w, tokens);
            }
            Comando::RegistrarSalida { batalla, salida } => {
                w.u8(104);
                w.u64(*batalla);
                salida_escribir(&mut w, salida);
            }
            Comando::AplicarResultado { batalla, resultado } => {
                w.u8(105);
                w.u64(*batalla);
                resultado_escribir(&mut w, resultado);
            }
            Comando::ColocarAvanzada { asentamiento, heroe, posicion } => {
                w.u8(106);
                w.u64(*asentamiento);
                w.u64(*heroe);
                w.punto(*posicion);
            }
            Comando::EntregarMaterialesAAvanzada { ejercito, avanzada } => {
                w.u8(107);
                w.u64(*ejercito);
                w.u64(*avanzada);
            }
            Comando::MejorarAvanzada { heroe, avanzada } => {
                w.u8(108);
                w.u64(*heroe);
                w.u64(*avanzada);
            }
            Comando::RepararAvanzada { heroe, avanzada } => {
                w.u8(109);
                w.u64(*heroe);
                w.u64(*avanzada);
            }
            Comando::DestruirAvanzada { heroe, avanzada } => {
                w.u8(110);
                w.u64(*heroe);
                w.u64(*avanzada);
            }
            Comando::ElegirTropaDeAvanzada { heroe, avanzada, tropa } => {
                w.u8(111);
                w.u64(*heroe);
                w.u64(*avanzada);
                w.u8(tropa_a_u8(*tropa));
            }
            Comando::GuarnecerAvanzada { heroe, avanzada, escuadras } => {
                w.u8(112);
                w.u64(*heroe);
                w.u64(*avanzada);
                lista_u64(&mut w, escuadras);
            }
            Comando::RetirarDeAvanzada { heroe, avanzada, escuadras } => {
                w.u8(113);
                w.u64(*heroe);
                w.u64(*avanzada);
                lista_u64(&mut w, escuadras);
            }
            Comando::RepostarEnAvanzada { heroe, avanzada } => {
                w.u8(114);
                w.u64(*heroe);
                w.u64(*avanzada);
            }
            Comando::DepositarEnAvanzada { ejercito, avanzada, recurso, cantidad } => {
                w.u8(115);
                w.u64(*ejercito);
                w.u64(*avanzada);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
            }
            Comando::CancelarObraDeAvanzada { heroe, avanzada } => {
                w.u8(116);
                w.u64(*heroe);
                w.u64(*avanzada);
            }
            Comando::EntrarEnPueblo { pueblo, heroe } => {
                w.u8(119);
                w.u64(*pueblo);
                w.u64(*heroe);
            }
            Comando::SalirDePueblo { pueblo, heroe } => {
                w.u8(120);
                w.u64(*pueblo);
                w.u64(*heroe);
            }
            Comando::EntrarEnAvanzada { avanzada, heroe } => {
                w.u8(121);
                w.u64(*avanzada);
                w.u64(*heroe);
            }
            Comando::SalirDeAvanzada { avanzada, heroe } => {
                w.u8(122);
                w.u64(*avanzada);
                w.u64(*heroe);
            }
            Comando::VaciarCarro { heroe } => {
                w.u8(118);
                w.u64(*heroe);
            }
            Comando::VolverABase { heroe } => {
                w.u8(EXTENDIDO);
                w.u8(20);
                w.u64(*heroe);
            }
            Comando::PedirAmistad { heroe, nombre } => {
                w.u8(EXTENDIDO);
                w.u8(73);
                w.u64(*heroe);
                w.texto(nombre);
            }
            Comando::ResponderAmistad { heroe, de, si } => {
                w.u8(EXTENDIDO);
                w.u8(74);
                w.u64(*heroe);
                w.u64(*de);
                w.bool(*si);
            }
            Comando::QuitarAmistad { heroe, otro } => {
                w.u8(EXTENDIDO);
                w.u8(75);
                w.u64(*heroe);
                w.u64(*otro);
            }
            Comando::Bloquear { heroe, nombre } => {
                w.u8(EXTENDIDO);
                w.u8(76);
                w.u64(*heroe);
                w.texto(nombre);
            }
            Comando::Desechar { heroe, caravana, recurso, cantidad } => {
                w.u8(EXTENDIDO);
                w.u8(78);
                w.u64(*heroe);
                w.opt_u64(*caravana);
                w.u8(recurso_a_u8(*recurso));
                w.opt_i64(*cantidad);
            }
            Comando::Desbloquear { heroe, otro } => {
                w.u8(EXTENDIDO);
                w.u8(77);
                w.u64(*heroe);
                w.u64(*otro);
            }
            Comando::AbrirAlijo { heroe, alijo } => {
                w.u8(174);
                w.u64(*heroe);
                w.u32(*alijo);
            }
            Comando::MarcarAldea { asentamiento, punto, cultivo } => {
                w.u8(183);
                w.u64(*asentamiento);
                w.punto(*punto);
                w.u8(*cultivo as u8);
            }
            Comando::MejorarAldea { pueblo } => {
                w.u8(184);
                w.u64(*pueblo);
            }
            Comando::ReclamarRecompensa { heroe, dueno, mision } => {
                w.u8(182);
                w.u64(*heroe);
                crate::misiones::escribir_dueno(&mut w, *dueno);
                w.texto(mision);
            }
            Comando::AceptarMision { heroe, dueno, mision } => {
                w.u8(185);
                w.u64(*heroe);
                crate::misiones::escribir_dueno(&mut w, *dueno);
                w.texto(mision);
            }
            Comando::ElegirTablon { heroe, dueno, diarias, semanales } => {
                w.u8(186);
                w.u64(*heroe);
                crate::misiones::escribir_dueno(&mut w, *dueno);
                for l in [diarias, semanales] {
                    w.u64(l.len() as u64);
                    l.iter().for_each(|x| w.texto(x));
                }
            }
            Comando::FijarCatalogoMisiones { catalogo } => {
                w.u8(187);
                w.texto(catalogo);
            }
            Comando::GuarnecerPueblo { heroe, pueblo, escuadras } | Comando::RetirarDePueblo { heroe, pueblo, escuadras } => {
                w.u8(if matches!(self.comando, Comando::GuarnecerPueblo { .. }) { 188 } else { 189 });
                w.u64(*heroe);
                w.u64(*pueblo);
                lista_u64(&mut w, escuadras);
            }
            Comando::CargarDePueblo { heroe, pueblo, recurso, cantidad } | Comando::DejarEnPueblo { heroe, pueblo, recurso, cantidad } => {
                w.u8(if matches!(self.comando, Comando::CargarDePueblo { .. }) { 190 } else { 191 });
                w.u64(*heroe);
                w.u64(*pueblo);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
            }
            Comando::CargarDePlaza { heroe, asentamiento, recurso, cantidad } | Comando::DejarEnPlaza { heroe, asentamiento, recurso, cantidad } => {
                w.u8(if matches!(self.comando, Comando::CargarDePlaza { .. }) { 192 } else { 193 });
                w.u64(*heroe);
                w.u64(*asentamiento);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
            }
            Comando::CerrarAlmacenACiudadanos { asentamiento, cerrado } => {
                w.u8(194);
                w.u64(*asentamiento);
                w.bool(*cerrado);
            }
            Comando::CerrarReclutamientoACiudadanos { asentamiento, cerrado } => {
                w.u8(218);
                w.u64(*asentamiento);
                w.bool(*cerrado);
            }
            Comando::PausarConsumo { asentamiento, recurso, pausado } => {
                w.u8(219);
                w.u64(*asentamiento);
                w.u8(recurso_a_u8(*recurso));
                w.bool(*pausado);
            }
            Comando::ElegirPoliticaAlimentaria { asentamiento, politica } => {
                w.u8(255);
                w.u64(*asentamiento);
                w.u8(*politica as u8);
            }
            Comando::CelebrarFiesta { asentamiento, fiesta } => {
                w.u8(EXTENDIDO);
                w.u8(65);
                w.u64(*asentamiento);
                w.u8(*fiesta as u8);
            }
            Comando::InvitarAGrupo { heroe, nombre } => {
                w.u8(EXTENDIDO);
                w.u8(66);
                w.u64(*heroe);
                w.texto(nombre);
            }
            Comando::ResponderInvitacionGrupo { heroe, grupo, si } => {
                w.u8(EXTENDIDO);
                w.u8(67);
                w.u64(*heroe);
                w.u64(*grupo);
                w.bool(*si);
            }
            Comando::PedirEntrarEnGrupo { heroe, nombre } => {
                w.u8(EXTENDIDO);
                w.u8(68);
                w.u64(*heroe);
                w.texto(nombre);
            }
            Comando::ResponderSolicitudGrupo { heroe, solicitante, si } => {
                w.u8(EXTENDIDO);
                w.u8(69);
                w.u64(*heroe);
                w.u64(*solicitante);
                w.bool(*si);
            }
            Comando::SalirDelGrupo { heroe } => {
                w.u8(EXTENDIDO);
                w.u8(70);
                w.u64(*heroe);
            }
            Comando::ExpulsarDelGrupo { heroe, miembro } => {
                w.u8(EXTENDIDO);
                w.u8(71);
                w.u64(*heroe);
                w.u64(*miembro);
            }
            Comando::PasarMandoDelGrupo { heroe, miembro } => {
                w.u8(EXTENDIDO);
                w.u8(72);
                w.u64(*heroe);
                w.u64(*miembro);
            }
            Comando::ComprarRumor { heroe, origen, tipo } => {
                w.u8(220);
                w.u64(*heroe);
                origen_escribir(&mut w, *origen);
                w.u8(*tipo as u8);
            }
            Comando::EncargarCaravana { caravana, destino, modo, salir_en, en_origen, en_destino, mas } => {
                w.u8(195);
                w.u64(*caravana);
                w.u64(*destino);
                w.u8(modo_a_u8(*modo));
                w.opt_i64(*salir_en);
                parada_escribir(&mut w, en_origen);
                parada_escribir(&mut w, en_destino);
                mas_escribir(&mut w, mas);
            }
            Comando::CambiarEncargo { caravana, destino, salir_en, en_origen, en_destino, mas } => {
                w.u8(196);
                w.u64(*caravana);
                w.u64(*destino);
                w.opt_i64(*salir_en);
                parada_escribir(&mut w, en_origen);
                parada_escribir(&mut w, en_destino);
                mas_escribir(&mut w, mas);
            }
            Comando::CancelarEncargo { caravana } => {
                w.u8(197);
                w.u64(*caravana);
            }
            Comando::DetenerEncargo { caravana } => {
                w.u8(212);
                w.u64(*caravana);
            }
            Comando::ContratarMercenario { heroe, mercenario, trabajo, plazo, residencia, pagar_con } => {
                // Sin `pagar_con`, el 200 de siempre; con él (2026-11-03), el 210, que lo lleva al final.
                w.u8(if pagar_con.is_some() { 210 } else { 200 });
                w.u64(*heroe);
                w.u64(*mercenario);
                w.u8(codec_contratos::trabajo_a_u8(*trabajo));
                w.opt_u64(plazo.map(u64::from));
                w.opt_u64(*residencia);
                if let Some(pagar_con) = pagar_con {
                    w.u8(*pagar_con as u8);
                }
            }
            Comando::ProrrogarContrato { heroe, mercenario, plazo, pagar_con } => {
                w.u8(if pagar_con.is_some() { 211 } else { 201 });
                w.u64(*heroe);
                w.u64(*mercenario);
                w.u8(*plazo);
                if let Some(pagar_con) = pagar_con {
                    w.u8(*pagar_con as u8);
                }
            }
            Comando::OrdenarMercenario { heroe, mercenarios, tipo, objetivo } => {
                w.u8(202);
                w.u64(*heroe);
                lista_u64(&mut w, mercenarios);
                w.u8(codec_contratos::tipo_orden_a_u8(*tipo));
                codec_contratos::objetivo_escribir(&mut w, objetivo);
            }
            Comando::TerminarOrdenMercenario { heroe, mercenarios } => {
                w.u8(EXTENDIDO);
                w.u8(60);
                w.u64(*heroe);
                lista_u64(&mut w, mercenarios);
            }
            Comando::PriorizarSequito { heroe, mercenarios } => {
                w.u8(239);
                w.u64(*heroe);
                lista_u64(&mut w, mercenarios);
            }
            Comando::MudarMercenario { heroe, mercenario, plaza } => {
                w.u8(203);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.u64(*plaza);
            }
            Comando::DespedirMercenario { heroe, mercenario } => {
                w.u8(204);
                w.u64(*heroe);
                w.u64(*mercenario);
            }
            Comando::ValorarMercenario { heroe, mercenario, buena } => {
                w.u8(205);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.bool(*buena);
            }
            Comando::ElegirPremioDeTropa { heroe, mercenario, tropa } => {
                w.u8(243);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.u8(tropa_a_u8(*tropa));
            }
            Comando::ProponerCesion { heroe, mercenario, a } => {
                w.u8(240);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.u64(*a);
            }
            Comando::ResponderCesion { heroe, mercenario, acepta } => {
                w.u8(241);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.bool(*acepta);
            }
            Comando::AcabarCesion { heroe, mercenario } => {
                w.u8(242);
                w.u64(*heroe);
                w.u64(*mercenario);
            }
            Comando::Juramentar { heroe, mercenario, pagar_con } => {
                w.u8(244);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.bool(pagar_con.is_some());
                if let Some(pagar_con) = pagar_con {
                    w.u8(*pagar_con as u8);
                }
            }
            Comando::ReponerMercenario { heroe, mercenario, escuadra } => {
                w.u8(247);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.bool(escuadra.is_some());
                if let Some(escuadra) = escuadra {
                    w.u64(*escuadra);
                }
            }
            Comando::ConfigurarRenovacion { heroe, mercenario, plazo } => {
                w.u8(245);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.bool(plazo.is_some());
                if let Some(dias) = plazo {
                    w.u8(*dias);
                }
            }
            Comando::EquiparAMercenario { heroe, mercenario, casilla } => {
                w.u8(250);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.u32(*casilla);
            }
            Comando::FijarLoadoutDeMercenario { heroe, mercenario, escuadras } => {
                w.u8(251);
                w.u64(*heroe);
                w.u64(*mercenario);
                lista_u64(&mut w, escuadras);
            }
            Comando::SoltarEquipoDeMercenario { heroe, mercenario, hueco } => {
                w.u8(252);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.u8(hueco_a_u8(*hueco));
            }
            Comando::SoltarLoadoutDeMercenario { heroe, mercenario } => {
                w.u8(253);
                w.u64(*heroe);
                w.u64(*mercenario);
            }
            Comando::RecogerDeLaConsigna { heroe, casilla } => {
                w.u8(254);
                w.u64(*heroe);
                w.u32(*casilla);
            }
            Comando::AnadirAlEjercito { heroe, mercenario } => {
                w.u8(161);
                w.u64(*heroe);
                w.u64(*mercenario);
            }
            Comando::QuitarDelEjercito { heroe, mercenario } => {
                w.u8(162);
                w.u64(*heroe);
                w.u64(*mercenario);
            }
            Comando::ElegirPiezaDeMercenario { heroe, mercenario, hueco } => {
                w.u8(164);
                w.u64(*heroe);
                w.u64(*mercenario);
                w.u8(hueco_a_u8(*hueco));
            }
            Comando::RepartirPuntosDeMercenario { heroe, mercenario, fuerza, destreza, armadura, vitalidad } => {
                w.u8(165);
                w.u64(*heroe);
                w.u64(*mercenario);
                [fuerza, destreza, armadura, vitalidad].into_iter().for_each(|&p| w.i64(p));
            }
            Comando::AdoptarTecnologia { heroe, faccion, tecnologia } => {
                w.u8(175);
                w.u64(*heroe);
                w.u32(*faccion);
                w.u8(*tecnologia);
            }
            Comando::ComprarTecnologiaAeda { heroe, asentamiento, tecnologia } => {
                w.u8(176);
                w.u64(*heroe);
                w.u64(*asentamiento);
                w.u8(*tecnologia);
            }
            Comando::EmpezarEpica { heroe, asentamiento, aeda, tecnologia } => {
                w.u8(177);
                w.u64(*heroe);
                w.u64(*asentamiento);
                w.u32(*aeda);
                w.u8(*tecnologia);
            }
            Comando::AbandonarEpica { heroe, asentamiento, aeda } => {
                w.u8(178);
                w.u64(*heroe);
                w.u64(*asentamiento);
                w.u32(*aeda);
            }
            Comando::ComprometerRecinto { asentamiento, cargo, nivel } => {
                w.u8(123);
                w.u64(*asentamiento);
                w.u8(cargo_a_u8(*cargo));
                w.u8(*nivel);
            }
            Comando::MejorarRecinto { asentamiento, cargo, recinto } => {
                w.u8(124);
                w.u64(*asentamiento);
                w.u8(cargo_a_u8(*cargo));
                w.u32(*recinto);
            }
            Comando::AbandonarRecinto { asentamiento, recinto } => {
                w.u8(125);
                w.u64(*asentamiento);
                w.u32(*recinto);
            }
            Comando::ComprarMirada { heroe, origen, centro } => {
                w.u8(126);
                w.u64(*heroe);
                origen_escribir(&mut w, *origen);
                w.punto(*centro);
            }
            Comando::ComprarInformePlaza { heroe, origen, asentamiento } => {
                w.u8(127);
                w.u64(*heroe);
                origen_escribir(&mut w, *origen);
                w.u64(*asentamiento);
            }
            Comando::ComprarInformeRegion { heroe, asentamiento, tipo } => {
                w.u8(215);
                w.u64(*heroe);
                w.u64(*asentamiento);
                w.u8(*tipo as u8);
            }
            Comando::TomarOrdenADistancia { asentamiento, orden, cantidad } => {
                w.u8(216);
                w.u64(*asentamiento);
                w.u64(*orden);
                w.i64(*cantidad);
            }
            Comando::GuardarEnAlmacenPersonal { heroe, recurso, cantidad } | Comando::SacarDelAlmacenPersonal { heroe, recurso, cantidad } => {
                w.u8(if matches!(self.comando, Comando::GuardarEnAlmacenPersonal { .. }) { 138 } else { 139 });
                w.u64(*heroe);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
            }
            Comando::CargarCaravana { ejercito, caravana, asentamiento, recurso, cantidad } => {
                w.u8(140);
                w.u64(*ejercito);
                w.u64(*caravana);
                w.u64(*asentamiento);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
            }
            Comando::ReclamarCaravana { heroe, caravana, politica } => {
                w.u8(141);
                w.u64(*heroe);
                w.u64(*caravana);
                w.u8(politica_a_u8(*politica));
            }
            Comando::SoltarCaravana { ejercito, caravana, heroe } => {
                w.u8(142);
                w.u64(*ejercito);
                w.u64(*caravana);
                w.u64(*heroe);
            }
            Comando::LlamarCaravanaACasa { heroe, caravana } => {
                w.u8(EXTENDIDO);
                w.u8(56);
                w.u64(*heroe);
                w.u64(*caravana);
            }
            Comando::ResponderLlamadaDeCaravana { heroe, caravana, entregar } => {
                w.u8(EXTENDIDO);
                w.u8(57);
                w.u64(*heroe);
                w.u64(*caravana);
                w.bool(*entregar);
            }
            Comando::CrearFaccion { heroe, nombre, sigilo } => {
                w.u8(128);
                w.u64(*heroe);
                w.texto(nombre);
                w.bool(sigilo.is_some());
                if let Some(s) = sigilo {
                    sigilo_escribir(&mut w, s);
                }
            }
            Comando::SolicitarIngreso { heroe, faccion } => {
                w.u8(129);
                w.u64(*heroe);
                w.u32(*faccion);
            }
            Comando::CancelarSolicitud { heroe, faccion } => {
                w.u8(238);
                w.u64(*heroe);
                w.u32(*faccion);
            }
            Comando::ResponderSolicitud { heroe, faccion, solicitante, aceptar } => {
                w.u8(130);
                w.u64(*heroe);
                w.u32(*faccion);
                w.u64(*solicitante);
                w.bool(*aceptar);
            }
            Comando::DejarFaccion { heroe } => {
                w.u8(131);
                w.u64(*heroe);
            }
            Comando::AsignarRey { heroe, faccion, designado } => {
                w.u8(132);
                w.u64(*heroe);
                w.u32(*faccion);
                w.u64(*designado);
            }
            Comando::AsignarEmbajador { heroe, faccion, designado } => {
                w.u8(133);
                w.u64(*heroe);
                w.u32(*faccion);
                w.u64(*designado);
            }
            Comando::CambiarResidencia { heroe, asentamiento } => {
                w.u8(134);
                w.u64(*heroe);
                w.u64(*asentamiento);
            }
            Comando::ResidirEnCampamento { heroe, campamento } => {
                w.u8(135);
                w.u64(*heroe);
                w.u32(*campamento);
            }
            Comando::DejarResidencia { heroe } => {
                w.u8(136);
                w.u64(*heroe);
            }
            Comando::DesignarCapital { heroe, faccion, asentamiento } => {
                w.u8(137);
                w.u64(*heroe);
                w.u32(*faccion);
                w.u64(*asentamiento);
            }
            Comando::RenombrarAsentamiento { heroe, asentamiento, nombre } => {
                w.u8(143);
                w.u64(*heroe);
                w.u64(*asentamiento);
                w.texto(nombre);
            }
            Comando::RenombrarPueblo { heroe, pueblo, nombre } => {
                w.u8(249);
                w.u64(*heroe);
                w.u64(*pueblo);
                w.texto(nombre);
            }
            Comando::ProponerRelacion { heroe, a, b, vasallaje, tributo } => {
                w.u8(144);
                w.u64(*heroe);
                w.u32(*a);
                w.u32(*b);
                w.bool(*vasallaje);
                w.bool(tributo.is_some());
                if let Some((r, n)) = tributo {
                    w.u8(recurso_a_u8(*r));
                    w.i64(*n);
                }
            }
            Comando::ResponderRelacion { heroe, propuesta, aceptar } => {
                w.u8(145);
                w.u64(*heroe);
                w.u64(*propuesta);
                w.bool(*aceptar);
            }
            Comando::RetirarRelacion { heroe, propuesta } => {
                w.u8(146);
                w.u64(*heroe);
                w.u64(*propuesta);
            }
            Comando::DeclararGuerra { heroe, a, b } => {
                w.u8(147);
                w.u64(*heroe);
                w.u32(*a);
                w.u32(*b);
            }
            Comando::ProponerPaz { heroe, relacion, faccion } => {
                w.u8(148);
                w.u64(*heroe);
                w.u64(*relacion);
                w.u32(*faccion);
            }
            Comando::RomperRelacion { heroe, relacion, iniciador } => {
                w.u8(149);
                w.u64(*heroe);
                w.u64(*relacion);
                w.u32(*iniciador);
            }
            Comando::ProponerAcuerdoComercial { heroe, a, b } => {
                w.u8(EXTENDIDO);
                w.u8(10);
                w.u64(*heroe);
                w.u32(*a);
                w.u32(*b);
            }
            Comando::RomperAcuerdoComercial { heroe, a, b } => {
                w.u8(EXTENDIDO);
                w.u8(11);
                w.u64(*heroe);
                w.u32(*a);
                w.u32(*b);
            }
            Comando::FijarMisionesUnicas { catalogo } => {
                w.u8(EXTENDIDO);
                w.u8(40);
                w.texto(catalogo);
            }
            Comando::RebelionVasallo { heroe, relacion } => {
                w.u8(150);
                w.u64(*heroe);
                w.u64(*relacion);
            }
            Comando::AdmitirOtrasFacciones { heroe, faccion, admitir } => {
                w.u8(151);
                w.u64(*heroe);
                w.u32(*faccion);
                w.bool(*admitir);
            }
            Comando::AlternarReabastecerAliados { asentamiento, permitido } => {
                w.u8(152);
                w.u64(*asentamiento);
                w.bool(*permitido);
            }
            Comando::AportarARefundacion { heroe, recurso, cantidad, lado } | Comando::RetirarDeRefundacion { heroe, recurso, cantidad, lado } => {
                w.u8(if matches!(self.comando, Comando::AportarARefundacion { .. }) { 153 } else { 154 });
                w.u64(*heroe);
                w.u8(recurso_a_u8(*recurso));
                w.i64(*cantidad);
                w.u8(lado_a_u8(*lado));
            }
            Comando::ComprarCaravanaDeRefundacion { heroe } => {
                w.u8(155);
                w.u64(*heroe);
            }
            Comando::LanzarCaravanaFundacion { heroe, asentamiento } => {
                w.u8(156);
                w.u64(*heroe);
                w.u64(*asentamiento);
            }
            Comando::DesarmarCaravanaFundacion { heroe, caravana } => {
                w.u8(157);
                w.u64(*heroe);
                w.u64(*caravana);
            }
            Comando::AsignarCargoLocal { heroe, asentamiento, cargo, designado } => {
                w.u8(158);
                w.u64(*heroe);
                w.u64(*asentamiento);
                w.u8(cargo_a_u8(*cargo));
                w.u64(*designado);
            }
            Comando::FijarPuerta { heroe, asentamiento, cerrada_a } => {
                w.u8(159);
                w.u64(*heroe);
                w.u64(*asentamiento);
                w.u8(cerrada_a.bits());
            }
            Comando::VetarJugador { heroe, asentamiento, vetado, vetar } => {
                w.u8(160);
                w.u64(*heroe);
                w.u64(*asentamiento);
                w.u64(*vetado);
                w.bool(*vetar);
            }
            Comando::ProponerAnexion { heroe, absorbente, absorbida } => {
                w.u8(168);
                w.u64(*heroe);
                w.u32(*absorbente);
                w.u32(*absorbida);
            }
            Comando::ResponderAnexion { heroe, propuesta, aceptar } | Comando::ResponderFusion { heroe, propuesta, aceptar } => {
                w.u8(if matches!(self.comando, Comando::ResponderAnexion { .. }) { 169 } else { 172 });
                w.u64(*heroe);
                w.u64(*propuesta);
                w.bool(*aceptar);
            }
            Comando::RetirarAnexion { heroe, propuesta } | Comando::RetirarFusion { heroe, propuesta } => {
                w.u8(if matches!(self.comando, Comando::RetirarAnexion { .. }) { 170 } else { 173 });
                w.u64(*heroe);
                w.u64(*propuesta);
            }
            Comando::ProponerFusion { heroe, a, b, nombre, rey } => {
                w.u8(171);
                w.u64(*heroe);
                w.u32(*a);
                w.u32(*b);
                w.texto(nombre);
                w.u64(*rey);
            }
        }
        w.0
    }

    pub(crate) fn decodificar(bytes: &[u8]) -> Result<Peticion, ErrorFormato> {
        let mut r = Lector::nuevo(bytes);
        let (actor, admin, peticion_id, version_esperada) = (r.texto()?, r.bool()?, r.texto()?, r.opt_u64()?);
        let codigo = r.u8()?;
        let comando = match codigo {
            1 => Comando::CrearEjercito { cuenta: r.texto()?, faccion: r.u32()?, posicion: r.punto()?, velocidad: r.i64()?, viveres: r.i64()? },
            2 => Comando::MarcharA { ejercito: r.u64()?, destino: r.punto()? },
            3 => Comando::Estacionar { ejercito: r.u64()? },
            4 => Comando::Reloj(match r.u8()? {
                0 => AccionReloj::Pausar,
                1 => AccionReloj::Reanudar,
                2 => AccionReloj::FijarFactor(r.u32()?),
                3 => AccionReloj::AvanzarHasta(r.i64()?),
                _ => return Err(ErrorFormato("acción de reloj desconocida")),
            }),
            5 => Comando::FijarNivelFaccion { faccion: r.u32()?, nivel: r.u32()? },
            6 => Comando::DarCaravanaFundacion { ejercito: r.u64()? },
            7 => Comando::Fundar { ejercito: r.u64()? },
            8 => Comando::FijarNivelAsentamiento { asentamiento: r.u64()?, nivel: r.u32()? },
            9 => Comando::AgrandarZona { asentamiento: r.u64()? },
            10 => Comando::ReclamarParcela { asentamiento: r.u64()? },
            11 => Comando::SoltarParcela { asentamiento: r.u64()?, parcela: r.u32()? },
            12 => Comando::AnadirEdificio { asentamiento: r.u64()?, tipo: tipo_de_u8(r.u8()?)? },
            13 => Comando::QuitarDeCola { asentamiento: r.u64()?, edificio: r.u32()? },
            14 => Comando::MoverEnCola { asentamiento: r.u64()?, edificio: r.u32()?, arriba: r.bool()? },
            15 => Comando::MejorarEdificio { asentamiento: r.u64()?, edificio: r.u32()? },
            16 => Comando::AlternarAutoConstruccion { asentamiento: r.u64()?, pausada: r.bool()? },
            17 => Comando::AlternarReceta { asentamiento: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, pausada: r.bool()? },
            18 => Comando::CalibrarReserva { asentamiento: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, valor: r.i64()? },
            19 => Comando::SolicitarAscenso { asentamiento: r.u64()? },
            20 => Comando::ActivarPolitica { asentamiento: r.u64()?, politica: r.texto()?, cargo: cargo_de_u8(r.u8()?)? },
            21 => Comando::ProponerTrueque { a: r.u64()?, b: r.u64()?, lineas_a: leer_lineas(&mut r)?, lineas_b: leer_lineas(&mut r)? },
            22 => Comando::AceptarTrueque { acuerdo: r.u64()? },
            23 => Comando::RechazarTrueque { acuerdo: r.u64()? },
            24 => Comando::ColocarOrdenMercado { asentamiento: r.u64()?, venta: r.bool()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()?, precio: r.opt_i64()? },
            25 => Comando::CancelarOrdenMercado { orden: r.u64()? },
            26 => Comando::ComerciarEnPlaza { ejercito: r.u64()?, orden: r.u64()?, cantidad: r.i64()? },
            27 => Comando::CrearCaravana { asentamiento: r.u64()? },
            28 => Comando::AnadirCarro { caravana: r.u64()?, tipo: tipo_carro_de_u8(r.u8()?)? },
            29 => Comando::AnadirAnimal { caravana: r.u64()?, carro: r.u32()?, animal: animal_de_u8(r.u8()?)? },
            30 => Comando::MoverCarro { de: r.u64()?, a: r.u64()?, carro: r.u32()? },
            31 => Comando::ReservarCaravana { caravana: r.u64()?, reservada: r.bool()? },
            32 => Comando::PrepararCaravana { caravana: r.u64()?, destino: r.u64()?, carga: leer_lineas(&mut r)?, salir_en: r.opt_i64()?, escolta: None },
            33 => Comando::CancelarCaravana { caravana: r.u64()? },
            34 => Comando::MoverCargaAparcada { caravana: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()?, cargar: r.bool()? },
            35 => Comando::EnviarCaravanaAlOrigen { caravana: r.u64()? },
            36 => Comando::EntregarDeCaravana { ejercito: r.u64()?, caravana: r.u64()?, acuerdo: r.u64()? },
            37 => Comando::DarRecursos { asentamiento: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            38 => Comando::DarSuministro { ejercito: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            39 => Comando::AdjuntarCaravana { caravana: r.u64()?, ejercito: r.u64()? },
            40 => return Err(ErrorFormato("comando retirado: el 40 era `AparcarCaravana`, que hace `SoltarCaravana` (2026-12-02)")),
            41 => Comando::ComprarEnCampamento { heroe: r.u64()?, campamento: r.u32()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()?, pagar_con: None },
            42 => Comando::RepostarEnCampamento { heroe: r.u64()?, campamento: r.u32()? },
            43 => Comando::FijarResidencia { heroe: r.u64()?, residencia: residencia_leer(&mut r)? },
            44 => Comando::DarAlmacenPersonal { heroe: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            45 => Comando::MarcarPueblo { asentamiento: r.u64()?, nodo: r.u32()? },
            46 => Comando::EntregarMateriales { ejercito: r.u64()?, pueblo: r.u64()? },
            47 => Comando::DestruirPueblo { pueblo: r.u64()? },
            237 => Comando::CancelarObraDePueblo { pueblo: r.u64()? },
            48 => Comando::ReponerCarro { pueblo: r.u64()? },
            246 => Comando::MejorarCarro { pueblo: r.u64()? },
            49 => Comando::CrearHeroe { cuenta: r.texto()?, campamento: r.u32()?, controlador: controlador_de_u8(r.u8()?)?, nombre: None, clase: r.texto()?, aspecto: crate::codec_militar::aspecto_leer(&mut r)? },
            50 => Comando::ReclutarTropa { asentamiento: r.u64()?, heroe: r.u64()?, tropa: tropa_de_u8(r.u8()?)? },
            51 => Comando::ReclutarEnCampamento { heroe: r.u64()?, tropa: tropa_de_u8(r.u8()?)?, pagar_con: pagar_con_de_u8(r.u8()?)? },
            52 | 53 => return Err(ErrorFormato("comando retirado: el 52 y el 53 eran `PedirPrestamo` y `ReponerPrestamo`; el héroe nace con sus levas y las repone reclutando (2026-12-16)")),
            54 => Comando::GuardarLoadout {
                heroe: r.u64()?,
                loadout: r.opt_u64()?,
                nombre: r.texto()?,
                escuadras: leer_lista_u64(&mut r)?,
                activo: match r.u8()? {
                    0 => Some(false),
                    1 => Some(true),
                    2 => None,
                    _ => return Err(ErrorFormato("valor de «activo» desconocido")),
                },
            },
            55 => Comando::BorrarLoadout { heroe: r.u64()?, loadout: r.u64()? },
            56 => Comando::RepartirPuntos { heroe: r.u64()?, fuerza: r.i64()?, destreza: r.i64()?, armadura: r.i64()?, vitalidad: r.i64()? },
            57 => Comando::OrdenarEscuadras { heroe: r.u64()?, escuadras: leer_lista_u64(&mut r)? },
            58 => Comando::AsignarGuarnicion { heroe: r.u64()?, escuadra: r.u64()? },
            59 => Comando::RetirarGuarnicion { heroe: r.u64()?, escuadra: r.u64()? },
            60 => Comando::PasarAViveres { heroe: r.u64()?, cantidad: r.i64()? },
            61 => Comando::AsignarEscolta { caravana: r.u64()?, heroe: r.u64()?, escuadras: leer_lista_u64(&mut r)? },
            62 => {
                let (caravana, heroe, con_ids) = (r.u64()?, r.u64()?, r.bool()?);
                let ids = leer_lista_u64(&mut r)?;
                Comando::QuitarEscolta { caravana, heroe, escuadras: con_ids.then_some(ids) }
            }
            163 => Comando::AnadirMercenarioACaravana { heroe: r.u64()?, caravana: r.u64()?, mercenario: r.u64()? },
            166 => Comando::QuitarMercenarioDeCaravana { heroe: r.u64()?, caravana: r.u64()?, mercenario: r.u64()? },
            167 => Comando::EntrarEnCaravana { heroe: r.u64()?, caravana: r.u64()? },
            63 => Comando::Desconectarse { heroe: r.u64()? },
            64 => Comando::Conectarse { heroe: r.u64()? },
            65 => Comando::FijarTecnologias { faccion: r.u32()?, tecnologias: (0..r.cuenta()?).map(|_| r.texto()).collect::<Result<_, _>>()? },
            66 => Comando::FijarFaccionDeHeroe {
                heroe: r.u64()?,
                faccion: r.opt_u64()?.map(u32::try_from).transpose().map_err(|_| ErrorFormato("Facción fuera de rango"))?,
            },
            67 => Comando::ColocarHeroe { heroe: r.u64()?, ubicacion: ubicacion_leer(&mut r)? },
            68 => Comando::HerirHeroe { heroe: r.u64()? },
            69 => Comando::SalirAlMundo { asentamiento: r.u64()?, heroe: r.u64()?, escuadras: leer_lista_u64(&mut r)?, carga: leer_lineas(&mut r)? },
            70 => Comando::MovilizarEjercito { asentamiento: r.u64()?, heroe: r.u64()?, escuadras: leer_lista_u64(&mut r)?, carga: leer_lineas(&mut r)?, politica: politica_de_u8(r.u8()?)?, caravana_fundacion: r.opt_u64()? },
            71 => Comando::SalirDelCampamento { campamento: r.u32()?, heroe: r.u64()?, escuadras: leer_lista_u64(&mut r)?, carga: leer_lineas(&mut r)?, politica: politica_de_u8(r.u8()?)?, caravana_fundacion: r.opt_u64()? },
            72 => Comando::EntrarEnAsentamiento { asentamiento: r.u64()?, heroe: r.u64()? },
            73 => Comando::SalirDeAsentamiento { asentamiento: r.u64()?, heroe: r.u64()? },
            74 => Comando::Guarnecer { asentamiento: r.u64()?, heroe: r.u64()? },
            75 => Comando::EntrarEnCampamento { campamento: r.u32()?, heroe: r.u64()? },
            76 => Comando::UnirseAEjercito { asentamiento: r.u64()?, heroe: r.u64()?, ejercito: r.u64()?, escuadras: leer_lista_u64(&mut r)?, carga: leer_lineas(&mut r)? },
            77 => Comando::UnirseEnCampo { heroe: r.u64()?, ejercito: r.u64()? },
            78 => Comando::ResponderPeticionDeUnion { heroe: r.u64()?, ejercito: r.u64()?, solicitante: r.u64()?, aceptar: r.bool()? },
            79 => Comando::SepararseDelEjercito { heroe: r.u64()? },
            80 => Comando::CederLiderazgo { heroe: r.u64()?, sucesor: r.u64()? },
            81 => Comando::OrganizarEjercito { heroe: r.u64()?, politica: politica_de_u8(r.u8()?)? },
            82 => Comando::CancelarFormacion { heroe: r.u64()? },
            83 => Comando::Repostar { heroe: r.u64()?, asentamiento: r.u64()? },
            84 => Comando::ConvocarEjercito { heroe: r.u64()?, escuadras: leer_lista_u64(&mut r)?, carga: leer_lineas(&mut r)?, politica: politica_de_u8(r.u8()?)? },
            85 => Comando::UnirseAConvocatoria { heroe: r.u64()?, convocatoria: r.u64()?, escuadras: leer_lista_u64(&mut r)?, carga: leer_lineas(&mut r)? },
            86 => Comando::ResponderPeticionDeConvocatoria { heroe: r.u64()?, convocatoria: r.u64()?, solicitante: r.u64()?, aceptar: r.bool()? },
            87 => Comando::CambiarSeleccionDeConvocatoria { heroe: r.u64()?, escuadras: leer_lista_u64(&mut r)?, carga: leer_lineas(&mut r)? },
            88 => Comando::SepararseDeConvocatoria { heroe: r.u64()? },
            89 => Comando::CancelarConvocatoria { heroe: r.u64()? },
            90 => Comando::PartirConvocatoria { heroe: r.u64()?, caravana_fundacion: r.opt_u64()? },
            91 => Comando::Perseguir { heroe: r.u64()?, objetivo: objetivo_leer(&mut r)? },
            92 => Comando::DejarDePerseguir { heroe: r.u64()? },
            93 => Comando::Inspeccionar { heroe: r.u64()?, objetivo: objetivo_leer(&mut r)? },
            94 => {
                let (a, b, hay, relacion) = (r.u32()?, r.u32()?, r.bool()?, relacion_de_u8(r.u8()?)?);
                Comando::FijarRelacion { a, b, relacion: hay.then_some(relacion) }
            }
            95 => Comando::Atacar { heroe: r.u64()?, objetivo: objetivo_de_ataque_leer(&mut r)?, declara_guerra: r.bool()? },
            96 => Comando::ColocarBandidos { posicion: r.punto()?, nivel: r.u8()? },
            97 => Comando::DarEscuadra { heroe: r.u64()?, tropa: tropa_de_u8(r.u8()?)?, cantidad: r.i64()? },
            98 => Comando::FijarControlador { heroe: r.u64()?, controlador: controlador_de_u8(r.u8()?)? },
            n @ (99 | 231) => Comando::UnirseABatalla {
                heroe: r.u64()?,
                batalla: r.u64()?,
                lado: match r.u8()? {
                    0 => None,
                    1 => Some(Lado::Atacante),
                    2 => Some(Lado::Defensor),
                    _ => return Err(ErrorFormato("lado de batalla desconocido")),
                },
                escuadras: if n == 231 { leer_lista_u64(&mut r)? } else { Vec::new() },
            },
            100 => Comando::CancelarBatalla { heroe: r.u64()?, batalla: r.u64()? },
            101 => Comando::RegistrarAsignacion { batalla: r.u64()?, asignacion: asignacion_leer(&mut r)? },
            102 => Comando::ConfirmarInicio { batalla: r.u64()?, intento: r.texto()?, revision: r.u32()? },
            103 => Comando::RegistrarTokens { batalla: r.u64()?, intento: r.texto()?, tokens: tokens_leer(&mut r)? },
            104 => Comando::RegistrarSalida { batalla: r.u64()?, salida: salida_leer(&mut r)? },
            105 => Comando::AplicarResultado { batalla: r.u64()?, resultado: resultado_leer(&mut r)? },
            106 => Comando::ColocarAvanzada { asentamiento: r.u64()?, heroe: r.u64()?, posicion: r.punto()? },
            107 => Comando::EntregarMaterialesAAvanzada { ejercito: r.u64()?, avanzada: r.u64()? },
            108 => Comando::MejorarAvanzada { heroe: r.u64()?, avanzada: r.u64()? },
            109 => Comando::RepararAvanzada { heroe: r.u64()?, avanzada: r.u64()? },
            110 => Comando::DestruirAvanzada { heroe: r.u64()?, avanzada: r.u64()? },
            111 => Comando::ElegirTropaDeAvanzada { heroe: r.u64()?, avanzada: r.u64()?, tropa: tropa_de_u8(r.u8()?)? },
            112 => Comando::GuarnecerAvanzada { heroe: r.u64()?, avanzada: r.u64()?, escuadras: leer_lista_u64(&mut r)? },
            113 => Comando::RetirarDeAvanzada { heroe: r.u64()?, avanzada: r.u64()?, escuadras: leer_lista_u64(&mut r)? },
            114 => Comando::RepostarEnAvanzada { heroe: r.u64()?, avanzada: r.u64()? },
            115 => Comando::DepositarEnAvanzada { ejercito: r.u64()?, avanzada: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            116 => Comando::CancelarObraDeAvanzada { heroe: r.u64()?, avanzada: r.u64()? },
            117 => return Err(ErrorFormato("comando retirado: el 117 era `FijarAcceso`, el alias de `FijarPuerta` (5E-12, retirado en 5H)")),
            118 => Comando::VaciarCarro { heroe: r.u64()? },
            119 => Comando::EntrarEnPueblo { pueblo: r.u64()?, heroe: r.u64()? },
            120 => Comando::SalirDePueblo { pueblo: r.u64()?, heroe: r.u64()? },
            121 => Comando::EntrarEnAvanzada { avanzada: r.u64()?, heroe: r.u64()? },
            122 => Comando::SalirDeAvanzada { avanzada: r.u64()?, heroe: r.u64()? },
            123 => Comando::ComprometerRecinto { asentamiento: r.u64()?, cargo: cargo_de_u8(r.u8()?)?, nivel: r.u8()? },
            124 => Comando::MejorarRecinto { asentamiento: r.u64()?, cargo: cargo_de_u8(r.u8()?)?, recinto: r.u32()? },
            125 => Comando::AbandonarRecinto { asentamiento: r.u64()?, recinto: r.u32()? },
            126 => Comando::ComprarMirada { heroe: r.u64()?, origen: origen_leer(&mut r)?, centro: r.punto()? },
            127 => Comando::ComprarInformePlaza { heroe: r.u64()?, origen: origen_leer(&mut r)?, asentamiento: r.u64()? },
            215 => Comando::ComprarInformeRegion { heroe: r.u64()?, asentamiento: r.u64()?, tipo: tipo_informe_region_leer(&mut r)? },
            216 => Comando::TomarOrdenADistancia { asentamiento: r.u64()?, orden: r.u64()?, cantidad: r.i64()? },
            138 => Comando::GuardarEnAlmacenPersonal { heroe: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            139 => Comando::SacarDelAlmacenPersonal { heroe: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            140 => Comando::CargarCaravana { ejercito: r.u64()?, caravana: r.u64()?, asentamiento: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            141 => Comando::ReclamarCaravana { heroe: r.u64()?, caravana: r.u64()?, politica: politica_de_u8(r.u8()?)? },
            142 => Comando::SoltarCaravana { ejercito: r.u64()?, caravana: r.u64()?, heroe: r.u64()? },
            128 => {
                let (heroe, nombre) = (r.u64()?, r.texto()?);
                Comando::CrearFaccion { heroe, nombre, sigilo: if r.bool()? { Some(sigilo_leer(&mut r)?) } else { None } }
            }
            129 => Comando::SolicitarIngreso { heroe: r.u64()?, faccion: r.u32()? },
            238 => Comando::CancelarSolicitud { heroe: r.u64()?, faccion: r.u32()? },
            239 => Comando::PriorizarSequito { heroe: r.u64()?, mercenarios: leer_lista_u64(&mut r)? },
            130 => Comando::ResponderSolicitud { heroe: r.u64()?, faccion: r.u32()?, solicitante: r.u64()?, aceptar: r.bool()? },
            131 => Comando::DejarFaccion { heroe: r.u64()? },
            132 => Comando::AsignarRey { heroe: r.u64()?, faccion: r.u32()?, designado: r.u64()? },
            133 => Comando::AsignarEmbajador { heroe: r.u64()?, faccion: r.u32()?, designado: r.u64()? },
            134 => Comando::CambiarResidencia { heroe: r.u64()?, asentamiento: r.u64()? },
            135 => Comando::ResidirEnCampamento { heroe: r.u64()?, campamento: r.u32()? },
            136 => Comando::DejarResidencia { heroe: r.u64()? },
            137 => Comando::DesignarCapital { heroe: r.u64()?, faccion: r.u32()?, asentamiento: r.u64()? },
            143 => Comando::RenombrarAsentamiento { heroe: r.u64()?, asentamiento: r.u64()?, nombre: r.texto()? },
            249 => Comando::RenombrarPueblo { heroe: r.u64()?, pueblo: r.u64()?, nombre: r.texto()? },
            144 => {
                let (heroe, a, b, vasallaje) = (r.u64()?, r.u32()?, r.u32()?, r.bool()?);
                let tributo = if r.bool()? { Some((recurso_de_u8(r.u8()?)?, r.i64()?)) } else { None };
                Comando::ProponerRelacion { heroe, a, b, vasallaje, tributo }
            }
            145 => Comando::ResponderRelacion { heroe: r.u64()?, propuesta: r.u64()?, aceptar: r.bool()? },
            146 => Comando::RetirarRelacion { heroe: r.u64()?, propuesta: r.u64()? },
            147 => Comando::DeclararGuerra { heroe: r.u64()?, a: r.u32()?, b: r.u32()? },
            148 => Comando::ProponerPaz { heroe: r.u64()?, relacion: r.u64()?, faccion: r.u32()? },
            149 => Comando::RomperRelacion { heroe: r.u64()?, relacion: r.u64()?, iniciador: r.u32()? },
            150 => Comando::RebelionVasallo { heroe: r.u64()?, relacion: r.u64()? },
            151 => Comando::AdmitirOtrasFacciones { heroe: r.u64()?, faccion: r.u32()?, admitir: r.bool()? },
            152 => Comando::AlternarReabastecerAliados { asentamiento: r.u64()?, permitido: r.bool()? },
            153 => Comando::AportarARefundacion { heroe: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()?, lado: lado_de_u8(r.u8()?)? },
            154 => Comando::RetirarDeRefundacion { heroe: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()?, lado: lado_de_u8(r.u8()?)? },
            155 => Comando::ComprarCaravanaDeRefundacion { heroe: r.u64()? },
            156 => Comando::LanzarCaravanaFundacion { heroe: r.u64()?, asentamiento: r.u64()? },
            157 => Comando::DesarmarCaravanaFundacion { heroe: r.u64()?, caravana: r.u64()? },
            158 => Comando::AsignarCargoLocal { heroe: r.u64()?, asentamiento: r.u64()?, cargo: cargo_de_u8(r.u8()?)?, designado: r.u64()? },
            159 => Comando::FijarPuerta { heroe: r.u64()?, asentamiento: r.u64()?, cerrada_a: Grupos::desde_bits(r.u8()?) },
            160 => Comando::VetarJugador { heroe: r.u64()?, asentamiento: r.u64()?, vetado: r.u64()?, vetar: r.bool()? },
            168 => Comando::ProponerAnexion { heroe: r.u64()?, absorbente: r.u32()?, absorbida: r.u32()? },
            169 => Comando::ResponderAnexion { heroe: r.u64()?, propuesta: r.u64()?, aceptar: r.bool()? },
            170 => Comando::RetirarAnexion { heroe: r.u64()?, propuesta: r.u64()? },
            171 => Comando::ProponerFusion { heroe: r.u64()?, a: r.u32()?, b: r.u32()?, nombre: r.texto()?, rey: r.u64()? },
            172 => Comando::ResponderFusion { heroe: r.u64()?, propuesta: r.u64()?, aceptar: r.bool()? },
            173 => Comando::RetirarFusion { heroe: r.u64()?, propuesta: r.u64()? },
            174 => Comando::AbrirAlijo { heroe: r.u64()?, alijo: r.u32()? },
            175 => Comando::AdoptarTecnologia { heroe: r.u64()?, faccion: r.u32()?, tecnologia: r.u8()? },
            176 => Comando::ComprarTecnologiaAeda { heroe: r.u64()?, asentamiento: r.u64()?, tecnologia: r.u8()? },
            177 => Comando::EmpezarEpica { heroe: r.u64()?, asentamiento: r.u64()?, aeda: r.u32()?, tecnologia: r.u8()? },
            178 => Comando::AbandonarEpica { heroe: r.u64()?, asentamiento: r.u64()?, aeda: r.u32()? },
            179 => Comando::PrepararCaravana { caravana: r.u64()?, destino: r.u64()?, carga: leer_lineas(&mut r)?, salir_en: r.opt_i64()?, escolta: Some((r.u64()?, leer_lista_u64(&mut r)?)) },
            180 => Comando::CrearHeroe { cuenta: r.texto()?, campamento: r.u32()?, controlador: controlador_de_u8(r.u8()?)?, nombre: Some(r.texto()?), clase: r.texto()?, aspecto: crate::codec_militar::aspecto_leer(&mut r)? },
            181 => Comando::MarchaForzada { ejercito: r.u64()?, activa: r.bool()? },
            182 => Comando::ReclamarRecompensa { heroe: r.u64()?, dueno: crate::misiones::leer_dueno(&mut r)?, mision: r.texto()? },
            183 => Comando::MarcarAldea { asentamiento: r.u64()?, punto: r.punto()?, cultivo: *Cultivo::TODOS.get(usize::from(r.u8()?)).ok_or(ErrorFormato("cultivo de aldea desconocido"))? },
            184 => Comando::MejorarAldea { pueblo: r.u64()? },
            185 => Comando::AceptarMision { heroe: r.u64()?, dueno: crate::misiones::leer_dueno(&mut r)?, mision: r.texto()? },
            186 => {
                let (heroe, dueno) = (r.u64()?, crate::misiones::leer_dueno(&mut r)?);
                let diarias = (0..r.cuenta()?).map(|_| r.texto()).collect::<Result<_, _>>()?;
                let semanales = (0..r.cuenta()?).map(|_| r.texto()).collect::<Result<_, _>>()?;
                Comando::ElegirTablon { heroe, dueno, diarias, semanales }
            }
            187 => Comando::FijarCatalogoMisiones { catalogo: r.texto()? },
            188 => Comando::GuarnecerPueblo { heroe: r.u64()?, pueblo: r.u64()?, escuadras: leer_lista_u64(&mut r)? },
            189 => Comando::RetirarDePueblo { heroe: r.u64()?, pueblo: r.u64()?, escuadras: leer_lista_u64(&mut r)? },
            190 => Comando::CargarDePueblo { heroe: r.u64()?, pueblo: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            191 => Comando::DejarEnPueblo { heroe: r.u64()?, pueblo: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            192 => Comando::CargarDePlaza { heroe: r.u64()?, asentamiento: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            193 => Comando::DejarEnPlaza { heroe: r.u64()?, asentamiento: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()? },
            194 => Comando::CerrarAlmacenACiudadanos { asentamiento: r.u64()?, cerrado: r.bool()? },
            195 => Comando::EncargarCaravana { caravana: r.u64()?, destino: r.u64()?, modo: modo_de_u8(r.u8()?)?, salir_en: r.opt_i64()?, en_origen: parada_leer(&mut r)?, en_destino: parada_leer(&mut r)?, mas: mas_leer(&mut r)? },
            196 => Comando::CambiarEncargo { caravana: r.u64()?, destino: r.u64()?, salir_en: r.opt_i64()?, en_origen: parada_leer(&mut r)?, en_destino: parada_leer(&mut r)?, mas: mas_leer(&mut r)? },
            197 => Comando::CancelarEncargo { caravana: r.u64()? },
            212 => Comando::DetenerEncargo { caravana: r.u64()? },
            213 => Comando::CancelarConstruccion { asentamiento: r.u64()?, edificio: r.u32()? },
            214 => Comando::AsignarBuey { asentamiento: r.u64()?, edificio: r.u32()? },
            217 => Comando::ElegirReceta { asentamiento: r.u64()?, edificio: r.u32()?, insumo: recurso_de_u8(r.u8()?)? },
            218 => Comando::CerrarReclutamientoACiudadanos { asentamiento: r.u64()?, cerrado: r.bool()? },
            219 => Comando::PausarConsumo { asentamiento: r.u64()?, recurso: recurso_de_u8(r.u8()?)?, pausado: r.bool()? },
            255 => Comando::ElegirPoliticaAlimentaria {
                asentamiento: r.u64()?,
                politica: *PoliticaAlimentaria::TODAS.get(r.u8()? as usize).ok_or(ErrorFormato("política alimentaria desconocida"))?,
            },
            220 => Comando::ComprarRumor { heroe: r.u64()?, origen: origen_leer(&mut r)?, tipo: tipo_rumor_leer(&mut r)? },
            198 | 199 => return Err(ErrorFormato("comando retirado: el 198 y el 199 eran `OfrecerseComoMercenario` y `RetirarOferta`; los mercenarios ya no tienen cuenta (2026-12-03)")),
            200 | 210 => Comando::ContratarMercenario {
                heroe: r.u64()?,
                mercenario: r.u64()?,
                trabajo: codec_contratos::trabajo_de_u8(r.u8()?)?,
                plazo: r.opt_u64()?.map(|d| u8::try_from(d).map_err(|_| ErrorFormato("plazo de contrato fuera de rango"))).transpose()?,
                residencia: r.opt_u64()?,
                pagar_con: if codigo == 210 { Some(pagar_con_de_u8(r.u8()?)?) } else { None },
            },
            201 => Comando::ProrrogarContrato { heroe: r.u64()?, mercenario: r.u64()?, plazo: r.u8()?, pagar_con: None },
            211 => Comando::ProrrogarContrato { heroe: r.u64()?, mercenario: r.u64()?, plazo: r.u8()?, pagar_con: Some(pagar_con_de_u8(r.u8()?)?) },
            202 => Comando::OrdenarMercenario { heroe: r.u64()?, mercenarios: leer_lista_u64(&mut r)?, tipo: codec_contratos::tipo_orden_de_u8(r.u8()?)?, objetivo: codec_contratos::objetivo_leer(&mut r)? },
            203 => Comando::MudarMercenario { heroe: r.u64()?, mercenario: r.u64()?, plaza: r.u64()? },
            204 => Comando::DespedirMercenario { heroe: r.u64()?, mercenario: r.u64()? },
            205 => Comando::ValorarMercenario { heroe: r.u64()?, mercenario: r.u64()?, buena: r.bool()? },
            240 => Comando::ProponerCesion { heroe: r.u64()?, mercenario: r.u64()?, a: r.u64()? },
            241 => Comando::ResponderCesion { heroe: r.u64()?, mercenario: r.u64()?, acepta: r.bool()? },
            242 => Comando::AcabarCesion { heroe: r.u64()?, mercenario: r.u64()? },
            243 => Comando::ElegirPremioDeTropa { heroe: r.u64()?, mercenario: r.u64()?, tropa: tropa_de_u8(r.u8()?)? },
            244 => Comando::Juramentar { heroe: r.u64()?, mercenario: r.u64()?, pagar_con: if r.bool()? { Some(pagar_con_de_u8(r.u8()?)?) } else { None } },
            247 => Comando::ReponerMercenario { heroe: r.u64()?, mercenario: r.u64()?, escuadra: if r.bool()? { Some(r.u64()?) } else { None } },
            245 => Comando::ConfigurarRenovacion { heroe: r.u64()?, mercenario: r.u64()?, plazo: if r.bool()? { Some(r.u8()?) } else { None } },
            250 => Comando::EquiparAMercenario { heroe: r.u64()?, mercenario: r.u64()?, casilla: r.u32()? },
            251 => Comando::FijarLoadoutDeMercenario { heroe: r.u64()?, mercenario: r.u64()?, escuadras: leer_lista_u64(&mut r)? },
            252 => Comando::SoltarEquipoDeMercenario { heroe: r.u64()?, mercenario: r.u64()?, hueco: hueco_de_u8(r.u8()?)? },
            253 => Comando::SoltarLoadoutDeMercenario { heroe: r.u64()?, mercenario: r.u64()? },
            254 => Comando::RecogerDeLaConsigna { heroe: r.u64()?, casilla: r.u32()? },
            161 => Comando::AnadirAlEjercito { heroe: r.u64()?, mercenario: r.u64()? },
            162 => Comando::QuitarDelEjercito { heroe: r.u64()?, mercenario: r.u64()? },
            164 => Comando::ElegirPiezaDeMercenario { heroe: r.u64()?, mercenario: r.u64()?, hueco: hueco_de_u8(r.u8()?)? },
            165 => Comando::RepartirPuntosDeMercenario { heroe: r.u64()?, mercenario: r.u64()?, fuerza: r.i64()?, destreza: r.i64()?, armadura: r.i64()?, vitalidad: r.i64()? },
            207 => Comando::CerrarSesion { heroe: r.u64()? },
            208 => Comando::ComprarEnCampamento { heroe: r.u64()?, campamento: r.u32()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.i64()?, pagar_con: Some(pagar_con_de_u8(r.u8()?)?) },
            209 => Comando::RenombrarCaravana { caravana: r.u64()?, nombre: r.texto()? },
            248 => Comando::ReponerCedida { heroe: r.u64()?, escuadra: r.u64()? },
            221 => Comando::ElegirFormacion { heroe: r.u64()?, escuadra: r.u64()?, formacion: r.texto()? },
            222 => Comando::EquiparObjeto { heroe: r.u64()?, casilla: r.u32()? },
            223 => Comando::DesequiparObjeto { heroe: r.u64()?, hueco: hueco_de_u8(r.u8()?)? },
            224 => Comando::GuardarObjeto { heroe: r.u64()?, casilla: r.u32()?, cantidad: r.u32()? },
            225 => Comando::SacarObjeto { heroe: r.u64()?, casilla: r.u32()?, cantidad: r.u32()? },
            226 => Comando::ComprarObjeto { heroe: r.u64()?, objeto: r.texto()? },
            227 => Comando::VenderObjeto { heroe: r.u64()?, casilla: r.u32()?, cantidad: r.u32()? },
            228 => Comando::ForjarObjeto { heroe: r.u64()?, objeto: r.texto()? },
            229 => Comando::UsarObjeto { heroe: r.u64()?, casilla: r.u32()?, escuadra: r.opt_u64()? },
            232 => Comando::BajarseDeBatalla { heroe: r.u64()?, batalla: r.u64()? },
            236 => Comando::ElegirEscuadrasDeBatalla { heroe: r.u64()?, batalla: r.u64()?, escuadras: leer_lista_u64(&mut r)? },
            233 => Comando::DarMonedas { heroe: r.u64()?, cantidad: r.i64()? },
            234 => Comando::DarFondoMonedas { asentamiento: r.u64()?, cantidad: r.i64()? },
            235 => Comando::ColocarAeda { asentamiento: r.u64()?, residente: r.bool()? },
            230 => Comando::ConfigurarForja { asentamiento: r.u64()?, grupo: grupo_de_forja_de_u8(r.u8()?)?, abierta: r.bool()?, recargo_pct: r.u32()? },
            EXTENDIDO => match r.u8()? {
                0 => Comando::QuitarCarro { caravana: r.u64()?, carro: r.u32()? },
                1 => Comando::AsignarCarroLibre { caravana: r.u64()?, carro: r.u32()? },
                2 => Comando::DestruirCarroLibre { asentamiento: r.u64()?, carro: r.u32()? },
                3 => Comando::DisolverCaravana { caravana: r.u64()? },
                10 => Comando::ProponerAcuerdoComercial { heroe: r.u64()?, a: r.u32()?, b: r.u32()? },
                11 => Comando::RomperAcuerdoComercial { heroe: r.u64()?, a: r.u32()?, b: r.u32()? },
                20 => Comando::VolverABase { heroe: r.u64()? },
                40 => Comando::FijarMisionesUnicas { catalogo: r.texto()? },
                56 => Comando::LlamarCaravanaACasa { heroe: r.u64()?, caravana: r.u64()? },
                57 => Comando::ResponderLlamadaDeCaravana { heroe: r.u64()?, caravana: r.u64()?, entregar: r.bool()? },
                58 => Comando::ResponderMudanzaAlFundar { heroe: r.u64()?, mudarse: r.bool()? },
                59 => Comando::CancelarFundacionPendiente { heroe: r.u64()? },
                60 => Comando::TerminarOrdenMercenario { heroe: r.u64()?, mercenarios: leer_lista_u64(&mut r)? },
                61 => Comando::LlevarCaravanaAlTaller { caravana: r.u64()? },
                62 => Comando::TerminarCaravana { caravana: r.u64()? },
                63 => Comando::RetirarTrueque { acuerdo: r.u64()? },
                64 => Comando::RecuperarEstructura { heroe: r.u64()?, objetivo: objetivo_de_ataque_leer(&mut r)? },
                73 => Comando::PedirAmistad { heroe: r.u64()?, nombre: r.texto()? },
                74 => Comando::ResponderAmistad { heroe: r.u64()?, de: r.u64()?, si: r.bool()? },
                75 => Comando::QuitarAmistad { heroe: r.u64()?, otro: r.u64()? },
                76 => Comando::Bloquear { heroe: r.u64()?, nombre: r.texto()? },
                78 => Comando::Desechar { heroe: r.u64()?, caravana: r.opt_u64()?, recurso: recurso_de_u8(r.u8()?)?, cantidad: r.opt_i64()? },
                77 => Comando::Desbloquear { heroe: r.u64()?, otro: r.u64()? },
                65 => Comando::CelebrarFiesta { asentamiento: r.u64()?, fiesta: *Fiesta::TODAS.get(r.u8()? as usize).ok_or(ErrorFormato("fiesta desconocida"))? },
                66 => Comando::InvitarAGrupo { heroe: r.u64()?, nombre: r.texto()? },
                67 => Comando::ResponderInvitacionGrupo { heroe: r.u64()?, grupo: r.u64()?, si: r.bool()? },
                68 => Comando::PedirEntrarEnGrupo { heroe: r.u64()?, nombre: r.texto()? },
                69 => Comando::ResponderSolicitudGrupo { heroe: r.u64()?, solicitante: r.u64()?, si: r.bool()? },
                70 => Comando::SalirDelGrupo { heroe: r.u64()? },
                71 => Comando::ExpulsarDelGrupo { heroe: r.u64()?, miembro: r.u64()? },
                72 => Comando::PasarMandoDelGrupo { heroe: r.u64()?, miembro: r.u64()? },
                _ => return Err(ErrorFormato("comando extendido desconocido")),
            },
            _ => return Err(ErrorFormato("comando desconocido")),
        };
        r.fin()?;
        Ok(Peticion { actor, admin, peticion_id, version_esperada, comando })
    }
}

/// El byte de código se acabó (el 254 fue el último libre): el 206 abre un segundo byte para los comandos nuevos (2026-12-11, comercio y caravanas).
/// Se escriben `w.u8(EXTENDIDO); w.u8(subcódigo)` y se leen en el `match` de `EXTENDIDO` de `decodificar`.
const EXTENDIDO: u8 = 206;

/// Códigos de rechazo estables (`RechazoOrden.codigo`).
pub mod rechazos {
    pub const NO_AUTORIZADO: &str = "no_autorizado";
    pub const VERSION_OBSOLETA: &str = "version.obsoleta";
    pub const EJERCITO_DESCONOCIDO: &str = "ejercito.desconocido";
    pub const HEROE_DESCONOCIDO: &str = "heroe.desconocido";
    pub const RUTA_IMPOSIBLE: &str = "ruta.imposible";
    /// Una orden vacía (sin cuerpo).
    pub const ORDEN_NO_SOPORTADA: &str = "orden.no_soportada";
    /// Una orden del contrato que el núcleo aún no tiene (política, tecnología, Aedas y refundación): se rechaza con este código estable en vez de descartarse.
    pub const ORDEN_NO_DISPONIBLE: &str = "orden.no_disponible";
    /// Un valor de la orden fuera de su catálogo cerrado, o un id que no tiene la forma de ninguna entidad (`orden.forma_invalida`).
    pub const ORDEN_FORMA_INVALIDA: &str = "orden.forma_invalida";
    /// La `peticion_id` que manda el cliente pasa de `PETICION_ID_MAX` bytes (64): la orden no llega al núcleo ni se recuerda.
    pub const PETICION_ID_LARGO: &str = "peticion_id.largo";
    /// `obra-N` no es ningún pueblo ni ninguna avanzada.
    pub const OBRA_DE_MAPA_DESCONOCIDA: &str = "obra_de_mapa.desconocida";
    /// `repostar` sin `lugar_id` y sin ninguna plaza ni avanzada operativa a la puerta de la columna.
    pub const REPOSTAR_SIN_LUGAR: &str = "repostar.sin_lugar";
    pub const OBJETIVO_NO_SOPORTADO: &str = "objetivo.no_soportado";
    pub const RELOJ_INVALIDO: &str = "reloj.invalido";
    pub const SIN_MUNDO: &str = "mundo.no_cargado";
    pub const ASENTAMIENTO_DESCONOCIDO: &str = "asentamiento.desconocido";
    pub const SIN_CARAVANA: &str = "fundacion.sin_caravana";
    pub const FUNDACION_SIN_FACCION: &str = "fundacion.sin_faccion";
    /// Ningún héroe de la columna es ciudadano de la Facción de la caravana: no hay fundadores (`minFundadoresParaFaccionNueva`, 1).
    pub const FUNDACION_SIN_FUNDADORES: &str = "fundacion.sin_fundadores";
    /// La columna espera las respuestas de la mudanza de su fundación (60 s): está parada y no admite órdenes que la muevan o la cambien (Víctor, 2026-12-11).
    pub const FUNDACION_EN_MUDANZA: &str = "fundacion.en_mudanza";
    /// Contestar a una mudanza o cancelar una fundación cuando no hay ninguna pendiente para el héroe.
    pub const FUNDACION_SIN_PENDIENTE: &str = "fundacion.sin_pendiente";

    pub const CAP_ALCANZADO: &str = "fundacion.cap_alcanzado";
    pub const NIVEL_INVALIDO: &str = "nivel.invalido";
    pub const PARCELA_SIN_LIBRES: &str = "parcela.sin_libres";
    pub const PARCELA_AJENA: &str = "parcela.no_es_tuya";
    // Obras (`ErrorObra` del crate `asentamiento`).
    pub const OBRA_TECNOLOGIA_FALTANTE: &str = "obra.tecnologia_faltante";
    pub const OBRA_TIPO_NO_MANUAL: &str = "obra.tipo_no_manual";
    pub const OBRA_UNICO: &str = "obra.unico";
    pub const OBRA_TOPE_ALMACENES: &str = "obra.tope_almacenes";
    pub const OBRA_TOPE_VIVIENDAS: &str = "obra.tope_viviendas";
    pub const OBRA_NIVEL_INSUFICIENTE: &str = "obra.nivel_insuficiente";
    /// Falta el edificio que pide para construirse, activo y con su nivel: el Albergue de caravanas pide un Mercado (2026-11-03).
    pub const OBRA_FALTA_EDIFICIO: &str = "obra.falta_edificio";
    pub const OBRA_SOLO_POR_PUEBLO: &str = "obra.solo_por_pueblo";
    /// El Corral solo existe en las aldeas agrícolas (§14.2).
    pub const OBRA_SOLO_EN_ALDEA: &str = "obra.solo_en_aldea";
    pub const OBRA_TOPE_TRANSFORMACION: &str = "obra.tope_transformacion";
    pub const OBRA_GRAN_FUNDICION: &str = "obra.gran_fundicion";
    pub const OBRA_COLA_LLENA: &str = "obra.cola_llena";
    pub const OBRA_SIN_SITIO: &str = "obra.sin_sitio";
    pub const OBRA_RECURSOS_INSUFICIENTES: &str = "obra.recursos_insuficientes";
    pub const EDIFICIO_DESCONOCIDO: &str = "edificio.desconocido";
    pub const OBRA_NO_ESTA_EN_COLA: &str = "obra.no_esta_en_cola";
    /// El edificio no tiene obra en curso que cancelar: ni en construcción ni mejorándose (2026-11-06).
    pub const OBRA_NO_ESTA_EN_CURSO: &str = "obra.no_esta_en_curso";
    pub const OBRA_NO_MEJORABLE: &str = "obra.no_mejorable";
    /// La Maravilla o la estatua piden más prestigio del que tiene la Facción (tanda 69 §13).
    pub const OBRA_PRESTIGIO_INSUFICIENTE: &str = "obra.prestigio_insuficiente";
    /// La estatua solo se levanta en la capital de la Facción (tanda 69 §13).
    pub const OBRA_SOLO_EN_CAPITAL: &str = "obra.solo_en_capital";
    /// La plaza ya tiene todas las bodegas (o prensas) que caben en ella (`TALLERES_DE_UNA_RECETA.maximoPorPlaza`, 2026-11-09).
    pub const OBRA_TOPE_POR_PLAZA: &str = "obra.tope_por_plaza";
    // El molino y su buey (tanda 69 §10).
    /// El edificio al que se asigna el buey no es un molino.
    pub const MOLINO_NO_ES_MOLINO: &str = "molino.no_es_molino";
    /// El molino ya tiene su buey.
    pub const MOLINO_YA_TIENE_BUEY: &str = "molino.ya_tiene_buey";
    // La receta de un taller con varias recetas (bodega y prensa, 2026-11-09; armería, fundición, curtiduría y gran fundición).
    /// El edificio no elige receta: solo los talleres con varias recetas trabajan una sola a la vez.
    pub const RECETA_NO_SE_ELIGE: &str = "receta.no_se_elige";
    /// Ese recurso no es el de ninguna receta del edificio.
    pub const RECETA_DESCONOCIDA: &str = "receta.desconocida";
    /// La plaza ya trabaja tantas recetas distintas en ese tipo de edificio como permite su nivel (`TALLERES_DE_UNA_RECETA.recetasDistintasPorNivel`).
    pub const RECETA_TOPE_POR_PLAZA: &str = "receta.tope_por_plaza";
    /// Ese recurso no es un bien de consumo que se pueda pausar: solo los de `BIENES_DE_CONSUMO` (trigo, pan, carne, queso, vino, cerveza, aceite y aceiteSesamo; el trigo desde el 2026-12-02).
    pub const CONSUMO_NO_SE_PAUSA: &str = "consumo.no_se_pausa";
    // El grupo (`InvitarAGrupo` y compañía, 2026-12-16).
    /// El héroe de ese nombre no está en el mundo, no existe o te ha bloqueado: el mismo texto para los tres, sin decir cuál.
    pub const GRUPO_NO_CONECTADO: &str = "grupo.no_conectado";
    /// Los bots no entran en grupos ni los forman.
    pub const GRUPO_ES_BOT: &str = "grupo.es_bot";
    /// El grupo ya tiene `GRUPO.maximo` miembros.
    pub const GRUPO_LLENO: &str = "grupo.lleno";
    /// El héroe (o quien invitas) ya está en un grupo.
    pub const GRUPO_YA_EN_GRUPO: &str = "grupo.ya_en_grupo";
    /// Solo el jefe del grupo invita, contesta solicitudes, expulsa y pasa el mando.
    pub const GRUPO_NO_ERES_JEFE: &str = "grupo.no_eres_jefe";
    /// La invitación o la solicitud ya no existe o venció (`GRUPO.invitacionSegundos`).
    pub const GRUPO_INVITACION_CADUCADA: &str = "grupo.invitacion_caducada";
    /// El héroe no está en un grupo (o ese no lo es de tu grupo).
    pub const GRUPO_NO_EN_GRUPO: &str = "grupo.no_en_grupo";
    /// No se abre un ataque contra una columna o una caravana donde va un compañero de grupo.
    pub const GRUPO_COMPANERO: &str = "grupo.companero";
    /// Un compañero de grupo ya está en el bando contrario de esa batalla (o lo estaría al entrar en el grupo).
    pub const GRUPO_COMPANERO_ENFRENTE: &str = "grupo.companero_enfrente";
    // Las fiestas (`CelebrarFiesta`, 2026-12-16).
    /// La plaza no tiene el nivel que pide esa fiesta (banquete desde la plaza 1, festival desde la 3, juegos desde la 4).
    pub const FIESTA_NIVEL_INSUFICIENTE: &str = "fiesta.nivel_insuficiente";
    /// Ya hay una fiesta en curso en la plaza: una a la vez.
    pub const FIESTA_EN_CURSO: &str = "fiesta.en_curso";
    /// La plaza descansa de su última fiesta (`ORDEN_PUBLICO.fiestas`, 48 h tras acabar).
    pub const FIESTA_EN_DESCANSO: &str = "fiesta.en_descanso";
    /// Faltan en el almacén el oro o los bienes que pide la fiesta para toda la población.
    pub const FIESTA_SIN_BIENES: &str = "fiesta.sin_bienes";
    /// La política alimentaria se cambió hace menos del enfriamiento (`POLITICAS_ALIMENTARIAS.enfriamientoMinutos`): el `detalle` lleva el instante en que se podrá (`disponible_en`).
    pub const POLITICA_ALIMENTARIA_EN_ENFRIAMIENTO: &str = "economia.politica_alimentaria_en_enfriamiento";
    // Ascenso (`Bloqueo`): el rechazo lleva el código del primero y todos en el mensaje.
    pub const ASCENSO_NIVEL_MAXIMO: &str = "ascenso.nivel_maximo";
    pub const ASCENSO_EN_CURSO: &str = "ascenso.en_curso";
    pub const ASCENSO_FALTA_POBLACION: &str = "ascenso.falta_poblacion";
    pub const ASCENSO_FALTAN_EDIFICIOS: &str = "ascenso.faltan_edificios";
    pub const ASCENSO_FALTA_ALDEA: &str = "ascenso.falta_aldea";
    pub const ASCENSO_SIN_CESTA: &str = "ascenso.sin_cesta";
    pub const ASCENSO_SIN_CUPO_DE_FACCION: &str = "ascenso.sin_cupo_de_faccion";
    pub const ASCENSO_RECURSOS_INSUFICIENTES: &str = "ascenso.recursos_insuficientes";
    // Políticas (`ErrorPolitica`).
    pub const POLITICA_DESCONOCIDA: &str = "politica.desconocida";
    pub const POLITICA_FUERA_DE_POOL: &str = "politica.fuera_de_pool";
    pub const POLITICA_CARGO_VACIO: &str = "politica.cargo_vacio";
    pub const POLITICA_YA_ACTIVA: &str = "politica.ya_activa";
    pub const POLITICA_SIN_SLOT: &str = "politica.sin_slot";
    // Trueque (`ErrorTrueque`).
    pub const TRUEQUE_DESCONOCIDO: &str = "trueque.desconocido";
    pub const TRUEQUE_MISMO_ASENTAMIENTO: &str = "trueque.mismo_asentamiento";
    pub const TRUEQUE_LADO_VACIO: &str = "trueque.lado_vacio";
    pub const TRUEQUE_CANTIDAD_NO_POSITIVA: &str = "trueque.cantidad_no_positiva";
    /// Una línea pasa de 50.000 u. (`comercio::trueque::TOPE_CANTIDAD`: lo más que lleva de una vez la flota de una plaza).
    pub const TRUEQUE_CANTIDAD_EXCESIVA: &str = "trueque.cantidad_excesiva";
    /// La plaza ya tiene `TRUEQUE.maxPropuestosPorPlaza` trueques propuestos sin contestar.
    pub const TRUEQUE_DEMASIADOS: &str = "trueque.demasiados";
    pub const TRUEQUE_RECURSO_REPETIDO: &str = "trueque.recurso_repetido";
    pub const TRUEQUE_NO_ESTA_PROPUESTO: &str = "trueque.no_esta_propuesto";
    pub const TRUEQUE_PROPUESTA_VENCIDA: &str = "trueque.propuesta_vencida";
    pub const TRUEQUE_NO_ACTIVO: &str = "trueque.no_activo";
    // Mercado de la plaza (`ErrorOrden`) y mostrador (`ErrorMostrador`).
    pub const MERCADO_SIN_MERCADO: &str = "mercado.sin_mercado";
    pub const ORDEN_DESCONOCIDA: &str = "orden.desconocida";
    pub const ORDEN_NO_ACTIVA: &str = "orden.no_activa";
    pub const ORDEN_CANTIDAD_NO_POSITIVA: &str = "orden.cantidad_no_positiva";
    /// La cantidad pasa de 50.000 u. (`comercio::trueque::TOPE_CANTIDAD`).
    pub const ORDEN_CANTIDAD_EXCESIVA: &str = "orden.cantidad_excesiva";
    /// La plaza ya tiene `MERCADO.maxActivasPorPlaza` órdenes activas.
    pub const ORDEN_DEMASIADAS: &str = "orden.demasiadas";
    pub const ORDEN_SIN_STOCK: &str = "orden.sin_stock";
    /// Una compra aparta el oro que cuesta y la plaza no lo tiene en el almacén.
    pub const ORDEN_SIN_ORO: &str = "orden.sin_oro";
    /// Una orden sobre el oro nunca se puede servir.
    pub const ORDEN_RECURSO_ORO: &str = "orden.recurso_oro";
    /// Una orden con precio ≤ 0 (dado o de referencia) nunca se puede servir.
    pub const ORDEN_PRECIO_NO_POSITIVO: &str = "orden.precio_no_positivo";
    /// Lo que la orden aparta no cabe en lo que le queda al Mercado de la plaza del espacio de comercio de su sentido: el de mercancía para una venta, el de oro para una compra.
    pub const ORDEN_SIN_ESPACIO: &str = "orden.sin_espacio";
    /// Ya hay una orden activa de la plaza de ese recurso y sentido.
    pub const ORDEN_REPETIDA: &str = "orden.repetida";
    pub const MOSTRADOR_NO_ES_LIDER: &str = "mostrador.no_es_lider";
    pub const MOSTRADOR_ORDEN_AJENA: &str = "mostrador.orden_ajena";
    pub const MOSTRADOR_ORDEN_CADUCADA: &str = "mostrador.orden_caducada";
    pub const MOSTRADOR_FUERA_DE_LA_PUERTA: &str = "mostrador.fuera_de_la_puerta";
    pub const MOSTRADOR_CANTIDAD_NO_POSITIVA: &str = "mostrador.cantidad_no_positiva";
    pub const MOSTRADOR_PRECIO_NO_POSITIVO: &str = "mostrador.precio_no_positivo";
    pub const MOSTRADOR_NADA_QUE_SERVIR: &str = "mostrador.nada_que_servir";
    // Caravanas (`ErrorCaravana`).
    pub const CARAVANA_DESCONOCIDA: &str = "caravana.desconocida";
    pub const CARAVANA_NO_ES_COMERCIAL: &str = "caravana.no_es_comercial";
    pub const CARAVANA_CON_MERCENARIOS: &str = "caravana.con_mercenarios";
    pub const CARAVANA_NO_DISPONIBLE: &str = "caravana.no_disponible";
    pub const CARAVANA_NO_PREPARANDO: &str = "caravana.no_preparando";
    pub const CARAVANA_NO_APARCADA: &str = "caravana.no_aparcada";
    pub const CARAVANA_ESTADO_INVALIDO: &str = "caravana.estado_invalido";
    pub const CARAVANA_SIN_MERCADO: &str = "caravana.sin_mercado";
    pub const CARAVANA_EN_COOLDOWN: &str = "caravana.en_cooldown";
    pub const CARAVANA_CUPO_DE_CARAVANAS: &str = "caravana.cupo_de_caravanas";
    pub const CARAVANA_CUPO_DE_CARROS: &str = "caravana.cupo_de_carros";
    pub const CARAVANA_SIN_CARPINTERIA: &str = "caravana.sin_carpinteria";
    pub const CARAVANA_SIN_RECURSOS: &str = "caravana.sin_recursos";
    pub const CARAVANA_CARRO_INEXISTENTE: &str = "caravana.carro_inexistente";
    pub const CARAVANA_CARRO_YA_TIENE_ANIMAL: &str = "caravana.carro_ya_tiene_animal";
    pub const CARAVANA_CARRO_LIBRE_INEXISTENTE: &str = "caravana.carro_libre_inexistente";
    pub const CARAVANA_CON_CARGA: &str = "caravana.con_carga";
    pub const CARAVANA_NO_EN_TALLER: &str = "caravana.no_en_taller";
    pub const CARAVANA_SIN_CARRO_CON_ANIMAL: &str = "caravana.sin_carro_con_animal";
    pub const CARAVANA_ORIGEN_DISTINTO: &str = "caravana.origen_distinto";
    pub const CARAVANA_SIN_CAPACIDAD: &str = "caravana.sin_capacidad";
    pub const CARAVANA_CARGA_INVALIDA: &str = "caravana.carga_invalida";
    pub const CARAVANA_SIN_STOCK: &str = "caravana.sin_stock";
    pub const CARAVANA_CUPO_DE_ESCOLTA: &str = "caravana.cupo_de_escolta";
    pub const CARAVANA_ESCOLTA_INVALIDA: &str = "caravana.escolta_invalida";
    pub const CARAVANA_SIN_RUTA: &str = "caravana.sin_ruta";
    pub const CARAVANA_SALIDA_INVALIDA: &str = "caravana.salida_invalida";
    pub const CARAVANA_NO_HA_LLEGADO: &str = "caravana.no_ha_llegado";
    pub const CARAVANA_SIN_PLAN: &str = "caravana.sin_plan";
    pub const CARAVANA_NADA_QUE_MOVER: &str = "caravana.nada_que_mover";
    /// Adjuntar o aparcar con la columna lejos de la puerta de la plaza donde está la caravana.
    pub const CARAVANA_FUERA_DE_LA_PUERTA: &str = "caravana.fuera_de_la_puerta";
    /// Adjuntar a una columna de otra Facción.
    pub const CARAVANA_FACCION_AJENA: &str = "caravana.faccion_ajena";
    pub const CARAVANA_PLAZA_AJENA: &str = "caravana.plaza_ajena";
    /// Preparar una caravana (sin encargo) hacia una plaza de otra Facción.
    pub const CARAVANA_DESTINO_DE_OTRA_FACCION: &str = "caravana.destino_de_otra_faccion";
    pub const CARAVANA_NO_ESTA_ADJUNTA: &str = "caravana.no_esta_adjunta";
    // Encargos de las caravanas (`ErrorEncargo` y lo que comprueba el núcleo; rutas de caravanas automáticas, 2026-10-31).
    /// El destino del encargo es el origen de la caravana.
    pub const ENCARGO_MISMO_ORIGEN: &str = "encargo.mismo_origen";
    /// Más de cinco paradas en el circuito, el origen incluido (la ruta compuesta, 2026-11-23).
    pub const ENCARGO_DEMASIADAS_PARADAS: &str = "encargo.demasiadas_paradas";
    /// La misma plaza en dos paradas seguidas del circuito, contando el cierre (la última con el origen).
    pub const ENCARGO_PARADA_REPETIDA: &str = "encargo.parada_repetida";
    /// Una parada deja un recurso que ninguna parada del circuito recoge (ella incluida: el sobrante da la vuelta); el oro siempre vale.
    pub const ENCARGO_DEJA_SIN_RECOGER: &str = "encargo.deja_sin_recoger";
    /// Una línea con cantidad o tope de menos de una unidad, un recurso repetido en la misma lista, precio en una plaza propia u oro en una ajena.
    pub const ENCARGO_LINEA_INVALIDA: &str = "encargo.linea_invalida";
    /// Una línea en una plaza ajena sin precio máximo (al recoger) o mínimo (al dejar), o con un precio que no es positivo.
    pub const ENCARGO_FALTA_PRECIO: &str = "encargo.falta_precio";
    /// En algún tramo de una vuelta con todo lo pedido, lo que lleva pasa de la capacidad de la caravana.
    pub const ENCARGO_SUPERA_CAPACIDAD: &str = "encargo.supera_capacidad";
    /// Una parada en plaza de otra Facción con la que la tuya no comercia (sin acuerdo comercial, alianza ni vasallaje, o en guerra).
    pub const ENCARGO_SIN_ACUERDO: &str = "encargo.sin_acuerdo";
    /// Una línea de una parada ajena sin orden activa que la sirva: de compra con precio ≥ el mínimo al dejar, de venta con precio ≤ el máximo al recoger.
    pub const ENCARGO_SIN_ORDEN: &str = "encargo.sin_orden";
    /// La caravana ya tiene un encargo: se cambia o se cancela.
    pub const ENCARGO_YA_TIENE: &str = "encargo.ya_tiene";
    /// La caravana no tiene encargo.
    pub const ENCARGO_NO_TIENE: &str = "encargo.no_tiene";
    // Entrega manual (§4.5).
    pub const ENTREGA_INVALIDA: &str = "entrega.invalida";
    pub const ENTREGA_NO_DEBE: &str = "entrega.no_debe";
    pub const ENTREGA_FUERA_DE_LA_PUERTA: &str = "entrega.fuera_de_la_puerta";
    pub const CANTIDAD_NO_POSITIVA: &str = "cantidad.no_positiva";
    // Pueblos extractores y obras de mapa (`ErrorPueblo` y lo que el núcleo comprueba sobre el mapa).
    pub const PUEBLO_DESCONOCIDO: &str = "pueblo.desconocido";
    pub const PUEBLO_NODO_DESCONOCIDO: &str = "pueblo.nodo_desconocido";
    /// El tipo del nodo no va por pueblo.
    pub const PUEBLO_NODO_NO_EXTRAIBLE: &str = "pueblo.nodo_no_extraible";
    pub const PUEBLO_NODO_OCUPADO: &str = "pueblo.nodo_ocupado";
    pub const PUEBLO_FUERA_DE_LA_ZONA: &str = "pueblo.fuera_de_la_zona";
    /// El nodo no tiene ruta por tierra hasta la plaza madre: su carro no podría acarrear.
    pub const PUEBLO_SIN_RUTA: &str = "pueblo.sin_ruta";
    /// El nodo o el punto está tan cerca del trazo de un río que el pueblo o la aldea quedaría dentro del cauce que se ve (`ORILLA_RIO`, 2026-11-18).
    pub const PUEBLO_JUNTO_AL_RIO: &str = "pueblo.junto_al_rio";
    pub const PUEBLO_TECNOLOGIA_FALTANTE: &str = "pueblo.tecnologia_faltante";
    pub const PUEBLO_NIVEL_INSUFICIENTE: &str = "pueblo.nivel_insuficiente";
    pub const PUEBLO_SIN_CUPO: &str = "pueblo.sin_cupo";
    pub const PUEBLO_NO_ESTA_PENDIENTE: &str = "pueblo.no_esta_pendiente";
    pub const PUEBLO_NADA_QUE_ENTREGAR: &str = "pueblo.nada_que_entregar";
    pub const PUEBLO_FACCION_AJENA: &str = "pueblo.faccion_ajena";
    pub const PUEBLO_FUERA_DE_LA_PUERTA: &str = "pueblo.fuera_de_la_puerta";
    pub const PUEBLO_NO_ESTA_ACTIVO: &str = "pueblo.no_esta_activo";
    pub const PUEBLO_YA_TIENE_CARRO: &str = "pueblo.ya_tiene_carro";
    /// Mejorar el carro de acarreo: el pueblo no tiene carro.
    pub const PUEBLO_SIN_CARRO: &str = "pueblo.sin_carro";
    /// Mejorar el carro de acarreo: la madre no tiene Carpintería activa.
    pub const PUEBLO_SIN_CARPINTERIA: &str = "pueblo.sin_carpinteria";
    /// Mejorar el carro de acarreo: ya es reforzado.
    pub const PUEBLO_CARRO_YA_REFORZADO: &str = "pueblo.carro_ya_reforzado";
    /// Mejorar el carro de acarreo: el carro no está parado en su pueblo.
    pub const PUEBLO_CARRO_DE_VIAJE: &str = "pueblo.carro_de_viaje";
    /// Aldea agrícola (§14.2): el punto no llega a la fertilidad mínima.
    pub const PUEBLO_FERTILIDAD_INSUFICIENTE: &str = "pueblo.fertilidad_insuficiente";
    /// Aldea agrícola: el punto está a menos de `separacionAPlaza` (15 u) del centro de una plaza o a menos de `separacionAPueblo` (7,5 u) de otro pueblo.
    pub const PUEBLO_DEMASIADO_CERCA: &str = "pueblo.demasiado_cerca";
    /// Aldea agrícola: el punto no cae en el anillo de la zona que toca a la siguiente aldea de la plaza (2026-11-01).
    pub const PUEBLO_FUERA_DE_SU_ANILLO: &str = "pueblo.fuera_de_su_anillo";
    pub const PUEBLO_NIVEL_MAXIMO: &str = "pueblo.nivel_maximo";
    pub const PUEBLO_MEJORA_EN_CURSO: &str = "pueblo.mejora_en_curso";
    /// `cancelarObra` sobre un pueblo activo sin subida de nivel marcada (2026-11-19).
    pub const PUEBLO_SIN_OBRA: &str = "pueblo.sin_obra";
    /// La plaza madre no tiene aún el nivel que pide ese cultivo (tanda 69 §12: la vid, el 3; la oliva, el 4).
    pub const PUEBLO_CULTIVO_BLOQUEADO: &str = "pueblo.cultivo_bloqueado";
    // Dentro de un pueblo o una aldea (§14.0.1, 2026-10-29).
    /// La escuadra que se deja en la guarnición del pueblo no va en la columna con la que entró el héroe.
    pub const PUEBLO_ESCUADRA_FUERA_DE_TU_COLUMNA: &str = "pueblo.escuadra_fuera_de_tu_columna";
    /// La escuadra que se recoge no está en la guarnición de ese pueblo.
    pub const PUEBLO_ESCUADRA_NO_ESTA: &str = "pueblo.escuadra_no_esta";
    /// Lo que se deja en el almacén local no es algo que ese pueblo produzca (la aldea, trigo y ganado; un extractor, su recurso).
    pub const PUEBLO_RECURSO_AJENO: &str = "pueblo.recurso_ajeno";
    /// El almacén local del pueblo no tiene sitio.
    pub const PUEBLO_ALMACEN_SIN_SITIO: &str = "pueblo.almacen_sin_sitio";
    /// El almacén local no tiene nada de ese recurso que cargar.
    pub const PUEBLO_NADA_QUE_CARGAR: &str = "pueblo.nada_que_cargar";
    /// El carro de la columna no lleva nada de ese recurso que dejar.
    pub const PUEBLO_NADA_QUE_DEJAR: &str = "pueblo.nada_que_dejar";
    // Avanzadas (`ErrorAvanzada` y lo que el núcleo comprueba sobre el mapa, la columna y la guarnición; fase 4F).
    pub const AVANZADA_DESCONOCIDA: &str = "avanzada.desconocida";
    pub const AVANZADA_NIVEL_INSUFICIENTE: &str = "avanzada.nivel_insuficiente";
    pub const AVANZADA_SIN_CUPO: &str = "avanzada.sin_cupo";
    pub const AVANZADA_FUERA_DE_LA_ZONA: &str = "avanzada.fuera_de_la_zona";
    /// El sitio está a menos de `AVANZADAS.distanciaALaMadre` (15 u) del centro de la plaza madre.
    pub const AVANZADA_DENTRO_DEL_ASENTAMIENTO: &str = "avanzada.dentro_del_asentamiento";
    /// El sitio pisa otra avanzada, un pueblo, una aldea o un campamento (con los radios de `TAMANOS_MAPA`; la avanzada reserva el de la ciudadela).
    pub const AVANZADA_PISA_OTRO_ELEMENTO: &str = "avanzada.pisa_otro_elemento";
    /// No hay una mejora ni una reparación que cancelar.
    pub const AVANZADA_NADA_QUE_CANCELAR: &str = "avanzada.nada_que_cancelar";
    /// El sitio donde se pide colocarla no es tierra firme (desde el 2026-11-04 se coloca desde dentro de la madre, como la aldea; antes: la columna del héroe no estaba en el sitio).
    pub const AVANZADA_FUERA_DEL_SITIO: &str = "avanzada.fuera_del_sitio";
    /// Del sitio no hay ruta por tierra hasta la plaza madre: no se le podrían llevar los materiales (2026-11-04).
    pub const AVANZADA_SIN_RUTA: &str = "avanzada.sin_ruta";
    /// El sitio está tan cerca del trazo de un río que la avanzada quedaría dentro del cauce que se ve (`ORILLA_RIO`, 2026-11-18).
    pub const AVANZADA_JUNTO_AL_RIO: &str = "avanzada.junto_al_rio";
    pub const AVANZADA_FACCION_AJENA: &str = "avanzada.faccion_ajena";
    pub const AVANZADA_FUERA_DE_LA_PUERTA: &str = "avanzada.fuera_de_la_puerta";
    pub const AVANZADA_NO_ESTA_PENDIENTE: &str = "avanzada.no_esta_pendiente";
    pub const AVANZADA_NADA_QUE_ENTREGAR: &str = "avanzada.nada_que_entregar";
    pub const AVANZADA_NO_MEJORABLE: &str = "avanzada.no_mejorable";
    pub const AVANZADA_NO_REPARABLE: &str = "avanzada.no_reparable";
    pub const AVANZADA_YA_HAY_OBRA: &str = "avanzada.ya_hay_obra";
    pub const AVANZADA_CIUDADELA_NO_SE_DESTRUYE: &str = "avanzada.ciudadela_no_se_destruye";
    /// Solo funciona una avanzada operativa (no una obra ni unas ruinas).
    pub const AVANZADA_NO_OPERATIVA: &str = "avanzada.no_operativa";
    pub const AVANZADA_SIN_ALMACEN: &str = "avanzada.sin_almacen";
    pub const AVANZADA_ALMACEN_LLENO: &str = "avanzada.almacen_lleno";
    pub const AVANZADA_NADA_QUE_DEPOSITAR: &str = "avanzada.nada_que_depositar";
    /// Un pueblo o una atalaya ocupados por los rebeldes no se usan: ni entrar, guarnecer, cargar, dejar, repostar ni mejorar (Orden_Publico §8.1).
    pub const ORDEN_ESTRUCTURA_OCUPADA: &str = "orden.estructura_ocupada";
    /// Una plaza tomada por los rebeldes no se administra ni se saca nada de ella; tampoco se vuelve a la base a ella ni se muda uno a ella (Orden_Publico §10.4).
    pub const ORDEN_PLAZA_TOMADA: &str = "orden.plaza_tomada";
    /// No se vuelve a la base a una plaza con un levantamiento convocado (Orden_Publico §9.1).
    pub const ORDEN_LEVANTAMIENTO_CONVOCADO: &str = "orden.levantamiento_convocado";
    /// «Recuperar» una estructura que los rebeldes no ocupan (Orden_Publico §8.4).
    pub const ORDEN_NO_OCUPADA: &str = "orden.no_ocupada";
    /// «Retomar» una plaza que los rebeldes no han tomado (Orden_Publico §10.5).
    pub const ORDEN_NO_TOMADA: &str = "orden.no_tomada";
    /// «Recuperar» una estructura de otra Facción que la del héroe: solo la dueña la recupera (Orden_Publico §8.4).
    pub const ORDEN_NO_ES_TUYA: &str = "orden.no_es_tuya";
    pub const AVANZADA_NO_RESIDES: &str = "avanzada.no_resides";
    pub const AVANZADA_ESCUADRA_FUERA_DE_TU_COLUMNA: &str = "avanzada.escuadra_fuera_de_tu_columna";
    pub const AVANZADA_ESCUADRA_NO_ESTA: &str = "avanzada.escuadra_no_esta";
    pub const AVANZADA_TROPA_NO_ELEGIBLE: &str = "avanzada.tropa_no_elegible";
    pub const AVANZADA_TROPA_SIN_TECNOLOGIA: &str = "avanzada.tropa_sin_tecnologia";
    /// La plaza madre no tiene el edificio activo, al nivel que pide la tropa, para reclutarla.
    pub const AVANZADA_TROPA_SIN_EDIFICIO: &str = "avanzada.tropa_sin_edificio";
    // Murallas (`ErrorRecinto` del crate `asentamiento` y `ErrorMuralla` del trazo), en el orden en que se comprueban.
    /// El cargo que se invoca no es el Gobernador ni el Maestro de Obras.
    pub const MURALLAS_SIN_CARGO: &str = "murallas.sin_cargo";
    pub const MURALLAS_NIVEL_INEXISTENTE: &str = "murallas.nivel_inexistente";
    /// La plaza no tiene el nivel operativo que pide el nivel de recinto (empalizada 2, piedra 3, adarve 4).
    pub const MURALLAS_NIVEL_DE_PLAZA: &str = "murallas.nivel_de_plaza";
    /// Hay un recinto sin cerrar (en obra, o dañado por una conquista).
    pub const MURALLAS_EN_OBRA: &str = "murallas.en_obra";
    /// Ampliar exige 6 edificios fuera del recinto exterior.
    pub const MURALLAS_ARRABAL: &str = "murallas.arrabal";
    pub const MURALLAS_SIN_CENTRO_URBANO: &str = "murallas.sin_centro_urbano";
    pub const MURALLAS_NO_SE_PUEDE_CERRAR: &str = "murallas.no_se_puede_cerrar";
    pub const MURALLAS_FUERA_DE_LA_VENTANA: &str = "murallas.fuera_de_la_ventana";
    /// El anillo nuevo no envuelve estrictamente al anterior.
    pub const MURALLAS_NO_ENVUELVE: &str = "murallas.no_envuelve";
    pub const MURALLAS_RECINTO_DESCONOCIDO: &str = "murallas.recinto_desconocido";
    /// Mejorar un recinto sin cerrar.
    pub const MURALLAS_INCOMPLETO: &str = "murallas.incompleto";
    pub const MURALLAS_YA_MEJORANDO: &str = "murallas.ya_mejorando";
    pub const MURALLAS_EN_EL_MAXIMO: &str = "murallas.en_el_maximo";
    /// Abandonar un recinto que alguna vez estuvo completo.
    pub const MURALLAS_YA_CERRADO: &str = "murallas.ya_cerrado";
    // Mercado de los campamentos de mercenarios (`ErrorMercenarios`).
    pub const CAMPAMENTO_DESCONOCIDO: &str = "campamento.desconocido";
    pub const CAMPAMENTO_FUERA_DE_LA_PUERTA: &str = "campamento.fuera_de_la_puerta";
    pub const MERCENARIOS_CANTIDAD_INVALIDA: &str = "mercenarios.cantidad_invalida";
    pub const MERCENARIOS_SIN_PRECIO: &str = "mercenarios.sin_precio";
    pub const MERCENARIOS_TRIGO_NO_VA_AL_CARRO: &str = "mercenarios.trigo_no_va_al_carro";
    pub const MERCENARIOS_SIN_STOCK: &str = "mercenarios.sin_stock";
    pub const MERCENARIOS_CUPO_AGOTADO: &str = "mercenarios.cupo_agotado";
    pub const MERCENARIOS_SIN_ORO: &str = "mercenarios.sin_oro";
    /// `contratar_mercenario` con `pagar_con = fondoPlaza`: el fondo de la plaza no llega a la tarifa en monedas (Mercenarios_Por_Contrato §5.1).
    pub const MERCENARIOS_SIN_FONDO: &str = "mercenarios.sin_fondo";
    pub const MERCENARIOS_SIN_SITIO: &str = "mercenarios.sin_sitio";
    pub const MERCENARIOS_VIVERES_LLENOS: &str = "mercenarios.viveres_llenos";
    // Reclutar en un campamento (`ErrorMercenarios`).
    pub const MERCENARIOS_NO_RESIDES: &str = "mercenarios.no_resides";
    pub const MERCENARIOS_TROPA_NO_DISPONIBLE: &str = "mercenarios.tropa_no_disponible";
    pub const MERCENARIOS_YA_LA_TIENES_FUERA: &str = "mercenarios.ya_la_tienes_fuera";
    pub const MERCENARIOS_AL_TOPE: &str = "mercenarios.al_tope";
    pub const MERCENARIOS_SIN_RECLUTAS: &str = "mercenarios.sin_reclutas";
    // Mercenarios por contrato (entrada 48, Mercenarios_Por_Contrato).
    /// El héroe no está en el tablón de ningún campamento.
    pub const MERCENARIO_NO_OFRECIDO: &str = "mercenario.no_ofrecido";
    /// Una Facción de bots no contrata mercenarios.
    pub const MERCENARIO_FACCION_DE_BOTS: &str = "mercenario.faccion_de_bots";
    /// Solo un jugador contrata un Séquito: un bot no.
    pub const MERCENARIO_SOLO_JUGADORES: &str = "mercenario.solo_jugadores";
    /// El Séquito del comandante no tiene plaza libre para otro mercenario.
    pub const MERCENARIO_SEQUITO_LLENO: &str = "mercenario.sequito_lleno";
    /// El objetivo no es de una clase que admite el trabajo o la orden, no existe o no vale para él (`atacar` solo vale contra un campamento de bandidos); o la residencia del permanente no es una plaza de la Facción.
    pub const MERCENARIO_OBJETIVO_INVALIDO: &str = "mercenario.objetivo_invalido";
    /// Un temporal sin uno de los plazos de la tabla, o un permanente con plazo.
    pub const MERCENARIO_PLAZO_INVALIDO: &str = "mercenario.plazo_invalido";
    /// `contratar_mercenario` del Rey o el Embajador sin residir en una plaza de su Facción: el contrato no tendría de qué plaza colgar (Mercenarios_Por_Contrato §2).
    pub const MERCENARIOS_SIN_PLAZA: &str = "mercenarios.sin_plaza";
    /// Ningún cargo de quien firma, ordena o valora le alcanza para ese contrato, esa orden o esa valoración.
    pub const MERCENARIO_SIN_ALCANCE: &str = "mercenario.sin_alcance";
    /// Se paga con un vale y no hay uno de esos días en la mochila, o el contrato no es de esos días.
    pub const MERCENARIO_SIN_VALE: &str = "mercenario.sin_vale";
    /// La Facción lo despidió hace menos de `esperaRecontratoHoras`.
    pub const MERCENARIO_RECONTRATO_EN_ESPERA: &str = "mercenario.recontrato_en_espera";
    /// No tiene contrato vigente con la Facción de quien lo pide.
    pub const MERCENARIO_SIN_CONTRATO: &str = "mercenario.sin_contrato";
    /// Lo pedido no vale para su tipo de contrato (prorrogar un permanente, mudar a un temporal).
    pub const MERCENARIO_TIPO_DE_CONTRATO: &str = "mercenario.tipo_de_contrato";
    /// El mercenario que se mete en una caravana no está donde puede entrar: en la plaza de su origen con la caravana parada allí, o en el mapa a `radioEncuentro` de ella (Peticiones del playtest 2026-12-07, §7).
    pub const MERCENARIO_NO_ESTA_PRESENTE: &str = "mercenario.no_esta_presente";
    /// El mercenario ya va dentro de otra caravana.
    pub const MERCENARIO_YA_VA_EN_CARAVANA: &str = "mercenario.ya_va_en_caravana";
    /// El mercenario que se quiere sacar de una caravana no va en ella.
    pub const MERCENARIO_NO_VA_EN_LA_CARAVANA: &str = "mercenario.no_va_en_la_caravana";
    /// Un marcado intenta algo que solo hace con una orden que se lo permita, o se termina la orden (`terminar_orden_mercenario`) de uno que no tiene ninguna que terminar.
    pub const MERCENARIO_SIN_ORDEN: &str = "mercenario.sin_orden";
    /// La orden no es de las que admite su trabajo.
    pub const MERCENARIO_ORDEN_FUERA_DE_CONTRATO: &str = "mercenario.orden_fuera_de_contrato";
    /// Ya tiene una orden de un cargo de más rango que el de quien ordena.
    pub const MERCENARIO_ORDEN_DE_MAS_RANGO: &str = "mercenario.orden_de_mas_rango";
    /// La lista de mercenarios de una orden está vacía, pasa de 16 o repite alguno; o la de `priorizar_sequito` no es el Séquito entero del comandante.
    pub const MERCENARIO_LISTA_INVALIDA: &str = "mercenario.lista_invalida";
    /// El héroe es un mercenario con marca: no deja la Facción por su cuenta ni recibe cargos, trono ni mando.
    pub const MERCENARIO_MARCADO: &str = "mercenario.marcado";
    /// No hay contrato terminado de ese mercenario con la Facción que se pueda valorar: no lo hubo, ya se valoró o pasó el plazo.
    pub const MERCENARIO_SIN_VALORACION: &str = "mercenario.sin_valoracion";
    /// La lealtad de la pareja no está en el tope: no se juramenta.
    pub const MERCENARIO_SIN_LEALTAD: &str = "mercenario.sin_lealtad";
    /// No le queda ningún premio de tropa por gastar.
    pub const MERCENARIO_SIN_PREMIO: &str = "mercenario.sin_premio";
    /// La tropa está por encima del escalón que permite su rango, o no se puede entrenar hoy en la plaza de quien manda.
    pub const MERCENARIO_FUERA_DE_LICENCIA: &str = "mercenario.fuera_de_licencia";
    /// Desde la taberna solo se contrata a los mercenarios de los campamentos de su región (tanda 69 §8).
    pub const MERCENARIO_FUERA_DE_LA_REGION: &str = "mercenario.fuera_de_la_region";
    /// La Facción ya tiene tantos permanentes como admite su nivel: otro permanente no cabe (Diplomacia_Facciones §3.5).
    pub const MERCENARIO_TOPE_PERMANENTES: &str = "mercenario.tope_permanentes";
    /// El permanente ya está cedido a un Séquito o tiene una propuesta de cesión abierta: no se le propone otra ni lo muda un cargo (Mercenarios_Por_Contrato §6.7).
    pub const MERCENARIO_CEDIDO: &str = "mercenario.cedido";
    /// No hay propuesta de cesión sin contestar para ti sobre ese mercenario, o no está cedido (Mercenarios_Por_Contrato §6.7).
    pub const MERCENARIO_SIN_CESION: &str = "mercenario.sin_cesion";
    /// Lo que el comandante fijó del equipo o del loadout de un mercenario de su Séquito no lo cambia el mercenario, ni lo desplaza el comandante sin soltarlo antes (Mercenarios_Por_Contrato §3.7).
    pub const MERCENARIO_FIJADO: &str = "mercenario.fijado";
    /// El comandante y el mercenario no están juntos dentro de una misma plaza, pueblo o campamento (Mercenarios_Por_Contrato §3.7).
    pub const MERCENARIO_NO_JUNTOS: &str = "mercenario.no_juntos";
    /// El comandante no prepara ningún ejército (no va en una convocatoria) al que añadir a su Séquito.
    pub const SEQUITO_SIN_EJERCITO: &str = "sequito.sin_ejercito";
    /// El mercenario no está dentro del lugar donde el comandante prepara su ejército.
    pub const SEQUITO_NO_ESTA_PRESENTE: &str = "sequito.no_esta_presente";
    /// El mercenario no fue añadido por su comandante al ejército que prepara.
    pub const SEQUITO_NO_VA_EN_EL_EJERCITO: &str = "sequito.no_va_en_el_ejercito";
    /// El comandante y el mercenario no están los dos dentro de la residencia del comandante: reponer su tropa se paga estando juntos en su plaza o su campamento.
    pub const SEQUITO_NO_ESTAN_JUNTOS: &str = "sequito.no_estan_juntos";
    /// No hay nada que reponer: la tropa del mercenario está completa, en batalla o fuera, o la escuadra pedida no es de las que se pueden reponer.
    pub const SEQUITO_NADA_QUE_REPONER: &str = "sequito.nada_que_reponer";
    /// No hay una pieza pendiente de elegir por ti para ese mercenario, o ya no tienes cargo para elegirla.
    pub const MERCENARIO_SIN_ELECCION: &str = "mercenario.sin_eleccion";
    /// El hueco elegido no es el de ninguna de las piezas que se ofrecen.
    pub const MERCENARIO_PIEZA_INVALIDA: &str = "mercenario.pieza_invalida";
    /// No hay pieza en esa casilla de la consigna del héroe.
    pub const CONSIGNA_SIN_PIEZA: &str = "consigna.sin_pieza";
    // Reclutar en una plaza (`ErrorReclutamiento`), en el orden en que se comprueban.
    pub const RECLUTAMIENTO_NO_PUEDES: &str = "reclutamiento.no_puedes";
    pub const RECLUTAMIENTO_SIN_TECNOLOGIA: &str = "reclutamiento.sin_tecnologia";
    pub const RECLUTAMIENTO_RESERVADA: &str = "reclutamiento.reservada";
    pub const RECLUTAMIENTO_YA_LA_TIENES_FUERA: &str = "reclutamiento.ya_la_tienes_fuera";
    pub const RECLUTAMIENTO_SOLO_REPONER: &str = "reclutamiento.solo_reponer";
    pub const RECLUTAMIENTO_AL_TOPE: &str = "reclutamiento.al_tope";
    pub const RECLUTAMIENTO_SIN_POBLACION: &str = "reclutamiento.sin_poblacion";
    pub const RECLUTAMIENTO_SIN_EDIFICIO: &str = "reclutamiento.sin_edificio";
    pub const RECLUTAMIENTO_SIN_RECURSOS: &str = "reclutamiento.sin_recursos";
    // El héroe, sus puntos, loadouts, escuadras y guarnición (`ErrorHeroe`).
    pub const HEROE_YA_EXISTE: &str = "heroe.ya_existe";
    /// El nombre del héroe está vacío, empieza o acaba en espacio, pasa de 24 caracteres o lleva caracteres de control.
    pub const HEROE_NOMBRE_INVALIDO: &str = "heroe.nombre_invalido";
    /// Una pieza del avatar (cabeza, pelo, barba o cejas) trae un id sin forma de id: más de 32 caracteres o alguno que no sea letra ASCII, cifra, `_` o `-` (2026-11-13; aún no hay catálogo de piezas de Conquest).
    pub const HEROE_ASPECTO_INVALIDO: &str = "heroe.aspecto_invalido";
    /// Ya hay otro héroe con ese nombre (sin distinguir mayúsculas; 2026-11-06, pedido del autor).
    pub const HEROE_NOMBRE_EN_USO: &str = "heroe.nombre_en_uso";
    /// El héroe no tiene las monedas que cuesta (tanda 69 §4).
    pub const HEROE_SIN_MONEDAS: &str = "heroe.sin_monedas";
    pub const HEROE_CAMPAMENTO_DESCONOCIDO: &str = "heroe.campamento_desconocido";
    /// `crear_heroe`: la clase está vacía o no es una de `CLASES_HEROE` (Heroe_Y_Tropa §3).
    pub const HEROE_CLASE_DESCONOCIDA: &str = "heroe.clase_desconocida";
    pub const HEROE_PUNTOS_NEGATIVOS: &str = "heroe.puntos_negativos";
    pub const HEROE_NINGUN_PUNTO: &str = "heroe.ningun_punto";
    pub const HEROE_PUNTOS_INSUFICIENTES: &str = "heroe.puntos_insuficientes";
    pub const HEROE_TOPE_DE_ATRIBUTO: &str = "heroe.tope_de_atributo";
    pub const LOADOUT_SIN_NOMBRE: &str = "loadout.sin_nombre";
    /// El nombre recortado del loadout pasa de `NOMBRE_ASENTAMIENTO.largoMaximo` caracteres (el mismo tope que el de las plazas).
    pub const LOADOUT_NOMBRE_LARGO: &str = "loadout.nombre_largo";
    /// El nombre del loadout lleva caracteres de control.
    pub const LOADOUT_NOMBRE_CONTROL: &str = "loadout.nombre_control";
    pub const LOADOUT_DESCONOCIDO: &str = "loadout.desconocido";
    pub const ESCUADRA_REPETIDA: &str = "escuadra.repetida";
    pub const ESCUADRA_AJENA: &str = "escuadra.ajena";
    /// De visita en una plaza de tu Facción (2026-11-04): la escuadra que dejas en su guarnición o cedes de escolta tiene que ir en la columna con la que entraste.
    pub const ESCUADRA_FUERA_DE_TU_COLUMNA: &str = "escuadra.fuera_de_tu_columna";
    pub const ESCUADRA_EN_BATALLA: &str = "escuadra.en_batalla";
    /// `reponerCedida`: la escuadra no está cedida (en la guarnición de una plaza, un pueblo, una aldea o una avanzada, o de escolta de una caravana): la de tu base se repone reclutando allí.
    pub const ESCUADRA_NO_CEDIDA: &str = "escuadra.no_cedida";
    /// `elegirFormacion`: no hay ninguna familia de formación con ese id en `FORMACIONES` (Heroe_Y_Tropa §10.4).
    pub const FORMACION_DESCONOCIDA: &str = "formacion.desconocida";
    /// `elegirFormacion`: la tecnología de la Facción del héroe no permite esa familia de formación (las cerradas piden Disciplina de formación).
    pub const FORMACION_SIN_TECNOLOGIA: &str = "formacion.sin_tecnologia";
    pub const LIDERAZGO_SUPERADO: &str = "liderazgo.superado";
    pub const GUARNICION_SIN_RESIDENCIA: &str = "guarnicion.sin_residencia";
    pub const GUARNICION_NO_EN_CAMPAMENTO: &str = "guarnicion.no_en_campamento";
    pub const GUARNICION_YA_ASIGNADA: &str = "guarnicion.ya_asignada";
    pub const GUARNICION_SUPERA_EL_CUPO: &str = "guarnicion.supera_el_cupo";
    pub const GUARNICION_NO_ASIGNADA: &str = "guarnicion.no_asignada";
    /// De visita (2026-11-04): solo se guarnece una plaza de tu Facción.
    pub const GUARNICION_FACCION_AJENA: &str = "guarnicion.faccion_ajena";
    /// La escuadra que dejaste de visita se recoge desde dentro de esa plaza.
    pub const GUARNICION_NO_ESTAS_DENTRO: &str = "guarnicion.no_estas_dentro";
    // El equipo, la mochila y el almacén de objetos del héroe (`ErrorEquipo` y `ErrorInventario` del crate `objetos`; Heroe_Y_Tropa §4.5).
    /// `equipar_objeto`, `desequipar_objeto` o `usar_objeto` fuera de una plaza, un pueblo o un campamento (D2): en una columna, en una avanzada o fuera del mundo.
    pub const EQUIPO_FUERA_DE_LUGAR: &str = "equipo.fuera_de_lugar";
    /// `equipar_objeto`, `desequipar_objeto` o `usar_objeto` con una escuadra del héroe reservada para una batalla (D2).
    pub const EQUIPO_EN_BATALLA: &str = "equipo.en_batalla";
    /// La pieza no está en el catálogo `OBJETOS`.
    pub const OBJETO_DESCONOCIDO: &str = "objeto.desconocido";
    /// Un material o un consumible: no va en ningún hueco.
    pub const EQUIPO_NO_EQUIPABLE: &str = "equipo.no_equipable";
    /// La clase del arma puesta no admite el peso de esa armadura (Objetos_Del_Heroe §3.2).
    pub const EQUIPO_INCOMPATIBLE: &str = "equipo.incompatible";
    /// El arma no se quita: solo se cambia por otra.
    pub const EQUIPO_ARMA_FIJA: &str = "equipo.arma_fija";
    /// No hay nada puesto en ese hueco.
    pub const EQUIPO_HUECO_VACIO: &str = "equipo.hueco_vacio";
    /// Lo que va a la mochila no cabe en ella (D17): no cambia nada.
    pub const MOCHILA_LLENA: &str = "mochila.llena";
    /// `guardar_objeto`: no cabe en el almacén de objetos.
    pub const ALMACEN_OBJETOS_LLENO: &str = "almacen_objetos.lleno";
    /// `guardar_objeto` o `sacar_objeto` fuera de la residencia del héroe, donde está su almacén de objetos (D22).
    pub const ALMACEN_OBJETOS_FUERA_DE_TU_RESIDENCIA: &str = "almacen_objetos.fuera_de_tu_residencia";
    /// La casilla de la mochila o del almacén de objetos está vacía o pasa de su capacidad.
    pub const INVENTARIO_CASILLA_VACIA: &str = "inventario.casilla_vacia";
    /// La casilla tiene menos de lo que se pide.
    pub const INVENTARIO_POCA_CANTIDAD: &str = "inventario.poca_cantidad";
    /// Una cantidad de 0, o una pila que pasaría del máximo.
    pub const INVENTARIO_CANTIDAD_INVALIDA: &str = "inventario.cantidad_invalida";
    // La Armería y los consumibles: comprar, vender, forjar y usar un objeto (`ErrorTienda`, `ErrorForja` y `ErrorUso` del crate `objetos`; Heroe_Y_Tropa §4.6).
    /// `comprar_objeto`, `vender_objeto` o `forjar_objeto` sin estar dentro de una plaza con la Armería activa (D1).
    pub const ARMERIA_SIN_ARMERIA: &str = "armeria.sin_armeria";
    /// `comprar_objeto`: la tienda no lo vende (no es arma, armadura ni montura, o pasa de `tiendaHastaTier`; Objetos_Del_Heroe §3.3).
    pub const ARMERIA_NO_SE_VENDE: &str = "armeria.no_se_vende";
    /// `comprar_objeto` o `forjar_objeto`: la Facción de la plaza no tiene la tecnología de su metal (D1).
    pub const ARMERIA_SIN_TECNOLOGIA: &str = "armeria.sin_tecnologia";
    /// `forjar_objeto`: la forja de la plaza está cerrada al grupo del héroe (Heroe_Y_Tropa §4.6).
    pub const FORJA_CERRADA: &str = "forja.cerrada";
    /// `forjar_objeto`: el tier de la pieza pide una Era que el mundo no ha alcanzado (`OBJETOS.forja.eraPorTier`; Objetos_Del_Heroe §3.4).
    pub const FORJA_ERA_CERRADA: &str = "forja.era_cerrada";
    /// `configurar_forja`: el recargo no es uno de `OBJETOS.forja.recargosPct` (Heroe_Y_Tropa §4.6).
    pub const FORJA_RECARGO_INVALIDO: &str = "forja.recargo_invalido";
    /// `forjar_objeto`: no tiene receta (no es arma ni armadura, o es de tier I; Objetos_Del_Heroe §3.4).
    pub const FORJA_SIN_RECETA: &str = "forja.sin_receta";
    /// `forjar_objeto`: no hay en la mochila un plano de su tier.
    pub const FORJA_SIN_PLANO: &str = "forja.sin_plano";
    /// `forjar_objeto`: no hay en la mochila los crisoles de su tier.
    pub const FORJA_SIN_CRISOLES: &str = "forja.sin_crisoles";
    /// `forjar_objeto`: el almacén personal (en su residencia) y el carro no tienen los materiales de la receta (Heroe_Y_Tropa §4.6).
    pub const FORJA_SIN_MATERIALES: &str = "forja.sin_materiales";
    /// `usar_objeto`: no es un consumible.
    pub const OBJETO_NO_SE_USA: &str = "objeto.no_se_usa";
    /// `usar_objeto`: una medalla de tropa sobre una escuadra que ya está en `nivelMaximoEscuadra`.
    pub const ESCUADRA_NIVEL_MAXIMO: &str = "escuadra.nivel_maximo";
    // Presencia: dónde está el héroe y si está en el mundo.
    pub const HEROE_FUERA_DEL_MUNDO: &str = "heroe.fuera_del_mundo";
    pub const HEROE_DESCONECTANDOSE: &str = "heroe.desconectandose";
    pub const HEROE_SIN_COLUMNA: &str = "heroe.sin_columna";
    pub const HEROE_EN_COLUMNA: &str = "heroe.en_columna";
    pub const HEROE_NO_ESTA_EN_LA_PLAZA: &str = "heroe.no_esta_en_la_plaza";
    pub const HEROE_SIN_RESIDENCIA: &str = "heroe.sin_residencia";
    /// `volverABase`: alguna columna persigue a la del héroe.
    pub const HEROE_VOLVER_BASE_PERSEGUIDO: &str = "heroe.volver_base_perseguido";
    /// `volverABase`: no han pasado `MOVIMIENTO.volverABaseHoras` desde la última vez.
    pub const HEROE_VOLVER_BASE_ENFRIAMIENTO: &str = "heroe.volver_base_enfriamiento";
    pub const HEROE_UBICACION_INVALIDA: &str = "heroe.ubicacion_invalida";
    // Tecnologías (andamiaje de administración).
    pub const TECNOLOGIA_DESCONOCIDA: &str = "tecnologia.desconocida";
    // Columnas (`ErrorColumna`) y convocatorias (`ErrorConvocatoria`).
    pub const COLUMNA_YA_VAS_EN_ELLA: &str = "columna.ya_vas_en_ella";
    pub const COLUMNA_NO_ADMITE: &str = "columna.no_admite";
    pub const COLUMNA_NO_ES_EJERCITO: &str = "columna.no_es_ejercito";
    pub const COLUMNA_SOLO_UNA_PERSONAL: &str = "columna.solo_una_personal";
    pub const COLUMNA_OTRA_FACCION: &str = "columna.otra_faccion";
    pub const COLUMNA_LEJOS: &str = "columna.lejos";
    pub const COLUMNA_NO_PREGUNTA: &str = "columna.no_pregunta";
    pub const COLUMNA_NO_VA_DENTRO: &str = "columna.no_va_dentro";
    pub const COLUMNA_DE_UNA_PERSONAL_NO_TE_SEPARAS: &str = "columna.de_una_personal_no_te_separas";
    pub const COLUMNA_EL_LIDER_NO_PUEDE: &str = "columna.el_lider_no_puede";
    pub const COLUMNA_ES_EL_ULTIMO: &str = "columna.es_el_ultimo";
    pub const COLUMNA_SOLO_EL_LIDER: &str = "columna.solo_el_lider";
    pub const COLUMNA_YA_ERES_EL_LIDER: &str = "columna.ya_eres_el_lider";
    pub const COLUMNA_SUCESOR_FUERA: &str = "columna.sucesor_fuera";
    pub const COLUMNA_NO_HAY_PETICION: &str = "columna.no_hay_peticion";
    pub const COLUMNA_PETICION_CADUCADA: &str = "columna.peticion_caducada";
    pub const COLUMNA_YA_ES_EJERCITO: &str = "columna.ya_es_ejercito";
    pub const COLUMNA_YA_ORGANIZANDO: &str = "columna.ya_organizando";
    pub const COLUMNA_NO_ESTA_SOLO: &str = "columna.no_esta_solo";
    pub const COLUMNA_POLITICA_INVALIDA: &str = "columna.politica_invalida";
    pub const COLUMNA_NO_ES_UNA_FORMACION: &str = "columna.no_es_una_formacion";
    pub const CONVOCATORIA_DESCONOCIDA: &str = "convocatoria.desconocida";
    pub const CONVOCATORIA_FUERA_DE_UN_LUGAR: &str = "convocatoria.fuera_de_un_lugar";
    pub const CONVOCATORIA_SIN_FACCION: &str = "convocatoria.sin_faccion";
    pub const CONVOCATORIA_YA_EN_ELLA: &str = "convocatoria.ya_en_ella";
    pub const CONVOCATORIA_POLITICA_INVALIDA: &str = "convocatoria.politica_invalida";
    pub const CONVOCATORIA_OTRO_LUGAR: &str = "convocatoria.otro_lugar";
    pub const CONVOCATORIA_OTRA_FACCION: &str = "convocatoria.otra_faccion";
    pub const CONVOCATORIA_NO_ESTAS: &str = "convocatoria.no_estas";
    pub const CONVOCATORIA_EL_LIDER_CANCELA: &str = "convocatoria.el_lider_cancela";
    pub const CONVOCATORIA_SOLO_EL_LIDER: &str = "convocatoria.solo_el_lider";
    pub const CONVOCATORIA_NO_HAY_PETICION: &str = "convocatoria.no_hay_peticion";
    pub const CONVOCATORIA_PETICION_CADUCADA: &str = "convocatoria.peticion_caducada";
    pub const CONVOCATORIA_LIDER_FUERA: &str = "convocatoria.lider_fuera";
    pub const CONVOCATORIA_NO_PUEDE_SALIR: &str = "convocatoria.no_puede_salir";
    // Salir y entrar en un lugar, y repostar.
    pub const HEROE_YA_EN_COLUMNA: &str = "heroe.ya_en_columna";
    pub const HEROE_EN_CONVOCATORIA: &str = "heroe.en_convocatoria";
    pub const HEROE_NO_ESTA_EN_EL_CAMPAMENTO: &str = "heroe.no_esta_en_el_campamento";
    pub const HEROE_DENTRO_DE_UN_LUGAR: &str = "heroe.dentro_de_un_lugar";
    pub const SALIDA_SOLO_DE_TU_RESIDENCIA: &str = "salida.solo_de_tu_residencia";
    pub const SALIDA_DESDE_TU_RESIDENCIA: &str = "salida.desde_tu_residencia";
    pub const SALIDA_SIN_ESCUADRAS: &str = "salida.sin_escuadras";
    pub const ESCUADRA_ANIQUILADA: &str = "escuadra.aniquilada";
    pub const ESCUADRA_FUERA_DEL_CAMPAMENTO: &str = "escuadra.fuera_del_campamento";
    pub const ESCUADRA_EN_LA_GUARNICION: &str = "escuadra.en_la_guarnicion";
    pub const CARGA_NEGATIVA: &str = "carga.negativa";
    pub const CARRO_LLENO: &str = "carro.no_cabe";
    pub const ALMACEN_SIN_EXISTENCIAS: &str = "almacen.sin_existencias";
    pub const COLUMNA_ES_UN_EJERCITO: &str = "columna.es_un_ejercito";
    pub const COLUMNA_EN_FORMACION: &str = "columna.en_formacion";
    pub const COLUMNA_PERSONAL_SIN_CARAVANAS: &str = "columna.personal_sin_caravanas";
    pub const COLUMNA_VIVERES_LLENOS: &str = "columna.viveres_llenos";
    pub const ASENTAMIENTO_FUERA_DE_LA_PUERTA: &str = "asentamiento.fuera_de_la_puerta";
    pub const PUERTA_CERRADA: &str = "puerta.cerrada";
    pub const HEROE_NO_ESTA_EN_EL_PUEBLO: &str = "heroe.no_esta_en_el_pueblo";
    pub const HEROE_NO_ESTA_EN_LA_AVANZADA: &str = "heroe.no_esta_en_la_avanzada";
    pub const VACIAR_SOLO_EN_TU_RESIDENCIA: &str = "carro.vaciar_solo_en_tu_residencia";
    pub const ALMACEN_PERSONAL_LLENO: &str = "almacen_personal.lleno";
    /// Guardar o sacar del almacén personal sin la columna a la puerta de la propia residencia, donde vive el almacén (5G-a); pagar con él (`pagar_con` = `almacenPersonal`) una
    /// compra del mercado de un campamento, una firma o una prórroga de un mercenario fuera del campamento donde se reside (2026-11-02 y 2026-11-03).
    pub const ALMACEN_PERSONAL_FUERA_DE_TU_RESIDENCIA: &str = "almacen_personal.fuera_de_tu_residencia";
    /// Guardar en el almacén personal un recurso que el carro de la columna no lleva (5G-a).
    pub const CARRO_NO_LLEVA: &str = "carro.no_lleva";
    /// Sacar del almacén de una plaza al carro es de los ciudadanos de su Facción (2026-10-29).
    pub const ALMACEN_SOLO_CIUDADANOS: &str = "almacen.solo_ciudadanos";
    /// El Gobernador cerró a los ciudadanos el sacar del almacén al carro (2026-10-29).
    pub const ALMACEN_CERRADO: &str = "almacen.cerrado";
    /// Dejar en el almacén de una plaza es de su Facción y de las aliadas o vasallas (2026-10-29).
    pub const ALMACEN_NI_FACCION_NI_ALIADA: &str = "almacen.ni_faccion_ni_aliada";
    /// El almacén de la plaza no tiene sitio para ese recurso (2026-10-29).
    pub const ALMACEN_SIN_SITIO: &str = "almacen.sin_sitio";
    /// Reclamar una caravana que no es la Caravana de Fundación que vuelve sola a su origen (5G-a): solo esa se reclama en mundo abierto.
    pub const CARAVANA_NO_RECLAMABLE: &str = "caravana.no_reclamable";
    /// Soltar o aparcar una caravana con la columna fuera de una plaza (a la puerta o en mundo abierto): solo se deja dentro, donde la columna entró con todo (5G-a, decisión 5G-a-5).
    pub const CARAVANA_SOLTAR_SOLO_DENTRO: &str = "caravana.soltar_solo_dentro";
    /// Llamar a casa una caravana que ya está en su origen, `disponible`, `preparando` o esperando entre dos pasos de su encargo (2026-12-11).
    pub const CARAVANA_YA_EN_CASA: &str = "caravana.ya_en_casa";
    /// Llamar a casa una caravana que está en una ruta o en un encargo en marcha, o que ya vuelve: no se toca lo que reparte el comercio automático (2026-12-11).
    pub const CARAVANA_EN_RUTA: &str = "caravana.en_ruta";
    /// Llamar a casa una caravana adjunta cuyo Líder ya tiene una llamada sin contestar (2026-12-11).
    pub const CARAVANA_LLAMADA_PENDIENTE: &str = "caravana.llamada_pendiente";
    /// Responder a una llamada que no existe (ya contestada o caducada) o que el Líder de la columna no tiene (2026-12-11).
    pub const CARAVANA_SIN_LLAMADA: &str = "caravana.sin_llamada";
    pub const REPOSTAR_PLAZA_CERRADA: &str = "repostar.plaza_cerrada";
    pub const REPOSTAR_SIN_EXISTENCIAS: &str = "repostar.sin_existencias";
    // Persecución (`ErrorPersecucion`), inspección (`ErrorInspeccion`) y batalla.
    pub const PERSECUCION_SIN_HEROE_SANO: &str = "persecucion.sin_heroe_sano";
    pub const PERSECUCION_PRESA_SIN_HEROE_SANO: &str = "persecucion.presa_sin_heroe_sano";
    pub const PERSECUCION_CLASE_DISTINTA: &str = "persecucion.clase_distinta";
    pub const PERSECUCION_PROPIA_O_ALIADA: &str = "persecucion.propia_o_aliada";
    pub const PERSECUCION_CARAVANA_ADJUNTA: &str = "persecucion.caravana_adjunta";
    pub const PERSECUCION_EJERCITO_SIN_CARAVANAS: &str = "persecucion.ejercito_sin_caravanas";
    pub const PERSECUCION_A_SI_MISMA: &str = "persecucion.a_si_misma";
    pub const PERSECUCION_A_CUBIERTO: &str = "persecucion.a_cubierto";
    pub const PERSECUCION_FUERA_DE_VISTA: &str = "persecucion.fuera_de_vista";
    pub const INSPECCION_LA_TUYA: &str = "inspeccion.la_tuya";
    pub const INSPECCION_PLAZA_PROPIA: &str = "inspeccion.plaza_propia";
    pub const INSPECCION_LEJOS: &str = "inspeccion.lejos";
    pub const INSPECCION_A_CUBIERTO: &str = "inspeccion.a_cubierto";
    /// No se ve desde la columna del héroe, o no existe: los dos casos se contestan igual (decisión del autor del 2026-11-29).
    pub const INSPECCION_FUERA_DE_VISTA: &str = "inspeccion.fuera_de_vista";
    // La intel de las tabernas (4H T3d; Niebla_De_Guerra §6).
    /// Quien compra intel tiene que ser ciudadano de una Facción (es para ella).
    pub const INTEL_SIN_FACCION: &str = "intel.sin_faccion";
    /// La taberna es de una plaza de otra Facción.
    pub const INTEL_PLAZA_AJENA: &str = "intel.plaza_ajena";
    /// Hay que estar dentro del lugar de la taberna.
    pub const INTEL_NO_PRESENTE: &str = "intel.no_presente";
    /// La plaza no tiene una Taberna levantada.
    pub const INTEL_SIN_TABERNA: &str = "intel.sin_taberna";
    pub const INTEL_FUERA_DEL_MAPA: &str = "intel.fuera_del_mapa";
    /// La taberna no admite Miradas (cupo 0).
    pub const INTEL_SIN_CUPO: &str = "intel.sin_cupo";
    /// La taberna ya tiene abiertas todas las Miradas que admite.
    pub const INTEL_CUPO_LLENO: &str = "intel.cupo_lleno";
    /// La Facción miró esa zona hace poco: hay que esperar a que se enfríe.
    pub const INTEL_ZONA_RECIENTE: &str = "intel.zona_reciente";
    pub const INTEL_PLAZA_PROPIA: &str = "intel.plaza_propia";
    /// La Facción no conoce esa plaza: ni tiene su ficha ni cae en una Mirada abierta.
    pub const INTEL_PLAZA_DESCONOCIDA: &str = "intel.plaza_desconocida";
    /// Ya tiene un Informe reciente de esa plaza o, en el informe de región, uno del mismo tipo de esa región.
    pub const INTEL_INFORME_RECIENTE: &str = "intel.informe_reciente";
    /// No hay oro para pagarla (en el almacén de la plaza, en el personal o en el carro).
    pub const INTEL_SIN_ORO: &str = "intel.sin_oro";
    /// La Facción ya tiene explorado todo lo que descubre el rumor (2026-11-10): no se cobra.
    pub const RUMOR_SIN_NOVEDAD: &str = "rumor.sin_novedad";
    /// La columna está apartada por una batalla: no se mueve ni se le dan órdenes de movimiento, de persecución ni de inspección.
    pub const COLUMNA_EN_BATALLA: &str = "columna.en_batalla";
    pub const RELACION_CONSIGO_MISMA: &str = "relacion.consigo_misma";
    // Combate con números (fase 4D).
    pub const HEROE_HERIDO: &str = "heroe.herido";
    pub const COMBATE_PROTECCION_DE_CAMPAMENTO: &str = "combate.proteccion_de_campamento";
    pub const COMBATE_LEJOS: &str = "combate.lejos";
    pub const COMBATE_PROPIA: &str = "combate.propia";
    /// Atacar a la propia señora o a la propia vasalla (5D): un vasallaje no se convierte en guerra; la vasalla se rebela (`rebelion_vasallo`) y la señora la libera (`romper_relacion`).
    pub const COMBATE_VASALLAJE: &str = "combate.vasallaje";
    /// `atacar` contra una Facción con la que no se está en guerra y sin `declara_guerra`: el cliente tiene que confirmarla (`Detalle::Guerra` dice contra quién).
    pub const GUERRA_CONFIRMAR: &str = "guerra.confirmar";
    pub const COMBATE_A_CUBIERTO: &str = "combate.a_cubierto";
    pub const COMBATE_CLASE_DISTINTA: &str = "combate.clase_distinta";
    pub const COMBATE_SIN_HEROE_SANO: &str = "combate.sin_heroe_sano";
    pub const ESCUADRA_CANTIDAD_INVALIDA: &str = "escuadra.cantidad_invalida";
    pub const COMBATE_SIN_FACCION: &str = "combate.sin_faccion";
    pub const COMBATE_SIN_ATACANTES: &str = "combate.sin_atacantes";
    pub const COMBATE_SOLO_UN_EJERCITO: &str = "combate.solo_un_ejercito";
    pub const COMBATE_CARAVANA_ADJUNTA: &str = "combate.caravana_adjunta";
    pub const COMBATE_PLAZA_PROTEGIDA: &str = "combate.plaza_protegida";
    pub const COMBATE_PLAZA_PROPIA: &str = "combate.plaza_propia";
    pub const COMBATE_PUEBLO_INACTIVO: &str = "combate.pueblo_inactivo";
    pub const COMBATE_AVANZADA_NO_EXISTE: &str = "combate.avanzada_no_existe";
    /// La avanzada aún es una obra pendiente de materiales o en marcha: se ve en el mapa, pero no se puede atacar (Doc 4.2.2).
    pub const COMBATE_AVANZADA_EN_OBRA: &str = "combate.avanzada_en_obra";
    /// Un fuerte en ruinas es invulnerable un día (Doc 5.17).
    pub const COMBATE_AVANZADA_INVULNERABLE: &str = "combate.avanzada_invulnerable";
    /// Unas ruinas de ciudadela sin dueño: no hay Facción con la que estar en guerra ni nada que defender.
    pub const COMBATE_AVANZADA_SIN_DUENO: &str = "combate.avanzada_sin_dueno";
    pub const CAMPAMENTO_DE_BANDIDOS_DESCONOCIDO: &str = "bandidos.desconocido";
    pub const BANDIDOS_NIVEL_INVALIDO: &str = "bandidos.nivel_invalido";
    pub const BANDIDOS_SOBRE_UNA_ZONA: &str = "bandidos.sobre_una_zona";
    // Batallas de Unity (fase 4E; Batalla_Unity_Ciclo §5-§9). El contrato responde `404` a `batalla.no_existe` y `409` al resto.
    /// Lo que toca la orden está en una batalla activa (§5): ni el héroe, ni su columna, ni la plaza asediada, ni el objetivo reciben órdenes.
    pub const BATALLA_BLOQUEADO: &str = "batalla.bloqueado";
    /// No existe, está cerrada o su plazo venció (404).
    pub const BATALLA_NO_EXISTE: &str = "batalla.no_existe";
    /// No puede unirse por otra razón (está herido, o le toca defender y no está dentro, o atacar y no está fuera), o el mensaje del servidor de batalla no se entiende (id, lado, cifra, esquema, motivo o razón desconocidos).
    pub const BATALLA_INVALIDA: &str = "batalla.invalida";
    /// Desde fuera hay que llegar con la columna para unirse.
    pub const BATALLA_SIN_COLUMNA: &str = "batalla.sin_columna";
    /// La columna está a más de `radioEncuentro` del punto de la batalla.
    pub const BATALLA_LEJOS: &str = "batalla.lejos";
    /// El bando se pasaría de su capacidad: si está lleno, no entra.
    pub const BATALLA_LADO_LLENO: &str = "batalla.lado_lleno";
    /// El héroe o su columna ya están en una batalla.
    pub const BATALLA_YA_COMBATE: &str = "batalla.ya_combate";
    /// El héroe ya salió de esta batalla y no vuelve a entrar.
    pub const BATALLA_YA_SALIO: &str = "batalla.ya_salio";
    /// En una batalla campal entre ejércitos no entra nadie de fuera.
    pub const BATALLA_NADIE_DE_FUERA: &str = "batalla.nadie_de_fuera";
    /// Una persecución solo admite columnas personales.
    pub const BATALLA_SOLO_PERSONALES: &str = "batalla.solo_personales";
    /// En una persecución hay que elegir bando.
    pub const BATALLA_LADO_OBLIGATORIO: &str = "batalla.lado_obligatorio";
    /// Contra un campamento de bandidos solo se ataca.
    pub const BATALLA_NADIE_AYUDA_A_BANDIDOS: &str = "batalla.nadie_ayuda_a_bandidos";
    /// Hace falta Facción para unirse a un asedio, una caravana, un pueblo o una avanzada.
    pub const BATALLA_SIN_FACCION: &str = "batalla.sin_faccion";
    /// Su ejército lleva caravanas: con ellas no se une a una batalla de caravana.
    pub const BATALLA_LLEVA_CARAVANAS: &str = "batalla.lleva_caravanas";
    /// Su Facción no combate aquí: en una caravana, si no es amiga de un bando; en un asedio, un pueblo o una avanzada, si no es la atacante ni amiga suya y su Rey no admite otras Facciones en los ataques.
    pub const BATALLA_NO_COMBATE_AQUI: &str = "batalla.no_combate_aqui";
    /// Pidió un bando distinto del que le toca (el mensaje dice cuál).
    pub const BATALLA_LADO_DISTINTO: &str = "batalla.lado_distinto";
    /// Solo quien la inició la cancela, y antes de que empiece la partida.
    pub const BATALLA_NO_PUEDE_CANCELAR: &str = "batalla.no_puede_cancelar";
    /// `bajarse_de_batalla` con la partida ya empezada: se sale desde dentro y la salida la cuenta el servidor de batalla (2026-11-16).
    pub const BATALLA_YA_EMPEZADA: &str = "batalla.ya_empezada";
    /// `bajarse_de_batalla` del defensor en campo abierto: la columna atacada está obligada a pelear (decisión del autor del 2026-11-29).
    pub const BATALLA_OBLIGADA_A_PELEAR: &str = "batalla.obligada_a_pelear";
    /// `unirse_a_batalla` con escuadras elegidas fuera de su base: fuera de ella las elegidas son todas las que lleva (2026-11-16).
    pub const BATALLA_SIN_ELEGIR_ESCUADRAS: &str = "batalla.sin_elegir_escuadras";
    /// Otro servidor la tiene: gana la primera asignación.
    pub const BATALLA_YA_ASIGNADA: &str = "batalla.ya_asignada";
    /// Un asedio en convocatoria no se publica ni se asigna.
    pub const BATALLA_EN_CONVOCATORIA: &str = "batalla.en_convocatoria";
    /// La revisión del ticket no es la vigente.
    pub const BATALLA_REVISION_VIEJA: &str = "batalla.revision_vieja";
    /// El estado de la batalla no admite esa operación (una salida que no toca en ese momento, un resultado o un token a destiempo).
    pub const BATALLA_ESTADO_INVALIDO: &str = "batalla.estado_invalido";
    /// No es el servidor de la asignación activa.
    pub const BATALLA_SERVIDOR_AJENO: &str = "batalla.servidor_ajeno";
    /// El mensaje no viene con la credencial de un servidor de batalla (`batalla-servidor:<id>`).
    pub const BATALLA_SIN_CREDENCIAL: &str = "batalla.sin_credencial";
    /// Un token, en la asignación o después, para un héroe que no es un humano de esta batalla (los bots no se conectan).
    pub const BATALLA_TOKEN_INVALIDO: &str = "batalla.token_invalido";
    /// La salida nombra a un héroe que no combate en esta batalla.
    pub const BATALLA_NO_COMBATE: &str = "batalla.no_combate";
    /// La salida trae una escuadra que no es del héroe, repetida o que no cierra sobre lo autorizado.
    pub const BATALLA_SALIDA_INVALIDA: &str = "batalla.salida_invalida";
    /// La salida de una partida en curso omite alguna de las escuadras autorizadas del héroe (Batalla_Unity_Ciclo §8.4).
    pub const BATALLA_SALIDA_INCOMPLETA: &str = "batalla.salida_incompleta";
    /// El checklist de §8.5 rechaza el resultado entero (el mensaje dice cuál de sus puntos).
    pub const BATALLA_RESULTADO_INVALIDO: &str = "batalla.resultado_invalido";
    /// «Ya se aplicó con otro resultado» (409).
    pub const BATALLA_OTRO_RESULTADO: &str = "batalla.otro_resultado";
    // La Facción, la ciudadanía y la residencia (sistema 5, tanda 5B; `ErrorFaccion` y `ErrorResidencia` del crate `politica`).
    pub const FACCION_NO_EXISTE: &str = "faccion.no_existe";
    /// El nombre queda vacío tras recortarlo.
    pub const FACCION_NOMBRE_VACIO: &str = "faccion.nombre_vacio";
    /// Otra Facción ya se llama así (sin mirar mayúsculas).
    pub const FACCION_NOMBRE_DUPLICADO: &str = "faccion.nombre_duplicado";
    /// El nombre recortado de la Facción (al crearla o al proponer una fusión) pasa de `NOMBRE_ASENTAMIENTO.largoMaximo` caracteres (el mismo tope que el de las plazas).
    pub const FACCION_NOMBRE_LARGO: &str = "faccion.nombre_largo";
    /// El nombre de la Facción (al crearla o al proponer una fusión) lleva caracteres de control.
    pub const FACCION_NOMBRE_CONTROL: &str = "faccion.nombre_control";
    /// Alguna pieza del sigilo no es del catálogo, o los dos colores del fondo son el mismo.
    pub const FACCION_SIGILO_INVALIDO: &str = "faccion.sigilo_invalido";
    /// Otra Facción lleva un sigilo idéntico.
    pub const FACCION_SIGILO_DUPLICADO: &str = "faccion.sigilo_duplicado";
    /// Ya es ciudadano de una Facción: 1 héroe, 1 Facción.
    pub const FACCION_YA_PERTENECE: &str = "faccion.ya_pertenece";
    /// Pide el ingreso habiendo dejado una Facción hace menos de `CIUDADANIA.cooldownIngresoFaccionHoras` (también en la que dejó; 2026-11-19, sustituye a `faccion.cooldown_creacion`).
    pub const FACCION_COOLDOWN_INGRESO: &str = "faccion.cooldown_ingreso";
    /// Responder a quien no ha pedido entrar, o cancelar una solicitud que no se tiene.
    pub const FACCION_NO_HA_PEDIDO: &str = "faccion.no_ha_pedido";
    /// No es ciudadano de ninguna Facción.
    pub const FACCION_NO_PERTENECE: &str = "faccion.no_pertenece";
    /// Dejar la Facción yendo en un ejército (aunque sea solo) o en uno en preparación (Q7): primero se separa.
    pub const FACCION_EN_EJERCITO: &str = "faccion.en_ejercito";
    /// El designado para Rey o Embajador no es ciudadano de la Facción.
    pub const FACCION_NO_CIUDADANO: &str = "faccion.no_ciudadano";
    /// Nombrar Embajador en una Facción sin Rey.
    pub const FACCION_SIN_REY: &str = "faccion.sin_rey";
    /// Un héroe humano pide entrar (o se acepta su solicitud) en una Facción de bots, la que tiene un Rey bot (2026-11-01).
    pub const FACCION_DE_BOTS: &str = "faccion.de_bots";
    /// Se pide o se acepta un ingreso con la Facción en el máximo de miembros de su nivel, o una anexión o fusión (al proponerla o aceptarla) dejaría a la que queda por encima de él (Diplomacia_Facciones §3.5).
    pub const FACCION_LLENA: &str = "faccion.llena";
    /// Un héroe bot pide entrar (o se acepta su solicitud) en una Facción cuyo Rey no es bot (2026-11-01).
    pub const FACCION_NO_ES_DE_BOTS: &str = "faccion.no_es_de_bots";
    /// Cambió de residencia hace menos de `CIUDADANIA.cooldownCambioResidenciaDias`.
    pub const RESIDENCIA_COOLDOWN: &str = "residencia.cooldown";
    /// Solo se reside en una plaza de la propia Facción.
    pub const RESIDENCIA_PLAZA_AJENA: &str = "residencia.plaza_ajena";
    pub const RESIDENCIA_YA_RESIDE: &str = "residencia.ya_reside";
    /// La plaza lo ha vetado (los vetos llegan en 5E).
    pub const RESIDENCIA_VETADO: &str = "residencia.vetado";
    /// Dejar la residencia sin residir en ninguna plaza (en un campamento de mercenarios se cambia de campamento o se muda a una plaza).
    pub const RESIDENCIA_SIN_PLAZA: &str = "residencia.sin_plaza";
    // La capital de la Facción (sistema 5, tanda 5C; `ErrorCapital` del crate `politica`).
    /// Designar capital una plaza que no es de la Facción.
    pub const CAPITAL_PLAZA_AJENA: &str = "capital.plaza_ajena";
    /// La plaza no tiene un Palacio activo.
    pub const CAPITAL_SIN_PALACIO: &str = "capital.sin_palacio";
    /// La plaza ya es la capital (efectiva) de la Facción.
    pub const CAPITAL_YA_ES_LA_CAPITAL: &str = "capital.ya_es_la_capital";
    /// La capital designada sigue en pie y no han pasado `CAPITAL.cooldownDias` desde que se designó.
    pub const CAPITAL_COOLDOWN: &str = "capital.cooldown";
    // El nombre de la plaza (correcciones del autor a 5C, 5C-6).
    /// El nombre recortado pasa de `NOMBRE_ASENTAMIENTO.largoMaximo` caracteres.
    pub const ASENTAMIENTO_NOMBRE_LARGO: &str = "asentamiento.nombre_largo";
    /// Otra plaza viva ya se llama así (sin mirar tildes ni mayúsculas).
    pub const ASENTAMIENTO_NOMBRE_DUPLICADO: &str = "asentamiento.nombre_duplicado";
    /// El nombre lleva caracteres de control (un salto de línea, una campana...).
    pub const ASENTAMIENTO_NOMBRE_CONTROL: &str = "asentamiento.nombre_control";
    // El nombre de una caravana (pedido del autor del 2026-11-02).
    /// El nombre recortado de la caravana pasa de `NOMBRE_ASENTAMIENTO.largoMaximo` caracteres (el mismo tope que el de las plazas; no tiene que ser único).
    pub const CARAVANA_NOMBRE_LARGO: &str = "caravana.nombre_largo";
    // Las relaciones entre Facciones (sistema 5, tanda 5D; `ErrorDiplomacia` y `ErrorPropuesta` del crate `politica`).
    /// Ya hay una relación activa entre las dos (de cualquier clase, la guerra incluida): para cambiarla hay que romperla antes (o firmar la paz).
    pub const DIPLOMACIA_YA_HAY_RELACION: &str = "diplomacia.ya_hay_relacion";
    /// `rel-N` no es ninguna relación.
    pub const DIPLOMACIA_RELACION_DESCONOCIDA: &str = "diplomacia.relacion_desconocida";
    /// La relación ya está rota (o la paz ya se firmó).
    pub const DIPLOMACIA_RELACION_ROTA: &str = "diplomacia.relacion_rota";
    /// La paz es de una guerra.
    pub const DIPLOMACIA_NO_ES_GUERRA: &str = "diplomacia.no_es_guerra";
    /// La rebelión es de un vasallaje.
    pub const DIPLOMACIA_NO_ES_VASALLAJE: &str = "diplomacia.no_es_vasallaje";
    /// Esa Facción no es parte de esa relación.
    pub const DIPLOMACIA_NO_ES_PARTE: &str = "diplomacia.no_es_parte";
    /// Esa Facción ya ofreció la paz: falta la otra.
    pub const DIPLOMACIA_YA_OFRECIO_PAZ: &str = "diplomacia.ya_ofrecio_paz";
    /// Una guerra no se rompe: se acaba con la paz.
    pub const DIPLOMACIA_GUERRA_NO_SE_ROMPE: &str = "diplomacia.guerra_no_se_rompe";
    /// Un vasallaje solo lo libera la señora; la vasalla se rebela.
    pub const DIPLOMACIA_SOLO_LA_SENORA: &str = "diplomacia.solo_la_senora";
    /// Una de las dos Facciones no tiene Rey que pacte o conteste.
    pub const DIPLOMACIA_SIN_REY: &str = "diplomacia.sin_rey";
    /// Una de las dos ya es vasalla de una tercera (una Facción tiene como mucho una señora).
    pub const DIPLOMACIA_VASALLA_DE_TERCERA: &str = "diplomacia.vasalla_de_tercera";
    /// Proponer una alianza con la reputación por debajo de `REPUTACION.umbralBajoParaEmbajador`.
    pub const DIPLOMACIA_REPUTACION_BAJA: &str = "diplomacia.reputacion_baja";
    /// Una de las dos ya tiene todas las alianzas activas que le deja su prestigio (una, y una más cada 100; tanda 69 §13).
    pub const DIPLOMACIA_TOPE_ALIANZAS: &str = "diplomacia.tope_alianzas";
    /// Ya hay una propuesta de esa clase (relación, anexión o fusión) vigente entre las dos, en cualquier sentido.
    pub const DIPLOMACIA_YA_PENDIENTE: &str = "diplomacia.ya_pendiente";
    /// `prop-N` no es ninguna propuesta pendiente de la clase de la orden (relación, anexión o fusión), o ya se contestó o se retiró.
    pub const DIPLOMACIA_PROPUESTA_DESCONOCIDA: &str = "diplomacia.propuesta_desconocida";
    /// La propuesta caducó (`RELACION_PROPUESTA`, `ANEXION` o `FUSION.caducidadDias`).
    pub const DIPLOMACIA_PROPUESTA_CADUCADA: &str = "diplomacia.propuesta_caducada";
    /// Aceptar una relación, una anexión o una fusión con una batalla abierta en la que combate alguna de las dos: se contesta cuando termine.
    pub const DIPLOMACIA_BATALLA_ABIERTA: &str = "diplomacia.batalla_abierta";
    /// El acuerdo comercial no se firma ni se acepta con las dos Facciones en guerra.
    pub const DIPLOMACIA_EN_GUERRA: &str = "diplomacia.en_guerra";
    /// Ya hay un acuerdo comercial firmado entre las dos Facciones.
    pub const DIPLOMACIA_YA_HAY_ACUERDO: &str = "diplomacia.ya_hay_acuerdo";
    /// No hay acuerdo comercial entre las dos Facciones que romper.
    pub const DIPLOMACIA_SIN_ACUERDO: &str = "diplomacia.sin_acuerdo";
    /// El tributo de un vasallaje es una cantidad por minuto de un recurso, no negativa.
    pub const DIPLOMACIA_TRIBUTO_INVALIDO: &str = "diplomacia.tributo_invalido";
    // La anexión y la fusión (sistema 5, tanda 5F; `ErrorPropuesta` del crate `politica`; comparten los demás rechazos con las relaciones y con el nombre de una Facción).
    /// El Rey de la Facción nueva de una fusión ha de ser el Rey de una de las dos.
    pub const DIPLOMACIA_REY_NO_VALIDO: &str = "diplomacia.rey_no_valido";
    /// Al aceptar una fusión, el Rey de la Facción que la propuso ya no es quien la propuso: su consentimiento no vale.
    pub const DIPLOMACIA_PROPONENTE_YA_NO_ES_REY: &str = "diplomacia.proponente_ya_no_es_rey";
    // Refundación y Caravana de Fundación (sistema 5, tanda 5G-b; Fundacion_Y_Refundacion §4, §6 y §9).
    /// Lanzar una Caravana de Fundación sin residir en la plaza o sin estar dentro de ella (Proyecciones §5.2.4).
    pub const FUNDACION_NO_RESIDES: &str = "fundacion.no_resides";
    /// El titular no es ciudadano de la Facción de la plaza de origen.
    pub const FUNDACION_NO_CIUDADANO: &str = "fundacion.no_ciudadano";
    /// La plaza de origen no está a nivel 2 (el operativo, no el alcanzado).
    pub const FUNDACION_NIVEL_INSUFICIENTE: &str = "fundacion.nivel_insuficiente";
    /// Solo su titular desarma la Caravana de Fundación.
    pub const FUNDACION_NO_TITULAR: &str = "fundacion.no_titular";
    /// La Caravana de Fundación que se quiere llevar al salir no espera dentro del lugar del que se sale.
    pub const FUNDACION_NO_ESTA_AQUI: &str = "fundacion.no_esta_aqui";
    /// Refundar desde un campamento es de una Facción sin ninguna plaza.
    pub const REFUNDACION_CON_PLAZAS: &str = "refundacion.con_plazas";
    /// La Facción ya tiene una Caravana de Fundación.
    pub const REFUNDACION_YA_TIENE_CARAVANA: &str = "refundacion.ya_tiene_caravana";
    /// El fondo de la Facción en el campamento no cubre el coste de la caravana (el mensaje dice cuánto falta; `detalle.faltan`, por recurso en milésimas).
    pub const REFUNDACION_FONDO_CORTO: &str = "refundacion.fondo_corto";
    /// Aportar o retirar con el almacén personal sin residir en ese campamento: el almacén vive donde se reside (aquí, con el carro).
    pub const REFUNDACION_NO_RESIDES: &str = "refundacion.no_resides";
    /// Retirar un recurso que el héroe no aportó al fondo de ese campamento.
    pub const REFUNDACION_SIN_APORTE: &str = "refundacion.sin_aporte";
    /// Reclamar la Caravana de Fundación lejos de ella (a más de `radioEncuentro`).
    pub const CARAVANA_LEJOS: &str = "caravana.lejos";
    // Cargos locales y puerta (sistema 5, tanda 5E; Diplomacia_Facciones §3.4 y §4.3).
    /// El designado para un cargo local no es ciudadano de la Facción dueña de la plaza.
    pub const CARGO_NO_CIUDADANO: &str = "cargo.no_ciudadano";
    /// El designado para un cargo local no reside en la plaza (Q4: solo se designa a quien reside).
    pub const CARGO_NO_RESIDE: &str = "cargo.no_reside";
    /// Tesorero, General y Maestro de Obras se designan cuando la plaza ya tiene Gobernador.
    pub const CARGO_SIN_GOBERNADOR: &str = "cargo.sin_gobernador";
    /// A un residente de la plaza no se le veta (sería el exilio).
    pub const PUERTA_RESIDENTE: &str = "puerta.residente";
    // Los alijos (sistema 6, tanda 6F; Generacion_Del_Mundo §12).
    /// El id no es el de ningún alijo del artefacto de mundo.
    pub const ALIJO_DESCONOCIDO: &str = "alijo.desconocido";
    /// Los alijos solo los abre un héroe sin Facción o de una Facción sin plazas.
    pub const ALIJO_NO_PUEDES_BUSCAR: &str = "alijo.no_puedes_buscar";
    /// Cada héroe abre cada alijo una sola vez.
    pub const ALIJO_YA_ABIERTO: &str = "alijo.ya_abierto";
    /// Hay que estar en el sitio: la columna del héroe, en el mapa, a `radioPuerta` del alijo.
    pub const ALIJO_LEJOS: &str = "alijo.lejos";
    // La adopción de una tecnología (sistema 6, tanda 6C; Tecnologia_Aedas §4).
    /// La tecnología aún no le ha aparecido a la Facción (ni por su hito ni por un Aeda).
    pub const TECNOLOGIA_NO_APARECIDA: &str = "tecnologia.no_aparecida";
    /// La Facción no ha adoptado alguna tecnología previa de su hito (aunque le haya aparecido por un Aeda).
    pub const TECNOLOGIA_FALTA_PREVIA: &str = "tecnologia.falta_previa";
    /// La Facción ya la tiene adoptada (también las de arranque).
    pub const TECNOLOGIA_YA_ADOPTADA: &str = "tecnologia.ya_adoptada";
    /// La Facción no tiene capital: no le queda ninguna plaza.
    pub const TECNOLOGIA_SIN_CAPITAL: &str = "tecnologia.sin_capital";
    /// El Rey tiene que estar dentro de la capital efectiva de su Facción.
    pub const TECNOLOGIA_REY_FUERA_DE_LA_CAPITAL: &str = "tecnologia.rey_fuera_de_la_capital";
    /// El almacén de la capital no tiene la tarifa de adopción de la Era de la tecnología.
    pub const TECNOLOGIA_SIN_TARIFA: &str = "tecnologia.sin_tarifa";
    // La compra a un Aeda itinerante (sistema 6, tanda 6D; Tecnologia_Aedas §6.4).
    /// No hay ningún Aeda itinerante parado en la plaza.
    pub const AEDAS_NO_HAY_AEDA: &str = "aedas.no_hay_aeda";
    /// Los Aedas solo venden las tecnologías de las Eras hasta `AEDAS.venta.ordenEraMaximo`.
    pub const AEDAS_ERA_NO_VENDIBLE: &str = "aedas.era_no_vendible";
    /// El Aeda aún no la conoce: sin logro cumplido, sin descubridora, antes del retraso de conocimiento o de una Era que no ha empezado.
    pub const AEDAS_NO_LA_CONOCE: &str = "aedas.no_la_conoce";
    /// A la Facción ya le ha aparecido.
    pub const AEDAS_YA_APARECIDA: &str = "aedas.ya_aparecida";
    /// La Facción no ha adoptado alguna tecnología previa de su hito: el Aeda se salta el resto del hito, esa no.
    pub const AEDAS_FALTA_PREVIA: &str = "aedas.falta_previa";
    /// El almacén de la plaza no tiene el oro del precio.
    pub const AEDAS_SIN_ORO: &str = "aedas.sin_oro";
    // Las épicas de los Aedas residentes (sistema 6, tanda 6E; Tecnologia_Aedas §7.2, en el orden del TypeScript).
    /// Ese Aeda no vive en esta plaza (o el id no es el de un residente, `aeda-rN`).
    pub const EPICA_NO_VIVE_AQUI: &str = "epica.no_vive_aqui";
    /// La tecnología no tiene épica (las de arranque).
    pub const EPICA_SIN_EPICA: &str = "epica.sin_epica";
    /// El Aeda aún no se ha asentado con el dueño actual de la plaza.
    pub const EPICA_AEDA_AJENO: &str = "epica.aeda_ajeno";
    /// El Aeda ya canta otra épica: hay que abandonarla antes.
    pub const EPICA_YA_CANTA: &str = "epica.ya_canta";
    /// El logro del servidor de esa tecnología aún no se ha cumplido.
    pub const EPICA_SIN_LOGRO: &str = "epica.sin_logro";
    /// La Era de esa tecnología aún no ha empezado.
    pub const EPICA_ERA_CERRADA: &str = "epica.era_cerrada";
    /// La tecnología ya le ha aparecido a la Facción.
    pub const EPICA_YA_APARECIDA: &str = "epica.ya_aparecida";
    /// Otro Aeda de la Facción ya canta la épica de esa tecnología.
    pub const EPICA_OTRO_LA_CANTA: &str = "epica.otro_la_canta";
    /// Abandonar: el Aeda no canta ninguna épica.
    pub const EPICA_NO_CANTA: &str = "epica.no_canta";
    // Las misiones (mecánica 49; Misiones §4).
    /// No hay misión con ese id para esa clase de dueño (`duenoId` de un héroe, una plaza o una Facción).
    pub const MISION_DESCONOCIDA: &str = "mision.desconocida";
    /// La misión aún no se ha cumplido.
    pub const MISION_NO_CUMPLIDA: &str = "mision.no_cumplida";
    /// La recompensa de la misión ya se reclamó.
    pub const MISION_YA_RECLAMADA: &str = "mision.ya_reclamada";
    /// Los recursos o el oro de la recompensa no caben enteros en el almacén de la plaza o de la capital: se reclaman cuando haya sitio.
    pub const MISION_ALMACEN_LLENO: &str = "mision.almacen_lleno";
    /// La recompensa lleva recursos u oro para una Facción que no tiene plazas: no hay capital donde dejarlos.
    pub const MISION_SIN_CAPITAL: &str = "mision.sin_capital";
    // Las misiones recurrentes y el tablón (mecánica 55; Misiones_Recurrentes §3, §4 y §6).
    /// Aceptar: el héroe no es residente de la plaza ni ciudadano de la Facción del tablón (Misiones_Recurrentes §3).
    pub const MISION_FUERA_DE_AMBITO: &str = "mision.fuera_de_ambito";
    /// Aceptar: esa misión no está hoy en el tablón.
    pub const MISION_NO_DISPONIBLE: &str = "mision.no_disponible";
    /// Aceptar: la misión es grupal: no se acepta, cuenta lo de todos.
    pub const MISION_GRUPAL: &str = "mision.grupal";
    /// Aceptar: la misión es del titular de un cargo que el héroe no tiene.
    pub const MISION_PIDE_CARGO: &str = "mision.pide_cargo";
    /// Aceptar: el héroe ya la aceptó en este periodo.
    pub const MISION_YA_ACEPTADA: &str = "mision.ya_aceptada";
    /// Aceptar: esa misión llegó a su tope de aceptaciones de esta semana en el tablón.
    pub const MISION_TOPE_SEMANAL: &str = "mision.tope_semanal";
    /// `fijar_catalogo_misiones`: el catálogo no es válido (el mensaje dice por qué); no entra nada.
    pub const MISION_CATALOGO_INVALIDO: &str = "mision.catalogo_invalido";
    /// `fijar_misiones_unicas`: el catálogo no es válido (el mensaje dice por qué: forma, previas, recompensas o un id que choca con una recurrente); no entra nada.
    pub const MISION_UNICAS_INVALIDAS: &str = "mision.unicas_invalidas";
    /// `fijar_misiones_unicas`: al catálogo le falta una misión del vigente (no se borra ninguna).
    pub const MISION_UNICAS_FALTA: &str = "mision.unicas_falta";
    /// `fijar_misiones_unicas`: una misión existente cambia de dueño (héroe, plaza o Facción).
    pub const MISION_UNICAS_CAMBIA_DE_DUENO: &str = "mision.unicas_cambia_de_dueno";
    /// El dueño no tiene tablón: no es una plaza ni una Facción que exista.
    pub const TABLON_DESCONOCIDO: &str = "tablon.desconocido";
    /// Elegir: más de 7 misiones en una lista, una repetida o una que no es del catálogo con ese ámbito y esa duración.
    pub const TABLON_ELECCION_INVALIDA: &str = "tablon.eleccion_invalida";
    // Amigos y bloqueados (Grupos_Y_Chat §5).
    /// No hay ningún héroe con ese nombre.
    pub const SOCIAL_HEROE_DESCONOCIDO: &str = "social.heroe_desconocido";
    /// Quien da la orden o a quien va dirigida es un bot (o no es el héroe de un jugador): los bots no hacen amigos ni bloquean.
    pub const SOCIAL_ES_BOT: &str = "social.es_bot";
    /// La orden apunta al propio héroe.
    pub const SOCIAL_UNO_MISMO: &str = "social.uno_mismo";
    /// Ya sois amigos.
    pub const SOCIAL_YA_AMIGOS: &str = "social.ya_amigos";
    /// Le tienes bloqueado: desbloquéalo antes de pedirle amistad.
    pub const SOCIAL_BLOQUEADO: &str = "social.bloqueado";
    /// Uno de los dos tiene ya los amigos que permite `SOCIAL.maxAmigos`.
    pub const SOCIAL_TOPE_AMIGOS: &str = "social.tope_amigos";
    /// Ya tienes los bloqueados que permite `SOCIAL.maxBloqueados`.
    pub const SOCIAL_TOPE_BLOQUEADOS: &str = "social.tope_bloqueados";
    /// Ya tienes las solicitudes de amistad enviadas que permite `SOCIAL.maxSolicitudes`.
    pub const SOCIAL_TOPE_SOLICITUDES: &str = "social.tope_solicitudes";
    /// Ese héroe no te ha pedido amistad.
    pub const SOCIAL_SIN_SOLICITUD: &str = "social.sin_solicitud";
}

/// Lo que un rechazo cuenta además de su código, para que el cliente decida con ello (`RechazoOrden.detalle`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Detalle {
    /// `guerra.confirmar`: la Facción contra la que quedaría en guerra quien ataca y las que entrarían por arrastre (aliados y vasallos; vacía hasta el sistema 5).
    Guerra { objetivo: u32, arrastre: Vec<u32> },
    /// `refundacion.fondo_corto` (fase 7, a petición del frente de bots): lo que le falta al fondo de la Facción para el coste, por recurso, en milésimas.
    Faltan { recursos: Vec<(Recurso, Mil)> },
    /// `economia.politica_alimentaria_en_enfriamiento`: el instante desde el que se podrá cambiar la política.
    DisponibleEn { instante: Instante },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resultado {
    Aceptada,
    Rechazada { codigo: &'static str, mensaje: String, detalle: Option<Detalle> },
    /// Válida pero no cambió nada: no sube la versión.
    SinCambios,
    /// Misma `peticion_id` ya aceptada: no se ejecuta otra vez.
    Duplicada,
}

/// Qué es lo que lleva `Respuesta::creadas` (cada orden crea, como mucho, una clase de entidad). Los ids son los del núcleo; el contrato los nombra con `proyeccion::ids`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoCreado {
    Ejercito,
    Asentamiento,
    Heroe,
    Escuadra,
    Caravana,
    Convocatoria,
    CampamentoBandidos,
    Acuerdo,
    OrdenMercado,
    /// Un pueblo extractor recién marcado: mientras está «pendiente de materiales» el contrato lo anuncia como `ObraDeMapa` (`proyeccion::referencia_creada`).
    Pueblo,
    /// Una avanzada recién marcada, igual que el pueblo.
    Avanzada,
    Loadout,
    /// Una parcela de bosque (andamiaje de administración): el contrato no la tiene como entidad, no sale en `ResultadoOrden.creadas`.
    Parcela,
    /// El edificio encolado, con la plaza a la que pertenece (los ids de edificio son de cada plaza).
    Edificio { plaza: u64 },
    /// El recinto comprometido, con su plaza.
    Recinto { plaza: u64 },
    /// Las incorporaciones (por su secuencia) de quien se unió a esa batalla.
    Incorporacion { batalla: u64 },
    /// Una Mirada de la taberna: vive en la memoria de la Facción (la `VISTA` la enseña; no es una entidad del registro de cambios).
    Mirada,
    /// Una Facción nueva (`crearFaccion`).
    Faccion,
    /// Una propuesta (`proponerRelacion`, `proponerAnexion`, `proponerFusion`): desde 5H, una clase del registro de cambios (`Clase::Propuesta`) que viaja a `FACCION` de las dos Facciones.
    Propuesta,
    /// El Aeda que colocó la administración (`ColocarAeda`, andamiaje de pruebas): itinerante o residente por su número; ya se tocó al colocarlo.
    Aeda,
}

impl TipoCreado {
    /// Las entidades que la orden toca al crear `ids` (el núcleo las anota en el registro de cambios).
    pub(crate) fn tocadas(self, ids: &[u64]) -> Vec<(Clase, u64)> {
        let de = |c: Clase| ids.iter().map(|&i| (c, i)).collect();
        match self {
            TipoCreado::Ejercito => de(Clase::Ejercito),
            TipoCreado::Asentamiento => de(Clase::Asentamiento),
            TipoCreado::Heroe => de(Clase::Heroe),
            TipoCreado::Escuadra => de(Clase::Escuadra),
            TipoCreado::Caravana => de(Clase::Caravana),
            TipoCreado::Convocatoria => de(Clase::Convocatoria),
            TipoCreado::CampamentoBandidos => de(Clase::Bandidos),
            TipoCreado::Acuerdo => de(Clase::Acuerdo),
            TipoCreado::OrdenMercado => de(Clase::OrdenMercado),
            TipoCreado::Pueblo => de(Clase::Pueblo),
            TipoCreado::Avanzada => de(Clase::Avanzada),
            TipoCreado::Faccion => de(Clase::Faccion),

            TipoCreado::Incorporacion { batalla } => vec![(Clase::Batalla, batalla)],
            TipoCreado::Edificio { plaza } | TipoCreado::Recinto { plaza } => vec![(Clase::Asentamiento, plaza)],
            // El loadout vive en el héroe que la orden nombra y la parcela, en la plaza que la orden nombra: ya van en `Comando::implicados`. La Mirada es de la memoria de la Facción.
            TipoCreado::Loadout | TipoCreado::Parcela | TipoCreado::Mirada | TipoCreado::Propuesta | TipoCreado::Aeda => vec![],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Respuesta {
    pub resultado: Resultado,
    /// Versión de mundo con los efectos ya aplicados.
    pub version_tras: u64,
    /// Los ids de lo que creó la orden, de la clase `tipo_creadas`.
    pub creadas: Vec<u64>,
    /// La clase de `creadas`; `None` si no creó nada.
    pub tipo_creadas: Option<TipoCreado>,
}

impl Respuesta {
    pub(crate) fn rechazo(codigo: &'static str, mensaje: impl Into<String>, version: u64) -> Self {
        Self::rechazo_con(codigo, mensaje, version, None)
    }
    pub(crate) fn rechazo_con(codigo: &'static str, mensaje: impl Into<String>, version: u64, detalle: Option<Detalle>) -> Self {
        Self { resultado: Resultado::Rechazada { codigo, mensaje: mensaje.into(), detalle }, version_tras: version, creadas: vec![], tipo_creadas: None }
    }
    pub(crate) fn sin_cambios(version: u64) -> Self {
        Self { resultado: Resultado::SinCambios, version_tras: version, creadas: vec![], tipo_creadas: None }
    }
    pub(crate) fn duplicada(version: u64) -> Self {
        Self { resultado: Resultado::Duplicada, version_tras: version, creadas: vec![], tipo_creadas: None }
    }
    pub(crate) fn aceptada_con(version: u64, creadas: Vec<u64>, tipo: Option<TipoCreado>) -> Self {
        let tipo_creadas = tipo.filter(|_| !creadas.is_empty());
        Self { resultado: Resultado::Aceptada, version_tras: version, creadas, tipo_creadas }
    }
    pub fn aceptada(&self) -> bool {
        self.resultado == Resultado::Aceptada
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use combate::ciclo::{EscuadraDeSalida, Instancia, MotivoSalida};
    use combate::resultado::{Razon, ResultadoEscuadra, ResultadoHeroe};
    use comercio::encargo::{LineaDejar, LineaRecoger};

    /// 5E-12 (retirado en 5H): el 117 era el alias `FijarAcceso`; una petición vieja con él ya no se lee.
    #[test]
    fn el_alias_fijar_acceso_ya_no_se_lee_del_registro() {
        let b = Peticion::nueva("ana", "p", Comando::VaciarCarro { heroe: 2 }).codificar();
        let mut viejo = b[..b.len() - 9].to_vec();
        viejo.push(117);
        viejo.extend(3u64.to_le_bytes());
        viejo.extend([1, 0, 1]);
        let e = Peticion::decodificar(&viejo).err().expect("el 117 está retirado");
        assert!(e.0.contains("FijarAcceso"), "{}", e.0);
    }

    /// 2026-12-02: el 40 era `AparcarCaravana`, que hace `SoltarCaravana`; una petición vieja con él ya no se lee.
    #[test]
    fn aparcar_caravana_ya_no_se_lee_del_registro() {
        let b = Peticion::nueva("ana", "p", Comando::VaciarCarro { heroe: 2 }).codificar();
        let mut viejo = b[..b.len() - 9].to_vec();
        viejo.push(40);
        viejo.extend(1u64.to_le_bytes());
        viejo.extend(3u64.to_le_bytes());
        let e = Peticion::decodificar(&viejo).err().expect("el 40 está retirado");
        assert!(e.0.contains("AparcarCaravana"), "{}", e.0);
    }

    /// 2026-12-03: el 198 y el 199 eran `OfrecerseComoMercenario` y `RetirarOferta`; los mercenarios ya no tienen cuenta y una petición vieja con ellos ya no se lee.
    #[test]
    fn ofrecerse_y_retirar_oferta_ya_no_se_leen_del_registro() {
        let b = Peticion::nueva("ana", "p", Comando::VaciarCarro { heroe: 2 }).codificar();
        for codigo in [198, 199] {
            let mut viejo = b[..b.len() - 9].to_vec();
            viejo.push(codigo);
            viejo.extend(3u64.to_le_bytes());
            let e = Peticion::decodificar(&viejo).expect_err("el comando está retirado");
            assert!(e.0.contains("OfrecerseComoMercenario"), "{}", e.0);
        }
    }

    /// 2026-12-16: el 52 y el 53 eran `PedirPrestamo` y `ReponerPrestamo`; el héroe nace con sus levas y una petición vieja con ellos ya no se lee.
    #[test]
    fn pedir_y_reponer_el_prestamo_ya_no_se_leen_del_registro() {
        let b = Peticion::nueva("ana", "p", Comando::VaciarCarro { heroe: 2 }).codificar();
        for codigo in [52, 53] {
            let mut viejo = b[..b.len() - 9].to_vec();
            viejo.push(codigo);
            viejo.extend(3u64.to_le_bytes());
            let e = Peticion::decodificar(&viejo).expect_err("el comando está retirado");
            assert!(e.0.contains("PedirPrestamo"), "{}", e.0);
        }
    }

    #[test]
    fn las_ordenes_de_economia_dan_la_vuelta_por_el_registro() {
        let comandos = vec![
            Comando::AnadirEdificio { asentamiento: 3, tipo: Tipo::Lenera },
            Comando::QuitarDeCola { asentamiento: 3, edificio: 17 },
            Comando::CancelarConstruccion { asentamiento: 3, edificio: 17 },
            Comando::MoverEnCola { asentamiento: 3, edificio: 17, arriba: true },
            Comando::MejorarEdificio { asentamiento: 3, edificio: 4 },
            Comando::AsignarBuey { asentamiento: 3, edificio: 4 },
            Comando::ElegirReceta { asentamiento: 3, edificio: 4, insumo: Recurso::Cebada },
            Comando::AlternarAutoConstruccion { asentamiento: 3, pausada: true },
            Comando::AlternarReceta { asentamiento: 3, recurso: Recurso::LingoteBronce, pausada: false },
            Comando::CalibrarReserva { asentamiento: 3, recurso: Recurso::Madera, valor: 12_345 },
            Comando::SolicitarAscenso { asentamiento: 3 },
            Comando::ActivarPolitica { asentamiento: 3, politica: "aranceles".into(), cargo: Cargo::Tesorero },
        ];
        for c in comandos {
            let p = Peticion { actor: "ana".into(), admin: false, peticion_id: "x".into(), version_esperada: Some(9), comando: c };
            assert_eq!(Peticion::decodificar(&p.codificar()).unwrap(), p);
        }
        // Un tipo o un recurso fuera de rango no se decodifica.
        let mut b = Peticion::nueva("a", "i", Comando::AnadirEdificio { asentamiento: 1, tipo: Tipo::Granja }).codificar();
        *b.last_mut().unwrap() = 200;
        assert!(Peticion::decodificar(&b).is_err());
    }

    #[test]
    fn las_ordenes_de_comercio_dan_la_vuelta_por_el_registro() {
        let comandos = vec![
            Comando::ProponerTrueque { a: 3, b: 4, lineas_a: vec![(Recurso::Madera, 100_000), (Recurso::Oro, 5)], lineas_b: vec![(Recurso::Cobre, 30_000)] },
            Comando::AceptarTrueque { acuerdo: 7 },
            Comando::RechazarTrueque { acuerdo: 7 },
            Comando::RetirarTrueque { acuerdo: 7 },
            Comando::RecuperarEstructura { heroe: 2, objetivo: ObjetivoAtaque::Pueblo(6) },
            Comando::RecuperarEstructura { heroe: 2, objetivo: ObjetivoAtaque::Avanzada(7) },
            Comando::ColocarOrdenMercado { asentamiento: 3, venta: true, recurso: Recurso::Piedra, cantidad: 9, precio: Some(-4) },
            Comando::ColocarOrdenMercado { asentamiento: 3, venta: false, recurso: Recurso::Piedra, cantidad: 9, precio: None },
            Comando::CancelarOrdenMercado { orden: 2 },
            Comando::ComerciarEnPlaza { ejercito: 1, orden: 2, cantidad: 3_000 },
            Comando::CrearCaravana { asentamiento: 3 },
            Comando::AnadirCarro { caravana: 1, tipo: TipoCarro::Reforzado },
            Comando::AnadirAnimal { caravana: 1, carro: 0, animal: Animal::Camello },
            Comando::MoverCarro { de: 1, a: 2, carro: 1 },
            Comando::QuitarCarro { caravana: 1, carro: 2 },
            Comando::AsignarCarroLibre { caravana: 1, carro: 0 },
            Comando::DestruirCarroLibre { asentamiento: 3, carro: 1 },
            Comando::DisolverCaravana { caravana: 1 },
            Comando::LlevarCaravanaAlTaller { caravana: 1 },
            Comando::TerminarCaravana { caravana: 1 },
            Comando::ReservarCaravana { caravana: 1, reservada: true },
            Comando::PrepararCaravana { caravana: 1, destino: 4, carga: vec![(Recurso::Madera, 1_000)], salir_en: Some(77), escolta: None },
            Comando::PrepararCaravana { caravana: 1, destino: 4, carga: vec![], salir_en: None, escolta: None },
            Comando::PrepararCaravana { caravana: 1, destino: 4, carga: vec![(Recurso::Cobre, 5)], salir_en: None, escolta: Some((2, vec![5, 6])) },
            Comando::CancelarCaravana { caravana: 1 },
            Comando::MoverCargaAparcada { caravana: 1, recurso: Recurso::Trigo, cantidad: 5, cargar: false },
            Comando::EnviarCaravanaAlOrigen { caravana: 1 },
            Comando::EntregarDeCaravana { ejercito: 2, caravana: 1, acuerdo: 3 },
            Comando::DarRecursos { asentamiento: 3, recurso: Recurso::Oro, cantidad: 1_000 },
            Comando::DarSuministro { ejercito: 2, recurso: Recurso::Oro, cantidad: 1_000 },
            Comando::AdjuntarCaravana { caravana: 1, ejercito: 2 },
            Comando::ComprarEnCampamento { heroe: 2, campamento: 7, recurso: Recurso::Cobre, cantidad: 5_000, pagar_con: None },
            Comando::ComprarEnCampamento { heroe: 2, campamento: 7, recurso: Recurso::Madera, cantidad: 3_000, pagar_con: Some(PagarCon::Carro) },
            Comando::RepostarEnCampamento { heroe: 2, campamento: 7 },
            Comando::MarcarPueblo { asentamiento: 3, nodo: 70_001 },
            Comando::EntregarMateriales { ejercito: 2, pueblo: 9 },
            Comando::DestruirPueblo { pueblo: 9 },
            Comando::CancelarObraDePueblo { pueblo: 9 },
            Comando::ReponerCarro { pueblo: 9 },
            Comando::MejorarCarro { pueblo: 9 },
            Comando::MarcarAldea { asentamiento: 3, punto: Punto::new(1_500, -2_000), cultivo: Cultivo::Vid },
            Comando::MejorarAldea { pueblo: 9 },
            Comando::RenombrarPueblo { heroe: 2, pueblo: 9, nombre: "Tirinto".into() },
        ];
        for c in comandos {
            let p = Peticion { actor: "ana".into(), admin: true, peticion_id: "y".into(), version_esperada: None, comando: c };
            assert_eq!(Peticion::decodificar(&p.codificar()).unwrap(), p);
        }
        // Un tipo de carro fuera de rango no se decodifica.
        let mut b = Peticion::nueva("a", "i", Comando::AnadirCarro { caravana: 1, tipo: TipoCarro::Basico }).codificar();
        *b.last_mut().unwrap() = 9;
        assert!(Peticion::decodificar(&b).is_err());
    }

    #[test]
    fn las_ordenes_de_la_faccion_y_la_residencia_dan_la_vuelta_por_el_registro() {
        let sigilo = politica::Reglas::default().sigilo.sigilo_libre("f-1", [].iter());
        let comandos = vec![
            Comando::CrearFaccion { heroe: 2, nombre: "Micenas".into(), sigilo: None },
            Comando::CrearFaccion { heroe: 2, nombre: "Troya".into(), sigilo: Some(sigilo) },
            Comando::SolicitarIngreso { heroe: 2, faccion: 3 },
            Comando::CancelarSolicitud { heroe: 2, faccion: 3 },
            Comando::ResponderSolicitud { heroe: 2, faccion: 3, solicitante: 9, aceptar: true },
            Comando::ResponderSolicitud { heroe: 2, faccion: 3, solicitante: 9, aceptar: false },
            Comando::DejarFaccion { heroe: 2 },
            Comando::AsignarRey { heroe: 2, faccion: 3, designado: 9 },
            Comando::AsignarEmbajador { heroe: 2, faccion: 3, designado: 9 },
            Comando::CambiarResidencia { heroe: 2, asentamiento: 5 },
            Comando::ResidirEnCampamento { heroe: 2, campamento: 4 },
            Comando::DejarResidencia { heroe: 2 },
        ];
        for c in comandos {
            let p = Peticion { actor: "ana".into(), admin: false, peticion_id: "pol".into(), version_esperada: None, comando: c };
            assert_eq!(Peticion::decodificar(&p.codificar()).unwrap(), p);
        }
        // Aceptar una solicitud no se da mientras el solicitante combate: el candado lo nombra.
        assert_eq!(Comando::ResponderSolicitud { heroe: 2, faccion: 3, solicitante: 9, aceptar: true }.implicados().heroes, vec![2, 9]);
        assert_eq!(Comando::ResponderPeticionDeUnion { heroe: 2, ejercito: 3, solicitante: 9, aceptar: true }.implicados().heroes, vec![2, 9]);
        assert_eq!(Comando::CrearFaccion { heroe: 2, nombre: "x".into(), sigilo: None }.tipo_creado(), Some(TipoCreado::Faccion));
    }

    #[test]
    fn las_ordenes_de_avanzadas_dan_la_vuelta_por_el_registro() {
        let comandos = vec![
            Comando::ColocarAvanzada { asentamiento: 3, heroe: 2, posicion: Punto::new(-5, 77_000) },
            Comando::EntregarMaterialesAAvanzada { ejercito: 9, avanzada: 12 },
            Comando::MejorarAvanzada { heroe: 2, avanzada: 12 },
            Comando::RepararAvanzada { heroe: 2, avanzada: 12 },
            Comando::DestruirAvanzada { heroe: 2, avanzada: 12 },
            Comando::ElegirTropaDeAvanzada { heroe: 2, avanzada: 12, tropa: Tropa::LancerosMimbre },
            Comando::GuarnecerAvanzada { heroe: 2, avanzada: 12, escuadras: vec![5, 6] },
            Comando::RetirarDeAvanzada { heroe: 2, avanzada: 12, escuadras: vec![6] },
            Comando::RepostarEnAvanzada { heroe: 2, avanzada: 12 },
            Comando::DepositarEnAvanzada { ejercito: 9, avanzada: 12, recurso: Recurso::Trigo, cantidad: 40_000 },
            Comando::CancelarObraDeAvanzada { heroe: 2, avanzada: 12 },
        ];
        for c in comandos {
            let p = Peticion { actor: "ana".into(), admin: false, peticion_id: "av".into(), version_esperada: Some(4), comando: c };
            assert_eq!(Peticion::decodificar(&p.codificar()).unwrap(), p);
        }
        // Una tropa fuera del catálogo no se decodifica, y cada orden nombra la avanzada que toca para el candado de las batallas.
        let mut b = Peticion::nueva("a", "i", Comando::ElegirTropaDeAvanzada { heroe: 1, avanzada: 1, tropa: Tropa::Arqueros }).codificar();
        *b.last_mut().unwrap() = 200;
        assert!(Peticion::decodificar(&b).is_err());
        for c in [
            Comando::EntregarMaterialesAAvanzada { ejercito: 9, avanzada: 12 },
            Comando::MejorarAvanzada { heroe: 2, avanzada: 12 },
            Comando::CancelarObraDeAvanzada { heroe: 2, avanzada: 12 },
            Comando::GuarnecerAvanzada { heroe: 2, avanzada: 12, escuadras: vec![] },
            Comando::DepositarEnAvanzada { ejercito: 9, avanzada: 12, recurso: Recurso::Oro, cantidad: 1 },
            Comando::Atacar { heroe: 2, objetivo: ObjetivoAtaque::Avanzada(12), declara_guerra: false },
            Comando::RecuperarEstructura { heroe: 2, objetivo: ObjetivoAtaque::Avanzada(12) },
        ] {
            assert_eq!(c.implicados().avanzadas, vec![12], "{c:?}");
        }
        assert!(Comando::ColocarAvanzada { asentamiento: 3, heroe: 2, posicion: Punto::new(0, 0) }.implicados().avanzadas.is_empty());
    }

    #[test]
    fn las_ordenes_de_heroes_dan_la_vuelta_por_el_registro() {
        let comandos = vec![
            Comando::FijarResidencia { heroe: 2, residencia: Some(Residencia::Campamento(7)) },
            Comando::FijarResidencia { heroe: 2, residencia: Some(Residencia::Asentamiento(3)) },
            Comando::FijarResidencia { heroe: 2, residencia: None },
            Comando::DarAlmacenPersonal { heroe: 2, recurso: Recurso::Oro, cantidad: 9 },
            Comando::CrearHeroe { cuenta: "ana".into(), campamento: 4, controlador: Controlador::Bot, nombre: None, clase: "dagas".into(), aspecto: Default::default() },
            Comando::CrearHeroe { cuenta: "ana".into(), campamento: 4, controlador: Controlador::Humano, nombre: Some("Arkanthos".into()), clase: "arco_lanza".into(), aspecto: crate::estado_militar::Aspecto { femenino: true, cabeza: "head_03".into(), pelo: "hair_01".into(), barba: String::new(), cejas: "eyebrows_02".into() } },
            Comando::MarchaForzada { ejercito: 7, activa: true },
            Comando::ReclutarTropa { asentamiento: 3, heroe: 2, tropa: Tropa::Espartiatas },
            Comando::ReclutarEnCampamento { heroe: 2, tropa: Tropa::LancerosMimbre, pagar_con: PagarCon::Carro },
            Comando::ReclutarEnCampamento { heroe: 2, tropa: Tropa::MiliciaLanceros, pagar_con: PagarCon::AlmacenPersonal },
            Comando::GuardarLoadout { heroe: 2, loadout: None, nombre: "Asalto".into(), escuadras: vec![5, 6], activo: None },
            Comando::GuardarLoadout { heroe: 2, loadout: Some(8), nombre: "Defensa".into(), escuadras: vec![], activo: Some(true) },
            Comando::GuardarLoadout { heroe: 2, loadout: Some(8), nombre: "Defensa".into(), escuadras: vec![5], activo: Some(false) },
            Comando::BorrarLoadout { heroe: 2, loadout: 8 },
            Comando::RepartirPuntos { heroe: 2, fuerza: 3, destreza: 0, armadura: 1, vitalidad: -2 },
            Comando::OrdenarEscuadras { heroe: 2, escuadras: vec![6, 5, 4] },
            Comando::AsignarGuarnicion { heroe: 2, escuadra: 5 },
            Comando::RetirarGuarnicion { heroe: 2, escuadra: 5 },
            Comando::PasarAViveres { heroe: 2, cantidad: 30_000 },
            Comando::AsignarEscolta { caravana: 1, heroe: 2, escuadras: vec![5, 6] },
            Comando::QuitarEscolta { caravana: 1, heroe: 2, escuadras: None },
            Comando::QuitarEscolta { caravana: 1, heroe: 2, escuadras: Some(vec![]) },
            Comando::QuitarEscolta { caravana: 1, heroe: 2, escuadras: Some(vec![5]) },
            Comando::AnadirMercenarioACaravana { heroe: 2, caravana: 1, mercenario: 8 },
            Comando::QuitarMercenarioDeCaravana { heroe: 2, caravana: 1, mercenario: 8 },
            Comando::EntrarEnCaravana { heroe: 8, caravana: 1 },
            Comando::Desconectarse { heroe: 2 },
            Comando::Conectarse { heroe: 2 },
            Comando::CerrarSesion { heroe: 2 },
            Comando::RenombrarCaravana { caravana: 4, nombre: "La de Tirinto".into() },
            Comando::ElegirFormacion { heroe: 2, escuadra: 5, formacion: "testudo".into() },
            Comando::ReponerCedida { heroe: 2, escuadra: 5 },
            Comando::EquiparObjeto { heroe: 2, casilla: 71 },
            Comando::DesequiparObjeto { heroe: 2, hueco: Hueco::Casco },
            Comando::DesequiparObjeto { heroe: 2, hueco: Hueco::Montura },
            Comando::GuardarObjeto { heroe: 2, casilla: 3, cantidad: 7 },
            Comando::SacarObjeto { heroe: 2, casilla: 143, cantidad: 1 },
            Comando::ComprarObjeto { heroe: 2, objeto: "dagas_cobre".into() },
            Comando::VenderObjeto { heroe: 2, casilla: 4, cantidad: 3 },
            Comando::ForjarObjeto { heroe: 2, objeto: "torso_pesada_bronce".into() },
            Comando::UsarObjeto { heroe: 2, casilla: 0, escuadra: Some(5) },
            Comando::UsarObjeto { heroe: 2, casilla: 1, escuadra: None },
            Comando::ConfigurarForja { asentamiento: 5, grupo: politica::Grupo::Aliados, abierta: true, recargo_pct: 0 },
            Comando::ConfigurarForja { asentamiento: 5, grupo: politica::Grupo::Neutrales, abierta: false, recargo_pct: 500 },
            Comando::ConfigurarForja { asentamiento: 5, grupo: politica::Grupo::Enemigos, abierta: true, recargo_pct: 200 },
            Comando::FijarTecnologias { faccion: 1, tecnologias: vec!["arco_compuesto".into(), "leva_comunal".into()] },
            Comando::FijarFaccionDeHeroe { heroe: 2, faccion: Some(3) },
            Comando::FijarFaccionDeHeroe { heroe: 2, faccion: None },
            Comando::ColocarHeroe { heroe: 2, ubicacion: Ubicacion::Asentamiento(3) },
            Comando::ColocarHeroe { heroe: 2, ubicacion: Ubicacion::Columna(9) },
            Comando::ColocarHeroe { heroe: 2, ubicacion: Ubicacion::Mercenarios(1) },
            Comando::ColocarHeroe { heroe: 2, ubicacion: Ubicacion::Desconectado(Punto::new(5, -7)) },
            Comando::ColocarHeroe { heroe: 2, ubicacion: Ubicacion::Pueblo(6) },
            Comando::ColocarHeroe { heroe: 2, ubicacion: Ubicacion::Avanzada(7) },
            Comando::HerirHeroe { heroe: 2 },
            Comando::SalirAlMundo { asentamiento: 3, heroe: 2, escuadras: vec![5, 6], carga: vec![(Recurso::Madera, 1_000)] },
            Comando::MovilizarEjercito { asentamiento: 3, heroe: 2, escuadras: vec![5], carga: vec![], politica: Politica::Preguntar, caravana_fundacion: Some(8) },
            Comando::SalirDelCampamento { campamento: 4, heroe: 2, escuadras: vec![], carga: vec![(Recurso::Oro, 9)], politica: Politica::Aceptar, caravana_fundacion: None },
            Comando::EntrarEnAsentamiento { asentamiento: 3, heroe: 2 },
            Comando::SalirDeAsentamiento { asentamiento: 3, heroe: 2 },
            Comando::Guarnecer { asentamiento: 3, heroe: 2 },
            Comando::EntrarEnCampamento { campamento: 4, heroe: 2 },
            Comando::UnirseAEjercito { asentamiento: 3, heroe: 2, ejercito: 9, escuadras: vec![5], carga: vec![(Recurso::Trigo, 7)] },
            Comando::UnirseEnCampo { heroe: 2, ejercito: 9 },
            Comando::ResponderPeticionDeUnion { heroe: 2, ejercito: 9, solicitante: 4, aceptar: true },
            Comando::ResponderPeticionDeUnion { heroe: 2, ejercito: 9, solicitante: 4, aceptar: false },
            Comando::ResponderMudanzaAlFundar { heroe: 2, mudarse: true },
            Comando::ResponderMudanzaAlFundar { heroe: 2, mudarse: false },
            Comando::CancelarFundacionPendiente { heroe: 2 },
            Comando::SepararseDelEjercito { heroe: 2 },
            Comando::CederLiderazgo { heroe: 2, sucesor: 3 },
            Comando::OrganizarEjercito { heroe: 2, politica: Politica::Aceptar },
            Comando::CancelarFormacion { heroe: 2 },
            Comando::Repostar { heroe: 2, asentamiento: 3 },
            Comando::ConvocarEjercito { heroe: 2, escuadras: vec![6, 5], carga: vec![], politica: Politica::Preguntar },
            Comando::UnirseAConvocatoria { heroe: 2, convocatoria: 8, escuadras: vec![5], carga: vec![(Recurso::Oro, 1)] },
            Comando::ResponderPeticionDeConvocatoria { heroe: 2, convocatoria: 8, solicitante: 4, aceptar: false },
            Comando::CambiarSeleccionDeConvocatoria { heroe: 2, escuadras: vec![], carga: vec![] },
            Comando::SepararseDeConvocatoria { heroe: 2 },
            Comando::CancelarConvocatoria { heroe: 2 },
            Comando::PartirConvocatoria { heroe: 2, caravana_fundacion: Some(3) },
            Comando::Perseguir { heroe: 2, objetivo: Objetivo::Ejercito(9) },
            Comando::Perseguir { heroe: 2, objetivo: Objetivo::Caravana(4) },
            Comando::DejarDePerseguir { heroe: 2 },
            Comando::Inspeccionar { heroe: 2, objetivo: Objetivo::Asentamiento(5) },
            Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Vasallaje) },
            Comando::FijarRelacion { a: 3, b: 2, relacion: None },
            Comando::Desechar { heroe: 2, caravana: Some(5), recurso: Recurso::Madera, cantidad: None },
            Comando::Desechar { heroe: 2, caravana: None, recurso: Recurso::Oro, cantidad: Some(123) },
            Comando::VaciarCarro { heroe: 2 },
            Comando::VolverABase { heroe: 2 },
            Comando::PedirAmistad { heroe: 2, nombre: "Arkanthos".into() },
            Comando::ResponderAmistad { heroe: 2, de: 9, si: true },
            Comando::QuitarAmistad { heroe: 2, otro: 9 },
            Comando::Bloquear { heroe: 2, nombre: "Arkanthos".into() },
            Comando::Desbloquear { heroe: 2, otro: 9 },
            Comando::EntrarEnPueblo { pueblo: 6, heroe: 2 },
            Comando::SalirDePueblo { pueblo: 6, heroe: 2 },
            Comando::EntrarEnAvanzada { avanzada: 7, heroe: 2 },
            Comando::SalirDeAvanzada { avanzada: 7, heroe: 2 },
            Comando::ComprometerRecinto { asentamiento: 3, cargo: Cargo::MaestroObras, nivel: 2 },
            Comando::MejorarRecinto { asentamiento: 3, cargo: Cargo::Gobernador, recinto: 1 },
            Comando::AbandonarRecinto { asentamiento: 3, recinto: 2 },
            Comando::ComprarMirada { heroe: 2, origen: OrigenIntel::Plaza(3), centro: Punto::new(40_000, -7) },
            Comando::ComprarMirada { heroe: 2, origen: OrigenIntel::Campamento(1), centro: Punto::new(0, 9) },
            Comando::ComprarInformePlaza { heroe: 2, origen: OrigenIntel::Campamento(4), asentamiento: 5 },
            Comando::ComprarInformePlaza { heroe: 2, origen: OrigenIntel::Plaza(3), asentamiento: 6 },
            Comando::ComprarInformeRegion { heroe: 2, asentamiento: 3, tipo: TipoInformeRegion::Plazas },
            Comando::ComprarInformeRegion { heroe: 2, asentamiento: 3, tipo: TipoInformeRegion::Ordenes },
            Comando::GuardarEnAlmacenPersonal { heroe: 2, recurso: Recurso::Oro, cantidad: 30_000 },
            Comando::SacarDelAlmacenPersonal { heroe: 2, recurso: Recurso::Madera, cantidad: 7_000 },
            Comando::CargarCaravana { ejercito: 9, caravana: 4, asentamiento: 3, recurso: Recurso::Piedra, cantidad: 12_000 },
            Comando::ReclamarCaravana { heroe: 2, caravana: 4, politica: Politica::Preguntar },
            Comando::SoltarCaravana { ejercito: 9, caravana: 4, heroe: 2 },
            Comando::LlamarCaravanaACasa { heroe: 2, caravana: 4 },
            Comando::ResponderLlamadaDeCaravana { heroe: 2, caravana: 4, entregar: true },
            Comando::ResponderLlamadaDeCaravana { heroe: 2, caravana: 4, entregar: false },
            Comando::ProponerRelacion { heroe: 2, a: 1, b: 3, vasallaje: false, tributo: None },
            Comando::ProponerRelacion { heroe: 2, a: 1, b: 3, vasallaje: true, tributo: Some((Recurso::Madera, 4_000)) },
            Comando::ResponderRelacion { heroe: 2, propuesta: 40, aceptar: true },
            Comando::RetirarRelacion { heroe: 2, propuesta: 40 },
            Comando::DeclararGuerra { heroe: 2, a: 1, b: 3 },
            Comando::ProponerPaz { heroe: 2, relacion: 41, faccion: 3 },
            Comando::RomperRelacion { heroe: 2, relacion: 41, iniciador: 1 },
            Comando::ProponerAcuerdoComercial { heroe: 2, a: 1, b: 3 },
            Comando::RomperAcuerdoComercial { heroe: 2, a: 1, b: 3 },
            Comando::RebelionVasallo { heroe: 2, relacion: 41 },
            Comando::AdmitirOtrasFacciones { heroe: 2, faccion: 1, admitir: true },
            Comando::AlternarReabastecerAliados { asentamiento: 3, permitido: true },
            Comando::AportarARefundacion { heroe: 2, recurso: Recurso::Oro, cantidad: 40_000, lado: LadoDelFondo::Carro },
            Comando::RetirarDeRefundacion { heroe: 2, recurso: Recurso::Madera, cantidad: 3_000, lado: LadoDelFondo::Almacen },
            Comando::ComprarCaravanaDeRefundacion { heroe: 2 },
            Comando::LanzarCaravanaFundacion { heroe: 2, asentamiento: 5 },
            Comando::DesarmarCaravanaFundacion { heroe: 2, caravana: 4 },
            Comando::AsignarCargoLocal { heroe: 2, asentamiento: 5, cargo: Cargo::Tesorero, designado: 3 },
            Comando::FijarPuerta { heroe: 2, asentamiento: 5, cerrada_a: Grupos::de([politica::Grupo::Neutrales, politica::Grupo::Aedas]) },
            Comando::VetarJugador { heroe: 2, asentamiento: 5, vetado: 7, vetar: true },
            Comando::ProponerAnexion { heroe: 2, absorbente: 1, absorbida: 3 },
            Comando::ResponderAnexion { heroe: 2, propuesta: 40, aceptar: true },
            Comando::RetirarAnexion { heroe: 2, propuesta: 40 },
            Comando::ProponerFusion { heroe: 2, a: 1, b: 3, nombre: "Argos".into(), rey: 5 },
            Comando::ResponderFusion { heroe: 2, propuesta: 41, aceptar: false },
            Comando::RetirarFusion { heroe: 2, propuesta: 41 },
            Comando::AbrirAlijo { heroe: 2, alijo: 7 },
            Comando::ReclamarRecompensa { heroe: 2, dueno: crate::misiones::Dueno::Asentamiento(5), mision: "A2".into() },
            Comando::ReclamarRecompensa { heroe: 2, dueno: crate::misiones::Dueno::Faccion(3), mision: "F1".into() },
            Comando::AceptarMision { heroe: 2, dueno: crate::misiones::Dueno::Asentamiento(5), mision: "PD1".into() },
            Comando::ElegirTablon { heroe: 2, dueno: crate::misiones::Dueno::Faccion(3), diarias: vec!["FD1".into(), "FD2".into()], semanales: vec![] },
            Comando::FijarCatalogoMisiones { catalogo: "{}".into() },
            Comando::FijarMisionesUnicas { catalogo: "{}".into() },
            Comando::GuarnecerPueblo { heroe: 2, pueblo: 9, escuadras: vec![4, 5] },
            Comando::RetirarDePueblo { heroe: 2, pueblo: 9, escuadras: vec![4] },
            Comando::CargarDePueblo { heroe: 2, pueblo: 9, recurso: Recurso::Trigo, cantidad: 20_000 },
            Comando::DejarEnPueblo { heroe: 2, pueblo: 9, recurso: Recurso::Piel, cantidad: 5_000 },
            Comando::CargarDePlaza { heroe: 2, asentamiento: 5, recurso: Recurso::Madera, cantidad: 20_000 },
            Comando::DejarEnPlaza { heroe: 2, asentamiento: 5, recurso: Recurso::Oro, cantidad: 3_000 },
            Comando::CerrarAlmacenACiudadanos { asentamiento: 5, cerrado: true },
            Comando::CerrarReclutamientoACiudadanos { asentamiento: 5, cerrado: true },
            Comando::PausarConsumo { asentamiento: 5, recurso: Recurso::Carne, pausado: true },
            Comando::ElegirPoliticaAlimentaria { asentamiento: 5, politica: PoliticaAlimentaria::Racionamiento },
            Comando::CelebrarFiesta { asentamiento: 5, fiesta: Fiesta::Festival },
            Comando::ComprarRumor { heroe: 2, origen: OrigenIntel::Campamento(1), tipo: TipoRumor::VetasEstano },
            Comando::EncargarCaravana {
                caravana: 4,
                destino: 6,
                modo: Modo::Envio,
                salir_en: Some(90_000),
                en_origen: Parada { recoger: vec![LineaRecoger { recurso: Recurso::Oro, cantidad: 50_000, precio_max: None }], esperar_existencias: true, dejar: vec![], desechar_sobrante: false },
                en_destino: Parada {
                    recoger: vec![LineaRecoger { recurso: Recurso::Trigo, cantidad: 100_000, precio_max: Some(2_000_000) }],
                    esperar_existencias: false,
                    dejar: vec![LineaDejar { recurso: Recurso::Madera, tope: Some(30_000), precio_min: Some(1_500_000) }, LineaDejar { recurso: Recurso::Cobre, tope: None, precio_min: Some(4_000_000) }],
                    desechar_sobrante: true,
                },
                mas: vec![],
            },
            Comando::EncargarCaravana { caravana: 4, destino: 6, modo: Modo::Ruta, salir_en: None, en_origen: Parada::default(), en_destino: Parada::default(), mas: vec![(8, Parada { recoger: vec![LineaRecoger { recurso: Recurso::Queso, cantidad: 2_000, precio_max: None }], ..Parada::default() })] },
            Comando::CambiarEncargo { caravana: 4, destino: 7, salir_en: None, en_origen: Parada { dejar: vec![LineaDejar { recurso: Recurso::Piedra, tope: None, precio_min: None }], ..Parada::default() }, en_destino: Parada::default(), mas: vec![(9, Parada::default())] },
            Comando::CancelarEncargo { caravana: 4 },
            Comando::DetenerEncargo { caravana: 4 },
            Comando::TomarOrdenADistancia { asentamiento: 3, orden: 9, cantidad: 40_000 },
            Comando::AdoptarTecnologia { heroe: 2, faccion: 1, tecnologia: 2 },
            Comando::ComprarTecnologiaAeda { heroe: 2, asentamiento: 5, tecnologia: 2 },
            Comando::EmpezarEpica { heroe: 2, asentamiento: 3, aeda: 4, tecnologia: 5 },
            Comando::AbandonarEpica { heroe: 2, asentamiento: 3, aeda: 4 },
            Comando::ContratarMercenario { heroe: 2, mercenario: 8, trabajo: Trabajo::Temporal, plazo: Some(3), residencia: None, pagar_con: None },
            Comando::ContratarMercenario { heroe: 2, mercenario: 8, trabajo: Trabajo::Permanente, plazo: None, residencia: Some(5), pagar_con: None },
            Comando::ContratarMercenario { heroe: 2, mercenario: 8, trabajo: Trabajo::Temporal, plazo: Some(1), residencia: None, pagar_con: Some(PagarCon::AlmacenPersonal) },
            Comando::ContratarMercenario { heroe: 2, mercenario: 8, trabajo: Trabajo::Permanente, plazo: None, residencia: Some(5), pagar_con: Some(PagarCon::Carro) },
            Comando::ProrrogarContrato { heroe: 2, mercenario: 8, plazo: 7, pagar_con: None },
            Comando::ProrrogarContrato { heroe: 2, mercenario: 8, plazo: 3, pagar_con: Some(PagarCon::AlmacenPersonal) },
            Comando::ContratarMercenario { heroe: 2, mercenario: 8, trabajo: Trabajo::Temporal, plazo: Some(1), residencia: None, pagar_con: Some(PagarCon::Monedas) },
            Comando::ContratarMercenario { heroe: 2, mercenario: 8, trabajo: Trabajo::Temporal, plazo: Some(1), residencia: None, pagar_con: Some(PagarCon::AlmacenPlaza) },
            Comando::ContratarMercenario { heroe: 2, mercenario: 8, trabajo: Trabajo::Temporal, plazo: Some(1), residencia: None, pagar_con: Some(PagarCon::FondoPlaza) },
            Comando::ContratarMercenario { heroe: 2, mercenario: 8, trabajo: Trabajo::Temporal, plazo: Some(7), residencia: None, pagar_con: Some(PagarCon::Vale) },
            Comando::ProrrogarContrato { heroe: 2, mercenario: 8, plazo: 1, pagar_con: Some(PagarCon::Monedas) },
            Comando::OrdenarMercenario { heroe: 2, mercenarios: vec![8, 9], tipo: TipoOrden::Atacar, objetivo: ObjetivoMercenario::Bandidos(7) },
            Comando::TerminarOrdenMercenario { heroe: 2, mercenarios: vec![8, 9] },
            Comando::OrdenarMercenario { heroe: 2, mercenarios: vec![8], tipo: TipoOrden::Unirse, objetivo: ObjetivoMercenario::Convocatoria(12) },
            Comando::MudarMercenario { heroe: 2, mercenario: 8, plaza: 6 },
            Comando::PriorizarSequito { heroe: 2, mercenarios: vec![9, 8] },
            Comando::DespedirMercenario { heroe: 2, mercenario: 8 },
            Comando::ValorarMercenario { heroe: 2, mercenario: 8, buena: false },
            Comando::ElegirPremioDeTropa { heroe: 2, mercenario: 8, tropa: Tropa::Arqueros },
            Comando::ProponerCesion { heroe: 2, mercenario: 8, a: 5 },
            Comando::ResponderCesion { heroe: 5, mercenario: 8, acepta: true },
            Comando::ResponderCesion { heroe: 5, mercenario: 8, acepta: false },
            Comando::AcabarCesion { heroe: 2, mercenario: 8 },
            Comando::Juramentar { heroe: 2, mercenario: 8, pagar_con: None },
            Comando::Juramentar { heroe: 2, mercenario: 8, pagar_con: Some(PagarCon::Monedas) },
            Comando::ReponerMercenario { heroe: 2, mercenario: 8, escuadra: None },
            Comando::ReponerMercenario { heroe: 2, mercenario: 8, escuadra: Some(21) },
            Comando::ConfigurarRenovacion { heroe: 2, mercenario: 8, plazo: Some(3) },
            Comando::ConfigurarRenovacion { heroe: 2, mercenario: 8, plazo: None },
            Comando::EquiparAMercenario { heroe: 2, mercenario: 8, casilla: 5 },
            Comando::EquiparAMercenario { heroe: 2, mercenario: 8, casilla: 0 },
            Comando::FijarLoadoutDeMercenario { heroe: 2, mercenario: 8, escuadras: vec![21, 20] },
            Comando::SoltarEquipoDeMercenario { heroe: 2, mercenario: 8, hueco: Hueco::Botas },
            Comando::SoltarLoadoutDeMercenario { heroe: 2, mercenario: 8 },
            Comando::RecogerDeLaConsigna { heroe: 2, casilla: 4 },
            Comando::AnadirAlEjercito { heroe: 2, mercenario: 8 },
            Comando::QuitarDelEjercito { heroe: 2, mercenario: 8 },
            Comando::ElegirPiezaDeMercenario { heroe: 2, mercenario: 8, hueco: Hueco::Torso },
            Comando::RepartirPuntosDeMercenario { heroe: 2, mercenario: 8, fuerza: 3, destreza: 0, armadura: 1, vitalidad: 2 },
            Comando::InvitarAGrupo { heroe: 2, nombre: "Beto".into() },
            Comando::ResponderInvitacionGrupo { heroe: 2, grupo: 9, si: true },
            Comando::PedirEntrarEnGrupo { heroe: 2, nombre: "Beto".into() },
            Comando::ResponderSolicitudGrupo { heroe: 2, solicitante: 5, si: false },
            Comando::SalirDelGrupo { heroe: 2 },
            Comando::ExpulsarDelGrupo { heroe: 2, miembro: 5 },
            Comando::PasarMandoDelGrupo { heroe: 2, miembro: 5 },
            Comando::Atacar { heroe: 2, objetivo: ObjetivoAtaque::Ejercito(9), declara_guerra: false },
            Comando::Atacar { heroe: 2, objetivo: ObjetivoAtaque::Caravana(4), declara_guerra: true },
            Comando::Atacar { heroe: 2, objetivo: ObjetivoAtaque::Campamento(1), declara_guerra: false },
            Comando::Atacar { heroe: 2, objetivo: ObjetivoAtaque::Asentamiento(5), declara_guerra: true },
            Comando::Atacar { heroe: 2, objetivo: ObjetivoAtaque::Pueblo(6), declara_guerra: false },
            Comando::Atacar { heroe: 2, objetivo: ObjetivoAtaque::Avanzada(7), declara_guerra: false },
            Comando::ColocarBandidos { posicion: Punto::new(-5, 9_000), nivel: 3 },
            Comando::DarEscuadra { heroe: 4, tropa: Tropa::Arqueros, cantidad: 12 },
            Comando::FijarControlador { heroe: 4, controlador: Controlador::Humano },
            Comando::UnirseABatalla { heroe: 4, batalla: 77, lado: None, escuadras: vec![] },
            Comando::UnirseABatalla { heroe: 4, batalla: 77, lado: Some(Lado::Atacante), escuadras: vec![] },
            Comando::UnirseABatalla { heroe: 4, batalla: 77, lado: Some(Lado::Defensor), escuadras: vec![] },
            Comando::UnirseABatalla { heroe: 4, batalla: 77, lado: None, escuadras: vec![8, 9] },
            Comando::CancelarBatalla { heroe: 4, batalla: 77 },
            Comando::BajarseDeBatalla { heroe: 4, batalla: 77 },
            Comando::ElegirEscuadrasDeBatalla { heroe: 4, batalla: 77, escuadras: vec![8, 9] },
            Comando::DarMonedas { heroe: 4, cantidad: 250 },
            Comando::DarFondoMonedas { asentamiento: 3, cantidad: 900 },
            Comando::ColocarAeda { asentamiento: 3, residente: false },
            Comando::ColocarAeda { asentamiento: 3, residente: true },
            Comando::RegistrarAsignacion {
                batalla: 77,
                asignacion: Asignacion { intento: "a1".into(), servidor: "srv".into(), revision: 2, instancia: Instancia { host: "10.0.0.1".into(), puerto: 7777, protocolo: "udp".into() }, tokens: vec![Token { heroe: 4, token: "t".into(), expira_en: 99 }] },
            },
            Comando::ConfirmarInicio { batalla: 77, intento: "a1".into(), revision: 2 },
            Comando::RegistrarTokens { batalla: 77, intento: "a1".into(), tokens: vec![Token { heroe: 5, token: "u".into(), expira_en: 100 }] },
            Comando::RegistrarSalida {
                batalla: 77,
                salida: SalidaBatalla { intento: "a1".into(), revision: 2, heroe: 4, motivo: MotivoSalida::Eliminado, derrotado: true, escuadras: vec![EscuadraDeSalida { escuadra: 8, supervivientes: 3, muertos: 7 }] },
            },
            Comando::AplicarResultado {
                batalla: 77,
                resultado: ResultadoDeBatalla {
                    resultado_id: "r1".into(),
                    revision: 2,
                    intento: "a1".into(),
                    inicio: 10,
                    fin: 90,
                    ganador: Lado::Defensor,
                    razon: Razon::TiempoAgotado,
                    objetivos: vec![("bandera".into(), None), ("torre".into(), Some(Lado::Atacante))],
                    por_escuadra: vec![ResultadoEscuadra { escuadra: 8, desplegados: 10, supervivientes_al_cierre: 3, muertos: 7 }],
                    por_heroe: vec![
                        ResultadoHeroe { heroe: 4, participo: true, sobrevivio_al_cierre: false, derrotado: Some(true) },
                        ResultadoHeroe { heroe: 5, participo: true, sobrevivio_al_cierre: true, derrotado: None },
                        ResultadoHeroe { heroe: 6, participo: false, sobrevivio_al_cierre: true, derrotado: Some(false) },
                    ],
                    version_servidor: "v1".into(),
                    carros_perdidos: vec!["0".into(), "2".into()],
                    empate: false,
                },
            },
        ];
        for c in comandos {
            let p = Peticion { actor: "ana".into(), admin: false, peticion_id: "z".into(), version_esperada: Some(3), comando: c };
            assert_eq!(Peticion::decodificar(&p.codificar()).unwrap(), p);
        }
        // Una tropa fuera del catálogo, una forma de pago o un controlador desconocidos no se decodifican.
        let mut b = Peticion::nueva("a", "i", Comando::ReclutarTropa { asentamiento: 1, heroe: 1, tropa: Tropa::Arqueros }).codificar();
        *b.last_mut().unwrap() = 200;
        assert!(Peticion::decodificar(&b).is_err());
        let mut b = Peticion::nueva("a", "i", Comando::ReclutarEnCampamento { heroe: 1, tropa: Tropa::Arqueros, pagar_con: PagarCon::Carro }).codificar();
        *b.last_mut().unwrap() = 7;
        assert!(Peticion::decodificar(&b).is_err());
        let mut b = Peticion::nueva("a", "i", Comando::CrearHeroe { cuenta: "a".into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: String::new(), aspecto: Default::default() }).codificar();
        let n = b.len();
        b[n - 5] = 7; // el controlador, justo antes de la clase vacía (su largo, en 4 bytes)
        assert!(Peticion::decodificar(&b).is_err());
        // Un lado de batalla desconocido tampoco.
        let mut b = Peticion::nueva("a", "i", Comando::UnirseABatalla { heroe: 1, batalla: 1, lado: None, escuadras: vec![] }).codificar();
        *b.last_mut().unwrap() = 9;
        assert!(Peticion::decodificar(&b).is_err());
        // Un objetivo de ataque desconocido tampoco.
        let mut b = Peticion::nueva("a", "i", Comando::Atacar { heroe: 1, objetivo: ObjetivoAtaque::Pueblo(3), declara_guerra: false }).codificar();
        let n = b.len();
        b[n - 10] = 9;
        assert!(Peticion::decodificar(&b).is_err());
        // El candado mira también las paradas extra de un encargo (hallazgo 51).
        let encargo = Comando::EncargarCaravana { caravana: 4, destino: 6, modo: Modo::Ruta, salir_en: None, en_origen: Parada::default(), en_destino: Parada::default(), mas: vec![(8, Parada::default())] };
        assert_eq!(encargo.implicados().asentamientos, vec![6, 8]);
    }
}

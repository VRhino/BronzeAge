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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccionReloj {
    Pausar,
    Reanudar,
    FijarFactor(u32),
    AvanzarHasta(Instante),
}

pub const NOMBRE_HEROE_MAX: usize = 24;

pub const PETICION_ID_MAX: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Comando {
    CrearEjercito { cuenta: String, faccion: u32, posicion: Punto, velocidad: Mil, viveres: Mil },
    MarcharA { ejercito: u64, destino: Punto },
    Estacionar { ejercito: u64 },
    MarchaForzada { ejercito: u64, activa: bool },
    Reloj(AccionReloj),
    FijarNivelFaccion { faccion: u32, nivel: u32 },
    DarCaravanaFundacion { ejercito: u64 },
    Fundar { ejercito: u64 },
    ResponderMudanzaAlFundar { heroe: u64, mudarse: bool },
    CancelarFundacionPendiente { heroe: u64 },
    FijarNivelAsentamiento { asentamiento: u64, nivel: u32 },
    AgrandarZona { asentamiento: u64 },
    ReclamarParcela { asentamiento: u64 },
    SoltarParcela { asentamiento: u64, parcela: u32 },
    AnadirEdificio { asentamiento: u64, tipo: Tipo },
    QuitarDeCola { asentamiento: u64, edificio: u32 },
    CancelarConstruccion { asentamiento: u64, edificio: u32 },
    MoverEnCola { asentamiento: u64, edificio: u32, arriba: bool },
    MejorarEdificio { asentamiento: u64, edificio: u32 },
    AsignarBuey { asentamiento: u64, edificio: u32 },
    ElegirReceta { asentamiento: u64, edificio: u32, insumo: Recurso },
    AlternarAutoConstruccion { asentamiento: u64, pausada: bool },
    AlternarReceta { asentamiento: u64, recurso: Recurso, pausada: bool },
    PausarConsumo { asentamiento: u64, recurso: Recurso, pausado: bool },
    ElegirPoliticaAlimentaria { asentamiento: u64, politica: PoliticaAlimentaria },
    CelebrarFiesta { asentamiento: u64, fiesta: Fiesta },
    CalibrarReserva { asentamiento: u64, recurso: Recurso, valor: Mil },
    SolicitarAscenso { asentamiento: u64 },
    ActivarPolitica { asentamiento: u64, politica: String, cargo: Cargo },
    ProponerTrueque { a: u64, b: u64, lineas_a: Vec<(Recurso, Mil)>, lineas_b: Vec<(Recurso, Mil)> },
    AceptarTrueque { acuerdo: u64 },
    RechazarTrueque { acuerdo: u64 },
    RetirarTrueque { acuerdo: u64 },
    RecuperarEstructura { heroe: u64, objetivo: ObjetivoAtaque },
    ColocarOrdenMercado { asentamiento: u64, venta: bool, recurso: Recurso, cantidad: Mil, precio: Option<i64> },
    CancelarOrdenMercado { orden: u64 },
    ComerciarEnPlaza { ejercito: u64, orden: u64, cantidad: Mil },
    CrearCaravana { asentamiento: u64 },
    AnadirCarro { caravana: u64, tipo: TipoCarro },
    AnadirAnimal { caravana: u64, carro: u32, animal: Animal },
    MoverCarro { de: u64, a: u64, carro: u32 },
    QuitarCarro { caravana: u64, carro: u32 },
    AsignarCarroLibre { caravana: u64, carro: u32 },
    DestruirCarroLibre { asentamiento: u64, carro: u32 },
    DisolverCaravana { caravana: u64 },
    LlevarCaravanaAlTaller { caravana: u64 },
    TerminarCaravana { caravana: u64 },
    ReservarCaravana { caravana: u64, reservada: bool },
    RenombrarCaravana { caravana: u64, nombre: String },
    PrepararCaravana { caravana: u64, destino: u64, carga: Vec<(Recurso, Mil)>, salir_en: Option<Instante>, escolta: Option<(u64, Vec<u64>)> },
    CancelarCaravana { caravana: u64 },
    MoverCargaAparcada { caravana: u64, recurso: Recurso, cantidad: Mil, cargar: bool },
    EnviarCaravanaAlOrigen { caravana: u64 },
    EntregarDeCaravana { ejercito: u64, caravana: u64, acuerdo: u64 },
    DarRecursos { asentamiento: u64, recurso: Recurso, cantidad: Mil },
    DarSuministro { ejercito: u64, recurso: Recurso, cantidad: Mil },
    AdjuntarCaravana { caravana: u64, ejercito: u64 },
    ComprarEnCampamento { heroe: u64, campamento: u32, recurso: Recurso, cantidad: Mil, pagar_con: Option<PagarCon> },
    RepostarEnCampamento { heroe: u64, campamento: u32 },
    FijarResidencia { heroe: u64, residencia: Option<Residencia> },
    DarAlmacenPersonal { heroe: u64, recurso: Recurso, cantidad: Mil },
    MarcarPueblo { asentamiento: u64, nodo: u32 },
    EntregarMateriales { ejercito: u64, pueblo: u64 },
    DestruirPueblo { pueblo: u64 },
    CancelarObraDePueblo { pueblo: u64 },
    ReponerCarro { pueblo: u64 },
    MejorarCarro { pueblo: u64 },
    MarcarAldea { asentamiento: u64, punto: Punto, cultivo: Cultivo },
    MejorarAldea { pueblo: u64 },
    CrearHeroe { cuenta: String, campamento: u32, controlador: Controlador, nombre: Option<String>, clase: String, aspecto: Aspecto },
    ReclutarTropa { asentamiento: u64, heroe: u64, tropa: Tropa },
    ReponerCedida { heroe: u64, escuadra: u64 },
    ReclutarEnCampamento { heroe: u64, tropa: Tropa, pagar_con: PagarCon },
    GuardarLoadout { heroe: u64, loadout: Option<u64>, nombre: String, escuadras: Vec<u64>, activo: Option<bool> },
    BorrarLoadout { heroe: u64, loadout: u64 },
    RepartirPuntos { heroe: u64, fuerza: i64, destreza: i64, armadura: i64, vitalidad: i64 },
    OrdenarEscuadras { heroe: u64, escuadras: Vec<u64> },
    ElegirFormacion { heroe: u64, escuadra: u64, formacion: String },
    EquiparObjeto { heroe: u64, casilla: u32 },
    DesequiparObjeto { heroe: u64, hueco: Hueco },
    GuardarObjeto { heroe: u64, casilla: u32, cantidad: u32 },
    SacarObjeto { heroe: u64, casilla: u32, cantidad: u32 },
    ComprarObjeto { heroe: u64, objeto: String },
    VenderObjeto { heroe: u64, casilla: u32, cantidad: u32 },
    ForjarObjeto { heroe: u64, objeto: String },
    UsarObjeto { heroe: u64, casilla: u32, escuadra: Option<u64> },
    ConfigurarForja { asentamiento: u64, grupo: politica::Grupo, abierta: bool, recargo_pct: u32 },
    AsignarGuarnicion { heroe: u64, escuadra: u64 },
    RetirarGuarnicion { heroe: u64, escuadra: u64 },
    PasarAViveres { heroe: u64, cantidad: Mil },
    AsignarEscolta { caravana: u64, heroe: u64, escuadras: Vec<u64> },
    QuitarEscolta { caravana: u64, heroe: u64, escuadras: Option<Vec<u64>> },
    AnadirMercenarioACaravana { heroe: u64, caravana: u64, mercenario: u64 },
    QuitarMercenarioDeCaravana { heroe: u64, caravana: u64, mercenario: u64 },
    EntrarEnCaravana { heroe: u64, caravana: u64 },
    Desconectarse { heroe: u64 },
    Conectarse { heroe: u64 },
    CerrarSesion { heroe: u64 },
    FijarTecnologias { faccion: u32, tecnologias: Vec<String> },
    FijarFaccionDeHeroe { heroe: u64, faccion: Option<u32> },
    ColocarHeroe { heroe: u64, ubicacion: Ubicacion },
    HerirHeroe { heroe: u64 },
    SalirAlMundo { asentamiento: u64, heroe: u64, escuadras: Vec<u64>, carga: Vec<(Recurso, Mil)> },
    MovilizarEjercito { asentamiento: u64, heroe: u64, escuadras: Vec<u64>, carga: Vec<(Recurso, Mil)>, politica: Politica, caravana_fundacion: Option<u64> },
    SalirDelCampamento { campamento: u32, heroe: u64, escuadras: Vec<u64>, carga: Vec<(Recurso, Mil)>, politica: Politica, caravana_fundacion: Option<u64> },
    EntrarEnAsentamiento { asentamiento: u64, heroe: u64 },
    SalirDeAsentamiento { asentamiento: u64, heroe: u64 },
    Guarnecer { asentamiento: u64, heroe: u64 },
    EntrarEnCampamento { campamento: u32, heroe: u64 },
    UnirseAEjercito { asentamiento: u64, heroe: u64, ejercito: u64, escuadras: Vec<u64>, carga: Vec<(Recurso, Mil)> },
    UnirseEnCampo { heroe: u64, ejercito: u64 },
    ResponderPeticionDeUnion { heroe: u64, ejercito: u64, solicitante: u64, aceptar: bool },
    SepararseDelEjercito { heroe: u64 },
    CederLiderazgo { heroe: u64, sucesor: u64 },
    OrganizarEjercito { heroe: u64, politica: Politica },
    CancelarFormacion { heroe: u64 },
    Repostar { heroe: u64, asentamiento: u64 },
    ConvocarEjercito { heroe: u64, escuadras: Vec<u64>, carga: Vec<(Recurso, Mil)>, politica: Politica },
    UnirseAConvocatoria { heroe: u64, convocatoria: u64, escuadras: Vec<u64>, carga: Vec<(Recurso, Mil)> },
    ResponderPeticionDeConvocatoria { heroe: u64, convocatoria: u64, solicitante: u64, aceptar: bool },
    CambiarSeleccionDeConvocatoria { heroe: u64, escuadras: Vec<u64>, carga: Vec<(Recurso, Mil)> },
    SepararseDeConvocatoria { heroe: u64 },
    CancelarConvocatoria { heroe: u64 },
    PartirConvocatoria { heroe: u64, caravana_fundacion: Option<u64> },
    Perseguir { heroe: u64, objetivo: Objetivo },
    DejarDePerseguir { heroe: u64 },
    Inspeccionar { heroe: u64, objetivo: Objetivo },
    FijarRelacion { a: u32, b: u32, relacion: Option<Relacion> },
    Atacar { heroe: u64, objetivo: ObjetivoAtaque, declara_guerra: bool },
    ColocarBandidos { posicion: Punto, nivel: u8 },
    DarEscuadra { heroe: u64, tropa: Tropa, cantidad: i64 },
    DarMonedas { heroe: u64, cantidad: i64 },
    DarFondoMonedas { asentamiento: u64, cantidad: i64 },
    ColocarAeda { asentamiento: u64, residente: bool },
    FijarControlador { heroe: u64, controlador: Controlador },
    UnirseABatalla { heroe: u64, batalla: u64, lado: Option<Lado>, escuadras: Vec<u64> },
    CancelarBatalla { heroe: u64, batalla: u64 },
    BajarseDeBatalla { heroe: u64, batalla: u64 },
    ElegirEscuadrasDeBatalla { heroe: u64, batalla: u64, escuadras: Vec<u64> },
    RegistrarAsignacion { batalla: u64, asignacion: Asignacion },
    ConfirmarInicio { batalla: u64, intento: String, revision: u32 },
    RegistrarTokens { batalla: u64, intento: String, tokens: Vec<Token> },
    RegistrarSalida { batalla: u64, salida: SalidaBatalla },
    AplicarResultado { batalla: u64, resultado: ResultadoDeBatalla },
    ColocarAvanzada { asentamiento: u64, heroe: u64, posicion: Punto },
    EntregarMaterialesAAvanzada { ejercito: u64, avanzada: u64 },
    MejorarAvanzada { heroe: u64, avanzada: u64 },
    RepararAvanzada { heroe: u64, avanzada: u64 },
    DestruirAvanzada { heroe: u64, avanzada: u64 },
    ElegirTropaDeAvanzada { heroe: u64, avanzada: u64, tropa: Tropa },
    GuarnecerAvanzada { heroe: u64, avanzada: u64, escuadras: Vec<u64> },
    RetirarDeAvanzada { heroe: u64, avanzada: u64, escuadras: Vec<u64> },
    RepostarEnAvanzada { heroe: u64, avanzada: u64 },
    DepositarEnAvanzada { ejercito: u64, avanzada: u64, recurso: Recurso, cantidad: Mil },
    CancelarObraDeAvanzada { heroe: u64, avanzada: u64 },
    VaciarCarro { heroe: u64 },
    Desechar { heroe: u64, caravana: Option<u64>, recurso: Recurso, cantidad: Option<Mil> },
    VolverABase { heroe: u64 },
    PedirAmistad { heroe: u64, nombre: String },
    ResponderAmistad { heroe: u64, de: u64, si: bool },
    QuitarAmistad { heroe: u64, otro: u64 },
    Bloquear { heroe: u64, nombre: String },
    Desbloquear { heroe: u64, otro: u64 },
    EntrarEnPueblo { pueblo: u64, heroe: u64 },
    SalirDePueblo { pueblo: u64, heroe: u64 },
    EntrarEnAvanzada { avanzada: u64, heroe: u64 },
    SalirDeAvanzada { avanzada: u64, heroe: u64 },
    ComprometerRecinto { asentamiento: u64, cargo: Cargo, nivel: u8 },
    MejorarRecinto { asentamiento: u64, cargo: Cargo, recinto: u32 },
    AbandonarRecinto { asentamiento: u64, recinto: u32 },
    ComprarMirada { heroe: u64, origen: OrigenIntel, centro: Punto },
    ComprarInformePlaza { heroe: u64, origen: OrigenIntel, asentamiento: u64 },
    ComprarInformeRegion { heroe: u64, asentamiento: u64, tipo: TipoInformeRegion },
    ComprarRumor { heroe: u64, origen: OrigenIntel, tipo: TipoRumor },
    GuardarEnAlmacenPersonal { heroe: u64, recurso: Recurso, cantidad: Mil },
    SacarDelAlmacenPersonal { heroe: u64, recurso: Recurso, cantidad: Mil },
    CargarCaravana { ejercito: u64, caravana: u64, asentamiento: u64, recurso: Recurso, cantidad: Mil },
    ReclamarCaravana { heroe: u64, caravana: u64, politica: Politica },
    SoltarCaravana { ejercito: u64, caravana: u64, heroe: u64 },
    LlamarCaravanaACasa { heroe: u64, caravana: u64 },
    ResponderLlamadaDeCaravana { heroe: u64, caravana: u64, entregar: bool },
    CrearFaccion { heroe: u64, nombre: String, sigilo: Option<Sigilo> },
    SolicitarIngreso { heroe: u64, faccion: u32 },
    CancelarSolicitud { heroe: u64, faccion: u32 },
    ResponderSolicitud { heroe: u64, faccion: u32, solicitante: u64, aceptar: bool },
    DejarFaccion { heroe: u64 },
    AsignarRey { heroe: u64, faccion: u32, designado: u64 },
    AsignarEmbajador { heroe: u64, faccion: u32, designado: u64 },
    CambiarResidencia { heroe: u64, asentamiento: u64 },
    ResidirEnCampamento { heroe: u64, campamento: u32 },
    DejarResidencia { heroe: u64 },
    DesignarCapital { heroe: u64, faccion: u32, asentamiento: u64 },
    RenombrarAsentamiento { heroe: u64, asentamiento: u64, nombre: String },
    RenombrarPueblo { heroe: u64, pueblo: u64, nombre: String },
    ProponerRelacion { heroe: u64, a: u32, b: u32, vasallaje: bool, tributo: Option<(Recurso, Mil)> },
    ResponderRelacion { heroe: u64, propuesta: u64, aceptar: bool },
    RetirarRelacion { heroe: u64, propuesta: u64 },
    DeclararGuerra { heroe: u64, a: u32, b: u32 },
    ProponerPaz { heroe: u64, relacion: u64, faccion: u32 },
    RomperRelacion { heroe: u64, relacion: u64, iniciador: u32 },
    ProponerAcuerdoComercial { heroe: u64, a: u32, b: u32 },
    RomperAcuerdoComercial { heroe: u64, a: u32, b: u32 },
    RebelionVasallo { heroe: u64, relacion: u64 },
    AdmitirOtrasFacciones { heroe: u64, faccion: u32, admitir: bool },
    AlternarReabastecerAliados { asentamiento: u64, permitido: bool },
    AportarARefundacion { heroe: u64, recurso: Recurso, cantidad: Mil, lado: LadoDelFondo },
    RetirarDeRefundacion { heroe: u64, recurso: Recurso, cantidad: Mil, lado: LadoDelFondo },
    ComprarCaravanaDeRefundacion { heroe: u64 },
    LanzarCaravanaFundacion { heroe: u64, asentamiento: u64 },
    DesarmarCaravanaFundacion { heroe: u64, caravana: u64 },
    AsignarCargoLocal { heroe: u64, asentamiento: u64, cargo: Cargo, designado: u64 },
    FijarPuerta { heroe: u64, asentamiento: u64, cerrada_a: Grupos },
    VetarJugador { heroe: u64, asentamiento: u64, vetado: u64, vetar: bool },
    ProponerAnexion { heroe: u64, absorbente: u32, absorbida: u32 },
    ResponderAnexion { heroe: u64, propuesta: u64, aceptar: bool },
    RetirarAnexion { heroe: u64, propuesta: u64 },
    ProponerFusion { heroe: u64, a: u32, b: u32, nombre: String, rey: u64 },
    ResponderFusion { heroe: u64, propuesta: u64, aceptar: bool },
    RetirarFusion { heroe: u64, propuesta: u64 },
    AbrirAlijo { heroe: u64, alijo: u32 },
    ReclamarRecompensa { heroe: u64, dueno: crate::misiones::Dueno, mision: String },
    AceptarMision { heroe: u64, dueno: crate::misiones::Dueno, mision: String },
    ElegirTablon { heroe: u64, dueno: crate::misiones::Dueno, diarias: Vec<String>, semanales: Vec<String> },
    FijarCatalogoMisiones { catalogo: String },
    FijarMisionesUnicas { catalogo: String },
    GuarnecerPueblo { heroe: u64, pueblo: u64, escuadras: Vec<u64> },
    RetirarDePueblo { heroe: u64, pueblo: u64, escuadras: Vec<u64> },
    CargarDePueblo { heroe: u64, pueblo: u64, recurso: Recurso, cantidad: Mil },
    DejarEnPueblo { heroe: u64, pueblo: u64, recurso: Recurso, cantidad: Mil },
    CargarDePlaza { heroe: u64, asentamiento: u64, recurso: Recurso, cantidad: Mil },
    DejarEnPlaza { heroe: u64, asentamiento: u64, recurso: Recurso, cantidad: Mil },
    CerrarAlmacenACiudadanos { asentamiento: u64, cerrado: bool },
    CerrarReclutamientoACiudadanos { asentamiento: u64, cerrado: bool },
    EncargarCaravana { caravana: u64, destino: u64, modo: Modo, salir_en: Option<Instante>, en_origen: Parada, en_destino: Parada, mas: Vec<(u64, Parada)> },
    TomarOrdenADistancia { asentamiento: u64, orden: u64, cantidad: Mil },
    CambiarEncargo { caravana: u64, destino: u64, salir_en: Option<Instante>, en_origen: Parada, en_destino: Parada, mas: Vec<(u64, Parada)> },
    CancelarEncargo { caravana: u64 },
    DetenerEncargo { caravana: u64 },
    AdoptarTecnologia { heroe: u64, faccion: u32, tecnologia: u8 },
    ComprarTecnologiaAeda { heroe: u64, asentamiento: u64, tecnologia: u8 },
    EmpezarEpica { heroe: u64, asentamiento: u64, aeda: u32, tecnologia: u8 },
    AbandonarEpica { heroe: u64, asentamiento: u64, aeda: u32 },
    ContratarMercenario { heroe: u64, mercenario: u64, trabajo: Trabajo, plazo: Option<u8>, residencia: Option<u64>, pagar_con: Option<PagarCon> },
    ProrrogarContrato { heroe: u64, mercenario: u64, plazo: u8, pagar_con: Option<PagarCon> },
    OrdenarMercenario { heroe: u64, mercenarios: Vec<u64>, tipo: TipoOrden, objetivo: ObjetivoMercenario },
    TerminarOrdenMercenario { heroe: u64, mercenarios: Vec<u64> },
    MudarMercenario { heroe: u64, mercenario: u64, plaza: u64 },
    PriorizarSequito { heroe: u64, mercenarios: Vec<u64> },
    DespedirMercenario { heroe: u64, mercenario: u64 },
    ValorarMercenario { heroe: u64, mercenario: u64, buena: bool },
    ElegirPremioDeTropa { heroe: u64, mercenario: u64, tropa: Tropa },
    ProponerCesion { heroe: u64, mercenario: u64, a: u64 },
    ResponderCesion { heroe: u64, mercenario: u64, acepta: bool },
    AcabarCesion { heroe: u64, mercenario: u64 },
    Juramentar { heroe: u64, mercenario: u64, pagar_con: Option<PagarCon> },
    ReponerMercenario { heroe: u64, mercenario: u64, escuadra: Option<u64> },
    ConfigurarRenovacion { heroe: u64, mercenario: u64, plazo: Option<u8> },
    EquiparAMercenario { heroe: u64, mercenario: u64, casilla: u32 },
    FijarLoadoutDeMercenario { heroe: u64, mercenario: u64, escuadras: Vec<u64> },
    SoltarEquipoDeMercenario { heroe: u64, mercenario: u64, hueco: Hueco },
    SoltarLoadoutDeMercenario { heroe: u64, mercenario: u64 },
    RecogerDeLaConsigna { heroe: u64, casilla: u32 },
    AnadirAlEjercito { heroe: u64, mercenario: u64 },
    QuitarDelEjercito { heroe: u64, mercenario: u64 },
    ElegirPiezaDeMercenario { heroe: u64, mercenario: u64, hueco: Hueco },
    RepartirPuntosDeMercenario { heroe: u64, mercenario: u64, fuerza: i64, destreza: i64, armadura: i64, vitalidad: i64 },
    InvitarAGrupo { heroe: u64, nombre: String },
    ResponderInvitacionGrupo { heroe: u64, grupo: u64, si: bool },
    PedirEntrarEnGrupo { heroe: u64, nombre: String },
    ResponderSolicitudGrupo { heroe: u64, solicitante: u64, si: bool },
    SalirDelGrupo { heroe: u64 },
    ExpulsarDelGrupo { heroe: u64, miembro: u64 },
    PasarMandoDelGrupo { heroe: u64, miembro: u64 },
}

pub const ACTOR_SERVIDOR_DE_BATALLA: &str = "batalla-servidor:";

#[derive(Default)]
pub(crate) struct Implicados {
    pub heroes: Vec<u64>,
    pub ejercitos: Vec<u64>,
    pub caravanas: Vec<u64>,
    pub asentamientos: Vec<u64>,
    pub pueblos: Vec<u64>,
    pub avanzadas: Vec<u64>,
    pub campamentos: Vec<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Autoriza {
    Administracion,
    ServidorDeBatalla,
    SuCuenta,
    CuentaDelHeroe,
    CuentaDelHeroeAunqueFuera,
    ReyDeLaFaccion,
    CiudadanoDeLaFaccion,
    GobernadorDeLaPlaza,
    AutoridadDiplomatica,
    Cargo(&'static [Cargo]),
    CargoDondeSea(&'static [Cargo]),
    CargoDeLaOrden,
    ResidenteDentro,
    OperaAparcada,
    AsignaCargoLocal,
    FijaPuerta,
    CompraIntel,
    CompraTecnologiaAeda,
    DirigeAedas,
    LiderDeLaColumna,
    ParticipanteDeLaColumna,
    ReclamaMision,
    AceptaMision,
    EligeTablon,
}

impl Autoriza {
    pub fn es_de_plaza(self) -> bool {
        matches!(self, Autoriza::Cargo(_) | Autoriza::CargoDeLaOrden | Autoriza::ResidenteDentro | Autoriza::OperaAparcada | Autoriza::FijaPuerta | Autoriza::AsignaCargoLocal | Autoriza::DirigeAedas)
    }
}

const GOBERNADOR: &[Cargo] = &[Cargo::Gobernador];
const TESORERO: &[Cargo] = &[Cargo::Tesorero];
const GOBERNADOR_O_MAESTRO: &[Cargo] = &[Cargo::Gobernador, Cargo::MaestroObras];
const GOBERNADOR_O_TESORERO: &[Cargo] = &[Cargo::Gobernador, Cargo::Tesorero];
const GOBERNADOR_TESORERO_O_MAESTRO_CARAVANAS: &[Cargo] = &[Cargo::Gobernador, Cargo::Tesorero, Cargo::MaestroCaravanas];
const GOBERNADOR_O_GENERAL: &[Cargo] = &[Cargo::Gobernador, Cargo::General];

impl Comando {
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

    pub(crate) fn es_salida_de_lugar(&self) -> bool {
        matches!(self, Comando::SalirDeAsentamiento { .. } | Comando::SalirDePueblo { .. } | Comando::SalirDeAvanzada { .. } | Comando::SalirAlMundo { .. })
    }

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
            Comando::AsignarCargoLocal { heroe, asentamiento, designado, .. } => {
                i.heroes.extend([*heroe, *designado]);
                i.asentamientos.push(*asentamiento);
            }
            Comando::FijarPuerta { heroe, asentamiento, .. } | Comando::VetarJugador { heroe, asentamiento, .. } => {
                i.heroes.push(*heroe);
                i.asentamientos.push(*asentamiento);
            }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PagarCon {
    AlmacenPersonal,
    Carro,
    Monedas,
    AlmacenPlaza,
    FondoPlaza,
    Vale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LadoDelFondo {
    Almacen,
    Carro,
}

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
    pub actor: String,
    pub admin: bool,
    pub peticion_id: String,
    pub version_esperada: Option<u64>,
    pub comando: Comando,
}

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

impl Peticion {
    pub fn nueva(actor: &str, peticion_id: &str, comando: Comando) -> Self {
        Self { actor: actor.into(), admin: false, peticion_id: peticion_id.into(), version_esperada: None, comando }
    }
    pub fn de_admin(mut self) -> Self {
        self.admin = true;
        self
    }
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
                w.u8(if escolta.is_some() { 179 } else { 32 });
                w.u64(*caravana);
                w.u64(*destino);
                lineas(&mut w, carga);
                w.opt_i64(*salir_en);
                if let Some((heroe, escuadras)) = escolta {
                    w.u64(*heroe);
                    w.lista_u64(escuadras);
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
                w.lista_u64(escuadras);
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
                w.lista_u64(escuadras);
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
                w.lista_u64(escuadras);
            }
            Comando::QuitarEscolta { caravana, heroe, escuadras } => {
                w.u8(62);
                w.u64(*caravana);
                w.u64(*heroe);
                w.bool(escuadras.is_some());
                w.lista_u64(escuadras.as_deref().unwrap_or_default());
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
                w.lista_u64(escuadras);
                lineas(&mut w, carga);
            }
            Comando::MovilizarEjercito { asentamiento, heroe, escuadras, carga, politica, caravana_fundacion } => {
                w.u8(70);
                w.u64(*asentamiento);
                w.u64(*heroe);
                w.lista_u64(escuadras);
                lineas(&mut w, carga);
                w.u8(politica_a_u8(*politica));
                w.opt_u64(*caravana_fundacion);
            }
            Comando::SalirDelCampamento { campamento, heroe, escuadras, carga, politica, caravana_fundacion } => {
                w.u8(71);
                w.u32(*campamento);
                w.u64(*heroe);
                w.lista_u64(escuadras);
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
                w.lista_u64(escuadras);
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
                w.lista_u64(escuadras);
                lineas(&mut w, carga);
                w.u8(politica_a_u8(*politica));
            }
            Comando::UnirseAConvocatoria { heroe, convocatoria, escuadras, carga } => {
                w.u8(85);
                w.u64(*heroe);
                w.u64(*convocatoria);
                w.lista_u64(escuadras);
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
                w.lista_u64(escuadras);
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
                w.u8(if escuadras.is_empty() { 99 } else { 231 });
                w.u64(*heroe);
                w.u64(*batalla);
                w.u8(match lado {
                    None => 0,
                    Some(Lado::Atacante) => 1,
                    Some(Lado::Defensor) => 2,
                });
                if !escuadras.is_empty() {
                    w.lista_u64(escuadras);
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
                w.lista_u64(escuadras);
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
                w.lista_u64(escuadras);
            }
            Comando::RetirarDeAvanzada { heroe, avanzada, escuadras } => {
                w.u8(113);
                w.u64(*heroe);
                w.u64(*avanzada);
                w.lista_u64(escuadras);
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
                w.lista_u64(escuadras);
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
                w.lista_u64(mercenarios);
                w.u8(codec_contratos::tipo_orden_a_u8(*tipo));
                codec_contratos::objetivo_escribir(&mut w, objetivo);
            }
            Comando::TerminarOrdenMercenario { heroe, mercenarios } => {
                w.u8(EXTENDIDO);
                w.u8(60);
                w.u64(*heroe);
                w.lista_u64(mercenarios);
            }
            Comando::PriorizarSequito { heroe, mercenarios } => {
                w.u8(239);
                w.u64(*heroe);
                w.lista_u64(mercenarios);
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
                w.lista_u64(escuadras);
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
                escuadras: r.lista_u64()?,
                activo: match r.u8()? {
                    0 => Some(false),
                    1 => Some(true),
                    2 => None,
                    _ => return Err(ErrorFormato("valor de «activo» desconocido")),
                },
            },
            55 => Comando::BorrarLoadout { heroe: r.u64()?, loadout: r.u64()? },
            56 => Comando::RepartirPuntos { heroe: r.u64()?, fuerza: r.i64()?, destreza: r.i64()?, armadura: r.i64()?, vitalidad: r.i64()? },
            57 => Comando::OrdenarEscuadras { heroe: r.u64()?, escuadras: r.lista_u64()? },
            58 => Comando::AsignarGuarnicion { heroe: r.u64()?, escuadra: r.u64()? },
            59 => Comando::RetirarGuarnicion { heroe: r.u64()?, escuadra: r.u64()? },
            60 => Comando::PasarAViveres { heroe: r.u64()?, cantidad: r.i64()? },
            61 => Comando::AsignarEscolta { caravana: r.u64()?, heroe: r.u64()?, escuadras: r.lista_u64()? },
            62 => {
                let (caravana, heroe, con_ids) = (r.u64()?, r.u64()?, r.bool()?);
                let ids = r.lista_u64()?;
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
            69 => Comando::SalirAlMundo { asentamiento: r.u64()?, heroe: r.u64()?, escuadras: r.lista_u64()?, carga: leer_lineas(&mut r)? },
            70 => Comando::MovilizarEjercito { asentamiento: r.u64()?, heroe: r.u64()?, escuadras: r.lista_u64()?, carga: leer_lineas(&mut r)?, politica: politica_de_u8(r.u8()?)?, caravana_fundacion: r.opt_u64()? },
            71 => Comando::SalirDelCampamento { campamento: r.u32()?, heroe: r.u64()?, escuadras: r.lista_u64()?, carga: leer_lineas(&mut r)?, politica: politica_de_u8(r.u8()?)?, caravana_fundacion: r.opt_u64()? },
            72 => Comando::EntrarEnAsentamiento { asentamiento: r.u64()?, heroe: r.u64()? },
            73 => Comando::SalirDeAsentamiento { asentamiento: r.u64()?, heroe: r.u64()? },
            74 => Comando::Guarnecer { asentamiento: r.u64()?, heroe: r.u64()? },
            75 => Comando::EntrarEnCampamento { campamento: r.u32()?, heroe: r.u64()? },
            76 => Comando::UnirseAEjercito { asentamiento: r.u64()?, heroe: r.u64()?, ejercito: r.u64()?, escuadras: r.lista_u64()?, carga: leer_lineas(&mut r)? },
            77 => Comando::UnirseEnCampo { heroe: r.u64()?, ejercito: r.u64()? },
            78 => Comando::ResponderPeticionDeUnion { heroe: r.u64()?, ejercito: r.u64()?, solicitante: r.u64()?, aceptar: r.bool()? },
            79 => Comando::SepararseDelEjercito { heroe: r.u64()? },
            80 => Comando::CederLiderazgo { heroe: r.u64()?, sucesor: r.u64()? },
            81 => Comando::OrganizarEjercito { heroe: r.u64()?, politica: politica_de_u8(r.u8()?)? },
            82 => Comando::CancelarFormacion { heroe: r.u64()? },
            83 => Comando::Repostar { heroe: r.u64()?, asentamiento: r.u64()? },
            84 => Comando::ConvocarEjercito { heroe: r.u64()?, escuadras: r.lista_u64()?, carga: leer_lineas(&mut r)?, politica: politica_de_u8(r.u8()?)? },
            85 => Comando::UnirseAConvocatoria { heroe: r.u64()?, convocatoria: r.u64()?, escuadras: r.lista_u64()?, carga: leer_lineas(&mut r)? },
            86 => Comando::ResponderPeticionDeConvocatoria { heroe: r.u64()?, convocatoria: r.u64()?, solicitante: r.u64()?, aceptar: r.bool()? },
            87 => Comando::CambiarSeleccionDeConvocatoria { heroe: r.u64()?, escuadras: r.lista_u64()?, carga: leer_lineas(&mut r)? },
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
                escuadras: if n == 231 { r.lista_u64()? } else { Vec::new() },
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
            112 => Comando::GuarnecerAvanzada { heroe: r.u64()?, avanzada: r.u64()?, escuadras: r.lista_u64()? },
            113 => Comando::RetirarDeAvanzada { heroe: r.u64()?, avanzada: r.u64()?, escuadras: r.lista_u64()? },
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
            239 => Comando::PriorizarSequito { heroe: r.u64()?, mercenarios: r.lista_u64()? },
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
            179 => Comando::PrepararCaravana { caravana: r.u64()?, destino: r.u64()?, carga: leer_lineas(&mut r)?, salir_en: r.opt_i64()?, escolta: Some((r.u64()?, r.lista_u64()?)) },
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
            188 => Comando::GuarnecerPueblo { heroe: r.u64()?, pueblo: r.u64()?, escuadras: r.lista_u64()? },
            189 => Comando::RetirarDePueblo { heroe: r.u64()?, pueblo: r.u64()?, escuadras: r.lista_u64()? },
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
            202 => Comando::OrdenarMercenario { heroe: r.u64()?, mercenarios: r.lista_u64()?, tipo: codec_contratos::tipo_orden_de_u8(r.u8()?)?, objetivo: codec_contratos::objetivo_leer(&mut r)? },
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
            251 => Comando::FijarLoadoutDeMercenario { heroe: r.u64()?, mercenario: r.u64()?, escuadras: r.lista_u64()? },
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
            236 => Comando::ElegirEscuadrasDeBatalla { heroe: r.u64()?, batalla: r.u64()?, escuadras: r.lista_u64()? },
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
                60 => Comando::TerminarOrdenMercenario { heroe: r.u64()?, mercenarios: r.lista_u64()? },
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

// Los códigos de un byte se acabaron: 206 abre un segundo byte y los ya escritos no se renumeran.
const EXTENDIDO: u8 = 206;

pub mod rechazos {
    pub const NO_AUTORIZADO: &str = "no_autorizado";
    pub const VERSION_OBSOLETA: &str = "version.obsoleta";
    pub const EJERCITO_DESCONOCIDO: &str = "ejercito.desconocido";
    pub const HEROE_DESCONOCIDO: &str = "heroe.desconocido";
    pub const RUTA_IMPOSIBLE: &str = "ruta.imposible";
    pub const ORDEN_NO_SOPORTADA: &str = "orden.no_soportada";
    pub const ORDEN_NO_DISPONIBLE: &str = "orden.no_disponible";
    pub const ORDEN_FORMA_INVALIDA: &str = "orden.forma_invalida";
    pub const PETICION_ID_LARGO: &str = "peticion_id.largo";
    pub const OBRA_DE_MAPA_DESCONOCIDA: &str = "obra_de_mapa.desconocida";
    pub const REPOSTAR_SIN_LUGAR: &str = "repostar.sin_lugar";
    pub const OBJETIVO_NO_SOPORTADO: &str = "objetivo.no_soportado";
    pub const RELOJ_INVALIDO: &str = "reloj.invalido";
    pub const SIN_MUNDO: &str = "mundo.no_cargado";
    pub const ASENTAMIENTO_DESCONOCIDO: &str = "asentamiento.desconocido";
    pub const SIN_CARAVANA: &str = "fundacion.sin_caravana";
    pub const FUNDACION_SIN_FACCION: &str = "fundacion.sin_faccion";
    pub const FUNDACION_SIN_FUNDADORES: &str = "fundacion.sin_fundadores";
    pub const FUNDACION_EN_MUDANZA: &str = "fundacion.en_mudanza";
    pub const FUNDACION_SIN_PENDIENTE: &str = "fundacion.sin_pendiente";

    pub const CAP_ALCANZADO: &str = "fundacion.cap_alcanzado";
    pub const NIVEL_INVALIDO: &str = "nivel.invalido";
    pub const PARCELA_SIN_LIBRES: &str = "parcela.sin_libres";
    pub const PARCELA_AJENA: &str = "parcela.no_es_tuya";
    pub const OBRA_TECNOLOGIA_FALTANTE: &str = "obra.tecnologia_faltante";
    pub const OBRA_TIPO_NO_MANUAL: &str = "obra.tipo_no_manual";
    pub const OBRA_UNICO: &str = "obra.unico";
    pub const OBRA_TOPE_ALMACENES: &str = "obra.tope_almacenes";
    pub const OBRA_TOPE_VIVIENDAS: &str = "obra.tope_viviendas";
    pub const OBRA_NIVEL_INSUFICIENTE: &str = "obra.nivel_insuficiente";
    pub const OBRA_FALTA_EDIFICIO: &str = "obra.falta_edificio";
    pub const OBRA_SOLO_POR_PUEBLO: &str = "obra.solo_por_pueblo";
    pub const OBRA_SOLO_EN_ALDEA: &str = "obra.solo_en_aldea";
    pub const OBRA_TOPE_TRANSFORMACION: &str = "obra.tope_transformacion";
    pub const OBRA_GRAN_FUNDICION: &str = "obra.gran_fundicion";
    pub const OBRA_COLA_LLENA: &str = "obra.cola_llena";
    pub const OBRA_SIN_SITIO: &str = "obra.sin_sitio";
    pub const OBRA_RECURSOS_INSUFICIENTES: &str = "obra.recursos_insuficientes";
    pub const EDIFICIO_DESCONOCIDO: &str = "edificio.desconocido";
    pub const OBRA_NO_ESTA_EN_COLA: &str = "obra.no_esta_en_cola";
    pub const OBRA_NO_ESTA_EN_CURSO: &str = "obra.no_esta_en_curso";
    pub const OBRA_NO_MEJORABLE: &str = "obra.no_mejorable";
    pub const OBRA_PRESTIGIO_INSUFICIENTE: &str = "obra.prestigio_insuficiente";
    pub const OBRA_SOLO_EN_CAPITAL: &str = "obra.solo_en_capital";
    pub const OBRA_TOPE_POR_PLAZA: &str = "obra.tope_por_plaza";
    pub const MOLINO_NO_ES_MOLINO: &str = "molino.no_es_molino";
    pub const MOLINO_YA_TIENE_BUEY: &str = "molino.ya_tiene_buey";
    pub const RECETA_NO_SE_ELIGE: &str = "receta.no_se_elige";
    pub const RECETA_DESCONOCIDA: &str = "receta.desconocida";
    pub const RECETA_TOPE_POR_PLAZA: &str = "receta.tope_por_plaza";
    pub const CONSUMO_NO_SE_PAUSA: &str = "consumo.no_se_pausa";
    pub const GRUPO_NO_CONECTADO: &str = "grupo.no_conectado";
    pub const GRUPO_ES_BOT: &str = "grupo.es_bot";
    pub const GRUPO_LLENO: &str = "grupo.lleno";
    pub const GRUPO_YA_EN_GRUPO: &str = "grupo.ya_en_grupo";
    pub const GRUPO_NO_ERES_JEFE: &str = "grupo.no_eres_jefe";
    pub const GRUPO_INVITACION_CADUCADA: &str = "grupo.invitacion_caducada";
    pub const GRUPO_NO_EN_GRUPO: &str = "grupo.no_en_grupo";
    pub const GRUPO_COMPANERO: &str = "grupo.companero";
    pub const GRUPO_COMPANERO_ENFRENTE: &str = "grupo.companero_enfrente";
    pub const FIESTA_NIVEL_INSUFICIENTE: &str = "fiesta.nivel_insuficiente";
    pub const FIESTA_EN_CURSO: &str = "fiesta.en_curso";
    pub const FIESTA_EN_DESCANSO: &str = "fiesta.en_descanso";
    pub const FIESTA_SIN_BIENES: &str = "fiesta.sin_bienes";
    pub const POLITICA_ALIMENTARIA_EN_ENFRIAMIENTO: &str = "economia.politica_alimentaria_en_enfriamiento";
    pub const ASCENSO_NIVEL_MAXIMO: &str = "ascenso.nivel_maximo";
    pub const ASCENSO_EN_CURSO: &str = "ascenso.en_curso";
    pub const ASCENSO_FALTA_POBLACION: &str = "ascenso.falta_poblacion";
    pub const ASCENSO_FALTAN_EDIFICIOS: &str = "ascenso.faltan_edificios";
    pub const ASCENSO_FALTA_ALDEA: &str = "ascenso.falta_aldea";
    pub const ASCENSO_SIN_CESTA: &str = "ascenso.sin_cesta";
    pub const ASCENSO_SIN_CUPO_DE_FACCION: &str = "ascenso.sin_cupo_de_faccion";
    pub const ASCENSO_RECURSOS_INSUFICIENTES: &str = "ascenso.recursos_insuficientes";
    pub const POLITICA_DESCONOCIDA: &str = "politica.desconocida";
    pub const POLITICA_FUERA_DE_POOL: &str = "politica.fuera_de_pool";
    pub const POLITICA_CARGO_VACIO: &str = "politica.cargo_vacio";
    pub const POLITICA_YA_ACTIVA: &str = "politica.ya_activa";
    pub const POLITICA_SIN_SLOT: &str = "politica.sin_slot";
    pub const TRUEQUE_DESCONOCIDO: &str = "trueque.desconocido";
    pub const TRUEQUE_MISMO_ASENTAMIENTO: &str = "trueque.mismo_asentamiento";
    pub const TRUEQUE_LADO_VACIO: &str = "trueque.lado_vacio";
    pub const TRUEQUE_CANTIDAD_NO_POSITIVA: &str = "trueque.cantidad_no_positiva";
    pub const TRUEQUE_CANTIDAD_EXCESIVA: &str = "trueque.cantidad_excesiva";
    pub const TRUEQUE_DEMASIADOS: &str = "trueque.demasiados";
    pub const TRUEQUE_RECURSO_REPETIDO: &str = "trueque.recurso_repetido";
    pub const TRUEQUE_NO_ESTA_PROPUESTO: &str = "trueque.no_esta_propuesto";
    pub const TRUEQUE_PROPUESTA_VENCIDA: &str = "trueque.propuesta_vencida";
    pub const TRUEQUE_NO_ACTIVO: &str = "trueque.no_activo";
    pub const MERCADO_SIN_MERCADO: &str = "mercado.sin_mercado";
    pub const ORDEN_DESCONOCIDA: &str = "orden.desconocida";
    pub const ORDEN_NO_ACTIVA: &str = "orden.no_activa";
    pub const ORDEN_CANTIDAD_NO_POSITIVA: &str = "orden.cantidad_no_positiva";
    pub const ORDEN_CANTIDAD_EXCESIVA: &str = "orden.cantidad_excesiva";
    pub const ORDEN_DEMASIADAS: &str = "orden.demasiadas";
    pub const ORDEN_SIN_STOCK: &str = "orden.sin_stock";
    pub const ORDEN_SIN_ORO: &str = "orden.sin_oro";
    pub const ORDEN_RECURSO_ORO: &str = "orden.recurso_oro";
    pub const ORDEN_PRECIO_NO_POSITIVO: &str = "orden.precio_no_positivo";
    pub const ORDEN_SIN_ESPACIO: &str = "orden.sin_espacio";
    pub const ORDEN_REPETIDA: &str = "orden.repetida";
    pub const MOSTRADOR_NO_ES_LIDER: &str = "mostrador.no_es_lider";
    pub const MOSTRADOR_ORDEN_AJENA: &str = "mostrador.orden_ajena";
    pub const MOSTRADOR_ORDEN_CADUCADA: &str = "mostrador.orden_caducada";
    pub const MOSTRADOR_FUERA_DE_LA_PUERTA: &str = "mostrador.fuera_de_la_puerta";
    pub const MOSTRADOR_CANTIDAD_NO_POSITIVA: &str = "mostrador.cantidad_no_positiva";
    pub const MOSTRADOR_PRECIO_NO_POSITIVO: &str = "mostrador.precio_no_positivo";
    pub const MOSTRADOR_NADA_QUE_SERVIR: &str = "mostrador.nada_que_servir";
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
    pub const CARAVANA_FUERA_DE_LA_PUERTA: &str = "caravana.fuera_de_la_puerta";
    pub const CARAVANA_FACCION_AJENA: &str = "caravana.faccion_ajena";
    pub const CARAVANA_PLAZA_AJENA: &str = "caravana.plaza_ajena";
    pub const CARAVANA_DESTINO_DE_OTRA_FACCION: &str = "caravana.destino_de_otra_faccion";
    pub const CARAVANA_NO_ESTA_ADJUNTA: &str = "caravana.no_esta_adjunta";
    pub const ENCARGO_MISMO_ORIGEN: &str = "encargo.mismo_origen";
    pub const ENCARGO_DEMASIADAS_PARADAS: &str = "encargo.demasiadas_paradas";
    pub const ENCARGO_PARADA_REPETIDA: &str = "encargo.parada_repetida";
    pub const ENCARGO_DEJA_SIN_RECOGER: &str = "encargo.deja_sin_recoger";
    pub const ENCARGO_LINEA_INVALIDA: &str = "encargo.linea_invalida";
    pub const ENCARGO_FALTA_PRECIO: &str = "encargo.falta_precio";
    pub const ENCARGO_SUPERA_CAPACIDAD: &str = "encargo.supera_capacidad";
    pub const ENCARGO_SIN_ACUERDO: &str = "encargo.sin_acuerdo";
    pub const ENCARGO_SIN_ORDEN: &str = "encargo.sin_orden";
    pub const ENCARGO_YA_TIENE: &str = "encargo.ya_tiene";
    pub const ENCARGO_NO_TIENE: &str = "encargo.no_tiene";
    pub const ENTREGA_INVALIDA: &str = "entrega.invalida";
    pub const ENTREGA_NO_DEBE: &str = "entrega.no_debe";
    pub const ENTREGA_FUERA_DE_LA_PUERTA: &str = "entrega.fuera_de_la_puerta";
    pub const CANTIDAD_NO_POSITIVA: &str = "cantidad.no_positiva";
    pub const PUEBLO_DESCONOCIDO: &str = "pueblo.desconocido";
    pub const PUEBLO_NODO_DESCONOCIDO: &str = "pueblo.nodo_desconocido";
    pub const PUEBLO_NODO_NO_EXTRAIBLE: &str = "pueblo.nodo_no_extraible";
    pub const PUEBLO_NODO_OCUPADO: &str = "pueblo.nodo_ocupado";
    pub const PUEBLO_FUERA_DE_LA_ZONA: &str = "pueblo.fuera_de_la_zona";
    pub const PUEBLO_SIN_RUTA: &str = "pueblo.sin_ruta";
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
    pub const PUEBLO_SIN_CARRO: &str = "pueblo.sin_carro";
    pub const PUEBLO_SIN_CARPINTERIA: &str = "pueblo.sin_carpinteria";
    pub const PUEBLO_CARRO_YA_REFORZADO: &str = "pueblo.carro_ya_reforzado";
    pub const PUEBLO_CARRO_DE_VIAJE: &str = "pueblo.carro_de_viaje";
    pub const PUEBLO_FERTILIDAD_INSUFICIENTE: &str = "pueblo.fertilidad_insuficiente";
    pub const PUEBLO_DEMASIADO_CERCA: &str = "pueblo.demasiado_cerca";
    pub const PUEBLO_FUERA_DE_SU_ANILLO: &str = "pueblo.fuera_de_su_anillo";
    pub const PUEBLO_NIVEL_MAXIMO: &str = "pueblo.nivel_maximo";
    pub const PUEBLO_MEJORA_EN_CURSO: &str = "pueblo.mejora_en_curso";
    pub const PUEBLO_SIN_OBRA: &str = "pueblo.sin_obra";
    pub const PUEBLO_CULTIVO_BLOQUEADO: &str = "pueblo.cultivo_bloqueado";
    pub const PUEBLO_ESCUADRA_FUERA_DE_TU_COLUMNA: &str = "pueblo.escuadra_fuera_de_tu_columna";
    pub const PUEBLO_ESCUADRA_NO_ESTA: &str = "pueblo.escuadra_no_esta";
    pub const PUEBLO_RECURSO_AJENO: &str = "pueblo.recurso_ajeno";
    pub const PUEBLO_ALMACEN_SIN_SITIO: &str = "pueblo.almacen_sin_sitio";
    pub const PUEBLO_NADA_QUE_CARGAR: &str = "pueblo.nada_que_cargar";
    pub const PUEBLO_NADA_QUE_DEJAR: &str = "pueblo.nada_que_dejar";
    pub const AVANZADA_DESCONOCIDA: &str = "avanzada.desconocida";
    pub const AVANZADA_NIVEL_INSUFICIENTE: &str = "avanzada.nivel_insuficiente";
    pub const AVANZADA_SIN_CUPO: &str = "avanzada.sin_cupo";
    pub const AVANZADA_FUERA_DE_LA_ZONA: &str = "avanzada.fuera_de_la_zona";
    pub const AVANZADA_DENTRO_DEL_ASENTAMIENTO: &str = "avanzada.dentro_del_asentamiento";
    pub const AVANZADA_PISA_OTRO_ELEMENTO: &str = "avanzada.pisa_otro_elemento";
    pub const AVANZADA_NADA_QUE_CANCELAR: &str = "avanzada.nada_que_cancelar";
    pub const AVANZADA_FUERA_DEL_SITIO: &str = "avanzada.fuera_del_sitio";
    pub const AVANZADA_SIN_RUTA: &str = "avanzada.sin_ruta";
    pub const AVANZADA_JUNTO_AL_RIO: &str = "avanzada.junto_al_rio";
    pub const AVANZADA_FACCION_AJENA: &str = "avanzada.faccion_ajena";
    pub const AVANZADA_FUERA_DE_LA_PUERTA: &str = "avanzada.fuera_de_la_puerta";
    pub const AVANZADA_NO_ESTA_PENDIENTE: &str = "avanzada.no_esta_pendiente";
    pub const AVANZADA_NADA_QUE_ENTREGAR: &str = "avanzada.nada_que_entregar";
    pub const AVANZADA_NO_MEJORABLE: &str = "avanzada.no_mejorable";
    pub const AVANZADA_NO_REPARABLE: &str = "avanzada.no_reparable";
    pub const AVANZADA_YA_HAY_OBRA: &str = "avanzada.ya_hay_obra";
    pub const AVANZADA_CIUDADELA_NO_SE_DESTRUYE: &str = "avanzada.ciudadela_no_se_destruye";
    pub const AVANZADA_NO_OPERATIVA: &str = "avanzada.no_operativa";
    pub const AVANZADA_SIN_ALMACEN: &str = "avanzada.sin_almacen";
    pub const AVANZADA_ALMACEN_LLENO: &str = "avanzada.almacen_lleno";
    pub const AVANZADA_NADA_QUE_DEPOSITAR: &str = "avanzada.nada_que_depositar";
    pub const ORDEN_ESTRUCTURA_OCUPADA: &str = "orden.estructura_ocupada";
    pub const ORDEN_PLAZA_TOMADA: &str = "orden.plaza_tomada";
    pub const ORDEN_LEVANTAMIENTO_CONVOCADO: &str = "orden.levantamiento_convocado";
    pub const ORDEN_NO_OCUPADA: &str = "orden.no_ocupada";
    pub const ORDEN_NO_TOMADA: &str = "orden.no_tomada";
    pub const ORDEN_NO_ES_TUYA: &str = "orden.no_es_tuya";
    pub const AVANZADA_NO_RESIDES: &str = "avanzada.no_resides";
    pub const AVANZADA_ESCUADRA_FUERA_DE_TU_COLUMNA: &str = "avanzada.escuadra_fuera_de_tu_columna";
    pub const AVANZADA_ESCUADRA_NO_ESTA: &str = "avanzada.escuadra_no_esta";
    pub const AVANZADA_TROPA_NO_ELEGIBLE: &str = "avanzada.tropa_no_elegible";
    pub const AVANZADA_TROPA_SIN_TECNOLOGIA: &str = "avanzada.tropa_sin_tecnologia";
    pub const AVANZADA_TROPA_SIN_EDIFICIO: &str = "avanzada.tropa_sin_edificio";
    pub const MURALLAS_SIN_CARGO: &str = "murallas.sin_cargo";
    pub const MURALLAS_NIVEL_INEXISTENTE: &str = "murallas.nivel_inexistente";
    pub const MURALLAS_NIVEL_DE_PLAZA: &str = "murallas.nivel_de_plaza";
    pub const MURALLAS_EN_OBRA: &str = "murallas.en_obra";
    pub const MURALLAS_ARRABAL: &str = "murallas.arrabal";
    pub const MURALLAS_SIN_CENTRO_URBANO: &str = "murallas.sin_centro_urbano";
    pub const MURALLAS_NO_SE_PUEDE_CERRAR: &str = "murallas.no_se_puede_cerrar";
    pub const MURALLAS_FUERA_DE_LA_VENTANA: &str = "murallas.fuera_de_la_ventana";
    pub const MURALLAS_NO_ENVUELVE: &str = "murallas.no_envuelve";
    pub const MURALLAS_RECINTO_DESCONOCIDO: &str = "murallas.recinto_desconocido";
    pub const MURALLAS_INCOMPLETO: &str = "murallas.incompleto";
    pub const MURALLAS_YA_MEJORANDO: &str = "murallas.ya_mejorando";
    pub const MURALLAS_EN_EL_MAXIMO: &str = "murallas.en_el_maximo";
    pub const MURALLAS_YA_CERRADO: &str = "murallas.ya_cerrado";
    pub const CAMPAMENTO_DESCONOCIDO: &str = "campamento.desconocido";
    pub const CAMPAMENTO_FUERA_DE_LA_PUERTA: &str = "campamento.fuera_de_la_puerta";
    pub const MERCENARIOS_CANTIDAD_INVALIDA: &str = "mercenarios.cantidad_invalida";
    pub const MERCENARIOS_SIN_PRECIO: &str = "mercenarios.sin_precio";
    pub const MERCENARIOS_TRIGO_NO_VA_AL_CARRO: &str = "mercenarios.trigo_no_va_al_carro";
    pub const MERCENARIOS_SIN_STOCK: &str = "mercenarios.sin_stock";
    pub const MERCENARIOS_CUPO_AGOTADO: &str = "mercenarios.cupo_agotado";
    pub const MERCENARIOS_SIN_ORO: &str = "mercenarios.sin_oro";
    pub const MERCENARIOS_SIN_FONDO: &str = "mercenarios.sin_fondo";
    pub const MERCENARIOS_SIN_SITIO: &str = "mercenarios.sin_sitio";
    pub const MERCENARIOS_VIVERES_LLENOS: &str = "mercenarios.viveres_llenos";
    pub const MERCENARIOS_NO_RESIDES: &str = "mercenarios.no_resides";
    pub const MERCENARIOS_TROPA_NO_DISPONIBLE: &str = "mercenarios.tropa_no_disponible";
    pub const MERCENARIOS_YA_LA_TIENES_FUERA: &str = "mercenarios.ya_la_tienes_fuera";
    pub const MERCENARIOS_AL_TOPE: &str = "mercenarios.al_tope";
    pub const MERCENARIOS_SIN_RECLUTAS: &str = "mercenarios.sin_reclutas";
    pub const MERCENARIO_NO_OFRECIDO: &str = "mercenario.no_ofrecido";
    pub const MERCENARIO_FACCION_DE_BOTS: &str = "mercenario.faccion_de_bots";
    pub const MERCENARIO_SOLO_JUGADORES: &str = "mercenario.solo_jugadores";
    pub const MERCENARIO_SEQUITO_LLENO: &str = "mercenario.sequito_lleno";
    pub const MERCENARIO_OBJETIVO_INVALIDO: &str = "mercenario.objetivo_invalido";
    pub const MERCENARIO_PLAZO_INVALIDO: &str = "mercenario.plazo_invalido";
    pub const MERCENARIOS_SIN_PLAZA: &str = "mercenarios.sin_plaza";
    pub const MERCENARIO_SIN_ALCANCE: &str = "mercenario.sin_alcance";
    pub const MERCENARIO_SIN_VALE: &str = "mercenario.sin_vale";
    pub const MERCENARIO_RECONTRATO_EN_ESPERA: &str = "mercenario.recontrato_en_espera";
    pub const MERCENARIO_SIN_CONTRATO: &str = "mercenario.sin_contrato";
    pub const MERCENARIO_TIPO_DE_CONTRATO: &str = "mercenario.tipo_de_contrato";
    pub const MERCENARIO_NO_ESTA_PRESENTE: &str = "mercenario.no_esta_presente";
    pub const MERCENARIO_YA_VA_EN_CARAVANA: &str = "mercenario.ya_va_en_caravana";
    pub const MERCENARIO_NO_VA_EN_LA_CARAVANA: &str = "mercenario.no_va_en_la_caravana";
    pub const MERCENARIO_SIN_ORDEN: &str = "mercenario.sin_orden";
    pub const MERCENARIO_ORDEN_FUERA_DE_CONTRATO: &str = "mercenario.orden_fuera_de_contrato";
    pub const MERCENARIO_ORDEN_DE_MAS_RANGO: &str = "mercenario.orden_de_mas_rango";
    pub const MERCENARIO_LISTA_INVALIDA: &str = "mercenario.lista_invalida";
    pub const MERCENARIO_MARCADO: &str = "mercenario.marcado";
    pub const MERCENARIO_SIN_VALORACION: &str = "mercenario.sin_valoracion";
    pub const MERCENARIO_SIN_LEALTAD: &str = "mercenario.sin_lealtad";
    pub const MERCENARIO_SIN_PREMIO: &str = "mercenario.sin_premio";
    pub const MERCENARIO_FUERA_DE_LICENCIA: &str = "mercenario.fuera_de_licencia";
    pub const MERCENARIO_FUERA_DE_LA_REGION: &str = "mercenario.fuera_de_la_region";
    pub const MERCENARIO_TOPE_PERMANENTES: &str = "mercenario.tope_permanentes";
    pub const MERCENARIO_CEDIDO: &str = "mercenario.cedido";
    pub const MERCENARIO_SIN_CESION: &str = "mercenario.sin_cesion";
    pub const MERCENARIO_FIJADO: &str = "mercenario.fijado";
    pub const MERCENARIO_NO_JUNTOS: &str = "mercenario.no_juntos";
    pub const SEQUITO_SIN_EJERCITO: &str = "sequito.sin_ejercito";
    pub const SEQUITO_NO_ESTA_PRESENTE: &str = "sequito.no_esta_presente";
    pub const SEQUITO_NO_VA_EN_EL_EJERCITO: &str = "sequito.no_va_en_el_ejercito";
    pub const SEQUITO_NO_ESTAN_JUNTOS: &str = "sequito.no_estan_juntos";
    pub const SEQUITO_NADA_QUE_REPONER: &str = "sequito.nada_que_reponer";
    pub const MERCENARIO_SIN_ELECCION: &str = "mercenario.sin_eleccion";
    pub const MERCENARIO_PIEZA_INVALIDA: &str = "mercenario.pieza_invalida";
    pub const CONSIGNA_SIN_PIEZA: &str = "consigna.sin_pieza";
    pub const RECLUTAMIENTO_NO_PUEDES: &str = "reclutamiento.no_puedes";
    pub const RECLUTAMIENTO_SIN_TECNOLOGIA: &str = "reclutamiento.sin_tecnologia";
    pub const RECLUTAMIENTO_RESERVADA: &str = "reclutamiento.reservada";
    pub const RECLUTAMIENTO_YA_LA_TIENES_FUERA: &str = "reclutamiento.ya_la_tienes_fuera";
    pub const RECLUTAMIENTO_SOLO_REPONER: &str = "reclutamiento.solo_reponer";
    pub const RECLUTAMIENTO_AL_TOPE: &str = "reclutamiento.al_tope";
    pub const RECLUTAMIENTO_SIN_POBLACION: &str = "reclutamiento.sin_poblacion";
    pub const RECLUTAMIENTO_SIN_EDIFICIO: &str = "reclutamiento.sin_edificio";
    pub const RECLUTAMIENTO_SIN_RECURSOS: &str = "reclutamiento.sin_recursos";
    pub const HEROE_YA_EXISTE: &str = "heroe.ya_existe";
    pub const HEROE_NOMBRE_INVALIDO: &str = "heroe.nombre_invalido";
    pub const HEROE_ASPECTO_INVALIDO: &str = "heroe.aspecto_invalido";
    pub const HEROE_NOMBRE_EN_USO: &str = "heroe.nombre_en_uso";
    pub const HEROE_SIN_MONEDAS: &str = "heroe.sin_monedas";
    pub const HEROE_CAMPAMENTO_DESCONOCIDO: &str = "heroe.campamento_desconocido";
    pub const HEROE_CLASE_DESCONOCIDA: &str = "heroe.clase_desconocida";
    pub const HEROE_PUNTOS_NEGATIVOS: &str = "heroe.puntos_negativos";
    pub const HEROE_NINGUN_PUNTO: &str = "heroe.ningun_punto";
    pub const HEROE_PUNTOS_INSUFICIENTES: &str = "heroe.puntos_insuficientes";
    pub const HEROE_TOPE_DE_ATRIBUTO: &str = "heroe.tope_de_atributo";
    pub const LOADOUT_SIN_NOMBRE: &str = "loadout.sin_nombre";
    pub const LOADOUT_NOMBRE_LARGO: &str = "loadout.nombre_largo";
    pub const LOADOUT_NOMBRE_CONTROL: &str = "loadout.nombre_control";
    pub const LOADOUT_DESCONOCIDO: &str = "loadout.desconocido";
    pub const ESCUADRA_REPETIDA: &str = "escuadra.repetida";
    pub const ESCUADRA_AJENA: &str = "escuadra.ajena";
    pub const ESCUADRA_FUERA_DE_TU_COLUMNA: &str = "escuadra.fuera_de_tu_columna";
    pub const ESCUADRA_EN_BATALLA: &str = "escuadra.en_batalla";
    pub const ESCUADRA_NO_CEDIDA: &str = "escuadra.no_cedida";
    pub const FORMACION_DESCONOCIDA: &str = "formacion.desconocida";
    pub const FORMACION_SIN_TECNOLOGIA: &str = "formacion.sin_tecnologia";
    pub const LIDERAZGO_SUPERADO: &str = "liderazgo.superado";
    pub const GUARNICION_SIN_RESIDENCIA: &str = "guarnicion.sin_residencia";
    pub const GUARNICION_NO_EN_CAMPAMENTO: &str = "guarnicion.no_en_campamento";
    pub const GUARNICION_YA_ASIGNADA: &str = "guarnicion.ya_asignada";
    pub const GUARNICION_SUPERA_EL_CUPO: &str = "guarnicion.supera_el_cupo";
    pub const GUARNICION_NO_ASIGNADA: &str = "guarnicion.no_asignada";
    pub const GUARNICION_FACCION_AJENA: &str = "guarnicion.faccion_ajena";
    pub const GUARNICION_NO_ESTAS_DENTRO: &str = "guarnicion.no_estas_dentro";
    pub const EQUIPO_FUERA_DE_LUGAR: &str = "equipo.fuera_de_lugar";
    pub const EQUIPO_EN_BATALLA: &str = "equipo.en_batalla";
    pub const OBJETO_DESCONOCIDO: &str = "objeto.desconocido";
    pub const EQUIPO_NO_EQUIPABLE: &str = "equipo.no_equipable";
    pub const EQUIPO_INCOMPATIBLE: &str = "equipo.incompatible";
    pub const EQUIPO_ARMA_FIJA: &str = "equipo.arma_fija";
    pub const EQUIPO_HUECO_VACIO: &str = "equipo.hueco_vacio";
    pub const MOCHILA_LLENA: &str = "mochila.llena";
    pub const ALMACEN_OBJETOS_LLENO: &str = "almacen_objetos.lleno";
    pub const ALMACEN_OBJETOS_FUERA_DE_TU_RESIDENCIA: &str = "almacen_objetos.fuera_de_tu_residencia";
    pub const INVENTARIO_CASILLA_VACIA: &str = "inventario.casilla_vacia";
    pub const INVENTARIO_POCA_CANTIDAD: &str = "inventario.poca_cantidad";
    pub const INVENTARIO_CANTIDAD_INVALIDA: &str = "inventario.cantidad_invalida";
    pub const ARMERIA_SIN_ARMERIA: &str = "armeria.sin_armeria";
    pub const ARMERIA_NO_SE_VENDE: &str = "armeria.no_se_vende";
    pub const ARMERIA_SIN_TECNOLOGIA: &str = "armeria.sin_tecnologia";
    pub const FORJA_CERRADA: &str = "forja.cerrada";
    pub const FORJA_ERA_CERRADA: &str = "forja.era_cerrada";
    pub const FORJA_RECARGO_INVALIDO: &str = "forja.recargo_invalido";
    pub const FORJA_SIN_RECETA: &str = "forja.sin_receta";
    pub const FORJA_SIN_PLANO: &str = "forja.sin_plano";
    pub const FORJA_SIN_CRISOLES: &str = "forja.sin_crisoles";
    pub const FORJA_SIN_MATERIALES: &str = "forja.sin_materiales";
    pub const OBJETO_NO_SE_USA: &str = "objeto.no_se_usa";
    pub const ESCUADRA_NIVEL_MAXIMO: &str = "escuadra.nivel_maximo";
    pub const HEROE_FUERA_DEL_MUNDO: &str = "heroe.fuera_del_mundo";
    pub const HEROE_DESCONECTANDOSE: &str = "heroe.desconectandose";
    pub const HEROE_SIN_COLUMNA: &str = "heroe.sin_columna";
    pub const HEROE_EN_COLUMNA: &str = "heroe.en_columna";
    pub const HEROE_NO_ESTA_EN_LA_PLAZA: &str = "heroe.no_esta_en_la_plaza";
    pub const HEROE_SIN_RESIDENCIA: &str = "heroe.sin_residencia";
    pub const HEROE_VOLVER_BASE_PERSEGUIDO: &str = "heroe.volver_base_perseguido";
    pub const HEROE_VOLVER_BASE_ENFRIAMIENTO: &str = "heroe.volver_base_enfriamiento";
    pub const HEROE_UBICACION_INVALIDA: &str = "heroe.ubicacion_invalida";
    pub const TECNOLOGIA_DESCONOCIDA: &str = "tecnologia.desconocida";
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
    pub const ALMACEN_PERSONAL_FUERA_DE_TU_RESIDENCIA: &str = "almacen_personal.fuera_de_tu_residencia";
    pub const CARRO_NO_LLEVA: &str = "carro.no_lleva";
    pub const ALMACEN_SOLO_CIUDADANOS: &str = "almacen.solo_ciudadanos";
    pub const ALMACEN_CERRADO: &str = "almacen.cerrado";
    pub const ALMACEN_NI_FACCION_NI_ALIADA: &str = "almacen.ni_faccion_ni_aliada";
    pub const ALMACEN_SIN_SITIO: &str = "almacen.sin_sitio";
    pub const CARAVANA_NO_RECLAMABLE: &str = "caravana.no_reclamable";
    pub const CARAVANA_SOLTAR_SOLO_DENTRO: &str = "caravana.soltar_solo_dentro";
    pub const CARAVANA_YA_EN_CASA: &str = "caravana.ya_en_casa";
    pub const CARAVANA_EN_RUTA: &str = "caravana.en_ruta";
    pub const CARAVANA_LLAMADA_PENDIENTE: &str = "caravana.llamada_pendiente";
    pub const CARAVANA_SIN_LLAMADA: &str = "caravana.sin_llamada";
    pub const REPOSTAR_PLAZA_CERRADA: &str = "repostar.plaza_cerrada";
    pub const REPOSTAR_SIN_EXISTENCIAS: &str = "repostar.sin_existencias";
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
    pub const INSPECCION_FUERA_DE_VISTA: &str = "inspeccion.fuera_de_vista";
    pub const INTEL_SIN_FACCION: &str = "intel.sin_faccion";
    pub const INTEL_PLAZA_AJENA: &str = "intel.plaza_ajena";
    pub const INTEL_NO_PRESENTE: &str = "intel.no_presente";
    pub const INTEL_SIN_TABERNA: &str = "intel.sin_taberna";
    pub const INTEL_FUERA_DEL_MAPA: &str = "intel.fuera_del_mapa";
    pub const INTEL_SIN_CUPO: &str = "intel.sin_cupo";
    pub const INTEL_CUPO_LLENO: &str = "intel.cupo_lleno";
    pub const INTEL_ZONA_RECIENTE: &str = "intel.zona_reciente";
    pub const INTEL_PLAZA_PROPIA: &str = "intel.plaza_propia";
    pub const INTEL_PLAZA_DESCONOCIDA: &str = "intel.plaza_desconocida";
    pub const INTEL_INFORME_RECIENTE: &str = "intel.informe_reciente";
    pub const INTEL_SIN_ORO: &str = "intel.sin_oro";
    pub const RUMOR_SIN_NOVEDAD: &str = "rumor.sin_novedad";
    pub const COLUMNA_EN_BATALLA: &str = "columna.en_batalla";
    pub const RELACION_CONSIGO_MISMA: &str = "relacion.consigo_misma";
    pub const HEROE_HERIDO: &str = "heroe.herido";
    pub const COMBATE_PROTECCION_DE_CAMPAMENTO: &str = "combate.proteccion_de_campamento";
    pub const COMBATE_LEJOS: &str = "combate.lejos";
    pub const COMBATE_PROPIA: &str = "combate.propia";
    pub const COMBATE_VASALLAJE: &str = "combate.vasallaje";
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
    pub const COMBATE_AVANZADA_EN_OBRA: &str = "combate.avanzada_en_obra";
    pub const COMBATE_AVANZADA_INVULNERABLE: &str = "combate.avanzada_invulnerable";
    pub const COMBATE_AVANZADA_SIN_DUENO: &str = "combate.avanzada_sin_dueno";
    pub const CAMPAMENTO_DE_BANDIDOS_DESCONOCIDO: &str = "bandidos.desconocido";
    pub const BANDIDOS_NIVEL_INVALIDO: &str = "bandidos.nivel_invalido";
    pub const BANDIDOS_SOBRE_UNA_ZONA: &str = "bandidos.sobre_una_zona";
    pub const BATALLA_BLOQUEADO: &str = "batalla.bloqueado";
    pub const BATALLA_NO_EXISTE: &str = "batalla.no_existe";
    pub const BATALLA_INVALIDA: &str = "batalla.invalida";
    pub const BATALLA_SIN_COLUMNA: &str = "batalla.sin_columna";
    pub const BATALLA_LEJOS: &str = "batalla.lejos";
    pub const BATALLA_LADO_LLENO: &str = "batalla.lado_lleno";
    pub const BATALLA_YA_COMBATE: &str = "batalla.ya_combate";
    pub const BATALLA_YA_SALIO: &str = "batalla.ya_salio";
    pub const BATALLA_NADIE_DE_FUERA: &str = "batalla.nadie_de_fuera";
    pub const BATALLA_SOLO_PERSONALES: &str = "batalla.solo_personales";
    pub const BATALLA_LADO_OBLIGATORIO: &str = "batalla.lado_obligatorio";
    pub const BATALLA_NADIE_AYUDA_A_BANDIDOS: &str = "batalla.nadie_ayuda_a_bandidos";
    pub const BATALLA_SIN_FACCION: &str = "batalla.sin_faccion";
    pub const BATALLA_LLEVA_CARAVANAS: &str = "batalla.lleva_caravanas";
    pub const BATALLA_NO_COMBATE_AQUI: &str = "batalla.no_combate_aqui";
    pub const BATALLA_LADO_DISTINTO: &str = "batalla.lado_distinto";
    pub const BATALLA_NO_PUEDE_CANCELAR: &str = "batalla.no_puede_cancelar";
    pub const BATALLA_YA_EMPEZADA: &str = "batalla.ya_empezada";
    pub const BATALLA_OBLIGADA_A_PELEAR: &str = "batalla.obligada_a_pelear";
    pub const BATALLA_SIN_ELEGIR_ESCUADRAS: &str = "batalla.sin_elegir_escuadras";
    pub const BATALLA_YA_ASIGNADA: &str = "batalla.ya_asignada";
    pub const BATALLA_EN_CONVOCATORIA: &str = "batalla.en_convocatoria";
    pub const BATALLA_REVISION_VIEJA: &str = "batalla.revision_vieja";
    pub const BATALLA_ESTADO_INVALIDO: &str = "batalla.estado_invalido";
    pub const BATALLA_SERVIDOR_AJENO: &str = "batalla.servidor_ajeno";
    pub const BATALLA_SIN_CREDENCIAL: &str = "batalla.sin_credencial";
    pub const BATALLA_TOKEN_INVALIDO: &str = "batalla.token_invalido";
    pub const BATALLA_NO_COMBATE: &str = "batalla.no_combate";
    pub const BATALLA_SALIDA_INVALIDA: &str = "batalla.salida_invalida";
    pub const BATALLA_SALIDA_INCOMPLETA: &str = "batalla.salida_incompleta";
    pub const BATALLA_RESULTADO_INVALIDO: &str = "batalla.resultado_invalido";
    pub const BATALLA_OTRO_RESULTADO: &str = "batalla.otro_resultado";
    pub const FACCION_NO_EXISTE: &str = "faccion.no_existe";
    pub const FACCION_NOMBRE_VACIO: &str = "faccion.nombre_vacio";
    pub const FACCION_NOMBRE_DUPLICADO: &str = "faccion.nombre_duplicado";
    pub const FACCION_NOMBRE_LARGO: &str = "faccion.nombre_largo";
    pub const FACCION_NOMBRE_CONTROL: &str = "faccion.nombre_control";
    pub const FACCION_SIGILO_INVALIDO: &str = "faccion.sigilo_invalido";
    pub const FACCION_SIGILO_DUPLICADO: &str = "faccion.sigilo_duplicado";
    pub const FACCION_YA_PERTENECE: &str = "faccion.ya_pertenece";
    pub const FACCION_COOLDOWN_INGRESO: &str = "faccion.cooldown_ingreso";
    pub const FACCION_NO_HA_PEDIDO: &str = "faccion.no_ha_pedido";
    pub const FACCION_NO_PERTENECE: &str = "faccion.no_pertenece";
    pub const FACCION_EN_EJERCITO: &str = "faccion.en_ejercito";
    pub const FACCION_NO_CIUDADANO: &str = "faccion.no_ciudadano";
    pub const FACCION_SIN_REY: &str = "faccion.sin_rey";
    pub const FACCION_DE_BOTS: &str = "faccion.de_bots";
    pub const FACCION_LLENA: &str = "faccion.llena";
    pub const FACCION_NO_ES_DE_BOTS: &str = "faccion.no_es_de_bots";
    pub const RESIDENCIA_COOLDOWN: &str = "residencia.cooldown";
    pub const RESIDENCIA_PLAZA_AJENA: &str = "residencia.plaza_ajena";
    pub const RESIDENCIA_YA_RESIDE: &str = "residencia.ya_reside";
    pub const RESIDENCIA_VETADO: &str = "residencia.vetado";
    pub const RESIDENCIA_SIN_PLAZA: &str = "residencia.sin_plaza";
    pub const CAPITAL_PLAZA_AJENA: &str = "capital.plaza_ajena";
    pub const CAPITAL_SIN_PALACIO: &str = "capital.sin_palacio";
    pub const CAPITAL_YA_ES_LA_CAPITAL: &str = "capital.ya_es_la_capital";
    pub const CAPITAL_COOLDOWN: &str = "capital.cooldown";
    pub const ASENTAMIENTO_NOMBRE_LARGO: &str = "asentamiento.nombre_largo";
    pub const ASENTAMIENTO_NOMBRE_DUPLICADO: &str = "asentamiento.nombre_duplicado";
    pub const ASENTAMIENTO_NOMBRE_CONTROL: &str = "asentamiento.nombre_control";
    pub const CARAVANA_NOMBRE_LARGO: &str = "caravana.nombre_largo";
    pub const DIPLOMACIA_YA_HAY_RELACION: &str = "diplomacia.ya_hay_relacion";
    pub const DIPLOMACIA_RELACION_DESCONOCIDA: &str = "diplomacia.relacion_desconocida";
    pub const DIPLOMACIA_RELACION_ROTA: &str = "diplomacia.relacion_rota";
    pub const DIPLOMACIA_NO_ES_GUERRA: &str = "diplomacia.no_es_guerra";
    pub const DIPLOMACIA_NO_ES_VASALLAJE: &str = "diplomacia.no_es_vasallaje";
    pub const DIPLOMACIA_NO_ES_PARTE: &str = "diplomacia.no_es_parte";
    pub const DIPLOMACIA_YA_OFRECIO_PAZ: &str = "diplomacia.ya_ofrecio_paz";
    pub const DIPLOMACIA_GUERRA_NO_SE_ROMPE: &str = "diplomacia.guerra_no_se_rompe";
    pub const DIPLOMACIA_SOLO_LA_SENORA: &str = "diplomacia.solo_la_senora";
    pub const DIPLOMACIA_SIN_REY: &str = "diplomacia.sin_rey";
    pub const DIPLOMACIA_VASALLA_DE_TERCERA: &str = "diplomacia.vasalla_de_tercera";
    pub const DIPLOMACIA_REPUTACION_BAJA: &str = "diplomacia.reputacion_baja";
    pub const DIPLOMACIA_TOPE_ALIANZAS: &str = "diplomacia.tope_alianzas";
    pub const DIPLOMACIA_YA_PENDIENTE: &str = "diplomacia.ya_pendiente";
    pub const DIPLOMACIA_PROPUESTA_DESCONOCIDA: &str = "diplomacia.propuesta_desconocida";
    pub const DIPLOMACIA_PROPUESTA_CADUCADA: &str = "diplomacia.propuesta_caducada";
    pub const DIPLOMACIA_BATALLA_ABIERTA: &str = "diplomacia.batalla_abierta";
    pub const DIPLOMACIA_EN_GUERRA: &str = "diplomacia.en_guerra";
    pub const DIPLOMACIA_YA_HAY_ACUERDO: &str = "diplomacia.ya_hay_acuerdo";
    pub const DIPLOMACIA_SIN_ACUERDO: &str = "diplomacia.sin_acuerdo";
    pub const DIPLOMACIA_TRIBUTO_INVALIDO: &str = "diplomacia.tributo_invalido";
    pub const DIPLOMACIA_REY_NO_VALIDO: &str = "diplomacia.rey_no_valido";
    pub const DIPLOMACIA_PROPONENTE_YA_NO_ES_REY: &str = "diplomacia.proponente_ya_no_es_rey";
    pub const FUNDACION_NO_RESIDES: &str = "fundacion.no_resides";
    pub const FUNDACION_NO_CIUDADANO: &str = "fundacion.no_ciudadano";
    pub const FUNDACION_NIVEL_INSUFICIENTE: &str = "fundacion.nivel_insuficiente";
    pub const FUNDACION_NO_TITULAR: &str = "fundacion.no_titular";
    pub const FUNDACION_NO_ESTA_AQUI: &str = "fundacion.no_esta_aqui";
    pub const REFUNDACION_CON_PLAZAS: &str = "refundacion.con_plazas";
    pub const REFUNDACION_YA_TIENE_CARAVANA: &str = "refundacion.ya_tiene_caravana";
    pub const REFUNDACION_FONDO_CORTO: &str = "refundacion.fondo_corto";
    pub const REFUNDACION_NO_RESIDES: &str = "refundacion.no_resides";
    pub const REFUNDACION_SIN_APORTE: &str = "refundacion.sin_aporte";
    pub const CARAVANA_LEJOS: &str = "caravana.lejos";
    pub const CARGO_NO_CIUDADANO: &str = "cargo.no_ciudadano";
    pub const CARGO_NO_RESIDE: &str = "cargo.no_reside";
    pub const CARGO_SIN_GOBERNADOR: &str = "cargo.sin_gobernador";
    pub const PUERTA_RESIDENTE: &str = "puerta.residente";
    pub const ALIJO_DESCONOCIDO: &str = "alijo.desconocido";
    pub const ALIJO_NO_PUEDES_BUSCAR: &str = "alijo.no_puedes_buscar";
    pub const ALIJO_YA_ABIERTO: &str = "alijo.ya_abierto";
    pub const ALIJO_LEJOS: &str = "alijo.lejos";
    pub const TECNOLOGIA_NO_APARECIDA: &str = "tecnologia.no_aparecida";
    pub const TECNOLOGIA_FALTA_PREVIA: &str = "tecnologia.falta_previa";
    pub const TECNOLOGIA_YA_ADOPTADA: &str = "tecnologia.ya_adoptada";
    pub const TECNOLOGIA_SIN_CAPITAL: &str = "tecnologia.sin_capital";
    pub const TECNOLOGIA_REY_FUERA_DE_LA_CAPITAL: &str = "tecnologia.rey_fuera_de_la_capital";
    pub const TECNOLOGIA_SIN_TARIFA: &str = "tecnologia.sin_tarifa";
    pub const AEDAS_NO_HAY_AEDA: &str = "aedas.no_hay_aeda";
    pub const AEDAS_ERA_NO_VENDIBLE: &str = "aedas.era_no_vendible";
    pub const AEDAS_NO_LA_CONOCE: &str = "aedas.no_la_conoce";
    pub const AEDAS_YA_APARECIDA: &str = "aedas.ya_aparecida";
    pub const AEDAS_FALTA_PREVIA: &str = "aedas.falta_previa";
    pub const AEDAS_SIN_ORO: &str = "aedas.sin_oro";
    pub const EPICA_NO_VIVE_AQUI: &str = "epica.no_vive_aqui";
    pub const EPICA_SIN_EPICA: &str = "epica.sin_epica";
    pub const EPICA_AEDA_AJENO: &str = "epica.aeda_ajeno";
    pub const EPICA_YA_CANTA: &str = "epica.ya_canta";
    pub const EPICA_SIN_LOGRO: &str = "epica.sin_logro";
    pub const EPICA_ERA_CERRADA: &str = "epica.era_cerrada";
    pub const EPICA_YA_APARECIDA: &str = "epica.ya_aparecida";
    pub const EPICA_OTRO_LA_CANTA: &str = "epica.otro_la_canta";
    pub const EPICA_NO_CANTA: &str = "epica.no_canta";
    pub const MISION_DESCONOCIDA: &str = "mision.desconocida";
    pub const MISION_NO_CUMPLIDA: &str = "mision.no_cumplida";
    pub const MISION_YA_RECLAMADA: &str = "mision.ya_reclamada";
    pub const MISION_ALMACEN_LLENO: &str = "mision.almacen_lleno";
    pub const MISION_SIN_CAPITAL: &str = "mision.sin_capital";
    pub const MISION_FUERA_DE_AMBITO: &str = "mision.fuera_de_ambito";
    pub const MISION_NO_DISPONIBLE: &str = "mision.no_disponible";
    pub const MISION_GRUPAL: &str = "mision.grupal";
    pub const MISION_PIDE_CARGO: &str = "mision.pide_cargo";
    pub const MISION_YA_ACEPTADA: &str = "mision.ya_aceptada";
    pub const MISION_TOPE_SEMANAL: &str = "mision.tope_semanal";
    pub const MISION_CATALOGO_INVALIDO: &str = "mision.catalogo_invalido";
    pub const MISION_UNICAS_INVALIDAS: &str = "mision.unicas_invalidas";
    pub const MISION_UNICAS_FALTA: &str = "mision.unicas_falta";
    pub const MISION_UNICAS_CAMBIA_DE_DUENO: &str = "mision.unicas_cambia_de_dueno";
    pub const TABLON_DESCONOCIDO: &str = "tablon.desconocido";
    pub const TABLON_ELECCION_INVALIDA: &str = "tablon.eleccion_invalida";
    pub const SOCIAL_HEROE_DESCONOCIDO: &str = "social.heroe_desconocido";
    pub const SOCIAL_ES_BOT: &str = "social.es_bot";
    pub const SOCIAL_UNO_MISMO: &str = "social.uno_mismo";
    pub const SOCIAL_YA_AMIGOS: &str = "social.ya_amigos";
    pub const SOCIAL_BLOQUEADO: &str = "social.bloqueado";
    pub const SOCIAL_TOPE_AMIGOS: &str = "social.tope_amigos";
    pub const SOCIAL_TOPE_BLOQUEADOS: &str = "social.tope_bloqueados";
    pub const SOCIAL_TOPE_SOLICITUDES: &str = "social.tope_solicitudes";
    pub const SOCIAL_SIN_SOLICITUD: &str = "social.sin_solicitud";
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Detalle {
    Guerra { objetivo: u32, arrastre: Vec<u32> },
    Faltan { recursos: Vec<(Recurso, Mil)> },
    DisponibleEn { instante: Instante },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resultado {
    Aceptada,
    Rechazada { codigo: &'static str, mensaje: String, detalle: Option<Detalle> },
    SinCambios,
    Duplicada,
}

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
    Pueblo,
    Avanzada,
    Loadout,
    Parcela,
    Edificio { plaza: u64 },
    Recinto { plaza: u64 },
    Incorporacion { batalla: u64 },
    Mirada,
    Faccion,
    Propuesta,
    Aeda,
}

impl TipoCreado {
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
            TipoCreado::Loadout | TipoCreado::Parcela | TipoCreado::Mirada | TipoCreado::Propuesta | TipoCreado::Aeda => vec![],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Respuesta {
    pub resultado: Resultado,
    pub version_tras: u64,
    pub creadas: Vec<u64>,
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
        let mut b = Peticion::nueva("a", "i", Comando::ReclutarTropa { asentamiento: 1, heroe: 1, tropa: Tropa::Arqueros }).codificar();
        *b.last_mut().unwrap() = 200;
        assert!(Peticion::decodificar(&b).is_err());
        let mut b = Peticion::nueva("a", "i", Comando::ReclutarEnCampamento { heroe: 1, tropa: Tropa::Arqueros, pagar_con: PagarCon::Carro }).codificar();
        *b.last_mut().unwrap() = 7;
        assert!(Peticion::decodificar(&b).is_err());
        let mut b = Peticion::nueva("a", "i", Comando::CrearHeroe { cuenta: "a".into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: String::new(), aspecto: Default::default() }).codificar();
        let n = b.len();
        b[n - 5] = 7;
        assert!(Peticion::decodificar(&b).is_err());
        let mut b = Peticion::nueva("a", "i", Comando::UnirseABatalla { heroe: 1, batalla: 1, lado: None, escuadras: vec![] }).codificar();
        *b.last_mut().unwrap() = 9;
        assert!(Peticion::decodificar(&b).is_err());
        let mut b = Peticion::nueva("a", "i", Comando::Atacar { heroe: 1, objetivo: ObjetivoAtaque::Pueblo(3), declara_guerra: false }).codificar();
        let n = b.len();
        b[n - 10] = 9;
        assert!(Peticion::decodificar(&b).is_err());
        let encargo = Comando::EncargarCaravana { caravana: 4, destino: 6, modo: Modo::Ruta, salir_en: None, en_origen: Parada::default(), en_destino: Parada::default(), mas: vec![(8, Parada::default())] };
        assert_eq!(encargo.implicados().asentamientos, vec![6, 8]);
    }
}

use super::*;

#[derive(Default)]
pub(crate) struct Implicados {
    pub heroes: Vec<u64>,
    pub ejercitos: Vec<u64>,
    pub caravanas: Vec<u64>,
    pub asentamientos: Vec<u64>,
    pub pueblos: Vec<u64>,
    pub avanzadas: Vec<u64>,
    pub campamentos: Vec<u64>,
    pub cercos: Vec<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Autoriza {
    Administracion,
    ServidorDeBatalla,
    SuCuenta,
    CuentaDelHeroe,
    CuentaDelHeroeAunqueFuera,
    ReyDeLaFaccion,
    AcogeEnLaFaccion,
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
            | Comando::FijarViaRapida { .. }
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
            | Comando::FijarMisionesUnicas { .. }
            | Comando::AbrirAsalto { .. }
            | Comando::AjustarHora { .. } => Administracion,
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
            | Comando::RecuperarEscolta { .. }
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
            | Comando::RecuperarEstructura { .. }
            | Comando::SofocarLevantamiento { .. }
            | Comando::PlantarCerco { .. }
            | Comando::LevantarCerco { .. }
            | Comando::EntrarEnCerco { .. }
            | Comando::SalirDeCerco { .. }
            | Comando::GuarnecerCerco { .. }
            | Comando::RetirarDeCerco { .. }
            | Comando::RepostarEnCerco { .. }
            | Comando::AmpliarAlmacenDeCerco { .. }
            | Comando::ArmarEnCerco { .. }
            | Comando::ColgarEncargo { .. }
            | Comando::AceptarEncargo { .. }
            | Comando::DejarEncargo { .. }
            | Comando::RetirarEncargo { .. }
            | Comando::CobrarEncargo { .. }
            | Comando::PremiarEncargo { .. }
            | Comando::ElegirRama { .. }
            | Comando::SaltarCapitulo { .. }
            | Comando::ElegirFinDeCerco { .. } => CuentaDelHeroe,
            Comando::ResponderSolicitud { .. } | Comando::AscenderRecluta { .. } | Comando::ExpulsarDeFaccion { .. } => AcogeEnLaFaccion,
            Comando::FijarPuertaDeFaccion { .. }
            | Comando::FijarBuscaDeFaccion { .. }
            | Comando::AsignarEmbajador { .. }
            | Comando::DesignarCapital { .. }
            | Comando::ResponderRelacion { .. }
            | Comando::AdmitirOtrasFacciones { .. }
            | Comando::ResponderAnexion { .. }
            | Comando::ProponerFusion { .. }
            | Comando::ResponderFusion { .. }
            | Comando::RetirarFusion { .. }
            | Comando::AdoptarTecnologia { .. }
            | Comando::FijarHoraDeAsalto { .. } => ReyDeLaFaccion,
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
            Comando::ComprometerRecinto { .. } | Comando::MejorarRecinto { .. } | Comando::RepararBrecha { .. } => CargoDeLaOrden,
            Comando::SolicitarAscenso { .. } | Comando::ElegirDecision { .. } | Comando::AbandonarRecinto { .. } | Comando::ElegirTropaDeAvanzada { .. } | Comando::VetarJugador { .. } | Comando::CerrarAlmacenACiudadanos { .. } => Cargo(GOBERNADOR),
            Comando::CalibrarReserva { .. } => Cargo(TESORERO),
            Comando::ColocarOrdenMercado { .. }
            | Comando::CancelarOrdenMercado { .. }
            | Comando::AlternarReabastecerAliados { .. }
            | Comando::ConfigurarForja { .. }
            | Comando::PausarConsumo { .. }
            | Comando::ElegirPoliticaAlimentaria { .. }
            | Comando::CelebrarFiesta { .. }
            | Comando::ComprarCabezas { .. } => Cargo(GOBERNADOR_O_TESORERO),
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
            Comando::MarcharA { .. }
            | Comando::Estacionar { .. }
            | Comando::MarchaForzada { .. }
            | Comando::Fundar { .. }
            | Comando::ComerciarEnPlaza { .. }
            | Comando::ComerciarACambio { .. }
            | Comando::AdjuntarCaravana { .. }
            | Comando::SoltarCaravana { .. } => LiderDeLaColumna,
            Comando::EntregarMateriales { .. }
            | Comando::EntregarMaterialesAAvanzada { .. }
            | Comando::DepositarEnAvanzada { .. }
            | Comando::DepositarEnCerco { .. }
            | Comando::CargarCaravana { .. }
            | Comando::DescargarCaravana { .. } => ParticipanteDeLaColumna,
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
            Comando::ColocarOrdenMercado { .. } => OrdenMercado,
            Comando::CrearCaravana { .. } | Comando::ComprarCaravanaDeRefundacion { .. } | Comando::LanzarCaravanaFundacion { .. } => Caravana,
            Comando::MarcarPueblo { .. } | Comando::MarcarAldea { .. } => Pueblo,
            Comando::ColocarAvanzada { .. } => Avanzada,
            Comando::PlantarCerco { .. } | Comando::AbrirAsalto { .. } => Cerco,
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
            Comando::ColgarEncargo { .. } => Encargo,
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
        matches!(self, Comando::SalirDeAsentamiento { .. } | Comando::SalirDePueblo { .. } | Comando::SalirDeAvanzada { .. } | Comando::SalirDeCerco { .. } | Comando::SalirAlMundo { .. })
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
                    ObjetivoAtaque::Cerco(x) => i.cercos.push(x),
                    ObjetivoAtaque::Asentamiento(_) => {}
                }
            }
            Comando::MarcharA { ejercito, .. } | Comando::Estacionar { ejercito } | Comando::MarchaForzada { ejercito, .. } | Comando::DarCaravanaFundacion { ejercito } | Comando::Fundar { ejercito, .. } | Comando::DarSuministro { ejercito, .. } => i.ejercitos.push(*ejercito),
            Comando::ComerciarEnPlaza { ejercito, .. } | Comando::ComerciarACambio { ejercito, .. } => i.ejercitos.push(*ejercito),
            Comando::AdjuntarCaravana { caravana, ejercito } => {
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
            Comando::PlantarCerco { heroe, asentamiento, .. } | Comando::AbrirAsalto { heroe, asentamiento } => {
                i.heroes.push(*heroe);
                i.asentamientos.push(*asentamiento);
            }
            Comando::LevantarCerco { heroe, cerco }
            | Comando::EntrarEnCerco { cerco, heroe }
            | Comando::SalirDeCerco { cerco, heroe }
            | Comando::GuarnecerCerco { heroe, cerco, .. }
            | Comando::RetirarDeCerco { heroe, cerco, .. }
            | Comando::RepostarEnCerco { heroe, cerco }
            | Comando::AmpliarAlmacenDeCerco { heroe, cerco }
            | Comando::ArmarEnCerco { heroe, cerco, .. }
            | Comando::ElegirFinDeCerco { heroe, cerco, .. } => {
                i.heroes.push(*heroe);
                i.cercos.push(*cerco);
            }
            Comando::DepositarEnCerco { ejercito, cerco, .. } => {
                i.ejercitos.push(*ejercito);
                i.cercos.push(*cerco);
            }
            Comando::FijarHoraDeAsalto { heroe, .. } => i.heroes.push(*heroe),
            Comando::RepararBrecha { asentamiento, .. } => i.asentamientos.push(*asentamiento),
            Comando::CargarCaravana { ejercito, caravana, asentamiento, .. } | Comando::DescargarCaravana { ejercito, caravana, asentamiento, .. } => {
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
            Comando::AscenderRecluta { heroe, recluta: otro, .. } | Comando::ExpulsarDeFaccion { heroe, expulsado: otro, .. } => i.heroes.extend([*heroe, *otro]),
            Comando::CambiarResidencia { heroe, asentamiento }
            | Comando::SofocarLevantamiento { heroe, asentamiento }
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
            | Comando::ElegirDecision { asentamiento, .. }
            | Comando::FijarViaRapida { asentamiento, .. }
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
            Comando::ComprarCabezas { asentamiento, pueblo, .. } => {
                i.asentamientos.push(*asentamiento);
                i.pueblos.push(*pueblo);
            }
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
            Comando::AsignarEscolta { caravana, heroe, .. } | Comando::QuitarEscolta { caravana, heroe, .. } | Comando::RecuperarEscolta { caravana, heroe } | Comando::EntrarEnCaravana { heroe, caravana } => {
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
            | Comando::ColgarEncargo { heroe, .. }
            | Comando::AceptarEncargo { heroe, .. }
            | Comando::DejarEncargo { heroe, .. }
            | Comando::RetirarEncargo { heroe, .. }
            | Comando::CobrarEncargo { heroe, .. }
            | Comando::PremiarEncargo { heroe, .. }
            | Comando::ElegirRama { heroe, .. }
            | Comando::SaltarCapitulo { heroe, .. }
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
            | Comando::FijarPuertaDeFaccion { heroe, .. }
            | Comando::FijarBuscaDeFaccion { heroe, .. }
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
            | Comando::AjustarHora { .. }
            | Comando::FijarMisionesUnicas { .. }
            | Comando::FijarNivelFaccion { .. }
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
        let mut v: Vec<(Clase, u64)> = [(Clase::Heroe, i.heroes), (Clase::Caravana, i.caravanas), (Clase::Pueblo, i.pueblos), (Clase::Avanzada, i.avanzadas), (Clase::Cerco, i.cercos)]
            .into_iter()
            .flat_map(|(clase, ids)| ids.into_iter().map(move |id| (clase, id)))
            .collect();
        match self {
            Comando::ComerciarACambio { venta, compra, .. } => v.extend([(Clase::OrdenMercado, *venta), (Clase::OrdenMercado, *compra)]),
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
            | Comando::AscenderRecluta { faccion, .. }
            | Comando::ExpulsarDeFaccion { faccion, .. }
            | Comando::FijarPuertaDeFaccion { faccion, .. }
            | Comando::FijarBuscaDeFaccion { faccion, .. }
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

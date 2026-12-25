use super::*;
use crate::comando::ObjetivoAtaque;
use ::mercenarios::Orden;
use combate::resolucion::Lado;
use militar::inspeccion::Objetivo as Perseguido;

fn objetivo_de_ataque(o: ObjetivoAtaque) -> Option<Objetivo> {
    Some(match o {
        ObjetivoAtaque::Ejercito(x) => Objetivo::Ejercito(x),
        ObjetivoAtaque::Caravana(x) => Objetivo::Caravana(x),
        ObjetivoAtaque::Campamento(x) => Objetivo::Bandidos(x),
        ObjetivoAtaque::Asentamiento(x) => Objetivo::Plaza(x),
        ObjetivoAtaque::Pueblo(x) => Objetivo::Pueblo(x),
        ObjetivoAtaque::Avanzada(x) => Objetivo::Avanzada(x),
        ObjetivoAtaque::Cerco(_) => return None,
    })
}

fn objetivo_de_persecucion(o: Perseguido) -> Objetivo {
    match o {
        Perseguido::Ejercito(x) => Objetivo::Ejercito(x),
        Perseguido::Caravana(x) => Objetivo::Caravana(x),
        Perseguido::Asentamiento(x) => Objetivo::Plaza(x),
    }
}

impl Nucleo {
    pub(super) fn orden_de(&self, heroe: u64) -> Option<&Orden> {
        self.estado.contratos.contratos.get(&heroe)?.orden.as_ref()
    }

    pub(super) fn lado_del_objetivo(&self, b: &Batalla, objetivo: &Objetivo) -> Option<Lado> {
        let k = &b.bloqueo;
        let atacado = match *objetivo {
            Objetivo::Plaza(x) => k.asentamiento.is_some_and(|a| u64::from(a) == x),
            Objetivo::Pueblo(x) => k.pueblo == Some(x),
            Objetivo::Avanzada(x) => k.avanzada == Some(x),
            Objetivo::Caravana(x) => k.caravanas.contains(&x),
            Objetivo::Bandidos(x) => k.campamento.is_some_and(|c| u64::from(c) == x),
            Objetivo::Ejercito(x) => return k.ejercitos.contains(&x).then(|| self.ejercito(x)).flatten().and_then(|e| e.columna.participantes.iter().find_map(|p| b.lado_de(p.heroe))),
            Objetivo::Convocatoria(_) | Objetivo::Faccion(_) | Objetivo::Heroe(_) => false,
        };
        atacado.then_some(Lado::Defensor)
    }

    fn pide_orden(&self, heroe: u64, tipo: TipoOrden, objetivo: Objetivo) -> Option<Respuesta> {
        let contrato = self.estado.contratos.contratos.get(&heroe)?;
        let con_su_comandante = |o: &Orden| matches!(o.objetivo, Objetivo::Heroe(h) if self.va_dentro_de(h, &objetivo));
        let permitido = contrato.orden.as_ref().is_some_and(|o| o.tipo == tipo && (o.objetivo == objetivo || con_su_comandante(o)));
        (!permitido).then(|| self.rechazo_sin_orden())
    }

    fn rechazo_sin_orden(&self) -> Respuesta {
        Respuesta::rechazo(rechazos::MERCENARIO_SIN_ORDEN, "un mercenario contratado solo hace eso con la orden que se lo permite", self.estado.version)
    }

    fn pide_orden_en_batalla(&self, t: Instante, heroe: u64, batalla: u64, pedido: Option<Lado>) -> Option<Respuesta> {
        let contrato = self.estado.contratos.contratos.get(&heroe)?;
        let (tipo, objetivo) = match contrato.orden.as_ref() {
            Some(o) if matches!(o.tipo, TipoOrden::Guardar | TipoOrden::Atacar) => (o.tipo, o.objetivo),
            Some(_) => return Some(self.rechazo_sin_orden()),
            None => (TipoOrden::Guardar, Objetivo::Plaza(contrato.disponible_en()?)),
        };
        let b = self.batalla(batalla).filter(|b| b.activa(t))?;
        let (lado, ..) = self.elegibilidad(t, heroe, b, pedido).ok()?;
        let de_x = self.lado_del_objetivo(b, &objetivo);
        let con_x = if tipo == TipoOrden::Guardar { de_x } else { de_x.map(Lado::otro) };
        (con_x != Some(lado)).then(|| self.rechazo_sin_orden())
    }

    pub(super) fn rechazo_de_guardas(&self, t: Instante, p: &Peticion) -> Option<Respuesta> {
        if p.admin || self.estado.contratos.contratos.is_empty() {
            return None;
        }
        match &p.comando {
            Comando::Atacar { heroe, objetivo, declara_guerra: false } | Comando::RecuperarEstructura { heroe, objetivo } => match objetivo_de_ataque(*objetivo) {
                Some(objetivo) => self.pide_orden(*heroe, TipoOrden::Atacar, objetivo),
                None => self.estado.contratos.contratos.contains_key(heroe).then(|| self.rechazo_sin_orden()),
            },
            Comando::Perseguir { heroe, objetivo } => self.pide_orden(*heroe, TipoOrden::Atacar, objetivo_de_persecucion(*objetivo)),
            Comando::UnirseAEjercito { heroe, ejercito, .. } | Comando::UnirseEnCampo { heroe, ejercito } => self.pide_orden(*heroe, TipoOrden::Unirse, Objetivo::Ejercito(*ejercito)),
            Comando::UnirseAConvocatoria { heroe, convocatoria, .. } if self.es_marcado(*heroe) => self.pide_orden(*heroe, TipoOrden::Unirse, Objetivo::Convocatoria(*convocatoria)),
            Comando::UnirseABatalla { heroe, batalla, lado, .. } => self.pide_orden_en_batalla(t, *heroe, *batalla, *lado),
            Comando::AdjuntarCaravana { caravana, ejercito } => self.pide_orden(self.ejercito(*ejercito)?.columna.lider, TipoOrden::Guardar, Objetivo::Caravana(*caravana)),
            Comando::PartirConvocatoria { heroe, caravanas, .. } => caravanas.iter().find_map(|&(k, _)| self.pide_orden(*heroe, TipoOrden::Guardar, Objetivo::Caravana(k))),
            Comando::AsignarEscolta { caravana, heroe, .. } | Comando::EntrarEnCaravana { heroe, caravana } => self.pide_orden(*heroe, TipoOrden::Guardar, Objetivo::Caravana(*caravana)),
            Comando::GuarnecerAvanzada { heroe, avanzada, .. } => self.pide_orden(*heroe, TipoOrden::Guardar, Objetivo::Avanzada(*avanzada)),
            Comando::CederLiderazgo { sucesor, .. } => self.es_marcado(*sucesor).then(|| Respuesta::rechazo(rechazos::MERCENARIO_MARCADO, "un mercenario contratado no recibe el mando de un ejército", self.estado.version)),
            Comando::CrearFaccion { .. }
            | Comando::SolicitarIngreso { .. }
            | Comando::Fundar { .. }
            | Comando::ResponderMudanzaAlFundar { .. }
            | Comando::CancelarFundacionPendiente { .. }
            | Comando::DeclararGuerra { .. }
            | Comando::ConvocarEjercito { .. }
            | Comando::Atacar { declara_guerra: true, .. }
            | Comando::UnirseAConvocatoria { .. }
            | Comando::CambiarResidencia { .. }
            | Comando::ResidirEnCampamento { .. }
            | Comando::DejarResidencia { .. }
            | Comando::ReclutarTropa { .. }
            | Comando::CargarDePlaza { .. }
            | Comando::DejarEnPlaza { .. }
            | Comando::Repostar { .. }
            | Comando::CargarDePueblo { .. }
            | Comando::DejarEnPueblo { .. }
            | Comando::RepostarEnAvanzada { .. }
            | Comando::CargarCaravana { .. }
            | Comando::DescargarCaravana { .. }
            | Comando::DepositarEnAvanzada { .. }
            | Comando::PlantarCerco { .. }
            | Comando::LevantarCerco { .. }
            | Comando::GuarnecerCerco { .. }
            | Comando::RepostarEnCerco { .. }
            | Comando::DepositarEnCerco { .. }
            | Comando::AmpliarAlmacenDeCerco { .. }
            | Comando::ArmarEnCerco { .. }
            | Comando::FijarHoraDeAsalto { .. }
            | Comando::ElegirFinDeCerco { .. }
            | Comando::ColgarEncargo { .. }
            | Comando::AceptarEncargo { .. }
            | Comando::DejarEncargo { .. }
            | Comando::RetirarEncargo { .. }
            | Comando::CobrarEncargo { .. }
            | Comando::PremiarEncargo { .. }
            | Comando::EquiparObjeto { .. }
            | Comando::DesequiparObjeto { .. }
            | Comando::GuardarLoadout { .. }
            | Comando::BorrarLoadout { .. }
            | Comando::CrearEjercito { .. }
            | Comando::MarcharA { .. }
            | Comando::Estacionar { .. }
            | Comando::MarchaForzada { .. }
            | Comando::Reloj(_)
            | Comando::FijarNivelFaccion { .. }
            | Comando::DarCaravanaFundacion { .. }
            | Comando::FijarNivelAsentamiento { .. }
            | Comando::AgrandarZona { .. }
            | Comando::ReclamarParcela { .. }
            | Comando::SoltarParcela { .. }
            | Comando::AnadirEdificio { .. }
            | Comando::QuitarDeCola { .. }
            | Comando::CancelarConstruccion { .. }
            | Comando::MoverEnCola { .. }
            | Comando::MejorarEdificio { .. }
            | Comando::AsignarBuey { .. }
            | Comando::ElegirReceta { .. }
            | Comando::AlternarAutoConstruccion { .. }
            | Comando::AlternarReceta { .. }
            | Comando::PausarConsumo { .. }
            | Comando::ElegirPoliticaAlimentaria { .. }
            | Comando::CelebrarFiesta { .. }
            | Comando::SofocarLevantamiento { .. }
            | Comando::CalibrarReserva { .. }
            | Comando::SolicitarAscenso { .. }
            | Comando::ElegirDecision { .. }
            | Comando::FijarViaRapida { .. }
            | Comando::ColocarOrdenMercado { .. }
            | Comando::CancelarOrdenMercado { .. }
            | Comando::ComerciarEnPlaza { .. }
            | Comando::ComerciarACambio { .. }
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
            | Comando::MoverCargaAparcada { .. }
            | Comando::EnviarCaravanaAlOrigen { .. }
            | Comando::DarRecursos { .. }
            | Comando::DarSuministro { .. }
            | Comando::ComprarEnCampamento { .. }
            | Comando::RepostarEnCampamento { .. }
            | Comando::FijarResidencia { .. }
            | Comando::DarAlmacenPersonal { .. }
            | Comando::MarcarPueblo { .. }
            | Comando::EntregarMateriales { .. }
            | Comando::DestruirPueblo { .. }
            | Comando::CancelarObraDePueblo { .. }
            | Comando::ReponerCarro { .. }
            | Comando::MejorarCarro { .. }
            | Comando::MarcarAldea { .. }
            | Comando::MejorarAldea { .. }
            | Comando::ComprarCabezas { .. }
            | Comando::CrearHeroe { .. }
            | Comando::ReclutarEnCampamento { .. }
            | Comando::RepartirPuntos { .. }
            | Comando::OrdenarEscuadras { .. }
            | Comando::ElegirFormacion { .. }
            | Comando::ReponerCedida { .. }
            | Comando::GuardarObjeto { .. }
            | Comando::SacarObjeto { .. }
            | Comando::ComprarObjeto { .. }
            | Comando::VenderObjeto { .. }
            | Comando::ForjarObjeto { .. }
            | Comando::UsarObjeto { .. }
            | Comando::AsignarGuarnicion { .. }
            | Comando::RetirarGuarnicion { .. }
            | Comando::PasarAViveres { .. }
            | Comando::QuitarEscolta { .. }
            | Comando::RecuperarEscolta { .. }
            | Comando::AnadirMercenarioACaravana { .. }
            | Comando::QuitarMercenarioDeCaravana { .. }
            | Comando::Desconectarse { .. }
            | Comando::CerrarSesion { .. }
            | Comando::Conectarse { .. }
            | Comando::FijarTecnologias { .. }
            | Comando::FijarFaccionDeHeroe { .. }
            | Comando::ColocarHeroe { .. }
            | Comando::HerirHeroe { .. }
            | Comando::SalirAlMundo { .. }
            | Comando::MovilizarEjercito { .. }
            | Comando::SalirDelCampamento { .. }
            | Comando::EntrarEnAsentamiento { .. }
            | Comando::SalirDeAsentamiento { .. }
            | Comando::Guarnecer { .. }
            | Comando::EntrarEnCampamento { .. }
            | Comando::VolverABase { .. }
            | Comando::ResponderPeticionDeUnion { .. }
            | Comando::SepararseDelEjercito { .. }
            | Comando::OrganizarEjercito { .. }
            | Comando::CancelarFormacion { .. }
            | Comando::ResponderPeticionDeConvocatoria { .. }
            | Comando::CambiarSeleccionDeConvocatoria { .. }
            | Comando::SepararseDeConvocatoria { .. }
            | Comando::CancelarConvocatoria { .. }
            | Comando::DejarDePerseguir { .. }
            | Comando::Inspeccionar { .. }
            | Comando::FijarRelacion { .. }
            | Comando::ColocarBandidos { .. }
            | Comando::DarEscuadra { .. }
            | Comando::DarMonedas { .. }
            | Comando::DarFondoMonedas { .. }
            | Comando::ColocarAeda { .. }
            | Comando::FijarControlador { .. }
            | Comando::CancelarBatalla { .. }
            | Comando::BajarseDeBatalla { .. }
            | Comando::ElegirEscuadrasDeBatalla { .. }
            | Comando::RegistrarAsignacion { .. }
            | Comando::ConfirmarInicio { .. }
            | Comando::RegistrarTokens { .. }
            | Comando::RegistrarSalida { .. }
            | Comando::AplicarResultado { .. }
            | Comando::ColocarAvanzada { .. }
            | Comando::EntregarMaterialesAAvanzada { .. }
            | Comando::MejorarAvanzada { .. }
            | Comando::RepararAvanzada { .. }
            | Comando::DestruirAvanzada { .. }
            | Comando::ElegirTropaDeAvanzada { .. }
            | Comando::RetirarDeAvanzada { .. }
            | Comando::CancelarObraDeAvanzada { .. }
            | Comando::VaciarCarro { .. }
            | Comando::EntrarEnPueblo { .. }
            | Comando::SalirDePueblo { .. }
            | Comando::EntrarEnAvanzada { .. }
            | Comando::EntrarEnCerco { .. }
            | Comando::SalirDeCerco { .. }
            | Comando::RetirarDeCerco { .. }
            | Comando::RepararBrecha { .. }
            | Comando::AbrirAsalto { .. }
            | Comando::AjustarHora { .. }
            | Comando::SalirDeAvanzada { .. }
            | Comando::ComprometerRecinto { .. }
            | Comando::MejorarRecinto { .. }
            | Comando::AbandonarRecinto { .. }
            | Comando::ComprarMirada { .. }
            | Comando::ComprarInformePlaza { .. }
            | Comando::ComprarInformeRegion { .. }
            | Comando::ComprarRumor { .. }
            | Comando::Desechar { .. }
            | Comando::GuardarEnAlmacenPersonal { .. }
            | Comando::SacarDelAlmacenPersonal { .. }
            | Comando::ReclamarCaravana { .. }
            | Comando::SoltarCaravana { .. }
            | Comando::LlamarCaravanaACasa { .. }
            | Comando::ResponderLlamadaDeCaravana { .. }
            | Comando::ResponderSolicitud { .. }
            | Comando::AscenderRecluta { .. }
            | Comando::ExpulsarDeFaccion { .. }
            | Comando::FijarPuertaDeFaccion { .. }
            | Comando::FijarBuscaDeFaccion { .. }
            | Comando::CancelarSolicitud { .. }
            | Comando::DejarFaccion { .. }
            | Comando::AsignarRey { .. }
            | Comando::AsignarEmbajador { .. }
            | Comando::DesignarCapital { .. }
            | Comando::RenombrarAsentamiento { .. }
            | Comando::RenombrarPueblo { .. }
            | Comando::ProponerRelacion { .. }
            | Comando::ResponderRelacion { .. }
            | Comando::RetirarRelacion { .. }
            | Comando::ProponerPaz { .. }
            | Comando::RomperRelacion { .. }
            | Comando::ProponerAcuerdoComercial { .. }
            | Comando::RomperAcuerdoComercial { .. }
            | Comando::RebelionVasallo { .. }
            | Comando::AdmitirOtrasFacciones { .. }
            | Comando::AlternarReabastecerAliados { .. }
            | Comando::ConfigurarForja { .. }
            | Comando::AportarARefundacion { .. }
            | Comando::RetirarDeRefundacion { .. }
            | Comando::ComprarCaravanaDeRefundacion { .. }
            | Comando::LanzarCaravanaFundacion { .. }
            | Comando::DesarmarCaravanaFundacion { .. }
            | Comando::AsignarCargoLocal { .. }
            | Comando::FijarPuerta { .. }
            | Comando::VetarJugador { .. }
            | Comando::ProponerAnexion { .. }
            | Comando::ResponderAnexion { .. }
            | Comando::RetirarAnexion { .. }
            | Comando::ProponerFusion { .. }
            | Comando::ResponderFusion { .. }
            | Comando::RetirarFusion { .. }
            | Comando::AbrirAlijo { .. }
            | Comando::PedirAmistad { .. }
            | Comando::ResponderAmistad { .. }
            | Comando::QuitarAmistad { .. }
            | Comando::Bloquear { .. }
            | Comando::Desbloquear { .. }
            | Comando::ReclamarRecompensa { .. }
            | Comando::ElegirRama { .. }
            | Comando::SaltarCapitulo { .. }
            | Comando::FijarMisionesUnicas { .. }
            | Comando::GuarnecerPueblo { .. }
            | Comando::RetirarDePueblo { .. }
            | Comando::CerrarAlmacenACiudadanos { .. }
            | Comando::CerrarReclutamientoACiudadanos { .. }
            | Comando::EncargarCaravana { .. }
            | Comando::TomarOrdenADistancia { .. }
            | Comando::CambiarEncargo { .. }
            | Comando::CancelarEncargo { .. }
            | Comando::DetenerEncargo { .. }
            | Comando::AdoptarTecnologia { .. }
            | Comando::ComprarTecnologiaAeda { .. }
            | Comando::EmpezarEpica { .. }
            | Comando::AbandonarEpica { .. }
            | Comando::ContratarMercenario { .. }
            | Comando::ProrrogarContrato { .. }
            | Comando::OrdenarMercenario { .. }
            | Comando::TerminarOrdenMercenario { .. }
            | Comando::MudarMercenario { .. }
            | Comando::PriorizarSequito { .. }
            | Comando::DespedirMercenario { .. }
            | Comando::ValorarMercenario { .. }
            | Comando::ElegirPremioDeTropa { .. }
            | Comando::ProponerCesion { .. }
            | Comando::ResponderCesion { .. }
            | Comando::AcabarCesion { .. }
            | Comando::ConfigurarRenovacion { .. }
            | Comando::Juramentar { .. }
            | Comando::EquiparAMercenario { .. }
            | Comando::FijarLoadoutDeMercenario { .. }
            | Comando::SoltarEquipoDeMercenario { .. }
            | Comando::SoltarLoadoutDeMercenario { .. }
            | Comando::RecogerDeLaConsigna { .. }
            | Comando::AnadirAlEjercito { .. }
            | Comando::ReponerMercenario { .. }
            | Comando::QuitarDelEjercito { .. }
            | Comando::ElegirPiezaDeMercenario { .. }
            | Comando::RepartirPuntosDeMercenario { .. }
            | Comando::InvitarAGrupo { .. }
            | Comando::ResponderInvitacionGrupo { .. }
            | Comando::PedirEntrarEnGrupo { .. }
            | Comando::ResponderSolicitudGrupo { .. }
            | Comando::SalirDelGrupo { .. }
            | Comando::ExpulsarDelGrupo { .. }
            | Comando::PasarMandoDelGrupo { .. } => None,
        }
    }
}

//! El ticket de una batalla de Unity y sus incorporaciones en el contrato 05 (`BattleTicket`, `IncorporacionBatalla`; 4H T4): lo que BronzeAge le manda a un servidor de batalla y lo que ven los
//! combatientes en `Batalla.ticket`. El ticket de `combate::ciclo` lleva lo que se congeló al abrir (los bandos, el nivel, la experiencia y la moral de cada escuadra, la plaza de un asedio); lo que no
//! puede cambiar mientras dura la batalla —el héroe, sus atributos, su comandante si va en un Séquito (su contrato no acaba mientras combate) y la carga de una caravana apartada— se lee del estado al proyectar.
//!
//! El héroe sale con su clase (la de su arma), su equipo real (las piezas forjadas con sus cifras en `estadisticas`, D13) y en `atributos_efectivos` la base de su clase más sus puntos (D16:
//! lo del equipo lo suma Conquest); las versiones de `CLASES_HEROE` y de `OBJETOS` van en `version_catalogo_heroe` y `version_catalogo_objetos`.
//! El nombre, el género y el avatar son los que eligió al crearlo (el aspecto desde el 2026-11-13); una escuadra no trae
//! habilidades (Unity las saca del nivel) y sí su formación y las que permite la tecnología de su Facción (Heroe_Y_Tropa §10.4, 2026-11-11); `experiencia` y `moral` de una escuadra viajan en puntos (como el contrato de TypeScript), no en milésimas;
//! `version_balance` vale 1 mientras Rust no tenga su numeración y `version_catalogo_tropas` es `VERSION_CATALOGO_TROPAS` (Heroe_Y_Tropa §12); el estandarte y el aspecto de una escuadra
//! viajan vacíos (D20); cada bando y cada participante llevan el sigilo de su estandarte (2026-11-15: el de su Facción, el reservado `bandidos` para los de un campamento y el
//! `neutro` sin Facción); la carga de cada carro es la parte de la carga de la caravana proporcional a su capacidad
//! (`Caravana::carga_por_carro`); el terreno de una batalla fuera de un asedio es el artefacto de mundo (`BattleMapReference`).

use super::propios::{aspecto_de_heroe, atributos, celdas, equipamiento, nombre_de_heroe, sigilo};
use super::{ids, punto};
use crate::estado_combate::OrigenBandidos;
use crate::nucleo::Nucleo;
use combate::caravana::Modalidad;
use combate::ciclo::{Asignacion, BandoDeTicket, Batalla, CaravanaEnBatalla, ClaseCaravana, Contexto, EscuadraEnBatalla, EstructuraOcupable, Incorporacion, MotivoSalida, Participante, PlazaCongelada};
use combate::resolucion::Lado;
use combate::resultado::{Razon, Resultado};
use contrato::v1 as pb;
use militar::heroe::Controlador;

/// La versión del esquema del contrato de batalla que habla este servidor (`SCHEMA_VERSION`).
pub const SCHEMA_VERSION: u32 = 1;

/// Hasta que Rust numere su balance (el contrato de TypeScript lo tomaba de `BALANCE_VERSION`).
const VERSION_POR_DEFECTO: u32 = 1;

/// Milésimas de punto a puntos enteros (la experiencia y la moral de un `SquadSnapshot`).
const MILESIMAS_POR_PUNTO: i64 = 1_000;

pub fn lado(l: Lado) -> pb::LadoId {
    if l == Lado::Atacante {
        pb::LadoId::Atacante
    } else {
        pb::LadoId::Defensor
    }
}

fn escuadra(n: &Nucleo, e: &EscuadraEnBatalla) -> pb::SquadSnapshot {
    let f = &n.estado().reglas.economia.militar.formaciones;
    pb::SquadSnapshot {
        squad_id: ids::escuadra(e.id),
        heroe_id: e.dueno.map(ids::heroe),
        tropa_id: e.tropa.nombre().to_owned(),
        efectivos_autorizados: e.efectivos.max(0) as u32,
        nivel: u32::from(e.nivel),
        experiencia: e.experiencia / MILESIMAS_POR_PUNTO,
        moral: e.moral / MILESIMAS_POR_PUNTO,
        formacion: f.id(e.formacion).to_owned(),
        formaciones_permitidas: f.de_mascara(e.formaciones).into_iter().map(|i| f.id(i).to_owned()).collect(),
        ..Default::default()
    }
}

fn participante(n: &Nucleo, p: &Participante) -> pb::BattleParticipantSnapshot {
    let (h, r) = (n.heroe(p.heroe).map(|h| &h.heroe), &n.estado().reglas.economia.militar);
    pb::BattleParticipantSnapshot {
        heroe_id: ids::heroe(p.heroe),
        faccion_id: p.faccion.map(ids::faccion),
        es_bot: p.controlador == Controlador::Bot,
        heroe: Some(pb::HeroSnapshot {
            display_name: nombre_de_heroe(n, p.heroe),
            class_definition_id: h.map(|h| h.clase(r).to_owned()).unwrap_or_default(),
            nivel: h.map_or(1, |h| h.nivel),
            femenino: aspecto_de_heroe(n, p.heroe).0,
            avatar: Some(aspecto_de_heroe(n, p.heroe).1),
            equipamiento: h.map(|h| equipamiento(&r.objetos, &h.equipo)),
            atributos_efectivos: h.map(|h| atributos(r, h)),
            ..Default::default()
        }),
        escuadras: p.escuadras.iter().map(|e| escuadra(n, e)).collect(),
        sigilo: Some(sigilo_de(n, p.faccion)),
        comandante_id: n.estado().comandante_de(p.heroe).map(ids::heroe),
    }
}

/// El sigilo de la Facción `faccion`; sin Facción (o si ya no existe), el reservado `neutro` del catálogo.
fn sigilo_de(n: &Nucleo, faccion: Option<u32>) -> pb::Sigilo {
    let cat = &n.estado().reglas.economia.politica.sigilo;
    sigilo(faccion.and_then(|f| n.faccion(f)).map_or(&cat.neutro, |f| &f.sigilo))
}

/// `bandidos`: el bando son los bandidos de un campamento (sin Facción ni héroes en una batalla con campamento: el que se ataca o el que acosa). Llevan el sigilo
/// reservado `bandidos`; cualquier otro bando sin Facción, el `neutro`.
fn bando(n: &Nucleo, b: &BandoDeTicket, bandidos: bool) -> pb::BattleSide {
    pb::BattleSide {
        faccion_id: b.faccion.map(ids::faccion),
        capacidad_maxima: b.capacidad as u32,
        participantes: b.participantes.iter().map(|p| participante(n, p)).collect(),
        escuadras_sin_heroe: b.sin_heroe.iter().map(|e| escuadra(n, e)).collect(),
        sigilo: Some(if bandidos { sigilo(&n.estado().reglas.economia.politica.sigilo.bandidos) } else { sigilo_de(n, b.faccion) }),
    }
}

/// ¿Son los bandidos de un campamento? Solo hay campamento en el bloqueo cuando se ataca uno o cuando uno acosa, y entonces el bando sin Facción ni héroes es el suyo.
fn son_bandidos(b: &Batalla, bando: &BandoDeTicket) -> bool {
    b.bloqueo.campamento.is_some() && bando.faccion.is_none() && bando.participantes.is_empty()
}

/// Los carros de una caravana con su id (`"<caravana>:<posición>"`) y su carga. Una caravana que ya no existe no trae carros.
fn carros(n: &Nucleo, caravana: u64) -> Vec<pb::CarroEnBatalla> {
    // La Caravana de Fundación es un solo carro con lo que costó (2026-10-24).
    if let Some(k) = n.estado().fundacion.caravanas.get(&caravana) {
        let carga = pb::Cantidades { por_id: k.contenido.iter().map(|(r, &n)| (r.nombre().to_owned(), n)).collect() };
        return vec![pb::CarroEnBatalla { carro_id: format!("{}:0", ids::caravana(caravana)), carga: Some(carga) }];
    }
    let Some(c) = n.estado().comercio.caravana(caravana) else { return Vec::new() };
    let flota = &n.estado().reglas.economia.comercio.flota;
    c.carga_por_carro(flota)
        .into_iter()
        .enumerate()
        .map(|(i, carga)| pb::CarroEnBatalla { carro_id: format!("{}:{i}", ids::caravana(caravana)), carga: Some(pb::Cantidades { por_id: carga.into_iter().map(|(r, n)| (r.nombre().to_owned(), n)).collect() }) })
        .collect()
}

/// El pueblo o la avanzada ocupables como los pide el contrato: su id y su tipo.
fn ocupable(e: EstructuraOcupable) -> (Option<String>, Option<String>, pb::TipoEstructuraOcupable) {
    match e {
        EstructuraOcupable::Extractor(x) => (Some(ids::pueblo(x)), None, pb::TipoEstructuraOcupable::EstructuraExtractor),
        EstructuraOcupable::Aldea(x) => (Some(ids::pueblo(x)), None, pb::TipoEstructuraOcupable::EstructuraAldea),
        EstructuraOcupable::Atalaya(x) => (None, Some(ids::avanzada(x)), pb::TipoEstructuraOcupable::EstructuraAtalaya),
    }
}

/// Cómo es el pueblo `id` para montarlo en el campo de su batalla; `None` si ya no existe.
fn pueblo_en_batalla(n: &Nucleo, id: u64) -> Option<pb::PuebloEnBatalla> {
    let (_, p) = n.pueblo(id)?;
    let datos = &n.estado().reglas.economia.datos;
    let tipo = if p.es_aldea() { pb::TipoEstructuraOcupable::EstructuraAldea } else { pb::TipoEstructuraOcupable::EstructuraExtractor };
    Some(pb::PuebloEnBatalla { tipo: tipo as i32, nivel: p.nivel, recurso: p.recurso(datos).nombre().to_owned(), cultivo: p.cultivo().map(|c| c.nombre().to_owned()) })
}

/// El pueblo de una estructura ocupable; `None` en una atalaya.
fn pueblo_ocupable(n: &Nucleo, e: EstructuraOcupable) -> Option<pb::PuebloEnBatalla> {
    match e {
        EstructuraOcupable::Extractor(x) | EstructuraOcupable::Aldea(x) => pueblo_en_batalla(n, x),
        EstructuraOcupable::Atalaya(_) => None,
    }
}

pub(super) fn contexto(n: &Nucleo, c: &Contexto) -> pb::ContextoEstrategico {
    use pb::contexto_estrategico::Tipo;
    let tipo = match c {
        Contexto::Asedio { asentamiento } => Tipo::Asedio(pb::ContextoAsedio { asentamiento_id: ids::asentamiento(u64::from(*asentamiento)) }),
        Contexto::CampoAbierto { punto: p, solitarios } => Tipo::CampoAbierto(pb::ContextoCampoAbierto { punto: Some(punto(*p)), solitarios: *solitarios }),
        Contexto::Caravana { caravanas, punto: p, modalidad } => {
            let en_juego = |k: &CaravanaEnBatalla| pb::CaravanaEnJuego { caravana_id: ids::caravana(k.id), carros: carros(n, k.id), lado: lado(k.lado) as i32, clase: if k.clase == ClaseCaravana::Fundacion { pb::ClaseCaravana::Fundacion } else { pb::ClaseCaravana::Comercial } as i32 };
            // La «primera» (compat v1) es la primera caravana defensora.
            let primera = caravanas.iter().find(|k| k.lado == Lado::Defensor);
            Tipo::Caravana(pb::ContextoCaravana {
                caravana_id: primera.map(|k| ids::caravana(k.id)).unwrap_or_default(),
                punto: Some(punto(*p)),
                modalidad: if *modalidad == Modalidad::Disputa { pb::ModalidadCaravana::ModalidadDisputa } else { pb::ModalidadCaravana::ModalidadAguante } as i32,
                carros: primera.map(|k| carros(n, k.id)).unwrap_or_default(),
                caravanas: caravanas.iter().map(en_juego).collect(),
            })
        }
        // (el nivel, del campamento, que sigue en pie mientras dura la batalla)
        Contexto::CampamentoBandidos { campamento, punto: p } => Tipo::CampamentoBandidos(pb::ContextoCampamentoBandidos {
            campamento_id: ids::bandidos(u64::from(*campamento)),
            punto: Some(punto(*p)),
            nivel: n.campamento_de_bandidos(u64::from(*campamento)).map_or(0, |c| u32::from(c.nivel)),
        }),
        // El origen sale del campamento, que sigue en pie mientras dura la batalla (sin él, el de un exterior).
        Contexto::SaqueoCaravana { campamento, nivel, caravanas, punto: p, modalidad } => {
            let origen = n.campamento_de_bandidos(u64::from(*campamento)).map(|c| c.origen);
            Tipo::SaqueoCaravana(pb::ContextoSaqueoCaravana {
                campamento_id: ids::bandidos(u64::from(*campamento)),
                nivel: u32::from(*nivel),
                origen: origen.map_or(pb::OrigenCampamento::NoEspecificado, super::propios::origen_de_campamento) as i32,
                asentamiento_id: origen.and_then(|o| if let OrigenBandidos::Fundacional(a) | OrigenBandidos::Descontento(a) = o { Some(ids::asentamiento(a)) } else { None }),
                punto: Some(punto(*p)),
                modalidad: if *modalidad == Modalidad::Disputa { pb::ModalidadCaravana::ModalidadDisputa } else { pb::ModalidadCaravana::ModalidadAguante } as i32,
                caravanas: caravanas.iter().map(|k| pb::CaravanaEnJuego { caravana_id: ids::caravana(k.id), carros: carros(n, k.id), lado: lado(k.lado) as i32, clase: if k.clase == ClaseCaravana::Fundacion { pb::ClaseCaravana::Fundacion } else { pb::ClaseCaravana::Comercial } as i32 }).collect(),
            })
        }
        Contexto::SaqueoPueblo { pueblo, punto: p } => {
            // Lo que el pueblo no deja llevarse: la fracción protegida de la capacidad de su almacén, del recurso que extrae.
            let e = n.estado();
            let protegido = n.pueblo(*pueblo).map(|(_, v)| {
                let r = v.recurso(&e.reglas.economia.datos);
                (r.nombre().to_owned(), (i128::from(v.almacen.capacidad(r)) * i128::from(e.reglas.economia.combate.numericas.protegida_pueblo) / i128::from(asentamiento::datos::UNO)) as i64)
            });
            Tipo::SaqueoPueblo(pb::ContextoSaqueoPueblo { pueblo_id: ids::pueblo(*pueblo), punto: Some(punto(*p)), protegido: Some(pb::Cantidades { por_id: protegido.into_iter().collect() }), pueblo: pueblo_en_batalla(n, *pueblo) })
        }
        Contexto::IntentoOcupacion { estructura, nivel, nivel_plaza, gravedad, punto: p } => {
            let (pueblo_id, avanzada_id, tipo) = ocupable(*estructura);
            Tipo::IntentoOcupacion(pb::ContextoIntentoOcupacion { pueblo_id, avanzada_id, tipo: tipo as i32, nivel: *nivel, nivel_plaza: *nivel_plaza, gravedad: u32::from(*gravedad), punto: Some(punto(*p)), pueblo: pueblo_ocupable(n, *estructura) })
        }
        Contexto::ContraRebeldes { estructura, nivel, nivel_plaza, gravedad, punto: p, recuperacion } => {
            let (pueblo_id, avanzada_id, tipo) = ocupable(*estructura);
            Tipo::ContraRebeldes(pb::ContextoContraRebeldes { pueblo_id, avanzada_id, tipo: tipo as i32, nivel: *nivel, nivel_plaza: *nivel_plaza, gravedad: u32::from(*gravedad), punto: Some(punto(*p)), recuperacion: *recuperacion, pueblo: pueblo_ocupable(n, *estructura) })
        }
        Contexto::Levantamiento { asentamiento, nivel_plaza, gravedad, campamentos, punto: p } => Tipo::Levantamiento(pb::ContextoLevantamiento {
            asentamiento_id: ids::asentamiento(u64::from(*asentamiento)),
            nivel_plaza: *nivel_plaza,
            gravedad: u32::from(*gravedad),
            campamentos: campamentos.iter().map(|&n| u32::from(n)).collect(),
            punto: Some(punto(*p)),
        }),
        Contexto::Retoma { asentamiento, nivel_plaza, punto: p } => Tipo::Retoma(pb::ContextoRetoma { asentamiento_id: ids::asentamiento(u64::from(*asentamiento)), nivel_plaza: *nivel_plaza, punto: Some(punto(*p)) }),
        Contexto::Avanzada { avanzada, etapa, punto: p } => Tipo::Avanzada(pb::ContextoAvanzada { avanzada_id: ids::avanzada(*avanzada), etapa: etapa.indice() as u32 + 1, punto: Some(punto(*p)) }),
    };
    pb::ContextoEstrategico { tipo: Some(tipo) }
}

fn mapa_de_plaza(plaza: u64, p: &PlazaCongelada) -> pb::SettlementBattleSnapshot {
    pb::SettlementBattleSnapshot {
        settlement_id: ids::asentamiento(plaza),
        layout_version: p.layout_version,
        unidades_por_celda: p.unidades_por_celda,
        edificios: p
            .edificios
            .iter()
            .map(|e| pb::EdificioEnBatalla {
                edificio_id: ids::edificio(plaza, e.id),
                tipo: e.tipo.clone(),
                posicion: Some(punto(e.centro)),
                ancho: e.ancho,
                alto: e.alto,
                nivel_interno: Some(u32::from(e.nivel_interno)),
                estado: match e.estado {
                    asentamiento::edificio::Estado::EnCola => pb::EstadoEdificio::EdificioEnCola,
                    asentamiento::edificio::Estado::EnConstruccion => pb::EstadoEdificio::EdificioEnConstruccion,
                    asentamiento::edificio::Estado::Activo => pb::EstadoEdificio::EdificioActivo,
                } as i32,
                danado: e.danado,
            })
            .collect(),
        recintos: p.recintos.iter().map(|r| pb::RecintoEnBatalla { recinto_id: ids::recinto(plaza, r.id), nivel: u32::from(r.nivel), celdas: celdas(&r.celdas) }).collect(),
    }
}

/// El `BattleTicket` de una batalla, tal como se congeló al abrir (con la revisión vigente).
pub fn ticket(n: &Nucleo, b: &Batalla) -> pb::BattleTicket {
    let t = &b.ticket;
    let cat = &n.estado().reglas.economia.militar.objetos;
    let mapa = match (&t.contexto, &t.plaza) {
        (&Contexto::Asedio { asentamiento }, Some(p)) => pb::battle_ticket::Mapa::MapaAsentamiento(mapa_de_plaza(u64::from(asentamiento), p)),
        _ => {
            let lugar = n.lugar_de_batalla(b);
            let centro = lugar.as_ref().map_or(b.punto, |l| l.0);
            pb::battle_ticket::Mapa::MapaReferencia(pb::BattleMapReference { mapa_id: n.mundo_hash().to_owned(), centro: Some(punto(centro)), recorte: lugar.map(|l| l.1) })
        }
    };
    pb::BattleTicket {
        schema_version: SCHEMA_VERSION,
        battle_id: n.uuid_de_batalla(b.id),
        game_id: n.id_de_partida(),
        ticket_revision: t.revision,
        contexto_estrategico: Some(contexto(n, &t.contexto)),
        atacante: Some(bando(n, &t.atacante, son_bandidos(b, &t.atacante))),
        defensor: Some(bando(n, &t.defensor, son_bandidos(b, &t.defensor))),
        mapa: Some(mapa),
        reglas: Some(pb::BattleRules {
            duracion_maxima_segundos: (t.duracion_maxima / 1_000) as u32,
            version_balance: VERSION_POR_DEFECTO,
            version_catalogo_tropas: n.estado().reglas.economia.militar.version_catalogo_tropas,
            version_catalogo_heroe: cat.version_clases.clone(),
            version_catalogo_objetos: cat.version_objetos.clone(),
        }),
    }
}

/// La batalla resumida para quien no la ve entera (contrato 0.72.0): su contexto, con los carros sin carga, y cuántos héroes hay y caben en cada bando.
pub fn resumen(n: &Nucleo, b: &Batalla) -> pb::ResumenBatalla {
    let mut contexto = contexto(n, &b.ticket.contexto);
    if let Some(pb::contexto_estrategico::Tipo::Caravana(c)) = &mut contexto.tipo {
        c.carros.iter_mut().chain(c.caravanas.iter_mut().flat_map(|k| k.carros.iter_mut())).for_each(|x| x.carga = None);
    }
    if let Some(pb::contexto_estrategico::Tipo::SaqueoCaravana(c)) = &mut contexto.tipo {
        c.caravanas.iter_mut().flat_map(|k| k.carros.iter_mut()).for_each(|x| x.carga = None);
    }
    let bando = |l: Lado| pb::BandoResumido {
        faccion_id: b.ticket.bando(l).faccion.map(ids::faccion),
        heroes: b.heroes_que_combaten().filter(|&h| b.lado_de(h) == Some(l)).count() as u32,
        capacidad_maxima: b.ticket.bando(l).capacidad as u32,
    };
    pb::ResumenBatalla { contexto: Some(contexto), atacante: Some(bando(Lado::Atacante)), defensor: Some(bando(Lado::Defensor)) }
}

/// Quien se unió después del ticket.
pub fn incorporacion(n: &Nucleo, b: &Batalla, i: &Incorporacion) -> pb::IncorporacionBatalla {
    pb::IncorporacionBatalla { ticket_revision: b.ticket.revision, schema_version: SCHEMA_VERSION, battle_id: n.uuid_de_batalla(b.id), secuencia: i.secuencia, lado: lado(i.lado) as i32, participante: Some(participante(n, &i.participante)) }
}

/// La asignación que ganó, **sin los tokens** (`tokens_participante` vacío): lo que ve la administración (`ADMIN`). Los tokens son de cada combatiente (`Batalla.asignacion_propia`).
pub fn asignacion_sin_tokens(n: &Nucleo, b: &Batalla, a: &Asignacion) -> pb::BattleServerAssignment {
    let i = &a.instancia;
    pb::BattleServerAssignment {
        schema_version: SCHEMA_VERSION,
        battle_id: n.uuid_de_batalla(b.id),
        ticket_revision: a.revision,
        intento_asignacion_id: a.intento.clone(),
        instancia: Some(pb::InstanciaDeBatalla { host: i.host.clone(), puerto: u32::from(i.puerto), protocolo: i.protocolo.clone() }),
        tokens_participante: Vec::new(),
        servidor_id: a.servidor.clone(),
    }
}

/// Por qué salió alguien de la batalla.
pub fn motivo(m: MotivoSalida) -> pb::MotivoSalida {
    match m {
        MotivoSalida::NoConectado => pb::MotivoSalida::SalidaNoConectado,
        MotivoSalida::Eliminado => pb::MotivoSalida::SalidaEliminado,
        MotivoSalida::Abandono => pb::MotivoSalida::SalidaAbandono,
        MotivoSalida::Desconexion => pb::MotivoSalida::SalidaDesconexion,
        MotivoSalida::Bajada => pb::MotivoSalida::SalidaBajada,
    }
}

/// Por qué ganó el que ganó.
pub(super) fn razon(r: Razon) -> pb::RazonVictoria {
    match r {
        Razon::ObjetivosCapturados => pb::RazonVictoria::ObjetivosCapturados,
        Razon::Aniquilacion => pb::RazonVictoria::Aniquilacion,
        Razon::TiempoAgotado => pb::RazonVictoria::TiempoAgotado,
        Razon::Rendicion => pb::RazonVictoria::Rendicion,
        Razon::TodosAsegurados => pb::RazonVictoria::TodosAsegurados,
    }
}

/// El resultado aplicado, tal como lo mandó Unity (se guarda entero en la batalla).
pub fn resultado(n: &Nucleo, b: &Batalla, r: &Resultado) -> pb::BattleResult {
    pb::BattleResult {
        schema_version: SCHEMA_VERSION,
        battle_id: n.uuid_de_batalla(b.id),
        result_id: r.resultado_id.clone(),
        ticket_revision: r.revision,
        intento_asignacion_id: r.intento.clone(),
        inicio_ms: r.inicio,
        fin_ms: r.fin,
        ganador: if r.empate { pb::LadoId::LadoNoEspecificado } else { lado(r.ganador) } as i32,
        razon: razon(r.razon) as i32,
        objetivos: r.objetivos.iter().map(|(id, por)| pb::ObjetivoResultado { objetivo_id: id.clone(), capturado_por: por.map(|l| lado(l) as i32) }).collect(),
        por_escuadra: r
            .por_escuadra
            .iter()
            .map(|e| pb::ResultadoEscuadra { squad_id: ids::escuadra(e.escuadra), desplegados: e.desplegados.max(0) as u32, supervivientes_al_cierre: e.supervivientes_al_cierre.max(0) as u32, muertos: e.muertos.max(0) as u32 })
            .collect(),
        por_heroe: r
            .por_heroe
            .iter()
            .map(|h| pb::ResultadoHeroe { heroe_id: ids::heroe(h.heroe), participo: h.participo, sobrevivio_al_cierre: h.sobrevivio_al_cierre, derrotado: h.derrotado })
            .collect(),
        version_servidor: r.version_servidor.clone(),
        carros_perdidos: r.carros_perdidos.clone(),
        empate: r.empate,
    }
}

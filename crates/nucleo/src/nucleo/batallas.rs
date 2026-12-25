use super::combates::{de_su_columna, loadout_en_el_campamento};
use super::contratos::puerta::Desenlace;
use super::*;
use super::progresion::Rival;
use super::botin_de_objetos::Fuente;
use super::rebeldes::Ocupada;
use crate::comando::Implicados;
use crate::estado::{Dato, SucesoBatalla, PRIO_BATALLA, PRIO_SALIDA, SIN_BANDERA};
use crate::estado_cercos::Cerco;
use crate::estado_batallas::entidad_batalla;
use crate::estado_militar::Relacion;
use ::mercenarios::Objetivo;
use combate::botin::{repartir_botin, CarroDeColumna};
use combate::caravana::Modalidad;
use asentamiento::recetas_unicas::receta_activa;
use combate::ciclo::{bloqueos_de, uuid_de_batalla, AscensoCongelado, Asignacion, BandoDeTicket, Batalla, Bloqueo, Bloqueos, CaravanaEnBatalla, ClaseCaravana, Contexto, EdificioCongelado, Efecto, EscuadraEnBatalla, ErrorBatalla, EstructuraOcupable, FaseDeAsalto, Participante, PlazaCongelada, RecintoCongelado, SalidaBatalla, Ticket, Token};
use combate::resolucion::Lado;
use combate::resultado::Resultado as ResultadoDeBatalla;
use combate::seleccion::{orden_de_entrada, Candidato};
use combate::union::{lado_para_unirse, Donde, ErrorUnion, Reparto};
use militar::columna::TipoColumna;
use militar::escuadra::{Contenedor, Escuadra};
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use militar::{sumar, Carga as Mercancia};

type SaqueoConResultado<'a> = Option<(&'a ResultadoDeBatalla, &'a [(u64, usize, Lado)])>;

struct AntesDelCierre {
    heroe: u64,
    lado: Lado,
    monedas: i64,
    experiencia: i64,
    herido_hasta: Option<Instante>,
    columna: Option<u64>,
    carro: Mercancia,
    escuadras: Vec<(u64, (i64, i64))>,
}

const SIN_ID: u64 = 0;

const SIN_HEROE: u64 = 0;

#[derive(Clone, Copy)]
enum Hecho {
    Abierta,
    Refuerzos,
    Asignada,
    EnCurso,
    Salida,
    Revisada,
    Aplicada,
    Cancelada,
    Fallida,
    ConvocatoriaCerrada,
}

impl Hecho {
    fn codigo(self, pve: bool) -> &'static str {
        match (self, pve) {
            (Hecho::Abierta, false) => "batalla.abierta",
            (Hecho::Abierta, true) => "evento_pve.abierta",
            (Hecho::Refuerzos, false) => "batalla.refuerzos",
            (Hecho::Refuerzos, true) => "evento_pve.refuerzos",
            (Hecho::Asignada, false) => "batalla.asignada",
            (Hecho::Asignada, true) => "evento_pve.asignada",
            (Hecho::EnCurso, false) => "batalla.en_curso",
            (Hecho::EnCurso, true) => "evento_pve.en_curso",
            (Hecho::Salida, false) => "batalla.salida",
            (Hecho::Salida, true) => "evento_pve.salida",
            (Hecho::Revisada, false) => "batalla.revisada",
            (Hecho::Revisada, true) => "evento_pve.revisada",
            (Hecho::Aplicada, false) => "batalla.aplicada",
            (Hecho::Aplicada, true) => "evento_pve.aplicada",
            (Hecho::Cancelada, false) => "batalla.cancelada",
            (Hecho::Cancelada, true) => "evento_pve.cancelada",
            (Hecho::Fallida, false) => "batalla.fallida",
            (Hecho::Fallida, true) => "evento_pve.fallida",
            (Hecho::ConvocatoriaCerrada, _) => "batalla.convocatoria_cerrada",
        }
    }
}

fn numero_de_contexto(c: &Contexto) -> i64 {
    match c {
        Contexto::Asedio { .. } => 0,
        Contexto::CampoAbierto { .. } => 1,
        Contexto::Caravana { .. } => 2,
        Contexto::CampamentoBandidos { .. } => 3,
        Contexto::SaqueoPueblo { .. } => 4,
        Contexto::Avanzada { .. } => 5,
        Contexto::SaqueoCaravana { .. } => 6,
        Contexto::IntentoOcupacion { .. } => 7,
        Contexto::ContraRebeldes { .. } => 8,
        Contexto::Levantamiento { .. } => 9,
        Contexto::Retoma { .. } => 10,
        Contexto::Cerco { .. } => 11,
    }
}

fn objetivo_de_contexto(c: &Contexto) -> Vec<(&'static str, i64)> {
    match c {
        Contexto::Asedio { asentamiento, cerco, fase, con_muralla, puerta_abierta, armas: [escalas, arietes, torres] } => {
            let mut d = vec![("plaza", i64::from(*asentamiento))];
            if *cerco != 0 {
                d.extend([("cerco", *cerco as i64), ("fase", *fase as i64), ("conMuralla", i64::from(*con_muralla)), ("puertaAbierta", i64::from(*puerta_abierta)), ("escalas", i64::from(*escalas)), ("arietes", i64::from(*arietes)), ("torres", i64::from(*torres))]);
            }
            d
        }
        Contexto::Cerco { cerco, asentamiento, .. } => vec![("plaza", i64::from(*asentamiento)), ("cerco", *cerco as i64)],
        Contexto::CampoAbierto { solitarios, .. } => vec![("solitarios", i64::from(*solitarios))],
        Contexto::Caravana { modalidad, .. } => vec![("modalidad", i64::from(*modalidad == Modalidad::Aguante))],
        Contexto::CampamentoBandidos { campamento, .. } => vec![("campamento", i64::from(*campamento))],
        Contexto::SaqueoPueblo { pueblo, .. } => vec![("pueblo", *pueblo as i64)],
        Contexto::Avanzada { avanzada, etapa, .. } => vec![("avanzada", *avanzada as i64), ("etapa", etapa.indice() as i64)],
        Contexto::SaqueoCaravana { campamento, nivel, modalidad, .. } => vec![("campamento", i64::from(*campamento)), ("nivel", i64::from(*nivel)), ("modalidad", i64::from(*modalidad == Modalidad::Aguante))],
        Contexto::IntentoOcupacion { estructura, nivel, nivel_plaza, gravedad, .. } => objetivo_de_ocupable(*estructura, *nivel, *nivel_plaza, *gravedad),
        Contexto::ContraRebeldes { estructura, nivel, nivel_plaza, gravedad, recuperacion, .. } => {
            let mut d = objetivo_de_ocupable(*estructura, *nivel, *nivel_plaza, *gravedad);
            d.push(("recuperacion", i64::from(*recuperacion)));
            d
        }
        Contexto::Levantamiento { asentamiento, nivel_plaza, gravedad, .. } => vec![("plaza", i64::from(*asentamiento)), ("nivelPlaza", i64::from(*nivel_plaza)), ("gravedad", i64::from(*gravedad))],
        Contexto::Retoma { asentamiento, nivel_plaza, .. } => vec![("plaza", i64::from(*asentamiento)), ("nivelPlaza", i64::from(*nivel_plaza))],
    }
}

fn objetivo_de_ocupable(estructura: EstructuraOcupable, nivel: u32, nivel_plaza: u32, gravedad: u8) -> Vec<(&'static str, i64)> {
    let (lugar, id, tipo) = match estructura {
        EstructuraOcupable::Extractor(x) => ("pueblo", x, 0),
        EstructuraOcupable::Aldea(x) => ("pueblo", x, 1),
        EstructuraOcupable::Atalaya(x) => ("avanzada", x, 2),
    };
    vec![(lugar, id as i64), ("tipo", tipo), ("nivel", i64::from(nivel)), ("nivelPlaza", i64::from(nivel_plaza)), ("gravedad", i64::from(gravedad))]
}

fn es_de_ataque_fijo(c: &Contexto) -> bool {
    matches!(c, Contexto::SaqueoCaravana { .. } | Contexto::IntentoOcupacion { .. } | Contexto::ContraRebeldes { .. } | Contexto::Levantamiento { .. } | Contexto::Retoma { .. })
}

pub(super) fn paga_solo_experiencia(c: &Contexto) -> bool {
    matches!(c, Contexto::IntentoOcupacion { .. } | Contexto::ContraRebeldes { .. } | Contexto::Levantamiento { .. } | Contexto::Retoma { .. })
}

pub(super) struct Apertura {
    contexto: Contexto,
    punto: Punto,
    iniciada_por: u64,
    pub(super) atacante: BandoDeTicket,
    defensor: BandoDeTicket,
    bloqueo: Bloqueo,
    plaza: Option<PlazaCongelada>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenDeJugador {
    NoExiste,
    NoCombate,
    SinToken,
    Token { instancia: combate::ciclo::Instancia, token: String, expira_en: i64 },
}

fn rechazo_de_batalla(e: ErrorBatalla, v: u64) -> Respuesta {
    use rechazos::*;
    let (codigo, mensaje) = match e {
        ErrorBatalla::NoActiva => (BATALLA_NO_EXISTE, "la batalla no existe o ya no está activa".to_string()),
        ErrorBatalla::YaAsignada => (BATALLA_YA_ASIGNADA, "otro servidor ya tiene esta batalla".into()),
        ErrorBatalla::EnConvocatoria => (BATALLA_EN_CONVOCATORIA, "un asedio en convocatoria no se publica ni se asigna".into()),
        ErrorBatalla::RevisionVieja => (BATALLA_REVISION_VIEJA, "la revisión del ticket no es la vigente".into()),
        ErrorBatalla::EstadoInvalido => (BATALLA_ESTADO_INVALIDO, "el estado de la batalla no admite esta operación".into()),
        ErrorBatalla::ServidorAjeno => (BATALLA_SERVIDOR_AJENO, "no es el servidor de la asignación activa".into()),
        ErrorBatalla::TokenInvalido(h) => (BATALLA_TOKEN_INVALIDO, format!("el héroe {h} no es un humano de esta batalla: no lleva token")),
        ErrorBatalla::NoCombate(h) => (BATALLA_NO_COMBATE, format!("el héroe {h} no combate en esta batalla")),
        ErrorBatalla::LadoLleno => (BATALLA_LADO_LLENO, "ese bando está lleno".into()),
        ErrorBatalla::YaSalio(h) => (BATALLA_YA_SALIO, format!("el héroe {h} ya salió de esta batalla y no vuelve a entrar")),
        ErrorBatalla::YaCombate(h) => (BATALLA_YA_COMBATE, format!("el héroe {h} ya combate en esta batalla")),
        ErrorBatalla::NoPuedeCancelar => (BATALLA_NO_PUEDE_CANCELAR, "solo quien la inició puede cancelarla, y antes de que empiece la partida".into()),
        ErrorBatalla::YaEmpezada => (BATALLA_YA_EMPEZADA, "la partida ya empezó: se sale desde la batalla".into()),
        ErrorBatalla::SalidaInvalida => (BATALLA_SALIDA_INVALIDA, "la salida trae una escuadra que no es del héroe, repetida o que no cierra sobre lo autorizado".into()),
        ErrorBatalla::SalidaIncompleta => (BATALLA_SALIDA_INCOMPLETA, "la salida no nombra todas las escuadras autorizadas del héroe".into()),
        ErrorBatalla::Resultado(e) => (BATALLA_RESULTADO_INVALIDO, format!("resultado inválido: {e:?}")),
        ErrorBatalla::OtroResultado => (BATALLA_OTRO_RESULTADO, "la batalla ya se aplicó con otro resultado".into()),
    };
    Respuesta::rechazo(codigo, mensaje, v)
}

fn rechazo_de_union(e: ErrorUnion, v: u64) -> Respuesta {
    use rechazos::*;
    let (codigo, mensaje) = match e {
        ErrorUnion::NadieDeFuera => (BATALLA_NADIE_DE_FUERA, "en una batalla campal entre ejércitos no entra nadie de fuera".to_string()),
        ErrorUnion::SoloColumnasPersonales => (BATALLA_SOLO_PERSONALES, "una persecución solo admite columnas personales".into()),
        ErrorUnion::LadoObligatorio => (BATALLA_LADO_OBLIGATORIO, "en una persecución hay que elegir bando".into()),
        ErrorUnion::NadieAyudaALosBandidos => (BATALLA_NADIE_AYUDA_A_BANDIDOS, "nadie ayuda a los bandidos".into()),
        ErrorUnion::SinFaccion => (BATALLA_SIN_FACCION, "hace falta Facción para unirse a esta batalla".into()),
        ErrorUnion::NoCombateAqui => (BATALLA_NO_COMBATE_AQUI, "tu Facción no combate aquí".into()),
        ErrorUnion::LadoDistinto(l) => (BATALLA_LADO_DISTINTO, format!("a ti te toca el bando {l:?}")),
        ErrorUnion::HayQueEstarDentro => (BATALLA_INVALIDA, "para defender hay que estar dentro (haber entrado): a la puerta, en el mapa, solo se ataca".into()),
        ErrorUnion::HayQueEstarFuera => (BATALLA_INVALIDA, "para atacar hay que estar fuera, en el mapa: desde dentro de un lugar no se ataca".into()),
    };
    Respuesta::rechazo(codigo, mensaje, v)
}

fn sin_cambios(v: u64) -> Respuesta {
    Respuesta::sin_cambios(v)
}

fn donde_esta(ubicacion: Ubicacion, contexto: &Contexto) -> Donde {
    match (ubicacion, contexto) {
        (Ubicacion::Columna(_), _) => Donde::Fuera,
        (Ubicacion::Asentamiento(a), Contexto::Asedio { asentamiento, .. } | Contexto::Levantamiento { asentamiento, .. }) if a == *asentamiento => Donde::Dentro,
        (Ubicacion::Cerco(x), Contexto::Cerco { cerco, .. }) if x == *cerco => Donde::Dentro,
        (Ubicacion::Cerco(x), Contexto::Asedio { cerco, .. }) if x == *cerco => Donde::Fuera,
        (Ubicacion::Pueblo(x), Contexto::SaqueoPueblo { pueblo, .. }) if x == *pueblo => Donde::Dentro,
        (Ubicacion::Avanzada(x), Contexto::Avanzada { avanzada, .. }) if x == *avanzada => Donde::Dentro,
        (Ubicacion::Pueblo(x), Contexto::IntentoOcupacion { estructura: EstructuraOcupable::Extractor(p) | EstructuraOcupable::Aldea(p), .. }) if x == *p => Donde::Dentro,
        (Ubicacion::Avanzada(x), Contexto::IntentoOcupacion { estructura: EstructuraOcupable::Atalaya(a), .. }) if x == *a => Donde::Dentro,
        _ => Donde::EnOtroLugar,
    }
}

fn escuadra_en_batalla(s: &Escuadra, t: Instante) -> EscuadraEnBatalla {
    EscuadraEnBatalla { id: s.id, tropa: s.tropa, dueno: Some(s.heroe), efectivos: s.cantidad, nivel: s.nivel, experiencia: s.experiencia, moral: s.moral_en(t), formacion: s.formacion, formaciones: 1 }
}

impl Nucleo {
    pub fn batalla(&self, id: u64) -> Option<&Batalla> {
        self.estado.batallas.batallas.get(&id)
    }

    pub fn batallas(&self) -> impl Iterator<Item = &Batalla> {
        self.estado.batallas.batallas.values()
    }

    pub fn batallas_activas(&self) -> impl Iterator<Item = &Batalla> {
        let t = self.estado.ahora;
        self.batallas().filter(move |b| b.activa(t))
    }

    pub(super) fn tocar_batallas_del_lugar(&mut self, lugar: Ubicacion) {
        if matches!(lugar, Ubicacion::Columna(_)) {
            return;
        }
        let suyas: Vec<u64> = self.batallas_activas().filter(|b| donde_esta(lugar, &b.ticket.contexto) != Donde::EnOtroLugar).map(|b| b.id).collect();
        self.tr.tocar_todos(Clase::Batalla, suyas);
    }

    pub fn batallas_pendientes(&self) -> Vec<u64> {
        let t = self.estado.ahora;
        self.batallas().filter(|b| b.pendiente_de_asignar(t)).map(|b| b.id).collect()
    }

    pub fn ticket_publicado(&self, id: u64) -> Option<&Ticket> {
        self.batalla(id).filter(|b| !b.en_convocatoria(self.estado.ahora)).map(|b| &b.ticket)
    }

    pub fn incorporaciones_vigentes(&self, id: u64) -> Vec<&combate::ciclo::Incorporacion> {
        self.batalla(id).map(|b| b.incorporaciones.iter().filter(|i| !b.salio(i.participante.heroe)).collect()).unwrap_or_default()
    }

    pub fn bloqueos(&self) -> Bloqueos {
        let mut b = bloqueos_de(self.batallas(), self.estado.ahora);
        self.bloquear_elecciones(&mut b);
        b
    }

    fn bloquear_elecciones(&self, b: &mut Bloqueos) {
        for c in self.estado.cercos.cercos.values().filter(|c| c.eleccion.is_some()) {
            b.asentamientos.extend(u32::try_from(c.plaza));
            b.cercos.insert(c.id);
        }
    }

    pub fn batalla_sobre(&self, lugar: Ubicacion) -> Option<&Batalla> {
        self.batallas_activas().find(|b| donde_esta(lugar, &b.ticket.contexto) == Donde::Dentro)
    }

    pub fn heroe_en_batalla(&self, heroe: u64) -> bool {
        self.batallas_activas().any(|b| b.heroes_que_combaten().any(|h| h == heroe))
    }

    pub(super) fn tropa_en_batalla(&self, heroe: u64) -> bool {
        self.heroe(heroe).is_some_and(|h| h.heroe.escuadras.iter().any(|e| e.reserva_batalla.is_some()))
    }

    pub fn uuid_de_batalla(&self, id: u64) -> String {
        uuid_de_batalla(&self.id_de_partida(), id)
    }

    pub fn id_de_partida(&self) -> String {
        self.estado.id_partida.clone()
    }

    pub fn id_de_batalla(&self, uuid: &str) -> Option<u64> {
        let hex = uuid.rsplit('-').take(2).collect::<Vec<_>>();
        let id = u64::from_str_radix(&format!("{}{}", hex.get(1)?, hex.first()?), 16).ok()?;
        (self.uuid_de_batalla(id) == uuid).then_some(id)
    }

    pub fn token_de_jugador(&self, heroe: u64, batalla: u64) -> TokenDeJugador {
        let Some(b) = self.batalla(batalla).filter(|b| b.activa(self.estado.ahora)) else { return TokenDeJugador::NoExiste };
        if b.participante(heroe).is_none() {
            return TokenDeJugador::NoCombate;
        }
        match b.asignacion.as_ref().and_then(|a| a.tokens.iter().find(|t| t.heroe == heroe).map(|t| (a, t))) {
            Some((a, t)) => TokenDeJugador::Token { instancia: a.instancia.clone(), token: t.token.clone(), expira_en: t.expira_en },
            None => TokenDeJugador::SinToken,
        }
    }

    pub fn tomar_batallas_retiradas(&mut self) -> Vec<Batalla> {
        std::mem::take(&mut self.retiradas)
    }

    pub(super) fn rechazo_por_batalla(&self, t: Instante, p: &Peticion) -> Option<Respuesta> {
        let eligiendo = self.estado.cercos.cercos.values().any(|c| c.eleccion.is_some());
        if p.admin || !p.comando.lleva_candado() || matches!(p.comando, Comando::ElegirFinDeCerco { .. }) || self.batallas_activas().next().is_none() && !eligiendo {
            return None;
        }
        let mut bloqueos = bloqueos_de(self.batallas(), t);
        self.bloquear_elecciones(&mut bloqueos);
        if matches!(p.comando, Comando::EntrarEnAsentamiento { .. } | Comando::EntrarEnCerco { .. }) {
            for x in self.batallas_activas().filter(|x| x.en_convocatoria(t) && matches!(x.ticket.contexto, Contexto::Asedio { .. })) {
                x.bloqueo.asentamiento.iter().for_each(|a| _ = bloqueos.asentamientos.remove(a));
                x.bloqueo.cerco.iter().for_each(|c| _ = bloqueos.cercos.remove(c));
            }
        }
        let Implicados { heroes, ejercitos, caravanas, mut asentamientos, mut pueblos, mut avanzadas, campamentos, mut cercos } = p.comando.implicados();
        let comercio = &self.estado.comercio;
        if let Comando::CancelarOrdenMercado { orden } = &p.comando {
            asentamientos.extend(comercio.libro.buscar(*orden).map(|o| o.asentamiento as u64));
        }
        let salida = p.comando.es_salida_de_lugar();
        if salida {
            (asentamientos, pueblos, avanzadas, cercos) = Default::default();
        }
        let heroe_bloqueado = |id: u64| {
            let dentro = self.heroe(id).map(|h| h.heroe.presencia.ubicacion);
            let plaza = match dentro {
                Some(Ubicacion::Asentamiento(a)) => Some(a),
                _ => None,
            };
            bloqueos.heroes.contains(&id)
                || (!salida
                    && (bloqueos.heroe_bloqueado(id, plaza) || matches!(dentro, Some(Ubicacion::Pueblo(x)) if bloqueos.pueblos.contains(&x)) || matches!(dentro, Some(Ubicacion::Avanzada(x)) if bloqueos.avanzadas.contains(&x)) || matches!(dentro, Some(Ubicacion::Cerco(x)) if bloqueos.cercos.contains(&x))))
        };
        let actor = self.heroe_de_cuenta(&p.actor).map(|h| h.heroe.id);
        let choca = actor.into_iter().chain(heroes).any(heroe_bloqueado)
            || asentamientos.iter().any(|a| bloqueos.asentamientos.contains(&(*a as u32)))
            || ejercitos.iter().any(|e| bloqueos.ejercitos.contains(e))
            || caravanas.iter().any(|c| bloqueos.caravanas.contains(c))
            || pueblos.iter().any(|x| bloqueos.pueblos.contains(x))
            || avanzadas.iter().any(|x| bloqueos.avanzadas.contains(x))
            || cercos.iter().any(|x| bloqueos.cercos.contains(x))
            || campamentos.iter().any(|c| bloqueos.campamentos.contains(&(*c as u32)));
        choca.then(|| Respuesta::rechazo(rechazos::BATALLA_BLOQUEADO, "lo que tocas está en una batalla: ni se mueve ni recibe órdenes hasta que acabe", self.estado.version))
    }

    fn heroes_de_columna(&self, columna: u64, t: Instante) -> Vec<Participante> {
        let e = &self.estado.ejercitos[&columna];
        e.columna
            .participantes
            .iter()
            .filter_map(|p| self.heroe(p.heroe))
            .filter(|h| !h.heroe.esta_herido(t))
            .map(|h| {
                let suyas = h.heroe.escuadras.iter().filter(|s| s.contenedor == Contenedor::Ejercito(columna) && s.con_soldados());
                self.participante(h, suyas.map(|s| escuadra_en_batalla(s, t)).collect())
            })
            .collect()
    }

    fn participante(&self, h: &HeroeNucleo, escuadras: Vec<EscuadraEnBatalla>) -> Participante {
        let escuadras = escuadras.into_iter().map(|e| self.con_formaciones(e)).collect();
        Participante { heroe: h.heroe.id, faccion: h.faccion, controlador: h.heroe.controlador, escuadras }
    }

    pub(crate) fn formaciones_de_faccion(&self, faccion: Option<u32>) -> u32 {
        self.estado.reglas.economia.militar.formaciones.mascara(|tec| faccion.is_some_and(|f| self.estado.tiene_tecnologia(f, tec)))
    }

    fn con_formaciones(&self, e: EscuadraEnBatalla) -> EscuadraEnBatalla {
        let faccion = e.dueno.and_then(|h| self.estado.militar.heroes.get(&h)).and_then(|h| h.faccion);
        let formaciones = self.formaciones_de_faccion(faccion);
        e.con_formaciones(formaciones)
    }

    fn bando_de_columna(&self, columna: u64, t: Instante) -> BandoDeTicket {
        BandoDeTicket::nuevo(self.estado.ejercitos[&columna].columna.faccion, self.heroes_de_columna(columna, t), vec![])
    }

    fn caravanas_de_columna(&self, columna: u64, lado: Lado) -> Vec<CaravanaEnBatalla> {
        let comerciales = self.estado.ejercitos[&columna].caravanas_adjuntas.iter().filter_map(|&k| self.estado.comercio.caravana(k)).map(|k| CaravanaEnBatalla { id: k.id, carros: k.carros.len(), lado, clase: ClaseCaravana::Comercial });
        let fundacion = self.estado.fundacion.de_columna(columna).map(|id| CaravanaEnBatalla { id, carros: 1, lado, clase: ClaseCaravana::Fundacion });
        comerciales.chain(fundacion).collect()
    }

    pub(super) fn apertura_de_columna(&self, t: Instante, heroe: u64, id: u64, x: u64) -> Apertura {
        let punto = self.estado.ejercitos[&x].posicion_en(t);
        let solitarios = self.estado.ejercitos[&id].columna.tipo == TipoColumna::Personal;
        let caravanas = [self.caravanas_de_columna(id, Lado::Atacante), self.caravanas_de_columna(x, Lado::Defensor)].concat();
        let (contexto, bloqueadas) = if caravanas.iter().any(|k| k.clase == ClaseCaravana::Fundacion) {
            let modalidad = combate::caravana::modalidad_de(self.zona_en(punto, self.estado.ejercitos[&x].columna.faccion));
            let ids = caravanas.iter().map(|k| k.id).collect();
            (Contexto::Caravana { caravanas, punto, modalidad }, ids)
        } else {
            (Contexto::CampoAbierto { punto, solitarios }, vec![])
        };
        Apertura {
            contexto,
            punto,
            iniciada_por: heroe,
            atacante: self.bando_de_columna(id, t),
            defensor: self.bando_de_columna(x, t),
            bloqueo: Bloqueo { ejercitos: vec![id, x], caravanas: bloqueadas, ..Default::default() },
            plaza: None,
        }
    }

    pub(super) fn apertura_de_caravana(&self, t: Instante, heroe: u64, id: u64, x: u64, punto: Punto, modalidad: Modalidad) -> Apertura {
        let k = self.estado.comercio.caravana(x).expect("existe");
        let escolta: Vec<EscuadraEnBatalla> = k.escolta.iter().filter_map(|c| self.escuadra(c.id).map(|(_, s)| s)).filter(|s| s.con_soldados()).map(|s| escuadra_en_batalla(s, t)).collect();
        let columnas_mercenarias = self.columnas_de_la_escolta(x);
        let mercenarios: Vec<Participante> = columnas_mercenarias.iter().flat_map(|&c| self.heroes_de_columna(c, t)).collect();
        let sin_heroe = if escolta.is_empty() && mercenarios.is_empty() {
            let (tropa, efectivos) = self.estado.reglas.economia.combate.batalla.carreteros;
            vec![EscuadraEnBatalla::sin_dueno(SIN_ID, tropa, efectivos)]
        } else {
            escolta
        };
        let faccion = self.estado.asentamientos.get(&(k.origen as u64)).map(|a| a.faccion);
        Apertura {
            contexto: Contexto::Caravana { caravanas: vec![CaravanaEnBatalla { id: x, carros: k.carros.len(), lado: Lado::Defensor, clase: ClaseCaravana::Comercial }], punto, modalidad },
            punto,
            iniciada_por: heroe,
            atacante: self.bando_de_columna(id, t),
            defensor: BandoDeTicket::nuevo(faccion, mercenarios, sin_heroe),
            bloqueo: Bloqueo { ejercitos: std::iter::once(id).chain(columnas_mercenarias).collect(), caravanas: vec![x], ..Default::default() },
            plaza: None,
        }
    }

    pub(super) fn apertura_de_fundacion(&self, t: Instante, heroe: u64, id: u64, x: u64, punto: Punto, modalidad: Modalidad) -> Apertura {
        let (tropa, efectivos) = self.estado.reglas.economia.combate.batalla.carreteros;
        Apertura {
            contexto: Contexto::Caravana { caravanas: vec![CaravanaEnBatalla { id: x, carros: 1, lado: Lado::Defensor, clase: ClaseCaravana::Fundacion }], punto, modalidad },
            punto,
            iniciada_por: heroe,
            atacante: self.bando_de_columna(id, t),
            defensor: BandoDeTicket::nuevo(self.estado.fundacion.caravanas[&x].faccion, vec![], vec![EscuadraEnBatalla::sin_dueno(SIN_ID, tropa, efectivos)]),
            bloqueo: Bloqueo { ejercitos: vec![id], caravanas: vec![x], ..Default::default() },
            plaza: None,
        }
    }

    pub(super) fn apertura_de_campamento(&self, t: Instante, heroe: u64, id: u64, x: u64) -> Apertura {
        let c = &self.estado.combate.bandidos[&x];
        Apertura {
            contexto: Contexto::CampamentoBandidos { campamento: x as u32, punto: c.posicion },
            punto: c.posicion,
            iniciada_por: heroe,
            atacante: self.bando_de_columna(id, t),
            defensor: BandoDeTicket::nuevo(None, vec![], vec![]),
            bloqueo: Bloqueo { ejercitos: vec![id], campamento: Some(x as u32), ..Default::default() },
            plaza: None,
        }
    }

    pub(super) fn acoso_ya_jugado(&self, campamento: u64, columna: u64) -> bool {
        self.batallas().any(|b| b.iniciada_por == SIN_HEROE && b.bloqueo.campamento == Some(campamento as u32) && b.bloqueo.ejercitos.contains(&columna))
    }

    pub(super) fn apertura_de_saqueo(&self, t: Instante, campamento: u64, columna: Option<u64>, caravanas: &[u64], fundacion: Option<u64>, punto: Punto) -> Apertura {
        let (defensor, ejercitos) = match columna {
            Some(c) => (self.bando_de_columna(c, t), vec![c]),
            None => {
                let k = self.estado.comercio.caravana(caravanas[0]).expect("es presa");
                let cedida = k.escolta.iter().filter_map(|c| self.escuadra(c.id).map(|(_, s)| s)).filter(|s| s.con_soldados()).map(|s| escuadra_en_batalla(s, t)).collect();
                let columnas: Vec<u64> = self.columnas_de_la_escolta(k.id).into_iter().filter(|c| self.estado.ejercitos.get(c).is_some_and(|e| !e.en_batalla)).collect();
                let mercenarios = columnas.iter().flat_map(|&c| self.heroes_de_columna(c, t)).collect();
                (BandoDeTicket::nuevo(self.estado.asentamientos.get(&(k.origen as u64)).map(|a| a.faccion), mercenarios, cedida), columnas)
            }
        };
        let comerciales = caravanas.iter().filter_map(|&k| self.estado.comercio.caravana(k)).map(|k| CaravanaEnBatalla { id: k.id, carros: k.carros.len(), lado: Lado::Defensor, clase: ClaseCaravana::Comercial });
        let en_juego = comerciales.chain(fundacion.map(|x| CaravanaEnBatalla { id: x, carros: 1, lado: Lado::Defensor, clase: ClaseCaravana::Fundacion })).collect();
        let modalidad = combate::caravana::modalidad_de(self.zona_en(punto, defensor.faccion));
        Apertura {
            contexto: Contexto::SaqueoCaravana { campamento: campamento as u32, nivel: self.estado.combate.bandidos[&campamento].nivel, caravanas: en_juego, punto, modalidad },
            punto,
            iniciada_por: SIN_HEROE,
            atacante: BandoDeTicket::nuevo(None, vec![], vec![]),
            defensor,
            bloqueo: Bloqueo { ejercitos, caravanas: caravanas.iter().copied().chain(fundacion).collect(), campamento: Some(campamento as u32), ..Default::default() },
            plaza: None,
        }
    }

    pub(super) fn apertura_de_intento(&self, t: Instante, plaza: u64, estructura: EstructuraOcupable, nivel: u32, gravedad: u8, punto: Punto) -> Apertura {
        let a = &self.estado.asentamientos[&plaza];
        let (faccion, nivel_plaza) = (a.faccion, a.economia.nivel);
        let (serie, jugadores, bloqueo) = match estructura {
            EstructuraOcupable::Extractor(x) | EstructuraOcupable::Aldea(x) => {
                let serie = self.estado.combate.guarniciones.get(&x).map(|g| &g.escuadra).into_iter().collect::<Vec<_>>();
                (serie, self.guarnicion_de_jugadores_de_pueblo(x), Bloqueo { pueblo: Some(x), ..Default::default() })
            }
            EstructuraOcupable::Atalaya(x) => (self.guarnicion_de_serie_de_avanzada(x).iter().collect(), self.guarnicion_de_jugadores_de_avanzada(x), Bloqueo { avanzada: Some(x), ..Default::default() }),
        };
        let serie = serie.into_iter().filter(|s| s.con_soldados()).map(|s| EscuadraEnBatalla { dueno: None, ..escuadra_en_batalla(s, t) });
        let jugadores = jugadores.into_iter().filter(|s| s.con_soldados()).map(|s| escuadra_en_batalla(s, t));
        Apertura {
            contexto: Contexto::IntentoOcupacion { estructura, nivel, nivel_plaza, gravedad, punto },
            punto,
            iniciada_por: SIN_HEROE,
            atacante: BandoDeTicket::nuevo(None, vec![], vec![]),
            defensor: BandoDeTicket::nuevo(Some(faccion), vec![], serie.chain(jugadores).collect()),
            bloqueo,
            plaza: None,
        }
    }

    pub(super) fn apertura_de_levantamiento(&self, t: Instante, plaza: u64) -> Apertura {
        let a = &self.estado.asentamientos[&plaza];
        let (faccion, nivel_plaza, punto) = (a.faccion, a.economia.nivel_actual(), a.posicion);
        let gravedad = self.estado.reglas.economia.datos.orden.cadencias.gravedad(a.economia.orden.efectivo);
        let campamentos = self.descontentos_de(plaza).filter_map(|id| self.estado.combate.bandidos.get(&id)).map(|c| c.nivel).collect();
        let guarnicion = self.escuadras_de_guarnicion(plaza).into_iter().filter(|s| s.con_soldados()).map(|s| escuadra_en_batalla(s, t));
        Apertura {
            contexto: Contexto::Levantamiento { asentamiento: plaza as u32, nivel_plaza, gravedad, campamentos, punto },
            punto,
            iniciada_por: SIN_HEROE,
            atacante: BandoDeTicket::nuevo(None, vec![], vec![]),
            defensor: BandoDeTicket::nuevo(Some(faccion), vec![], guarnicion.collect()),
            bloqueo: Bloqueo { asentamiento: Some(plaza as u32), ..Default::default() },
            plaza: Some(self.plaza_congelada(t, plaza)),
        }
    }

    pub(super) fn apertura_contra_rebeldes(&self, t: Instante, heroe: u64, columna: u64, o: &Ocupada, recuperacion: bool) -> Apertura {
        let &Ocupada { estructura, nivel, nivel_plaza, gravedad, punto, .. } = o;
        let bloqueo = match estructura {
            EstructuraOcupable::Extractor(x) | EstructuraOcupable::Aldea(x) => Bloqueo { ejercitos: vec![columna], pueblo: Some(x), ..Default::default() },
            EstructuraOcupable::Atalaya(x) => Bloqueo { ejercitos: vec![columna], avanzada: Some(x), ..Default::default() },
        };
        Apertura {
            contexto: Contexto::ContraRebeldes { estructura, nivel, nivel_plaza, gravedad, punto, recuperacion },
            punto,
            iniciada_por: heroe,
            atacante: self.bando_de_columna(columna, t),
            defensor: BandoDeTicket::nuevo(None, vec![], vec![]),
            bloqueo,
            plaza: None,
        }
    }

    pub(super) fn apertura_de_retoma(&self, t: Instante, heroe: u64, columna: u64, plaza: u64, nivel_plaza: u32, punto: Punto) -> Apertura {
        Apertura {
            contexto: Contexto::Retoma { asentamiento: plaza as u32, nivel_plaza, punto },
            punto,
            iniciada_por: heroe,
            atacante: self.bando_de_columna(columna, t),
            defensor: BandoDeTicket::nuevo(None, vec![], vec![]),
            bloqueo: Bloqueo { ejercitos: vec![columna], asentamiento: Some(plaza as u32), ..Default::default() },
            plaza: Some(self.plaza_congelada(t, plaza)),
        }
    }

    pub(super) fn apertura_de_asalto(&self, c: &Cerco, t: Instante) -> Apertura {
        let a = &self.estado.asentamientos[&c.plaza];
        let plaza = c.plaza as u32;
        let fase = match c.cita {
            Some(x) if x.fases == 2 && x.fase == 0 => FaseDeAsalto::Murallas,
            Some(x) if x.fases == 2 => FaseDeAsalto::Interior,
            _ => FaseDeAsalto::Unica,
        };
        let con_muralla = !self.recintos_en_pie(c.plaza).is_empty();
        let guarnicion = self.escuadras_de_guarnicion(c.plaza).into_iter().filter(|s| s.con_soldados() && !self.salio_despues(s.heroe, c.plantado_en));
        Apertura {
            contexto: Contexto::Asedio { asentamiento: plaza, cerco: c.id, fase, con_muralla, puerta_abierta: self.puerta_abierta(c.plaza), armas: if fase == FaseDeAsalto::Interior { [0; 3] } else { c.armas } },
            punto: a.posicion,
            iniciada_por: SIN_HEROE,
            atacante: BandoDeTicket::nuevo(Some(c.atacante), vec![], vec![]),
            defensor: BandoDeTicket::nuevo(Some(a.faccion), vec![], guarnicion.map(|s| escuadra_en_batalla(s, t)).collect()),
            bloqueo: Bloqueo { asentamiento: Some(plaza), cerco: Some(c.id), ..Default::default() },
            plaza: Some(self.plaza_congelada(t, c.plaza)),
        }
    }

    fn plaza_congelada(&self, t: Instante, plaza: u64) -> PlazaCongelada {
        let a = &self.estado.asentamientos[&plaza];
        let catalogo = &self.estado.reglas.economia.datos.catalogo;
        let celda = trazado::CELDA_UL;
        let vista = self.vista_ciudad(plaza).expect("una plaza en batalla tiene ciudad");
        let edificios = vista.piezas.iter().filter_map(|p| {
            let e = a.economia.edificio(p.id)?;
            Some(EdificioCongelado {
                id: p.id,
                tipo: p.tipo.nombre().to_owned(),
                centro: p.centro,
                ancho: (p.rect.ancho / celda) as u32,
                alto: (p.rect.alto / celda) as u32,
                nivel_interno: e.nivel_interno,
                estado: e.estado,
                danado: e.danado,
                receta: receta_activa(catalogo, e).map(|r| r.nombre().to_owned()),
                buey: e.buey,
                mejorando: e.mejora.is_some(),
                frente: p.frente,
            })
        });
        let brechas = self.brechas_abiertas(plaza);
        let recintos = self.recintos_en_pie(plaza).into_iter().map(|r| {
            let suyas = brechas.iter().filter(|b| b.recinto == r.id && (b.desde as usize) < r.celdas.len()).map(|b| (b.desde, b.celdas.min(u32::try_from(r.celdas.len()).expect("las celdas de un recinto caben en u32") - b.desde))).collect();
            RecintoCongelado { id: r.id, nivel: r.nivel, celdas: r.celdas, brechas: suyas }
        });
        let ascenso = a.economia.ascenso.map(|x| AscensoCongelado { nivel_objetivo: x.nivel_objetivo, avance: u32::try_from(((t - x.iniciado_en) * 1_000 / (x.completa_en - x.iniciado_en).max(1)).clamp(0, 1_000)).unwrap_or(0) });
        PlazaCongelada {
            layout_version: trazado::LAYOUT_VERSION,
            unidades_por_celda: celda as u32,
            edificios: edificios.collect(),
            recintos: recintos.collect(),
            radio_ul: vista.radio_ul,
            nivel: a.economia.nivel,
            era: a.estilo.era,
            grado: a.estilo.grado,
            ascenso,
            por_levantar: self.celdas_por_levantar(plaza),
            calles: vista.calles,
            caminos: vista.caminos,
        }
    }

    fn defensor_de_dentro(&self, t: Instante, h: &HeroeNucleo, dentro: Ubicacion) -> Participante {
        let en_su_plaza = matches!(dentro, Ubicacion::Asentamiento(a) if h.heroe.residencia == Some(Residencia::Asentamiento(a)));
        let escuadras = if en_su_plaza { loadout_en_el_campamento(h) } else { de_su_columna(h) };
        self.participante(h, escuadras.into_iter().map(|s| escuadra_en_batalla(s, t)).collect())
    }

    pub(super) fn apertura_de_pueblo(&self, t: Instante, heroe: u64, id: u64, pueblo: u64, madre: u64, punto: Punto) -> Apertura {
        let g = &self.estado.combate.guarniciones[&pueblo].escuadra;
        let mineros = Some(g).filter(|s| s.con_soldados()).map(|s| EscuadraEnBatalla { dueno: None, ..escuadra_en_batalla(s, t) });
        let jugadores = self.guarnicion_de_jugadores_de_pueblo(pueblo).into_iter().filter(|s| s.con_soldados()).map(|s| escuadra_en_batalla(s, t));
        let faccion = self.estado.asentamientos[&madre].faccion;
        Apertura {
            contexto: Contexto::SaqueoPueblo { pueblo, punto },
            punto,
            iniciada_por: heroe,
            atacante: self.bando_de_columna(id, t),
            defensor: BandoDeTicket::nuevo(Some(faccion), vec![], mineros.into_iter().chain(jugadores).collect()),
            bloqueo: Bloqueo { ejercitos: vec![id], pueblo: Some(pueblo), ..Default::default() },
            plaza: None,
        }
    }

    pub(super) fn apertura_de_avanzada(&self, t: Instante, heroe: u64, id: u64, avanzada: u64, madre: u64) -> Apertura {
        let (_, v) = self.avanzada(avanzada).expect("existe");
        let serie = self.guarnicion_de_serie_de_avanzada(avanzada).iter().filter(|s| s.con_soldados()).map(|s| EscuadraEnBatalla { dueno: None, ..escuadra_en_batalla(s, t) });
        let jugadores = self.guarnicion_de_jugadores_de_avanzada(avanzada).into_iter().filter(|s| s.con_soldados()).map(|s| escuadra_en_batalla(s, t));
        let faccion = self.estado.asentamientos[&madre].faccion;
        Apertura {
            contexto: Contexto::Avanzada { avanzada, etapa: v.etapa, punto: v.posicion },
            punto: v.posicion,
            iniciada_por: heroe,
            atacante: self.bando_de_columna(id, t),
            defensor: BandoDeTicket::nuevo(Some(faccion), vec![], serie.chain(jugadores).collect()),
            bloqueo: Bloqueo { ejercitos: vec![id], avanzada: Some(avanzada), ..Default::default() },
            plaza: None,
        }
    }

    pub(super) fn apertura_de_salida(&self, t: Instante, heroe: u64, id: u64, cerco: u64) -> Apertura {
        let c = self.cerco(cerco).expect("existe");
        let guarnicion = self.guarnicion_de_jugadores_de_cerco(cerco).into_iter().filter(|s| s.con_soldados()).map(|s| escuadra_en_batalla(s, t));
        Apertura {
            contexto: Contexto::Cerco { cerco, asentamiento: u32::try_from(c.plaza).expect("id de plaza"), punto: c.posicion },
            punto: c.posicion,
            iniciada_por: heroe,
            atacante: self.bando_de_columna(id, t),
            defensor: BandoDeTicket::nuevo(Some(c.atacante), vec![], guarnicion.collect()),
            bloqueo: Bloqueo { ejercitos: vec![id], cerco: Some(cerco), ..Default::default() },
            plaza: None,
        }
    }

    pub(super) fn abrir_batalla(&mut self, t: Instante, ap: Apertura) -> u64 {
        self.abrir_batalla_hasta(t, ap, None)
    }

    pub(super) fn abrir_batalla_hasta(&mut self, t: Instante, mut ap: Apertura, convocatoria: Option<Instante>) -> u64 {
        let cr = self.estado.reglas.economia.combate.clone();
        let id = self.nuevo_id();
        for e in ap.atacante.sin_heroe.iter_mut().chain(ap.defensor.sin_heroe.iter_mut()).filter(|e| e.id == SIN_ID) {
            e.id = self.nuevo_id();
        }
        for bando in [&mut ap.atacante, &mut ap.defensor] {
            let sin_heroe = std::mem::take(&mut bando.sin_heroe);
            bando.sin_heroe = sin_heroe.into_iter().map(|e| self.con_formaciones(e)).collect();
        }
        for bando in [&mut ap.atacante, &mut ap.defensor] {
            if bando.participantes.iter().any(|p| p.controlador == Controlador::Humano) {
                let candidato = |p: &Participante| {
                    let h = &self.heroe(p.heroe)?.heroe;
                    let suyas: Vec<&Escuadra> = h.escuadras.iter().filter(|s| p.escuadras.iter().any(|e| e.id == s.id)).collect();
                    Some(Candidato::de(&cr, h, &suyas, self.puesto_en_sequito(h.id)))
                };
                let orden = orden_de_entrada(&bando.participantes.iter().filter_map(candidato).collect::<Vec<_>>());
                bando.participantes.sort_by_key(|p| orden.iter().position(|&h| h == p.heroe));
            }
        }
        let ticket = Ticket { plaza: ap.plaza, ..Ticket::nuevo(&cr, ap.contexto, ap.atacante, ap.defensor) };
        let mut b = Batalla::abrir(&cr, id, ap.iniciada_por, ap.punto, ticket, ap.bloqueo, t);
        if let Some(h) = convocatoria {
            (b.convocatoria_hasta, b.expira_en) = (Some(h), h + cr.batalla.plazo_asignacion);
        }
        debug_assert!(b.escuadras_con_candado().iter().all(|&s| self.escuadra(s).is_none_or(|(_, x)| x.reserva_batalla.is_none())), "una escuadra del ticket ya está en otra batalla");
        debug_assert!(b.bloqueo.ejercitos.iter().all(|c| self.estado.ejercitos.get(c).is_none_or(|e| !e.en_batalla)), "una columna del ticket ya está en otra batalla");
        b.procedencias = self.procedencias_de(t, &b);
        self.reservar(&b.escuadras_con_candado(), Some(id));
        for c in &b.bloqueo.ejercitos {
            self.apartar_columna(t, *c);
        }
        for k in &b.bloqueo.caravanas {
            self.apartar_caravana(t, *k);
        }
        self.estado.batallas.batallas.insert(id, b);
        self.tr.tocar(Clase::Batalla, id);
        self.tocar_lo_disputado(id);
        self.programar_batalla(id);
        self.hecho_de_batalla(t, id, Hecho::Abierta, None);
        self.batalla_abierta(id);
        id
    }

    fn ejercito_atacado(b: &Batalla) -> Option<u64> {
        let hay_dos = match &b.ticket.contexto {
            Contexto::CampoAbierto { .. } => true,
            Contexto::Caravana { caravanas, .. } => b.bloqueo.campamento.is_none() && caravanas.iter().any(|k| k.clase == ClaseCaravana::Fundacion),
            _ => false,
        };
        b.bloqueo.ejercitos.get(1).copied().filter(|_| hay_dos)
    }

    fn procedencias_de(&self, t: Instante, b: &Batalla) -> [Option<Punto>; 2] {
        let columna = |id: Option<&u64>| id.and_then(|id| self.estado.ejercitos.get(id)).and_then(|e| super::lugar::procedencia_en(&e.plan, t));
        let caravana = |id: Option<&u64>| {
            let id = *id?;
            match self.estado.comercio.caravana(id) {
                Some(k) if k.estado == comercio::caravana::EstadoCaravana::Adjunta => self.estado.ejercitos.values().find(|e| e.caravanas_adjuntas.contains(&id)).and_then(|e| super::lugar::procedencia_en(&e.plan, t)),
                Some(k) => k.plan.as_ref().and_then(|p| super::lugar::procedencia_en(p, t)),
                None => match &self.estado.fundacion.caravanas.get(&id)?.situacion {
                    crate::estado_fundacion::Situacion::Retornando(p) => super::lugar::procedencia_en(p, t),
                    _ => None,
                },
            }
        };
        let ej = &b.bloqueo.ejercitos;
        match &b.ticket.contexto {
            Contexto::CampoAbierto { .. } => [columna(ej.first()), columna(ej.get(1))],
            Contexto::CampamentoBandidos { .. } => [columna(ej.first()), None],
            Contexto::SaqueoCaravana { .. } => [None, match b.bloqueo.ejercitos.first().filter(|c| self.estado.ejercitos.get(c).is_some_and(|e| e.caravanas_adjuntas.iter().any(|k| b.bloqueo.caravanas.contains(k)) || self.estado.fundacion.de_columna(e.id).is_some())) {
                Some(c) => columna(Some(c)),
                None => caravana(b.bloqueo.caravanas.first()),
            }],
            Contexto::Caravana { caravanas, .. } => {
                let defensora = caravanas.iter().find(|k| k.lado == Lado::Defensor).map(|k| k.id);
                [columna(ej.first()), match Self::ejercito_atacado(b) { Some(e) => columna(Some(&e)), None => caravana(defensora.as_ref()) }]
            }
            _ => [None, None],
        }
    }

    pub(super) fn abrir_batalla_de_ataque(&mut self, t: Instante, ap: Apertura, guerra: Option<(u32, u32)>) {
        if let Some((a, b)) = guerra {
            self.declarar_guerra(t, a, b);
        }
        self.abrir_batalla(t, ap);
    }

    fn reservar(&mut self, escuadras: &[u64], batalla: Option<u64>) {
        for h in self.estado.militar.heroes.values_mut() {
            if h.heroe.escuadras.iter().any(|s| escuadras.contains(&s.id)) {
                self.tr.tocar(Clase::Heroe, h.heroe.id);
            }
            for s in h.heroe.escuadras.iter_mut().filter(|s| escuadras.contains(&s.id)) {
                s.reserva_batalla = batalla;
            }
        }
    }

    fn escuadra_mut(&mut self, id: u64) -> Option<&mut Escuadra> {
        let h = self.estado.militar.heroes.values_mut().find(|h| h.heroe.escuadras.iter().any(|e| e.id == id))?;
        self.tr.tocar(Clase::Heroe, h.heroe.id);
        h.heroe.escuadra_mut(id)
    }

    fn programar_batalla(&mut self, id: u64) {
        let t = self.estado.ahora;
        let Some(b) = self.estado.batallas.batallas.get(&id) else { return };
        let (cerrada, expira_en, convocatoria, retirada) = (b.cerrada(), b.expira_en, b.convocatoria_hasta, b.cerrada_en.unwrap_or(t) + self.estado.reglas.economia.combate.batalla.conservar_cerradas);
        let entidad = entidad_batalla(id);
        self.estado.generaciones.subir(entidad);
        let clave = self.estado.generaciones.clave(entidad);
        if cerrada {
            self.estado.cola.programar(retirada, PRIO_BATALLA, clave, Carga::Batalla(SucesoBatalla::Retira));
            self.tocar_lo_disputado(id);
            return;
        }
        if let Some(h) = convocatoria.filter(|&h| h > t) {
            self.estado.cola.programar(h, PRIO_BATALLA, clave, Carga::Batalla(SucesoBatalla::FinConvocatoria));
        }
        self.estado.cola.programar(expira_en.max(t), PRIO_BATALLA, clave, Carga::Batalla(SucesoBatalla::Vence));
    }

    fn tocar_lo_disputado(&mut self, id: u64) {
        let Some(b) = self.estado.batallas.batallas.get(&id) else { return };
        let (plaza, pueblo, avanzada, cerco) = (b.bloqueo.asentamiento, b.bloqueo.pueblo, b.bloqueo.avanzada, b.bloqueo.cerco);
        if let Some(cerco) = cerco {
            self.tr.tocar(Clase::Cerco, cerco);
        }
        if let Some(plaza) = plaza {
            self.tr.tocar(Clase::Asentamiento, u64::from(plaza));
        }
        if let Some(pueblo) = pueblo {
            self.tr.tocar(Clase::Pueblo, pueblo);
        }
        if let Some(avanzada) = avanzada {
            self.tr.tocar(Clase::Avanzada, avanzada);
        }
    }

    fn hecho_de_batalla(&mut self, t: Instante, id: u64, hecho: Hecho, ganador: Option<Lado>) {
        let b = &self.estado.batallas.batallas[&id];
        let pve = matches!(b.ticket.contexto, Contexto::CampamentoBandidos { .. } | Contexto::SaqueoCaravana { .. });
        let mut plazas: Vec<u64> = b.bloqueo.asentamiento.map(u64::from).into_iter().collect();
        plazas.extend(b.bloqueo.caravanas.iter().filter_map(|&k| self.estado.comercio.caravana(k)).map(|k| k.origen as u64));
        plazas.extend(b.bloqueo.caravanas.iter().filter_map(|k| self.estado.fundacion.caravanas.get(k)).filter_map(|k| if let crate::estado_fundacion::Origen::Plaza(a) = k.origen { Some(a) } else { None }));
        plazas.extend(b.bloqueo.pueblo.and_then(|p| self.pueblo(p)).map(|(madre, _)| madre));
        plazas.extend(b.bloqueo.avanzada.and_then(|a| self.avanzada(a)).and_then(|(madre, _)| madre));
        plazas.retain(|p| self.estado.asentamientos.contains_key(p));
        plazas.sort_unstable();
        plazas.dedup();
        let bandera = |f: Option<u32>| f.unwrap_or(SIN_BANDERA) as i64;
        let heroes = |l: Lado| b.heroes_que_combaten().filter(|&h| b.lado_de(h) == Some(l)).count() as i64;
        let mut datos = vec![
            ("batalla", id as i64),
            ("contexto", numero_de_contexto(&b.ticket.contexto)),
            ("faccionAtacante", bandera(b.ticket.atacante.faccion)),
            ("faccionDefensora", bandera(b.ticket.defensor.faccion)),
            ("heroesAtacante", heroes(Lado::Atacante)),
            ("heroesDefensor", heroes(Lado::Defensor)),
            ("capacidad", b.ticket.atacante.capacidad as i64),
        ];
        if let Some(l) = ganador {
            datos.push(("ganaElAtacante", (l == Lado::Atacante) as i64));
        }
        let mut valores = Vec::new();
        if let Hecho::Abierta = hecho {
            datos.extend(objetivo_de_contexto(&b.ticket.contexto));
            if b.iniciada_por != SIN_HEROE {
                datos.push(("iniciador", b.iniciada_por as i64));
            }
            datos.extend(b.convocatoria_hasta.map(|h| ("convocatoriaHasta", h)));
            if let Contexto::Caravana { caravanas, .. } | Contexto::SaqueoCaravana { caravanas, .. } = &b.ticket.contexto {
                valores.push(("caravanasIds", Dato::Lista(caravanas.iter().map(|k| Dato::Texto(ids::caravana(k.id))).collect())));
                valores.push(("caravanasLados", Dato::Lista(caravanas.iter().map(|k| Dato::Numero((k.lado == Lado::Defensor) as i64)).collect())));
                valores.push(("caravanasClases", Dato::Lista(caravanas.iter().map(|k| Dato::Numero((k.clase == ClaseCaravana::Fundacion) as i64)).collect())));
            }
            if let Contexto::Levantamiento { campamentos, .. } = &b.ticket.contexto {
                valores.push(("campamentos", Dato::Lista(campamentos.iter().map(|&n| Dato::Numero(i64::from(n))).collect())));
            }
        }
        let ejercitos = b.bloqueo.ejercitos.iter().copied().filter(|e| self.estado.ejercitos.contains_key(e)).collect();
        let cedidos = b.ticket.atacante.sin_heroe.iter().chain(&b.ticket.defensor.sin_heroe).filter_map(|e| e.dueno);
        let mut heroes: Vec<u64> = b.heroes_que_combaten().chain(b.salidas.iter().map(|s| s.heroe)).chain(cedidos).filter(|&h| h != SIN_HEROE).collect();
        heroes.sort_unstable();
        heroes.dedup();
        let codigo = hecho.codigo(pve);
        self.tr.emitir(&self.estado, EventoNucleo { codigo: Cow::Borrowed(codigo), en: t, ejercitos, asentamientos: plazas, punto: Some(b.punto), datos, valores, heroes, ..Default::default() });
    }

    fn objetivos_atacados(&self, b: &Batalla) -> Vec<Objetivo> {
        match &b.ticket.contexto {
            Contexto::Asedio { asentamiento, .. } => vec![Objetivo::Plaza(u64::from(*asentamiento))],
            Contexto::Cerco { .. } => vec![],
            Contexto::CampoAbierto { .. } => self.atacados_en_campo(&self.columnas_del_bando(b, Lado::Defensor)),
            Contexto::Caravana { caravanas, .. } => {
                let ejercito = Self::ejercito_atacado(b).map(Objetivo::Ejercito);
                ejercito.into_iter().chain(caravanas.iter().filter(|k| k.lado == Lado::Defensor).map(|k| Objetivo::Caravana(k.id))).collect()
            }
            Contexto::SaqueoCaravana { caravanas, .. } => caravanas.iter().map(|k| Objetivo::Caravana(k.id)).collect(),
            Contexto::CampamentoBandidos { campamento, .. } => vec![Objetivo::Bandidos(u64::from(*campamento))],
            Contexto::SaqueoPueblo { pueblo, .. } => vec![Objetivo::Pueblo(*pueblo)],
            Contexto::Avanzada { avanzada, .. } => vec![Objetivo::Avanzada(*avanzada)],
            Contexto::IntentoOcupacion { .. } | Contexto::ContraRebeldes { .. } | Contexto::Levantamiento { .. } | Contexto::Retoma { .. } => vec![],
        }
    }

    pub(super) fn atacados_en_campo(&self, columnas: &[u64]) -> Vec<Objetivo> {
        let adjuntas = columnas.iter().flat_map(|c| self.estado.ejercitos[c].caravanas_adjuntas.iter().map(|&k| Objetivo::Caravana(k)));
        columnas.iter().map(|&c| Objetivo::Ejercito(c)).chain(adjuntas).collect()
    }

    fn columnas_del_bando(&self, b: &Batalla, lado: Lado) -> Vec<u64> {
        b.bloqueo.ejercitos.iter().copied().filter(|c| self.estado.ejercitos.get(c).is_some_and(|e| e.columna.participantes.iter().any(|p| b.lado_de(p.heroe) == Some(lado)))).collect()
    }

    pub(super) fn reparto_en_columnas(&self, columnas: &[u64], botin: &Mercancia) -> (Vec<CarroDeColumna>, Mercancia) {
        let mut carros: Vec<CarroDeColumna> = columnas.iter().map(|&c| CarroDeColumna { carga: self.estado.ejercitos[&c].columna.carga.clone(), capacidad: self.capacidad_de_carga(c).unwrap_or(0) }).collect();
        let perdido = repartir_botin(&mut carros, botin);
        let mut cogido = Mercancia::new();
        for (&r, &n) in botin {
            sumar(&mut cogido, r, n - perdido.get(&r).copied().unwrap_or(0));
        }
        cogido.retain(|_, n| *n > 0);
        (carros, cogido)
    }

    pub(super) fn repartir_en_columnas(&mut self, columnas: &[u64], botin: &Mercancia) -> Mercancia {
        if columnas.is_empty() || botin.is_empty() {
            return Mercancia::new();
        }
        let (carros, cogido) = self.reparto_en_columnas(columnas, botin);
        for (&c, carro) in columnas.iter().zip(carros) {
            self.estado.ejercitos.get_mut(&c).expect("existe").columna.carga = carro.carga;
            self.tr.tocar(Clase::Ejercito, c);
        }
        cogido
    }

    fn cerrar_batalla(&mut self, t: Instante, id: u64, liberar: &[u64], hecho: Hecho) {
        self.reservar(liberar, None);
        self.devolver_al_mundo(t, id);
        self.programar_batalla(id);
        self.hecho_de_batalla(t, id, hecho, None);
    }

    fn devolver_al_mundo(&mut self, t: Instante, id: u64) {
        let b = &self.estado.batallas.batallas[&id];
        let (columnas, caravanas) = (b.bloqueo.ejercitos.clone(), b.bloqueo.caravanas.clone());
        let heroes: Vec<u64> = b.ticket.atacante.participantes.iter().chain(&b.ticket.defensor.participantes).chain(b.incorporaciones.iter().map(|i| &i.participante)).map(|p| p.heroe).collect();
        for c in columnas {
            self.reponer_columna(t, c);
        }
        for k in caravanas {
            self.reponer_caravana(t, k);
        }
        for h in heroes {
            let pendiente = self.heroe(h).is_some_and(|x| x.heroe.presencia.desconecta_en.is_some() && !x.heroe.presencia.fuera() && !matches!(x.heroe.presencia.ubicacion, Ubicacion::Columna(_)));
            if pendiente && !self.heroe_en_batalla(h) {
                let clave = self.estado.generaciones.clave(h);
                self.estado.cola.programar(t, PRIO_SALIDA, clave, Carga::SalidaDelMundo);
            }
        }
    }

    pub(super) fn suceso_de_batalla(&mut self, id: u64, suceso: SucesoBatalla, t: Instante) {
        match suceso {
            SucesoBatalla::FinConvocatoria if self.estado.batallas.batallas.get(&id).is_some_and(|b| es_de_ataque_fijo(&b.ticket.contexto)) => self.fin_de_la_convocatoria_de_ataque_fijo(t, id),
            SucesoBatalla::FinConvocatoria => self.fin_de_la_convocatoria_del_asalto(t, id),
            SucesoBatalla::Vence if self.estado.batallas.batallas.get(&id).is_some_and(|b| es_de_ataque_fijo(&b.ticket.contexto)) => {
                let Some(liberar) = self.estado.batallas.batallas.get_mut(&id).and_then(|b| b.agotar_el_tiempo(t)) else { return };
                self.cerrar_ataque_fijo_sin_resultado(t, id, &liberar, false);
            }
            SucesoBatalla::Vence if self.estado.batallas.batallas.get(&id).is_some_and(|b| matches!(b.ticket.contexto, Contexto::Asedio { .. })) => self.vence_el_asalto(t, id),
            SucesoBatalla::Vence => {
                let Some(liberar) = self.estado.batallas.batallas.get_mut(&id).and_then(|b| b.vencer(t)) else { return };
                self.tr.tocar(Clase::Batalla, id);
                self.cerrar_batalla(t, id, &liberar, Hecho::Fallida);
            }
            SucesoBatalla::Retira => {
                let cr = self.estado.reglas.economia.combate.clone();
                if self.estado.batallas.batallas.get(&id).is_some_and(|b| b.retirable(&cr, t)) {
                    let b = self.estado.batallas.batallas.remove(&id).expect("existe");
                    self.tr.tocar(Clase::Batalla, id);
                    let facciones = [b.ticket.atacante.faccion, b.ticket.defensor.faccion].into_iter().flatten().collect();
                    self.archivar_batalla(b);
                    self.tr.emitir(&self.estado, EventoNucleo { facciones, ..EventoNucleo::nuevo("batalla.retirada", t, vec![("batalla", id as i64)]) });
                }
            }
        }
    }

    fn fin_de_la_convocatoria_del_asalto(&mut self, t: Instante, id: u64) {
        let Some(b) = self.estado.batallas.batallas.get(&id).filter(|b| b.activa(t)) else { return };
        if let Contexto::Asedio { cerco, .. } = b.ticket.contexto {
            self.ayuda_de_asalto(t, cerco);
        }
        let Some(b) = self.estado.batallas.batallas.get(&id) else { return };
        if self.estado.reglas.batallas_en_unity && !b.ticket.atacante.participantes.is_empty() {
            self.sumar_sequitos_al_asalto(t, id);
            self.hecho_de_batalla(t, id, Hecho::ConvocatoriaCerrada, None);
            return;
        }
        let numeros = !self.estado.reglas.batallas_en_unity;
        let Some(liberar) = self.estado.batallas.batallas.get_mut(&id).and_then(|b| b.resolver_con_numeros(t)) else { return };
        self.cerrar_asalto_sin_resultado(t, id, &liberar, numeros);
    }

    fn vence_el_asalto(&mut self, t: Instante, id: u64) {
        let Some(sin_empezar) = self.estado.batallas.batallas.get(&id).map(|b| b.estado != combate::ciclo::EstadoBatalla::EnCurso) else { return };
        let Some(liberar) = self.estado.batallas.batallas.get_mut(&id).and_then(|b| b.agotar_el_tiempo(t)) else { return };
        self.cerrar_asalto_sin_resultado(t, id, &liberar, sin_empezar);
    }

    fn cerrar_asalto_sin_resultado(&mut self, t: Instante, id: u64, liberar: &[u64], numeros: bool) {
        self.tr.tocar(Clase::Batalla, id);
        let b = self.estado.batallas.batallas[&id].clone();
        let Contexto::Asedio { cerco, .. } = b.ticket.contexto else { unreachable!("solo un asalto") };
        self.reservar(liberar, None);
        self.devolver_al_mundo(t, id);
        self.programar_batalla(id);
        let gana = if numeros {
            self.resolver_asalto_con_numeros(t, cerco)
        } else {
            let presentado = self.participantes_del_lado(&b, Lado::Atacante).iter().any(|p| !self.es_mercenario(p.heroe));
            let jugado = self.jugado_de_verdad(t, &b, false);
            self.fin_de_asalto(t, cerco, false, presentado, jugado, Default::default());
            false
        };
        self.hecho_de_batalla(t, id, Hecho::Aplicada, Some(if gana { Lado::Atacante } else { Lado::Defensor }));
    }

    fn jugado_de_verdad(&self, t: Instante, b: &Batalla, gana: bool) -> bool {
        let cr = &self.estado.reglas.economia.combate.cerco;
        let en_el_ataque = b.ticket.atacante.participantes.iter().chain(b.incorporaciones.iter().filter(|i| i.lado == Lado::Atacante).map(|i| &i.participante));
        let heroes: Vec<u64> = en_el_ataque.map(|p| p.heroe).collect();
        self.sin_mercenarios(&heroes) >= cr.descanso_heroes && (gana || b.iniciada_en.is_some_and(|i| t - i >= cr.descanso_batalla))
    }

    fn fin_de_la_convocatoria_de_ataque_fijo(&mut self, t: Instante, id: u64) {
        let Some(b) = self.estado.batallas.batallas.get(&id).filter(|b| b.activa(t)) else { return };
        let con_heroes = if matches!(b.ticket.contexto, Contexto::ContraRebeldes { .. } | Contexto::Retoma { .. }) { &b.ticket.atacante } else { &b.ticket.defensor };
        if self.estado.reglas.batallas_en_unity && !con_heroes.participantes.is_empty() {
            self.hecho_de_batalla(t, id, Hecho::ConvocatoriaCerrada, None);
            return;
        }
        let Some(liberar) = self.estado.batallas.batallas.get_mut(&id).and_then(|b| b.resolver_con_numeros(t)) else { return };
        self.cerrar_ataque_fijo_sin_resultado(t, id, &liberar, true);
    }

    fn cerrar_ataque_fijo_sin_resultado(&mut self, t: Instante, id: u64, liberar: &[u64], numeros: bool) {
        self.tr.tocar(Clase::Batalla, id);
        let b = self.estado.batallas.batallas[&id].clone();
        self.reservar(liberar, None);
        self.devolver_al_mundo(t, id);
        self.programar_batalla(id);
        let gana_el_atacante = match (&b.ticket.contexto, numeros) {
            (Contexto::IntentoOcupacion { .. }, true) => self.intento_con_numeros(t, &b),
            (Contexto::IntentoOcupacion { .. }, false) => {
                self.cerrar_intento(t, &b, false);
                false
            }
            (Contexto::Levantamiento { .. }, true) => self.levantamiento_con_numeros(t, &b),
            (Contexto::Levantamiento { .. }, false) => {
                self.cerrar_levantamiento(t, &b, false);
                false
            }
            (Contexto::ContraRebeldes { .. }, true) => self.contra_rebeldes_con_numeros(t, &b),
            (Contexto::ContraRebeldes { .. }, false) => {
                self.cerrar_contra_rebeldes(t, &b, false);
                false
            }
            (Contexto::Retoma { .. }, true) => self.retoma_con_numeros(t, &b),
            (Contexto::Retoma { .. }, false) => {
                self.cerrar_retoma(t, &b, false);
                false
            }
            (_, true) => self.saqueo_con_numeros(t, &b),
            (_, false) => {
                self.saqueo_de_batalla(t, &b, false, None);
                false
            }
        };
        self.hecho_de_batalla(t, id, Hecho::Aplicada, Some(if gana_el_atacante { Lado::Atacante } else { Lado::Defensor }));
    }

    pub(super) fn ejecutar_batallas(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        match &p.comando {
            Comando::FijarControlador { heroe, controlador } => self.fijar_controlador(*heroe, *controlador),
            Comando::UnirseABatalla { heroe, batalla, lado, escuadras } => self.unirse_a_batalla(t, p, *heroe, *batalla, *lado, escuadras),
            Comando::CancelarBatalla { heroe, batalla } => self.cancelar_batalla(t, p, *heroe, *batalla),
            Comando::BajarseDeBatalla { heroe, batalla } => self.bajarse_de_batalla(t, p, *heroe, *batalla),
            Comando::ElegirEscuadrasDeBatalla { heroe, batalla, escuadras } => self.elegir_escuadras_de_batalla(t, p, *heroe, *batalla, escuadras),
            Comando::RegistrarAsignacion { batalla, asignacion } => {
                let servidor = self.servidor_de(p)?;
                let a = Asignacion { servidor, ..asignacion.clone() };
                let cr = self.estado.reglas.economia.combate.clone();
                let b = self.batalla_mut(*batalla)?;
                match b.registrar_asignacion(&cr, t, a).map_err(|e| rechazo_de_batalla(e, v))? {
                    Efecto::SinCambios => Err(sin_cambios(v)),
                    Efecto::Aplicado(()) => {
                        self.programar_batalla(*batalla);
                        self.hecho_de_batalla(t, *batalla, Hecho::Asignada, None);
                        Ok(vec![])
                    }
                }
            }
            Comando::ConfirmarInicio { batalla, intento, revision } => {
                let servidor = self.servidor_de(p)?;
                let cr = self.estado.reglas.economia.combate.clone();
                let b = self.batalla_mut(*batalla)?;
                match b.confirmar_inicio(&cr, t, intento, &servidor, *revision).map_err(|e| rechazo_de_batalla(e, v))? {
                    Efecto::SinCambios => Err(sin_cambios(v)),
                    Efecto::Aplicado(()) => {
                        self.programar_batalla(*batalla);
                        self.hecho_de_batalla(t, *batalla, Hecho::EnCurso, None);
                        Ok(vec![])
                    }
                }
            }
            Comando::RegistrarTokens { batalla, intento, tokens } => {
                let servidor = self.servidor_de(p)?;
                let b = self.batalla_mut(*batalla)?;
                let antes = ordenados(b.asignacion.as_ref().map(|a| a.tokens.clone()));
                b.registrar_tokens(t, intento, &servidor, tokens.clone()).map_err(|e| rechazo_de_batalla(e, v))?;
                if ordenados(b.asignacion.as_ref().map(|a| a.tokens.clone())) == antes {
                    return Err(sin_cambios(v));
                }
                Ok(vec![])
            }
            Comando::RegistrarSalida { batalla, salida } => {
                let servidor = self.servidor_de(p)?;
                self.registrar_salida(t, *batalla, &servidor, salida.clone())
            }
            Comando::AplicarResultado { batalla, resultado } => {
                let servidor = self.servidor_de(p)?;
                self.aplicar_resultado(t, *batalla, &servidor, resultado.clone())
            }
            otra => unreachable!("no es una orden de batalla: {otra:?}"),
        }
    }

    fn servidor_de(&self, p: &Peticion) -> Result<String, Respuesta> {
        p.actor.strip_prefix(crate::comando::ACTOR_SERVIDOR_DE_BATALLA).filter(|s| !s.is_empty()).map(str::to_owned).ok_or_else(|| {
            Respuesta::rechazo(rechazos::BATALLA_SIN_CREDENCIAL, "los mensajes del servidor de batalla llevan la credencial del servidor, no la de un jugador", self.estado.version)
        })
    }

    fn batalla_mut(&mut self, id: u64) -> Result<&mut Batalla, Respuesta> {
        let (v, t) = (self.estado.version, self.estado.ahora);
        self.tr.tocar(Clase::Batalla, id);
        self.estado.batallas.batallas.get_mut(&id).filter(|b| b.activa(t)).ok_or_else(|| Respuesta::rechazo(rechazos::BATALLA_NO_EXISTE, format!("batalla-{id}"), v))
    }

    fn fijar_controlador(&mut self, heroe: u64, controlador: Controlador) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let h = self.heroe(heroe).ok_or_else(|| Respuesta::rechazo(rechazos::HEROE_DESCONOCIDO, ids::heroe(heroe), v))?;
        if h.heroe.controlador == controlador {
            return Err(sin_cambios(v));
        }
        self.heroe_mut(heroe).heroe.controlador = controlador;
        if controlador == Controlador::Bot {
            for mercenario in self.sequito_de(heroe) {
                if self.es_personal(mercenario) {
                    self.terminar_contrato(self.estado.ahora, mercenario, ::mercenarios::Fin::Plazo);
                } else {
                    self.devolver_al_pool(self.estado.ahora, mercenario);
                }
            }
        }
        if let Some(f) = self.heroe(heroe).and_then(|h| h.faccion) {
            self.tr.tocar(Clase::Faccion, u64::from(f));
        }
        Ok(vec![])
    }

    fn unirse_a_batalla(&mut self, t: Instante, p: &Peticion, heroe: u64, id: u64, pedido: Option<Lado>, elegidas: &[u64]) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        self.autorizar_heroe(p, heroe, false)?;
        let b = self.batalla_mut(id)?.clone();
        let (lado, donde, columna) = self.elegibilidad(t, heroe, &b, pedido)?;
        self.exigir_sin_companero_enfrente(&b, heroe, lado)?;
        let hn = self.heroe(heroe).expect("autorizado");
        let entran = match donde {
            Donde::Dentro if elegidas.is_empty() => vec![self.defensor_de_dentro(t, hn, hn.heroe.presencia.ubicacion)],
            Donde::Dentro => {
                let escuadras = self.escuadras_elegidas(hn, elegidas, None)?;
                vec![self.participante(hn, escuadras.into_iter().map(|s| escuadra_en_batalla(s, t)).collect())]
            }
            _ => {
                let entran = self.heroes_de_columna(columna.expect("comprobado"), t);
                if !elegidas.is_empty() {
                    let suyas: std::collections::BTreeSet<u64> = entran.iter().filter(|p| p.heroe == heroe).flat_map(|p| p.escuadras.iter().map(|e| e.id)).collect();
                    if elegidas.iter().copied().collect::<std::collections::BTreeSet<u64>>() != suyas || elegidas.len() != suyas.len() {
                        return Err(Respuesta::rechazo(rechazos::BATALLA_SIN_ELEGIR_ESCUADRAS, "fuera de tu base entras con todas las escuadras que llevas", v));
                    }
                }
                entran
            }
        };
        let secuencias = self.meter_en_batalla(t, id, lado, entran, columna)?;
        if lado == Lado::Atacante && !b.en_convocatoria(t) {
            self.sumar_sequitos_al_asalto(t, id);
        }
        Ok(secuencias.into_iter().map(u64::from).collect())
    }

    fn meter_en_batalla(&mut self, t: Instante, id: u64, lado: Lado, entran: Vec<Participante>, columna: Option<u64>) -> Result<Vec<u32>, Respuesta> {
        let v = self.estado.version;
        let reservadas: Vec<u64> = entran.iter().flat_map(|p| p.escuadras.iter().map(|e| e.id)).collect();
        let secuencias = self.batalla_mut(id)?.unirse(t, lado, entran, columna).map_err(|e| rechazo_de_batalla(e, v))?;
        self.reservar(&reservadas, Some(id));
        if let Some(c) = columna {
            self.apartar_columna(t, c);
        }
        self.hecho_de_batalla(t, id, Hecho::Refuerzos, None);
        Ok(secuencias)
    }

    fn sumar_sequitos_al_asalto(&mut self, t: Instante, id: u64) {
        let Some(b) = self.batalla(id).cloned() else { return };
        let Contexto::Asedio { cerco, .. } = b.ticket.contexto else { return };
        let cr = self.estado.reglas.economia.combate.clone();
        let dentro: Vec<u64> = self.participantes_del_lado(&b, Lado::Atacante).iter().map(|p| p.heroe).collect();
        let sequitos: Vec<u64> = dentro
            .iter()
            .flat_map(|&c| self.sequito_de(c))
            .filter(|&m| self.comandante_contigo(m).is_some() && self.heroe(m).is_some_and(|h| h.heroe.presencia.ubicacion == Ubicacion::Cerco(cerco)) && self.elegibilidad(t, m, &b, Some(Lado::Atacante)).is_ok())
            .collect();
        let candidatos: Vec<Candidato> = dentro.iter().chain(&sequitos).filter_map(|&h| self.heroe(h)).map(|h| Candidato::de(&cr, &h.heroe, &de_su_columna(h), self.puesto_en_sequito(h.heroe.id))).collect();
        for m in orden_de_entrada(&candidatos).into_iter().filter(|h| sequitos.contains(h)) {
            let h = self.heroe(m).expect("es candidato");
            let entra = self.participante(h, de_su_columna(h).into_iter().map(|s| escuadra_en_batalla(s, t)).collect());
            let columna = self.estado.ejercito_de_heroe(m);
            if self.meter_en_batalla(t, id, Lado::Atacante, vec![entra], columna).is_err() {
                break;
            }
        }
    }

    fn escuadras_elegidas<'a>(&self, hn: &'a HeroeNucleo, elegidas: &[u64], esta: Option<u64>) -> Result<Vec<&'a Escuadra>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let en_su_plaza = matches!(hn.heroe.presencia.ubicacion, Ubicacion::Asentamiento(a) if hn.heroe.residencia == Some(Residencia::Asentamiento(a)));
        let mut vistas: Vec<&Escuadra> = Vec::new();
        for &id in elegidas {
            let e = hn.heroe.escuadra(id).ok_or_else(|| rechazo(rechazos::ESCUADRA_AJENA, format!("la escuadra {id} no es tuya")))?;
            if vistas.iter().any(|x| x.id == id) {
                return Err(rechazo(rechazos::ESCUADRA_REPETIDA, format!("la escuadra {id} se repite")));
            }
            if en_su_plaza && e.contenedor != Contenedor::Campamento {
                return Err(rechazo(rechazos::ESCUADRA_FUERA_DEL_CAMPAMENTO, format!("la escuadra {id} no está en tu campamento")));
            }
            if !en_su_plaza && !matches!(e.contenedor, Contenedor::Ejercito(_)) {
                return Err(rechazo(rechazos::ESCUADRA_FUERA_DE_TU_COLUMNA, format!("la escuadra {id} no va en la columna con la que entraste")));
            }
            if !e.con_soldados() {
                return Err(rechazo(rechazos::ESCUADRA_ANIQUILADA, format!("la escuadra {id} está aniquilada")));
            }
            if e.en_guarnicion {
                return Err(rechazo(rechazos::ESCUADRA_EN_LA_GUARNICION, format!("la escuadra {id} está en la guarnición")));
            }
            if e.reserva_batalla.is_some() && e.reserva_batalla != esta {
                return Err(rechazo(rechazos::ESCUADRA_EN_BATALLA, format!("la escuadra {id} está reservada para una batalla")));
            }
            vistas.push(e);
        }
        if !en_su_plaza && vistas.len() != de_su_columna(hn).len() {
            return Err(rechazo(rechazos::BATALLA_SIN_ELEGIR_ESCUADRAS, "fuera de tu base entras con todas las escuadras que llevas".into()));
        }
        if en_su_plaza {
            let mr = &self.estado.reglas.economia.militar;
            if !militar::liderazgo::puede_llevar(mr, hn.heroe.liderazgo_base, vistas.iter().copied()) {
                return Err(rechazo(rechazos::LIDERAZGO_SUPERADO, "las escuadras pasan del Liderazgo del héroe".into()));
            }
        }
        Ok(vistas)
    }

    fn elegir_escuadras_de_batalla(&mut self, t: Instante, p: &Peticion, heroe: u64, id: u64, elegidas: &[u64]) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        self.autorizar_heroe(p, heroe, false)?;
        {
            let b = self.batalla_mut(id)?;
            let previo = if !b.activa(t) {
                Some(ErrorBatalla::NoActiva)
            } else if b.salio(heroe) {
                Some(ErrorBatalla::YaSalio(heroe))
            } else if b.participante(heroe).is_none() {
                Some(ErrorBatalla::NoCombate(heroe))
            } else if b.estado == combate::ciclo::EstadoBatalla::EnCurso {
                Some(ErrorBatalla::YaEmpezada)
            } else {
                None
            };
            if let Some(e) = previo {
                return Err(rechazo_de_batalla(e, v));
            }
        }
        if elegidas.is_empty() {
            return Err(Respuesta::rechazo(rechazos::BATALLA_INVALIDA, "hay que elegir al menos una escuadra", v));
        }
        let hn = self.heroe(heroe).expect("autorizado");
        let nuevas: Vec<EscuadraEnBatalla> = self.escuadras_elegidas(hn, elegidas, Some(id))?.into_iter().map(|s| escuadra_en_batalla(s, t)).collect();
        let reservar: Vec<u64> = nuevas.iter().map(|e| e.id).collect();
        let cr = self.estado.reglas.economia.combate.clone();
        let (liberar, reabierta) = match self.batalla_mut(id)?.cambiar_escuadras(&cr, t, heroe, nuevas).map_err(|e| rechazo_de_batalla(e, v))? {
            Efecto::SinCambios => return Err(sin_cambios(v)),
            Efecto::Aplicado(x) => x,
        };
        self.reservar(&liberar, None);
        self.reservar(&reservar, Some(id));
        self.tr.tocar(Clase::Batalla, id);
        if reabierta {
            self.programar_batalla(id);
            self.hecho_de_batalla(t, id, Hecho::Revisada, None);
        }
        Ok(vec![])
    }

    fn bajarse_de_batalla(&mut self, t: Instante, p: &Peticion, heroe: u64, id: u64) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        self.autorizar_heroe(p, heroe, false)?;
        if let Some(b) = self.batalla(id) {
            let columna = self.estado.ejercito_de_heroe(heroe);
            let con_caravana = columna.is_some_and(|c| self.caravanas_de_columna(c, Lado::Defensor).iter().any(|k| b.bloqueo.caravanas.contains(&k.id)));
            let atacado_inicial = columna.is_some() && Self::ejercito_atacado(b) == columna;
            let obligado = match b.ticket.contexto {
                Contexto::CampoAbierto { .. } => b.lado_de(heroe) == Some(Lado::Defensor),
                Contexto::Caravana { .. } => con_caravana || atacado_inicial,
                _ => false,
            };
            if obligado {
                return Err(Respuesta::rechazo(rechazos::BATALLA_OBLIGADA_A_PELEAR, "la columna atacada está obligada a pelear: no se baja", v));
            }
        }
        let cr = self.estado.reglas.economia.combate.clone();
        let aplicada = self.batalla_mut(id)?.bajarse(&cr, t, heroe).map_err(|e| rechazo_de_batalla(e, v))?;
        self.tras_la_salida(t, id, heroe, aplicada);
        Ok(vec![])
    }

    pub(super) fn elegibilidad(&self, t: Instante, heroe: u64, b: &Batalla, pedido: Option<Lado>) -> Result<(Lado, Donde, Option<u64>), Respuesta> {
        let v = self.estado.version;
        let rechazo = |codigo: &'static str, m: &str| Respuesta::rechazo(codigo, m, v);
        let hn = self.heroe(heroe).ok_or_else(|| Respuesta::rechazo(rechazos::HEROE_DESCONOCIDO, ids::heroe(heroe), v))?;
        if self.heroe_herido(heroe) {
            return Err(rechazo(rechazos::BATALLA_INVALIDA, "estás herido: no puedes entrar en batalla"));
        }
        let bloqueos = self.bloqueos();
        if bloqueos.heroes.contains(&heroe) {
            return Err(rechazo(rechazos::BATALLA_YA_COMBATE, "ya estás en una batalla"));
        }
        let donde = donde_esta(hn.heroe.presencia.ubicacion, &b.ticket.contexto);
        let columna = self.estado.ejercito_de_heroe(heroe);
        let en_el_campamento = matches!(b.ticket.contexto, Contexto::Asedio { cerco, .. } if hn.heroe.presencia.ubicacion == Ubicacion::Cerco(cerco));
        if donde != Donde::Dentro && !en_el_campamento {
            let Some(c) = columna else { return Err(rechazo(rechazos::BATALLA_SIN_COLUMNA, "hay que llegar con tu columna")) };
            let radio = self.estado.reglas.economia.militar.logistica.radio_encuentro;
            if Self::desde_el_borde(b.punto, self.radio_en(b.punto), self.estado.ejercitos[&c].posicion_en(t)) > radio {
                return Err(rechazo(rechazos::BATALLA_LEJOS, &format!("hay que estar a {radio} o menos de la batalla")));
            }
        }
        if columna.is_some_and(|c| bloqueos.ejercitos.contains(&c)) {
            return Err(rechazo(rechazos::BATALLA_YA_COMBATE, "tu columna ya está en una batalla"));
        }
        if matches!(b.ticket.contexto, Contexto::Caravana { .. }) {
            let lado = self.lado_en_caravana(b, hn.faccion, columna, donde, pedido)?;
            return Ok((lado, donde, columna));
        }
        if let Contexto::Asedio { cerco, .. } = b.ticket.contexto {
            if self.cerco(cerco).is_some_and(|c| self.salio_despues(heroe, c.plantado_en)) {
                return Err(rechazo(rechazos::CERCO_RECIEN_LLEGADO, "cambiaste de Facción después de plantarse el cerco: no entras en este asalto"));
            }
        }
        let aliadas = |a: u32, b: u32| matches!(self.estado.relacion(a, b), Some(Relacion::Alianza | Relacion::Vasallaje));
        let personal = columna.is_some_and(|c| self.estado.ejercitos[&c].columna.tipo == TipoColumna::Personal);
        let amigas = |a: u32, b: u32| self.son_amigas(a, b);
        let rey_admite_otras = b.ticket.atacante.faccion.and_then(|a| self.faccion(a)).is_some_and(|f| f.admite_otras_en_ataques);
        let reparto = Reparto { contexto: b.ticket.contexto.clone(), atacante: b.ticket.atacante.faccion, defensor: b.ticket.defensor.faccion, aliadas_en_batalla: &aliadas, amigas: &amigas, rey_admite_otras, donde };
        let lado = lado_para_unirse(&reparto, hn.faccion, personal, pedido).map_err(|e| rechazo_de_union(e, v))?;
        if lado == Lado::Atacante && matches!(b.ticket.contexto, Contexto::Asedio { .. }) && !en_el_campamento {
            return Err(rechazo(rechazos::CERCO_NO_ESTAS_DENTRO, "el asalto lo dan los que están en el campamento del cerco"));
        }
        Ok((lado, donde, columna))
    }

    pub(super) fn son_amigas(&self, f: u32, o: u32) -> bool {
        let rs = &self.estado.politica.relaciones;
        f == o || matches!(self.estado.relacion(f, o), Some(Relacion::Alianza | Relacion::Vasallaje)) || rs.senora_de(f).is_some_and(|s| rs.senora_de(o) == Some(s))
    }

    fn lado_en_caravana(&self, b: &Batalla, faccion: Option<u32>, columna: Option<u64>, donde: Donde, pedido: Option<Lado>) -> Result<Lado, Respuesta> {
        let v = self.estado.version;
        let rechazo = |codigo: &'static str, m: &str| Respuesta::rechazo(codigo, m, v);
        let Some(f) = faccion else { return Err(rechazo(rechazos::BATALLA_SIN_FACCION, "hace falta Facción para unirse a esta batalla")) };
        if columna.is_some_and(|c| !self.estado.ejercitos[&c].caravanas_adjuntas.is_empty() || self.estado.fundacion.de_columna(c).is_some()) {
            return Err(rechazo(rechazos::BATALLA_LLEVA_CARAVANAS, "no puedes unirte a una batalla de caravana llevando caravanas"));
        }
        if donde != Donde::Fuera {
            return Err(rechazo_de_union(ErrorUnion::HayQueEstarFuera, v));
        }
        let bandidos = b.bloqueo.campamento.is_some();
        if bandidos && pedido == Some(Lado::Atacante) {
            return Err(rechazo_de_union(ErrorUnion::NadieAyudaALosBandidos, v));
        }
        let amiga = |otra: Option<u32>| otra.is_some_and(|o| self.son_amigas(f, o));
        let (en_ataque, en_defensa) = (!bandidos && amiga(b.ticket.atacante.faccion), amiga(b.ticket.defensor.faccion));
        let lado = match (en_ataque, en_defensa, pedido) {
            (false, false, _) => return Err(rechazo_de_union(ErrorUnion::NoCombateAqui, v)),
            (true, true, Some(p)) => p,
            (true, true, None) => return Err(rechazo_de_union(ErrorUnion::LadoObligatorio, v)),
            (true, false, _) => Lado::Atacante,
            (false, true, _) => Lado::Defensor,
        };
        match pedido {
            Some(p) if p != lado => Err(rechazo_de_union(ErrorUnion::LadoDistinto(lado), v)),
            _ => Ok(lado),
        }
    }

    pub fn lado_para_unirse(&self, heroe: u64, id: u64) -> Option<Lado> {
        let t = self.estado.ahora;
        let b = self.batalla(id).filter(|b| b.activa(t) && !b.salio(heroe))?;
        self.elegibilidad(t, heroe, b, None).ok().map(|(lado, _, _)| lado)
    }

    fn cancelar_batalla(&mut self, t: Instante, p: &Peticion, heroe: u64, id: u64) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        self.autorizar_heroe(p, heroe, false)?;
        let liberar = self.batalla_mut(id)?.cancelar(t, heroe).map_err(|e| rechazo_de_batalla(e, v))?;
        self.cerrar_batalla(t, id, &liberar, Hecho::Cancelada);
        Ok(vec![])
    }

    fn registrar_salida(&mut self, t: Instante, id: u64, servidor: &str, s: SalidaBatalla) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let cr = self.estado.reglas.economia.combate.clone();
        let heroe = s.heroe;
        let aplicada = match self.batalla_mut(id)?.registrar_salida(&cr, t, servidor, s).map_err(|e| rechazo_de_batalla(e, v))? {
            Efecto::SinCambios => return Err(sin_cambios(v)),
            Efecto::Aplicado(a) => a,
        };
        self.tras_la_salida(t, id, heroe, aplicada);
        Ok(vec![])
    }

    fn tras_la_salida(&mut self, t: Instante, id: u64, heroe: u64, aplicada: combate::ciclo::SalidaAplicada) {
        for &(escuadra, supervivientes) in &aplicada.bajas {
            if let Some(e) = self.escuadra_mut(escuadra) {
                e.cantidad = supervivientes;
            }
        }
        self.reservar(&aplicada.liberar, None);
        if aplicada.herido {
            self.herir_heroes(&[heroe], t);
        }
        if aplicada.cancelada {
            self.cerrar_batalla(t, id, &[], Hecho::Cancelada);
            return;
        }
        if let Some(columna) = self.estado.ejercito_de_heroe(heroe) {
            self.tr.tocar(Clase::Batalla, id);
            let b = self.estado.batallas.batallas.get_mut(&id).expect("existe");
            let sigue = self.estado.ejercitos.get(&columna).is_some_and(|e| e.columna.participantes.iter().any(|p| b.lado_de(p.heroe).is_some()));
            if !sigue && b.bloqueo.ejercitos.contains(&columna) {
                b.bloqueo.ejercitos.retain(|&c| c != columna);
                self.reponer_columna(t, columna);
            }
        }
        if aplicada.reabierta {
            self.programar_batalla(id);
        }
        self.hecho_de_batalla(t, id, if aplicada.reabierta { Hecho::Revisada } else { Hecho::Salida }, None);
    }

    fn aplicar_resultado(&mut self, t: Instante, id: u64, servidor: &str, res: ResultadoDeBatalla) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        self.tr.tocar(Clase::Batalla, id);
        let b = self.estado.batallas.batallas.get_mut(&id).ok_or_else(|| Respuesta::rechazo(rechazos::BATALLA_NO_EXISTE, format!("batalla-{id}"), v))?;
        let efectos = match b.aplicar_resultado(t, servidor, res.clone()).map_err(|e| rechazo_de_batalla(e, v))? {
            Efecto::SinCambios => return Err(sin_cambios(v)),
            Efecto::Aplicado(e) => e,
        };
        let b = self.estado.batallas.batallas[&id].clone();
        let mr = self.estado.reglas.economia.militar.clone();
        let antes: Vec<AntesDelCierre> = res.por_heroe.iter().filter_map(|x| self.antes_del_cierre(&b, x.heroe)).collect();
        let desde_evento = self.tr.eventos.len();

        let xp = |victoria: Option<bool>| victoria.map_or(0, |v| if v { mr.militar.experiencia_unity_victoria } else { mr.militar.experiencia_unity_derrota });
        let rival = match b.ticket.contexto {
            Contexto::CampamentoBandidos { campamento, .. } => Rival::Bandidos(self.estado.combate.bandidos.get(&u64::from(campamento)).map_or(1, |c| c.nivel)),
            Contexto::SaqueoCaravana { nivel, .. } => Rival::Bandidos(nivel),
            ref c if paga_solo_experiencia(c) => Rival::Rebeldes,
            _ => Rival::Jugadores,
        };
        let saqueo = matches!(b.ticket.contexto, Contexto::SaqueoCaravana { .. });
        let contra_bandidos = saqueo || matches!(b.ticket.contexto, Contexto::CampamentoBandidos { .. });
        let solo_xp = paga_solo_experiencia(&b.ticket.contexto);
        let participo = |h: u64| res.por_heroe.iter().any(|x| x.heroe == h && x.participo);
        for e in &efectos.escuadras {
            let ganada = xp(e.victoria);
            if let Some(mut s) = self.escuadra(e.escuadra).map(|(_, s)| s.clone()) {
                let (antes, xp_antes) = (s.cantidad, s.experiencia);
                s.cantidad = e.cantidad;
                let con_grupo = self.con_bono_de_grupo(ganada, s.heroe);
                self.experiencia_de_escuadra(t, &mut s, con_grupo);
                if let Some(gana) = e.victoria {
                    self.avisar_cedida_que_combate(t, &s, gana, antes - s.cantidad, s.experiencia - xp_antes, id);
                }
                self.volcar_escuadras(std::slice::from_ref(&s));
            } else if let Some((&pueblo, g)) = self.estado.combate.guarniciones.iter().find(|(_, g)| g.escuadra.id == e.escuadra) {
                let mut mineros = g.escuadra.clone();
                mineros.cantidad = e.cantidad;
                self.experiencia_de_escuadra(t, &mut mineros, ganada);
                self.guardar_guarnicion(pueblo, mineros, t);
            } else if let Some((&avanzada, g)) = self.estado.combate.avanzadas.iter().find(|(_, g)| g.escuadras.iter().any(|s| s.id == e.escuadra)) {
                let mut escuadras = g.escuadras.clone();
                let s = escuadras.iter_mut().find(|s| s.id == e.escuadra).expect("está");
                s.cantidad = e.cantidad;
                self.experiencia_de_escuadra(t, s, ganada);
                self.guardar_guarnicion_de_avanzada(avanzada, escuadras, t);
            }
        }
        for e in &efectos.heroes {
            if let Some(gana) = e.victoria {
                self.experiencia_de_batalla_del_heroe(t, e.heroe, rival, gana, false);
            }
            if let Some(gana) = e.victoria.filter(|_| !contra_bandidos && !solo_xp) {
                self.botin_de_objetos(t, e.heroe, Fuente::Unity { gana });
            }
        }
        self.reservar(&efectos.soltar, None);
        if !paga_solo_experiencia(&b.ticket.contexto) {
            self.herir_heroes(&efectos.heridos, t);
        }
        let defendieron: Vec<u64> = self.participantes_del_lado(&b, Lado::Defensor).iter().map(|q| q.heroe).filter(|&h| res.por_heroe.iter().any(|x| x.heroe == h && x.participo)).collect();
        if !solo_xp {
            self.defensa_de_vasallo(t, b.ticket.defensor.faccion, &defendieron, res.ganador == Lado::Defensor && !res.empate);
        }
        let logros = self.contadores_de_batalla(&b, &res);
        let contexto = match b.ticket.contexto {
            Contexto::CampoAbierto { .. } => tecnologia::epicas::ContextoUnity::CampoAbierto,
            Contexto::Asedio { asentamiento, fase, .. } if !(fase == FaseDeAsalto::Murallas && res.ganador == Lado::Atacante && !res.empate) => tecnologia::epicas::ContextoUnity::Asedio(asentamiento),
            _ => tecnologia::epicas::ContextoUnity::Otro,
        };
        if !res.empate {
            self.hecho_epico(tecnologia::epicas::Hecho::de_unity(id, contexto, b.ticket.atacante.faccion, b.ticket.defensor.faccion, Some(res.ganador == Lado::Atacante)));
        }
        let defendidas: Vec<u64> = match &b.ticket.contexto {
            Contexto::Asedio { asentamiento, .. } => vec![u64::from(*asentamiento)],
            Contexto::SaqueoPueblo { pueblo, .. } => self.pueblo(*pueblo).map(|(madre, _)| madre).into_iter().collect(),
            Contexto::Caravana { caravanas, .. } => caravanas.iter().filter(|k| k.lado == Lado::Defensor).filter_map(|k| self.estado.comercio.caravana(k.id)).map(|k| u64::from(k.origen)).collect(),
            Contexto::SaqueoCaravana { caravanas, .. } => caravanas.iter().filter_map(|k| self.estado.comercio.caravana(k.id)).map(|k| u64::from(k.origen)).collect(),
            _ => vec![],
        };
        let atacados = self.objetivos_atacados(&b);
        let nivel_bandidos = match b.ticket.contexto {
            Contexto::CampamentoBandidos { campamento, .. } => self.estado.combate.bandidos.get(&u64::from(campamento)).map(|c| c.nivel),
            Contexto::SaqueoCaravana { nivel, .. } => Some(nivel),
            _ => None,
        };
        let ganadores: Vec<u64> = if saqueo || res.empate { vec![] } else { self.participantes_del_lado(&b, res.ganador).iter().map(|q| q.heroe).filter(|&h| res.por_heroe.iter().any(|x| x.heroe == h && x.participo)).collect() };
        let tropa_defensora: Vec<u64> = b.ticket.defensor.sin_heroe.iter().filter_map(|e| e.dueno).collect();
        let plaza_defendida = match b.ticket.contexto {
            Contexto::Avanzada { avanzada, .. } => self.avanzada(avanzada).and_then(|(madre, _)| madre),
            Contexto::Levantamiento { asentamiento, .. } => Some(u64::from(asentamiento)),
            Contexto::IntentoOcupacion { estructura, .. } => self.madre_de_ocupable(estructura),
            _ => defendidas.first().copied(),
        };
        let presas = if res.ganador == Lado::Atacante && !res.empate { self.presas_de_cerco(t, &atacados) } else { vec![] };
        if let (&Contexto::Cerco { cerco, .. }, Some(rival), false) = (&b.ticket.contexto, b.ticket.atacante.participantes.first(), res.empate) {
            self.ayuda_de_salida(t, cerco, res.ganador == Lado::Atacante, &ganadores, rival.heroe);
        }
        self.consecuencias_de_batalla(t, &b, &res, &efectos.carros);
        if !solo_xp {
            self.participacion_de_batalla(&defendidas, &defendieron, &ganadores);
        }
        if let Some(plaza) = plaza_defendida {
            self.participacion_sin_heroe(t, plaza, &tropa_defensora, &defendieron);
        }
        if matches!(b.ticket.contexto, Contexto::Cerco { .. }) {
            self.participacion_sin_heroe_en_su_casa(t, &tropa_defensora, &defendieron);
        }
        let atacantes: Vec<u64> = self.participantes_del_lado(&b, Lado::Atacante).iter().map(|q| q.heroe).filter(|&h| res.por_heroe.iter().any(|x| x.heroe == h && x.participo)).collect();
        let mut defensores = defendieron.clone();
        if matches!(b.ticket.contexto, Contexto::Caravana { .. } | Contexto::SaqueoCaravana { .. }) {
            defensores.extend(b.ticket.defensor.sin_heroe.iter().filter_map(|e| e.dueno));
            defensores.sort_unstable();
            defensores.dedup();
        }
        self.cortar_convoyes(t, &presas, &atacantes);
        self.tras_batalla(t, &Desenlace { atacados: &atacados, atacantes: &atacantes, defensores: &defensores, tropa_defensora: &tropa_defensora, gana_atacante: res.ganador == Lado::Atacante && !res.empate, empate: res.empate, jugada: true, nivel_bandidos });
        self.contar(t, logros);
        let heroes: Vec<u64> = [Lado::Atacante, Lado::Defensor].into_iter().flat_map(|l| self.participantes_del_lado(&b, l)).map(|q| q.heroe).filter(|&h| res.por_heroe.iter().any(|x| x.heroe == h && x.participo)).collect();
        self.avance_de_heroes(t, &heroes, "batallas", 1);
        match b.ticket.contexto {
            Contexto::CampamentoBandidos { campamento, .. } if res.ganador == Lado::Atacante => {
                let mut atacantes: Vec<u64> = self.participantes_del_lado(&b, Lado::Atacante).iter().map(|q| q.heroe).collect();
                for c in &b.bloqueo.ejercitos {
                    for h in self.estado.ejercitos.get(c).map(Self::participantes_de).unwrap_or_default() {
                        if !b.salio(h) && !atacantes.contains(&h) {
                            atacantes.push(h);
                        }
                    }
                }
                self.avance_de_bandidos(t, u64::from(campamento), &atacantes);
                if let Some(f) = b.ticket.atacante.faccion {
                    self.avance(t, Dueno::Faccion(f), "bandidos", 1);
                }
            }
            Contexto::Asedio { asentamiento, .. } => {
                let plaza = asentamiento as u64;
                if res.ganador == Lado::Defensor {
                    self.avance(t, Dueno::Asentamiento(plaza), "asedios", 1);
                }
            }
            _ => {}
        }
        let mut por_faccion = std::collections::BTreeMap::new();
        if !matches!(b.ticket.contexto, Contexto::CampamentoBandidos { .. }) {
            for p in [Lado::Atacante, Lado::Defensor].into_iter().flat_map(|l| self.participantes_del_lado(&b, l)) {
                if let Some(f) = p.faccion.filter(|_| participo(p.heroe)) {
                    *por_faccion.entry(f).or_insert(0u32) += 1;
                }
            }
        }
        self.experiencia_de_batalla(t, por_faccion);
        if !res.empate && !matches!(b.ticket.contexto, Contexto::CampamentoBandidos { .. }) && !solo_xp {
            let del_lado = |n: &Nucleo, lado: Lado| -> Vec<(u64, u32)> { n.participantes_del_lado(&b, lado).iter().filter(|p| participo(p.heroe)).filter_map(|p| Some((p.heroe, p.faccion?))).collect() };
            let (ganadores, perdedores) = (del_lado(self, res.ganador), del_lado(self, res.ganador.otro()));
            self.monedas_de_combate(t, &ganadores, &perdedores);
            self.prestigio_por_victoria(t, &ganadores, &perdedores);
        }
        self.devolver_al_mundo(t, id);
        self.programar_batalla(id);
        self.hecho_de_batalla(t, id, Hecho::Aplicada, (!res.empate).then_some(res.ganador));
        for a in antes {
            self.hecho_de_cierre(t, &b, &res, a, desde_evento);
        }
        Ok(vec![])
    }

    fn antes_del_cierre(&self, b: &Batalla, heroe: u64) -> Option<AntesDelCierre> {
        let (h, p) = (self.heroe(heroe)?, b.participante(heroe)?);
        let columna = self.estado.ejercito_de_heroe(heroe);
        let escuadras = p.escuadras.iter().map(|e| (e.id, h.heroe.escuadra(e.id).map_or((0, 0), |s| (s.cantidad, s.experiencia)))).collect();
        Some(AntesDelCierre {
            heroe,
            lado: b.lado_de(heroe)?,
            monedas: h.heroe.monedas,
            experiencia: h.heroe.experiencia,
            herido_hasta: h.heroe.herido_hasta,
            columna,
            carro: columna.and_then(|c| self.estado.ejercitos.get(&c)).map(|e| e.columna.carga.clone()).unwrap_or_default(),
            escuadras,
        })
    }

    fn hecho_de_cierre(&mut self, t: Instante, b: &Batalla, res: &ResultadoDeBatalla, a: AntesDelCierre, desde_evento: usize) {
        let Some(h) = self.heroe(a.heroe).map(|h| h.heroe.clone()) else { return };
        let carro_despues = self.estado.ejercito_de_heroe(a.heroe).and_then(|c| self.estado.ejercitos.get(&c)).map(|e| e.columna.carga.clone()).unwrap_or_default();
        let (mut botin, mut perdido) = (Vec::new(), Vec::new());
        let recursos: std::collections::BTreeSet<_> = a.carro.keys().chain(carro_despues.keys()).copied().collect();
        for r in recursos {
            let d = carro_despues.get(&r).copied().unwrap_or(0) - a.carro.get(&r).copied().unwrap_or(0);
            let linea = |n: i64| Dato::Lista(vec![Dato::Texto(r.nombre().into()), Dato::Numero(n)]);
            match d.signum() {
                1 => botin.push(linea(d)),
                -1 => perdido.push(linea(-d)),
                _ => {}
            }
        }
        let (mut objetos, mut objetos_perdidos) = (Vec::new(), Vec::new());
        for ev in self.tr.eventos[desde_evento..].iter().filter(|e| e.codigo == "heroe.botin" && e.heroes == [a.heroe]) {
            for (clave, v) in &ev.valores {
                match (*clave, v) {
                    ("mochila" | "almacen", Dato::Lista(l)) => objetos.extend(l.iter().cloned()),
                    ("perdido", Dato::Lista(l)) => objetos_perdidos.extend(l.iter().cloned()),
                    _ => {}
                }
            }
        }
        let muertos = |e: u64| res.por_escuadra.iter().find(|x| x.escuadra == e).map_or(0, |x| x.muertos);
        let escuadras = a
            .escuadras
            .iter()
            .map(|&(e, (_, xp_antes))| {
                let (cantidad, xp) = h.escuadra(e).map_or((0, xp_antes), |s| (s.cantidad, s.experiencia));
                Dato::Lista(vec![Dato::Texto(ids::escuadra(e)), Dato::Numero(cantidad), Dato::Numero(muertos(e)), Dato::Numero((xp - xp_antes).max(0))])
            })
            .collect();
        let herido = h.herido_hasta != a.herido_hasta && h.esta_herido(t);
        let mut datos = vec![
            ("batalla", b.id as i64),
            ("heroe", a.heroe as i64),
            ("ganaSuBando", (!res.empate && res.ganador == a.lado) as i64),
            ("herido", herido as i64),
            ("monedas", (h.monedas - a.monedas).max(0)),
            ("experiencia", (h.experiencia - a.experiencia).max(0)),
        ];
        datos.extend(a.columna.map(|c| ("columna", c as i64)));
        let valores = vec![
            ("botin", Dato::Lista(botin)),
            ("perdidoDelCarro", Dato::Lista(perdido)),
            ("objetos", Dato::Lista(objetos)),
            ("objetosPerdidos", Dato::Lista(objetos_perdidos)),
            ("escuadras", Dato::Lista(escuadras)),
        ];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![a.heroe], valores, ..EventoNucleo::nuevo("heroe.cierre_batalla", t, datos) });
    }

    fn contadores_de_batalla(&self, b: &Batalla, res: &ResultadoDeBatalla) -> tecnologia::contador::Delta {
        use tecnologia::contador::{batalla_unity, combate_resuelto, de_batalla, persecucion, ContextoBatalla, ResumenBatalla};
        let lados = [Lado::Atacante, Lado::Defensor];
        let escuadras = lados.iter().flat_map(|&l| self.participantes_del_lado(b, l).into_iter().flat_map(|p| p.escuadras.iter()).chain(&b.ticket.bando(l).sin_heroe).map(|e| e.tropa).collect::<Vec<_>>());
        let hoplitas = super::logros::con_hoplitas(escuadras);
        let contexto = match b.ticket.contexto {
            Contexto::CampoAbierto { .. } => Some(ContextoBatalla::CampoAbierto),
            Contexto::Caravana { .. } | Contexto::SaqueoCaravana { .. } => Some(ContextoBatalla::Caravana),
            Contexto::CampamentoBandidos { .. } => Some(ContextoBatalla::CampamentoBandidos),
            Contexto::Asedio { asentamiento, .. } => Some(ContextoBatalla::Asedio {
                muralla_completa: self.estado.asentamientos.get(&u64::from(asentamiento)).is_some_and(|a| asentamiento::recintos::muralla_completa(&a.economia.recintos)),
                con_heroe_defensor: !self.participantes_del_lado(b, Lado::Defensor).is_empty(),
            }),
            Contexto::Avanzada { .. } | Contexto::SaqueoPueblo { .. } | Contexto::IntentoOcupacion { .. } | Contexto::ContraRebeldes { .. } | Contexto::Levantamiento { .. } | Contexto::Retoma { .. } | Contexto::Cerco { .. } => None,
        };
        let mut d = match contexto {
            Some(c) => batalla_unity(c, res.ganador == Lado::Atacante && !res.empate, hoplitas),
            None => combate_resuelto(hoplitas),
        };
        let participo = |h: u64| res.por_heroe.iter().any(|x| x.heroe == h && x.participo);
        let quedan = |e: u64| res.por_escuadra.iter().find(|x| x.escuadra == e).map_or(0, |x| x.supervivientes_al_cierre);
        let heroes = |l: Lado| self.participantes_del_lado(b, l).into_iter().map(|p| p.heroe).filter(|&h| participo(h)).collect::<Vec<u64>>();
        let bando = |l: Lado| {
            let escuadras = self.participantes_del_lado(b, l).into_iter().flat_map(|p| p.escuadras.iter()).chain(&b.ticket.bando(l).sin_heroe);
            self.bando_de_batalla(&heroes(l), escuadras.map(|e| (e.tropa, e.efectivos, quedan(e.id))))
        };
        let resumen = ResumenBatalla {
            atacante: bando(Lado::Atacante),
            defensor: bando(Lado::Defensor),
            con_rey: self.con_rey(lados.iter().flat_map(|&l| heroes(l))),
            gana_el_atacante: (!res.empate).then_some(res.ganador == Lado::Atacante),
            campo_abierto: matches!(b.ticket.contexto, Contexto::CampoAbierto { .. }),
        };
        d.sumar(&de_batalla(&resumen));
        let columna_ataca = matches!(b.ticket.contexto, Contexto::CampoAbierto { .. } | Contexto::Caravana { .. }) && !self.participantes_del_lado(b, Lado::Atacante).is_empty();
        if columna_ataca {
            d.sumar(&persecucion(&resumen.atacante));
        }
        d
    }

    fn consecuencias_de_batalla(&mut self, t: Instante, b: &Batalla, res: &ResultadoDeBatalla, carros: &[(u64, usize, Lado)]) {
        let (ganador, perdedor) = (res.ganador, res.ganador.otro());
        let ya_es_suya = |madre: Option<u64>| madre.and_then(|m| self.estado.asentamientos.get(&m)).is_some_and(|a| b.ticket.atacante.faccion == Some(a.faccion));
        let avanzada_suya = matches!(b.ticket.contexto, Contexto::Avanzada { avanzada, .. } if ya_es_suya(self.avanzada(avanzada).and_then(|(m, _)| m)));
        let pueblo_suyo = matches!(b.ticket.contexto, Contexto::SaqueoPueblo { pueblo, .. } if ya_es_suya(self.pueblo(pueblo).map(|(m, _)| m)));
        match &b.ticket.contexto {
            &Contexto::Asedio { asentamiento, cerco, .. } => {
                let plaza = asentamiento as u64;
                let gana = ganador == Lado::Atacante && !res.empate;
                let enemiga = b.ticket.atacante.faccion.is_some_and(|f| self.estado.asentamientos.get(&plaza).is_some_and(|a| a.faccion != f));
                if enemiga && !gana && res.bandera_del_tesoro() {
                    let atacantes: Vec<u64> = self.participantes_del_lado(b, Lado::Atacante).iter().map(|q| q.heroe).filter(|&h| res.por_heroe.iter().any(|x| x.heroe == h && x.participo)).collect();
                    self.saquear_oro(t, plaza, &atacantes);
                }
                let lucharon: Vec<(u64, Vec<u64>)> = self.participantes_del_lado(b, Lado::Defensor).iter().map(|p| (p.heroe, p.escuadras.iter().map(|e| e.id).collect())).collect();
                let columnas = self.columnas_del_bando(b, Lado::Atacante);
                let presentado = self.participantes_del_lado(b, Lado::Atacante).iter().any(|p| !self.es_mercenario(p.heroe));
                let jugado = self.jugado_de_verdad(t, b, gana);
                self.fin_de_asalto(t, cerco, gana, presentado, jugado, (columnas, lucharon));
            }
            &Contexto::Avanzada { avanzada, .. } if ganador == Lado::Atacante && !avanzada_suya => {
                if matches!(self.avanzada(avanzada), Some((Some(_), _))) {
                    self.castigo_a_los_defensores(b);
                }
                let atacantes = self.columnas_del_bando(b, Lado::Atacante);
                self.cae_avanzada(t, avanzada, &atacantes);
            }
            Contexto::Avanzada { .. } => {}
            &Contexto::Cerco { cerco, .. } => {
                let columnas = self.columnas_del_bando(b, Lado::Atacante);
                if let Some(yo) = b.ticket.atacante.faccion {
                    self.cerrar_salida(t, cerco, yo, &columnas, ganador == Lado::Atacante, vec![]);
                }
            }
            Contexto::Caravana { .. } => self.consecuencias_de_caravana(t, b, res, carros),
            Contexto::CampoAbierto { .. } | Contexto::CampamentoBandidos { .. } => {
                let campal = matches!(b.ticket.contexto, Contexto::CampoAbierto { .. });
                let mut robado = Mercancia::new();
                for c in self.columnas_del_bando(b, perdedor) {
                    for (r, n) in self.perder_la_mitad_del_carro(c) {
                        sumar(&mut robado, r, n);
                    }
                    if campal {
                        self.adjuntas_de_la_derrotada(t, c).iter().for_each(|(&r, &n)| sumar(&mut robado, r, n));
                    }
                }
                let ganadoras = self.columnas_del_bando(b, ganador);
                self.repartir_en_columnas(&ganadoras, &robado);
                if ganador == Lado::Atacante {
                    self.captura_de_batalla(t, b);
                }
            }
            &Contexto::SaqueoPueblo { pueblo, .. } if ganador == Lado::Atacante && !pueblo_suyo => {
                if let Some((madre, _)) = self.pueblo(pueblo) {
                    let cr = self.estado.reglas.economia.combate.clone();
                    let columnas = self.columnas_del_bando(b, Lado::Atacante);
                    let mut carros: Vec<CarroDeColumna> = columnas.iter().map(|&c| CarroDeColumna { carga: self.estado.ejercitos[&c].columna.carga.clone(), capacidad: self.capacidad_de_carga(c).unwrap_or(0) }).collect();
                    let almacen = &mut self.estado.asentamientos.get_mut(&madre).expect("existe").economia.pueblos.iter_mut().find(|p| p.id == pueblo).expect("existe").almacen;
                    combate::pueblo::saquear(&cr, almacen, &mut carros);
                    self.saquear_rebano(madre, pueblo, &mut carros);
                    for (&c, carro) in columnas.iter().zip(carros) {
                        self.estado.ejercitos.get_mut(&c).expect("existe").columna.carga = carro.carga;
                        self.tr.tocar(Clase::Ejercito, c);
                    }
                    self.dejar_sin_sujetar(madre, pueblo, t);
                    self.agraviar(madre, asentamiento::orden::Agravio::Saqueo, t);
                    self.castigo_a_los_defensores(b);
                }
            }
            Contexto::SaqueoPueblo { .. } => {}
            Contexto::SaqueoCaravana { .. } => {
                self.consecuencias_de_caravana(t, b, res, carros);
                self.saqueo_de_batalla(t, b, ganador == Lado::Atacante, Some((res, carros)));
            }
            Contexto::IntentoOcupacion { .. } => self.cerrar_intento(t, b, ganador == Lado::Atacante),
            Contexto::ContraRebeldes { .. } => self.cerrar_contra_rebeldes(t, b, ganador == Lado::Atacante),
            Contexto::Levantamiento { .. } => self.cerrar_levantamiento(t, b, ganador == Lado::Atacante),
            Contexto::Retoma { .. } => self.cerrar_retoma(t, b, ganador == Lado::Atacante),
        }
        if !res.empate && !paga_solo_experiencia(&b.ticket.contexto) {
            self.recoger_chatarra(b, res);
        }
    }

    fn consecuencias_de_caravana(&mut self, t: Instante, b: &Batalla, res: &ResultadoDeBatalla, carros: &[(u64, usize, Lado)]) {
        let (Contexto::Caravana { caravanas, punto, .. } | Contexto::SaqueoCaravana { caravanas, punto, .. }) = &b.ticket.contexto else { return };
        let mut botin: Vec<(Lado, Vec<comercio::caravana::Carro>, Mercancia)> = vec![];
        for k in caravanas {
            let gana = |i: usize| carros.iter().find(|&&(c, j, _)| c == k.id && j == i).map_or(k.lado, |&(_, _, l)| l);
            let perdidos: Vec<usize> = (0..k.carros).filter(|&i| gana(i) != k.lado).collect();
            if perdidos.is_empty() {
                continue;
            }
            let quien = k.lado.otro();
            let (robados, carga) = if k.clase == ClaseCaravana::Fundacion || self.estado.fundacion.caravanas.contains_key(&k.id) {
                let materiales = self.destruir_fundacion_perdida(t, k.id);
                (vec![comercio::caravana::Carro { tipo: comercio::caravana::TipoCarro::Basico, animal: Some(comercio::caravana::Animal::Buey) }], materiales)
            } else {
                let Some((antes, escolta)) = self.estado.comercio.caravana(k.id).map(|c| (c.carros.clone(), c.escolta.iter().map(|e| e.id).collect::<Vec<_>>())) else { continue };
                let cae = !res.empate && res.ganador != k.lado && matches!(b.ticket.contexto, Contexto::Caravana { .. });
                if cae {
                    for id in escolta {
                        if let Some(s) = self.escuadra_mut(id) {
                            s.cantidad = 0;
                        }
                    }
                }
                let perdidos: Vec<usize> = perdidos.into_iter().filter(|&i| i < antes.len()).collect();
                let robados: Vec<_> = perdidos.iter().map(|&i| antes[i]).collect();
                let p = self.caer_caravana(t, k.id, Modalidad::Disputa, Some(&perdidos), cae);
                (robados, p.carga_perdida)
            };
            match botin.iter_mut().find(|(l, ..)| *l == quien) {
                Some((_, cs, m)) => {
                    cs.extend(robados);
                    carga.into_iter().for_each(|(r, n)| sumar(m, r, n));
                }
                None => botin.push((quien, robados, carga)),
            }
        }
        for (lado, carros, carga) in botin {
            self.enganchar_robadas(t, b, lado, *punto, carros, carga);
        }
    }

    fn ejercito_inicial(&self, b: &Batalla, lado: Lado) -> Option<u64> {
        self.columnas_del_bando(b, lado).into_iter().find(|c| self.estado.ejercitos[c].columna.tipo == TipoColumna::Ejercito)
    }

    // shortcut: sin plazas de la Facción lo robado se destruye, mejorarlo cuando un campamento de mercenarios pueda ser origen de una caravana.
    fn enganchar_robadas(&mut self, t: Instante, b: &Batalla, lado: Lado, punto: Punto, carros: Vec<comercio::caravana::Carro>, carga: Mercancia) {
        let ejercito = self.ejercito_inicial(b, lado);
        let (aqui, faccion) = match ejercito {
            Some(c) => (self.estado.ejercitos[&c].posicion_en(t), self.estado.ejercitos[&c].columna.faccion),
            None => (punto, b.ticket.bando(lado).faccion),
        };
        let Some((origen, plaza)) = self.estado.asentamientos.iter().filter(|(_, a)| faccion.is_some() && Some(a.faccion) == faccion).min_by_key(|&(&id, a)| (a.posicion.dist2(punto), id)).map(|(&id, a)| (id, a.posicion)) else { return };
        let id = self.estado.comercio.siguiente_caravana;
        self.estado.comercio.siguiente_caravana += 1;
        let mut k = comercio::caravana::Caravana::nueva(id, super::mercado::id32(origen), if ejercito.is_some() { aqui } else { plaza });
        (k.carros, k.contenido) = (carros, carga);
        if ejercito.is_some() {
            k.adjuntar().expect("nace disponible");
        }
        self.estado.comercio.flota.push(k);
        self.tr.tocar(Clase::Caravana, id);
        self.tr.tocar(Clase::Asentamiento, origen);
        let Some(ejercito) = ejercito else { return };
        let e = self.estado.ejercitos.get_mut(&ejercito).expect("existe");
        e.caravanas_adjuntas.push(id);
        e.caravanas_adjuntas.sort_unstable();
        e.version = self.estado.version;
        self.tr.tocar(Clase::Ejercito, ejercito);
        self.evento("ejercito.caravana_adjuntada", t, ejercito, None, vec![("caravana", id as i64), ("robada", 1)]);
    }

    fn saqueo_de_batalla(&mut self, t: Instante, b: &Batalla, gana_el_bandido: bool, con: SaqueoConResultado) {
        let res = con.map(|(r, _)| r);
        let participo = |h: u64| res.is_none_or(|r| r.por_heroe.iter().any(|x| x.heroe == h && x.participo));
        let defensores: Vec<u64> = self.participantes_del_lado(b, Lado::Defensor).iter().map(|p| p.heroe).filter(|&h| participo(h)).collect();
        let de_la_defensa = |e: u64| b.ticket.defensor.sin_heroe.iter().any(|x| x.id == e) || self.participantes_del_lado(b, Lado::Defensor).iter().any(|p| p.escuadras.iter().any(|x| x.id == e));
        let bajas = res.map_or(0, |r| r.por_escuadra.iter().filter(|e| de_la_defensa(e.escuadra)).map(|e| e.muertos).sum());
        self.cerrar_saqueo_de_batalla(t, b, gana_el_bandido, defensores, bajas, con.map(|(_, c)| c));
    }

    fn castigo_a_los_defensores(&mut self, b: &Batalla) {
        let defensores: Vec<u64> = self.participantes_del_lado(b, Lado::Defensor).iter().map(|p| p.heroe).collect();
        let robado = self.pierden_la_mitad_del_carro(&defensores);
        let atacantes = self.columnas_del_bando(b, Lado::Atacante);
        self.repartir_en_columnas(&atacantes, &robado);
    }

    fn captura_de_batalla(&mut self, t: Instante, b: &Batalla) {
        let atacantes = self.columnas_del_bando(b, Lado::Atacante);
        if let &Contexto::CampamentoBandidos { campamento, .. } = &b.ticket.contexto {
            let campamento = u64::from(campamento);
            let Some((nivel, origen)) = self.estado.combate.bandidos.get(&campamento).map(|c| (c.nivel, c.origen)) else { return };
            let heroes: Vec<u64> = self.participantes_del_lado(b, Lado::Atacante).iter().map(|p| p.heroe).collect();
            let (recursos, _) = self.botin_de_los_heroes(heroes, origen, nivel, t);
            self.repartir_en_columnas(&atacantes, &recursos);
            self.destruir_bandidos(campamento, t);
            self.experiencia_de_bandidos(t, b.ticket.atacante.faccion);
        }
    }

    fn participantes_del_lado<'a>(&self, b: &'a Batalla, lado: Lado) -> Vec<&'a Participante> {
        let t = &b.ticket;
        t.bando(lado).participantes.iter().chain(b.incorporaciones.iter().filter(|i| i.lado == lado).map(|i| &i.participante)).filter(|p| !b.salio(p.heroe)).collect()
    }

    fn recoger_chatarra(&mut self, b: &Batalla, res: &ResultadoDeBatalla) {
        let cr = self.estado.reglas.economia.combate.clone();
        let mut chatarra = Mercancia::new();
        for e in &res.por_escuadra {
            let Some(s) = b.escuadras_de().find(|s| s.id == e.escuadra) else { continue };
            for (r, n) in cr.chatarra.de_muertos(s.tropa, e.muertos) {
                sumar(&mut chatarra, r, n);
            }
        }
        chatarra.values_mut().for_each(|n| *n = base::entero(*n));
        chatarra.retain(|_, n| *n > 0);
        if chatarra.is_empty() {
            return;
        }
        if let (&Contexto::Cerco { cerco, .. }, Lado::Defensor) = (&b.ticket.contexto, res.ganador) {
            return self.guardar_en_campamento(cerco, &chatarra);
        }
        let plaza = match (&b.ticket.contexto, res.ganador) {
            (&Contexto::Asedio { asentamiento, .. }, Lado::Defensor) => Some(asentamiento as u64),
            (&Contexto::Avanzada { avanzada, .. }, Lado::Defensor) => self.avanzada(avanzada).and_then(|(madre, _)| madre),
            _ => None,
        };
        if let Some(plaza) = plaza {
            if let Some(a) = self.estado.asentamientos.get_mut(&plaza) {
                chatarra.iter().for_each(|(&r, &n)| {
                    a.economia.almacen.agregar(r, n);
                });
                self.tr.tocar(Clase::Asentamiento, plaza);
            }
            return;
        }
        let ganadoras = self.columnas_del_bando(b, res.ganador);
        self.repartir_en_columnas(&ganadoras, &chatarra);
    }
}

fn ordenados(tokens: Option<Vec<Token>>) -> Vec<Token> {
    let mut v = tokens.unwrap_or_default();
    v.sort_by_key(|t| t.heroe);
    v
}

pub const HISTORICO_DE_BATALLAS: &str = "batallas.jsonl";

fn lado_json(l: Lado) -> &'static str {
    match l {
        Lado::Atacante => "atacante",
        Lado::Defensor => "defensor",
    }
}

impl Nucleo {
    fn archivar_batalla(&mut self, b: Batalla) {
        let Some(dir) = self.persist.as_ref().map(|p| p.dir.clone()) else {
            self.retiradas.push(b);
            return;
        };
        let linea = format!("{}\n", self.historico_de_batalla(&b));
        let anexar = || -> std::io::Result<()> {
            use std::io::Write;
            std::fs::OpenOptions::new().create(true).append(true).open(dir.join(HISTORICO_DE_BATALLAS))?.write_all(linea.as_bytes())
        };
        if let Err(e) = anexar() {
            eprintln!("nucleo: no se pudo anexar la batalla {} al histórico ({e})", b.id);
        }
    }

    pub fn historico_de_batalla(&self, b: &Batalla) -> serde_json::Value {
        use serde_json::json;
        let escuadras = |v: &[combate::ciclo::EscuadraEnBatalla]| v.iter().map(|s| json!({ "id": s.id, "tropa": format!("{:?}", s.tropa), "efectivos": s.efectivos, "dueno": s.dueno, "nivel": s.nivel })).collect::<Vec<_>>();
        let participante = |p: &combate::ciclo::Participante| json!({ "heroe": p.heroe, "faccion": p.faccion, "controlador": format!("{:?}", p.controlador), "escuadras": escuadras(&p.escuadras) });
        let bando = |x: &combate::ciclo::BandoDeTicket| json!({ "faccion": x.faccion, "capacidad": x.capacidad, "participantes": x.participantes.iter().map(participante).collect::<Vec<_>>(), "sinHeroe": escuadras(&x.sin_heroe) });
        let resultado = b.resultado.as_ref().map(|r| {
            json!({
                "resultadoId": r.resultado_id, "revision": r.revision, "intento": r.intento, "inicio": r.inicio, "fin": r.fin, "ganador": lado_json(r.ganador), "razon": format!("{:?}", r.razon),
                "objetivos": r.objetivos.iter().map(|(o, l)| json!({ "objetivo": o, "lado": l.map(lado_json) })).collect::<Vec<_>>(),
                "porEscuadra": r.por_escuadra.iter().map(|s| json!({ "escuadra": s.escuadra, "desplegados": s.desplegados, "supervivientes": s.supervivientes_al_cierre, "muertos": s.muertos })).collect::<Vec<_>>(),
                "porHeroe": r.por_heroe.iter().map(|h| json!({ "heroe": h.heroe, "participo": h.participo, "sobrevivio": h.sobrevivio_al_cierre, "derrotado": h.derrotado })).collect::<Vec<_>>(),
                "versionServidor": r.version_servidor, "carrosPerdidos": r.carros_perdidos, "empate": r.empate,
            })
        });
        let contexto: serde_json::Map<String, serde_json::Value> = objetivo_de_contexto(&b.ticket.contexto).into_iter().map(|(k, v)| (k.to_string(), json!(v))).chain([("tipo".to_string(), json!(numero_de_contexto(&b.ticket.contexto)))]).collect();
        json!({
            "gameId": self.id_de_partida(),
            "archivadaMs": acceso_ahora_ms(),
            "batalla": {
                "id": b.id, "battleId": self.uuid_de_batalla(b.id), "estado": format!("{:?}", b.estado), "iniciadaPor": b.iniciada_por, "punto": { "x": b.punto.x, "y": b.punto.y },
                "contexto": contexto, "revision": b.ticket.revision, "duracionMaxima": b.ticket.duracion_maxima,
                "atacante": bando(&b.ticket.atacante), "defensor": bando(&b.ticket.defensor),
                "incorporaciones": b.incorporaciones.iter().map(|i| json!({ "secuencia": i.secuencia, "lado": lado_json(i.lado), "participante": participante(&i.participante) })).collect::<Vec<_>>(),
                "salidas": b.salidas.iter().map(|s| json!({ "heroe": s.heroe, "motivo": format!("{:?}", s.motivo), "derrotado": s.derrotado, "en": s.en })).collect::<Vec<_>>(),
                "expiraEn": b.expira_en, "convocatoriaHasta": b.convocatoria_hasta, "iniciadaEn": b.iniciada_en, "aplicadaEn": b.aplicada_en, "cerradaEn": b.cerrada_en,
                "asignacion": b.asignacion.as_ref().map(|a| json!({ "intento": a.intento, "instancia": { "host": a.instancia.host, "puerto": a.instancia.puerto, "protocolo": a.instancia.protocolo } })),
                "resultado": resultado,
            }
        })
    }
}

fn acceso_ahora_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

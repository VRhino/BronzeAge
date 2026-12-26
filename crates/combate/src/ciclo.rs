use crate::avanzada::Etapa;
use crate::caravana::Modalidad;
use crate::cerco::Armas;
use crate::datos::Reglas;
use crate::resolucion::Lado;
use asentamiento::edificio::Estado as EstadoEdificio;
use base::{Instante, Mil, Punto};
use militar::escuadra::MORAL_MAXIMA;
use militar::heroe::Controlador;
use militar::Tropa;
use militar::{AsentamientoId, BatallaId, CampamentoId, CaravanaId, ColumnaId, EscuadraId, FaccionId, HeroeId};
use std::collections::BTreeSet;
use trazado::{CeldaMuro, RectLocal};

pub use crate::resultado::{Efectos, ErrorResultado, Resultado};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaseCaravana {
    Comercial,
    Fundacion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaravanaEnBatalla {
    pub id: CaravanaId,
    pub carros: usize,
    pub lado: Lado,
    pub clase: ClaseCaravana,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstructuraOcupable {
    Extractor(u64),
    Aldea(u64),
    Atalaya(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaseDeAsalto {
    Unica,
    Murallas,
    Interior,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Contexto {
    Asedio { asentamiento: AsentamientoId, cerco: u64, fase: FaseDeAsalto, con_muralla: bool, puerta_abierta: bool, armas: Armas },
    Cerco { cerco: u64, asentamiento: AsentamientoId, punto: Punto },
    CampoAbierto { punto: Punto, solitarios: bool },
    Caravana { caravanas: Vec<CaravanaEnBatalla>, punto: Punto, modalidad: Modalidad },
    CampamentoBandidos { campamento: CampamentoId, punto: Punto },
    SaqueoCaravana { campamento: CampamentoId, nivel: u8, caravanas: Vec<CaravanaEnBatalla>, punto: Punto, modalidad: Modalidad },
    SaqueoPueblo { pueblo: u64, punto: Punto },
    Avanzada { avanzada: u64, etapa: Etapa, punto: Punto },
    IntentoOcupacion { estructura: EstructuraOcupable, nivel: u32, nivel_plaza: u32, gravedad: u8, punto: Punto },
    ContraRebeldes { estructura: EstructuraOcupable, nivel: u32, nivel_plaza: u32, gravedad: u8, punto: Punto, recuperacion: bool },
    Levantamiento { asentamiento: AsentamientoId, nivel_plaza: u32, gravedad: u8, campamentos: Vec<u8>, punto: Punto },
    Retoma { asentamiento: AsentamientoId, nivel_plaza: u32, punto: Punto },
}

impl Contexto {
    fn es_de_asedio(&self) -> bool {
        matches!(self, Contexto::Asedio { .. } | Contexto::Avanzada { .. } | Contexto::Levantamiento { .. } | Contexto::Retoma { .. } | Contexto::Caravana { .. } | Contexto::Cerco { .. })
    }

    pub fn capacidad(&self, r: &Reglas) -> usize {
        if self.es_de_asedio() {
            r.batalla.capacidad_asedio
        } else {
            r.batalla.capacidad_resto
        }
    }

    pub fn duracion(&self, r: &Reglas) -> i64 {
        match self {
            Contexto::Asedio { fase: FaseDeAsalto::Unica, con_muralla: false, .. } => r.cerco.duracion_sin_muralla,
            Contexto::Asedio { .. } => r.cerco.duracion_con_muralla,
            _ if self.es_de_asedio() => r.batalla.duracion_asedio,
            _ => r.batalla.duracion_resto,
        }
    }

    pub fn tiene_convocatoria(&self) -> bool {
        matches!(self, Contexto::Asedio { .. } | Contexto::SaqueoCaravana { .. } | Contexto::IntentoOcupacion { .. } | Contexto::Levantamiento { .. } | Contexto::ContraRebeldes { recuperacion: true, .. } | Contexto::Retoma { .. })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EscuadraEnBatalla {
    pub id: EscuadraId,
    pub tropa: Tropa,
    pub dueno: Option<HeroeId>,
    pub efectivos: i64,
    pub nivel: u8,
    pub experiencia: Mil,
    pub moral: Mil,
    pub formacion: u8,
    pub formaciones: u32,
}

impl EscuadraEnBatalla {
    pub fn sin_dueno(id: EscuadraId, tropa: Tropa, efectivos: i64) -> Self {
        Self { id, tropa, dueno: None, efectivos, nivel: 1, experiencia: 0, moral: MORAL_MAXIMA, formacion: 0, formaciones: 1 }
    }

    pub fn con_formaciones(mut self, formaciones: u32, primera: u8) -> Self {
        self.formaciones = formaciones;
        if self.formacion >= 32 || formaciones & (1 << self.formacion) == 0 {
            self.formacion = primera;
        }
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Participante {
    pub heroe: HeroeId,
    pub faccion: Option<FaccionId>,
    pub controlador: Controlador,
    pub escuadras: Vec<EscuadraEnBatalla>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BandoDeTicket {
    pub faccion: Option<FaccionId>,
    pub capacidad: usize,
    pub participantes: Vec<Participante>,
    pub sin_heroe: Vec<EscuadraEnBatalla>,
}

impl BandoDeTicket {
    pub fn nuevo(faccion: Option<FaccionId>, participantes: Vec<Participante>, sin_heroe: Vec<EscuadraEnBatalla>) -> Self {
        Self { faccion, capacidad: 0, participantes, sin_heroe }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdificioCongelado {
    pub id: u32,
    pub tipo: String,
    pub centro: Punto,
    pub ancho: u32,
    pub alto: u32,
    pub nivel_interno: u8,
    pub estado: EstadoEdificio,
    pub danado: bool,
    pub receta: Option<String>,
    pub buey: bool,
    pub mejorando: bool,
    pub frente: trazado::Lado,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecintoCongelado {
    pub id: u32,
    pub nivel: u8,
    pub celdas: Vec<CeldaMuro>,
    pub brechas: Vec<(u32, u32)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AscensoCongelado {
    pub nivel_objetivo: u32,
    pub avance: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlazaCongelada {
    pub layout_version: u32,
    pub unidades_por_celda: u32,
    pub edificios: Vec<EdificioCongelado>,
    pub recintos: Vec<RecintoCongelado>,
    pub radio_ul: i32,
    pub calles: Vec<RectLocal>,
    pub caminos: Vec<RectLocal>,
    pub nivel: u32,
    pub era: u8,
    pub grado: u8,
    pub ascenso: Option<AscensoCongelado>,
    pub por_levantar: Vec<CeldaMuro>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ticket {
    pub revision: u32,
    pub contexto: Contexto,
    pub duracion_maxima: i64,
    pub atacante: BandoDeTicket,
    pub defensor: BandoDeTicket,
    pub plaza: Option<PlazaCongelada>,
}

impl Ticket {
    pub fn nuevo(r: &Reglas, contexto: Contexto, mut atacante: BandoDeTicket, mut defensor: BandoDeTicket) -> Self {
        atacante.capacidad = contexto.capacidad(r);
        defensor.capacidad = contexto.capacidad(r);
        let duracion_maxima = contexto.duracion(r);
        Self { revision: 0, contexto, duracion_maxima, atacante, defensor, plaza: None }
    }

    pub fn bando(&self, lado: Lado) -> &BandoDeTicket {
        match lado {
            Lado::Atacante => &self.atacante,
            Lado::Defensor => &self.defensor,
        }
    }

    fn bando_mut(&mut self, lado: Lado) -> &mut BandoDeTicket {
        match lado {
            Lado::Atacante => &mut self.atacante,
            Lado::Defensor => &mut self.defensor,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Incorporacion {
    pub secuencia: u32,
    pub lado: Lado,
    pub participante: Participante,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotivoSalida {
    NoConectado,
    Eliminado,
    Abandono,
    Desconexion,
    Bajada,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EscuadraDeSalida {
    pub escuadra: EscuadraId,
    pub supervivientes: i64,
    pub muertos: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SalidaBatalla {
    pub intento: String,
    pub revision: u32,
    pub heroe: HeroeId,
    pub motivo: MotivoSalida,
    pub derrotado: bool,
    pub escuadras: Vec<EscuadraDeSalida>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Salida {
    pub heroe: HeroeId,
    pub motivo: MotivoSalida,
    pub derrotado: bool,
    pub en: Instante,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bloqueo {
    pub ejercitos: Vec<ColumnaId>,
    pub caravanas: Vec<CaravanaId>,
    pub asentamiento: Option<AsentamientoId>,
    pub campamento: Option<CampamentoId>,
    pub pueblo: Option<u64>,
    pub avanzada: Option<u64>,
    pub cerco: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstadoBatalla {
    Convocando,
    Asignada,
    EnCurso,
    Aplicada,
    Cancelada,
    Fallida,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instancia {
    pub host: String,
    pub puerto: u16,
    pub protocolo: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub heroe: HeroeId,
    pub token: String,
    pub expira_en: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asignacion {
    pub intento: String,
    pub servidor: String,
    pub revision: u32,
    pub instancia: Instancia,
    pub tokens: Vec<Token>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorBatalla {
    NoActiva,
    YaAsignada,
    EnConvocatoria,
    RevisionVieja,
    EstadoInvalido,
    ServidorAjeno,
    TokenInvalido(HeroeId),
    NoCombate(HeroeId),
    LadoLleno,
    YaSalio(HeroeId),
    YaCombate(HeroeId),
    NoPuedeCancelar,
    YaEmpezada,
    SalidaInvalida,
    SalidaIncompleta,
    Resultado(ErrorResultado),
    OtroResultado,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Efecto<T> {
    Aplicado(T),
    SinCambios,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SalidaAplicada {
    pub liberar: Vec<EscuadraId>,
    pub bajas: Vec<(EscuadraId, i64)>,
    pub herido: bool,
    pub cancelada: bool,
    pub reabierta: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Batalla {
    pub id: BatallaId,
    pub estado: EstadoBatalla,
    pub iniciada_por: HeroeId,
    pub punto: Punto,
    pub ticket: Ticket,
    pub incorporaciones: Vec<Incorporacion>,
    pub salidas: Vec<Salida>,
    pub bloqueo: Bloqueo,
    pub expira_en: Instante,
    pub convocatoria_hasta: Option<Instante>,
    pub iniciada_en: Option<Instante>,
    pub aplicada_en: Option<Instante>,
    pub cerrada_en: Option<Instante>,
    pub asignacion: Option<Asignacion>,
    pub asignada_en: Instante,
    pub resultado: Option<Resultado>,
    pub procedencias: [Option<Punto>; 2],
}

impl Batalla {
    pub fn abrir(r: &Reglas, id: BatallaId, iniciada_por: HeroeId, punto: Punto, ticket: Ticket, bloqueo: Bloqueo, ahora: Instante) -> Self {
        let convocatoria_hasta = ticket.contexto.tiene_convocatoria().then_some(ahora + r.batalla.convocatoria);
        Self {
            id,
            estado: EstadoBatalla::Convocando,
            iniciada_por,
            punto,
            ticket,
            incorporaciones: vec![],
            salidas: vec![],
            bloqueo,
            expira_en: convocatoria_hasta.unwrap_or(ahora) + r.batalla.plazo_asignacion,
            convocatoria_hasta,
            iniciada_en: None,
            aplicada_en: None,
            cerrada_en: None,
            asignacion: None,
            asignada_en: 0,
            resultado: None,
            procedencias: [None, None],
        }
    }

    pub fn cerrada(&self) -> bool {
        matches!(self.estado, EstadoBatalla::Aplicada | EstadoBatalla::Cancelada | EstadoBatalla::Fallida)
    }

    pub fn activa(&self, ahora: Instante) -> bool {
        !self.cerrada() && ahora < self.expira_en
    }

    pub fn en_convocatoria(&self, ahora: Instante) -> bool {
        self.convocatoria_hasta.is_some_and(|h| ahora < h)
    }

    pub fn pendiente_de_asignar(&self, ahora: Instante) -> bool {
        self.estado == EstadoBatalla::Convocando && self.activa(ahora) && !self.en_convocatoria(ahora)
    }

    pub fn retirable(&self, r: &Reglas, ahora: Instante) -> bool {
        self.cerrada() && ahora >= self.cerrada_en.or(self.aplicada_en).unwrap_or(self.expira_en) + r.batalla.conservar_cerradas
    }

    pub fn salio(&self, heroe: HeroeId) -> bool {
        self.salidas.iter().any(|s| s.heroe == heroe)
    }

    fn participantes(&self) -> impl Iterator<Item = (Lado, &Participante)> {
        let t = &self.ticket;
        t.atacante
            .participantes
            .iter()
            .map(|p| (Lado::Atacante, p))
            .chain(t.defensor.participantes.iter().map(|p| (Lado::Defensor, p)))
            .chain(self.incorporaciones.iter().map(|i| (i.lado, &i.participante)))
            .filter(|(_, p)| !self.salio(p.heroe))
    }

    pub fn participante(&self, heroe: HeroeId) -> Option<&Participante> {
        self.participantes().find(|(_, p)| p.heroe == heroe).map(|(_, p)| p)
    }

    pub fn lado_de(&self, heroe: HeroeId) -> Option<Lado> {
        self.participantes().find(|(_, p)| p.heroe == heroe).map(|(l, _)| l)
    }

    pub fn salida_de(&self, heroe: HeroeId) -> Option<&Salida> {
        self.salidas.iter().find(|s| s.heroe == heroe)
    }

    pub fn lado_de_quien_salio(&self, heroe: HeroeId) -> Option<Lado> {
        let t = &self.ticket;
        let en = |ps: &[Participante]| ps.iter().any(|p| p.heroe == heroe);
        if !self.salio(heroe) {
            return None;
        }
        if en(&t.atacante.participantes) {
            return Some(Lado::Atacante);
        }
        if en(&t.defensor.participantes) {
            return Some(Lado::Defensor);
        }
        self.incorporaciones.iter().find(|i| i.participante.heroe == heroe).map(|i| i.lado)
    }

    pub fn heroes_que_combaten(&self) -> impl Iterator<Item = HeroeId> + '_ {
        self.participantes().map(|(_, p)| p.heroe)
    }

    pub fn escuadras_de(&self) -> impl Iterator<Item = &EscuadraEnBatalla> + '_ {
        let t = &self.ticket;
        self.participantes().flat_map(|(_, p)| p.escuadras.iter()).chain(t.atacante.sin_heroe.iter()).chain(t.defensor.sin_heroe.iter())
    }

    pub fn escuadras_con_candado(&self) -> Vec<EscuadraId> {
        self.escuadras_de().filter(|e| e.dueno.is_some()).map(|e| e.id).collect()
    }

    fn humanos(&self) -> usize {
        self.participantes().filter(|(_, p)| p.controlador == Controlador::Humano).count()
    }

    fn en_el_lado(&self, lado: Lado) -> usize {
        self.participantes().filter(|(l, _)| *l == lado).count()
    }

    pub fn unirse(&mut self, ahora: Instante, lado: Lado, entran: Vec<Participante>, columna: Option<ColumnaId>) -> Result<Vec<u32>, ErrorBatalla> {
        if !self.activa(ahora) {
            return Err(ErrorBatalla::NoActiva);
        }
        if let Some(p) = entran.iter().find(|p| self.salio(p.heroe)) {
            return Err(ErrorBatalla::YaSalio(p.heroe));
        }
        if let Some(p) = entran.iter().enumerate().find(|(i, p)| self.participante(p.heroe).is_some() || entran[..*i].iter().any(|x| x.heroe == p.heroe)) {
            return Err(ErrorBatalla::YaCombate(p.1.heroe));
        }
        if self.en_el_lado(lado) + entran.len() > self.ticket.bando(lado).capacidad {
            return Err(ErrorBatalla::LadoLleno);
        }
        if let Some(c) = columna.filter(|c| !self.bloqueo.ejercitos.contains(c)) {
            self.bloqueo.ejercitos.push(c);
        }
        if self.en_convocatoria(ahora) {
            self.ticket.bando_mut(lado).participantes.extend(entran);
            return Ok(vec![]);
        }
        let base = self.incorporaciones.iter().map(|i| i.secuencia).max().unwrap_or(0);
        let secuencias = (1..=entran.len() as u32).map(|i| base + i).collect();
        self.incorporaciones.extend(entran.into_iter().enumerate().map(|(i, participante)| Incorporacion { secuencia: base + i as u32 + 1, lado, participante }));
        Ok(secuencias)
    }

    pub fn cancelar(&mut self, ahora: Instante, heroe: HeroeId) -> Result<Vec<EscuadraId>, ErrorBatalla> {
        if !self.activa(ahora) {
            return Err(ErrorBatalla::NoActiva);
        }
        if heroe != self.iniciada_por || !matches!(self.estado, EstadoBatalla::Convocando | EstadoBatalla::Asignada) {
            return Err(ErrorBatalla::NoPuedeCancelar);
        }
        let liberar = self.escuadras_con_candado();
        self.cerrar(EstadoBatalla::Cancelada, ahora);
        Ok(liberar)
    }

    pub fn vencer(&mut self, ahora: Instante) -> Option<Vec<EscuadraId>> {
        if self.cerrada() || ahora < self.expira_en {
            return None;
        }
        let liberar = self.escuadras_con_candado();
        self.cerrar(EstadoBatalla::Fallida, ahora);
        Some(liberar)
    }

    pub fn agotar_el_tiempo(&mut self, ahora: Instante) -> Option<Vec<EscuadraId>> {
        if self.cerrada() || ahora < self.expira_en {
            return None;
        }
        let liberar = self.escuadras_con_candado();
        self.aplicada_en = Some(ahora);
        self.cerrar(EstadoBatalla::Aplicada, ahora);
        Some(liberar)
    }

    pub fn resolver_con_numeros(&mut self, ahora: Instante) -> Option<Vec<EscuadraId>> {
        if !self.activa(ahora) || self.convocatoria_hasta.is_none_or(|h| ahora < h) {
            return None;
        }
        let liberar = self.escuadras_con_candado();
        self.aplicada_en = Some(ahora);
        self.cerrar(EstadoBatalla::Aplicada, ahora);
        Some(liberar)
    }

    fn cerrar(&mut self, estado: EstadoBatalla, ahora: Instante) {
        self.estado = estado;
        self.cerrada_en = Some(ahora);
    }

    fn comprobar_asignacion(&self, intento: &str, servidor: &str, revision: u32) -> Result<(), ErrorBatalla> {
        match &self.asignacion {
            Some(a) if a.intento == intento && a.servidor == servidor => {}
            _ => return Err(ErrorBatalla::ServidorAjeno),
        }
        if revision != self.ticket.revision {
            return Err(ErrorBatalla::RevisionVieja);
        }
        Ok(())
    }

    fn token_valido(&self, t: &Token) -> bool {
        self.participante(t.heroe).is_some_and(|p| p.controlador == Controlador::Humano)
    }

    pub fn registrar_asignacion(&mut self, r: &Reglas, ahora: Instante, a: Asignacion) -> Result<Efecto<()>, ErrorBatalla> {
        if !self.activa(ahora) {
            return Err(ErrorBatalla::NoActiva);
        }
        if self.asignacion.as_ref().is_some_and(|x| x.intento == a.intento && x.servidor == a.servidor) {
            return Ok(Efecto::SinCambios);
        }
        if self.estado != EstadoBatalla::Convocando {
            return Err(ErrorBatalla::YaAsignada);
        }
        if self.en_convocatoria(ahora) {
            return Err(ErrorBatalla::EnConvocatoria);
        }
        if a.revision != self.ticket.revision {
            return Err(ErrorBatalla::RevisionVieja);
        }
        if let Some((_, t)) = a.tokens.iter().enumerate().find(|&(i, t)| !self.token_valido(t) || a.tokens[..i].iter().any(|x| x.heroe == t.heroe)) {
            return Err(ErrorBatalla::TokenInvalido(t.heroe));
        }
        self.asignacion = Some(a);
        self.asignada_en = ahora;
        self.estado = EstadoBatalla::Asignada;
        self.expira_en = ahora + r.batalla.plazo_inicio;
        Ok(Efecto::Aplicado(()))
    }

    pub fn confirmar_inicio(&mut self, r: &Reglas, ahora: Instante, intento: &str, servidor: &str, revision: u32) -> Result<Efecto<()>, ErrorBatalla> {
        if !self.activa(ahora) {
            return Err(ErrorBatalla::NoActiva);
        }
        self.comprobar_asignacion(intento, servidor, revision)?;
        match self.estado {
            EstadoBatalla::EnCurso => Ok(Efecto::SinCambios),
            EstadoBatalla::Asignada => {
                self.estado = EstadoBatalla::EnCurso;
                self.iniciada_en = Some(ahora);
                self.expira_en = ahora + self.ticket.duracion_maxima + r.batalla.margen;
                Ok(Efecto::Aplicado(()))
            }
            _ => Err(ErrorBatalla::EstadoInvalido),
        }
    }

    pub fn registrar_tokens(&mut self, ahora: Instante, intento: &str, servidor: &str, tokens: Vec<Token>) -> Result<(), ErrorBatalla> {
        if !self.activa(ahora) {
            return Err(ErrorBatalla::NoActiva);
        }
        self.comprobar_asignacion(intento, servidor, self.ticket.revision)?;
        if !matches!(self.estado, EstadoBatalla::Asignada | EstadoBatalla::EnCurso) {
            return Err(ErrorBatalla::EstadoInvalido);
        }
        if let Some(t) = tokens.iter().find(|t| !self.token_valido(t)) {
            return Err(ErrorBatalla::TokenInvalido(t.heroe));
        }
        let a = self.asignacion.as_mut().expect("comprobar_asignacion lo garantiza");
        for t in tokens {
            a.tokens.retain(|x| x.heroe != t.heroe);
            a.tokens.push(t);
        }
        Ok(())
    }

    pub fn registrar_salida(&mut self, r: &Reglas, ahora: Instante, servidor: &str, s: SalidaBatalla) -> Result<Efecto<SalidaAplicada>, ErrorBatalla> {
        if !self.activa(ahora) {
            return Err(ErrorBatalla::NoActiva);
        }
        if self.salio(s.heroe) {
            return Ok(Efecto::SinCambios);
        }
        self.comprobar_asignacion(&s.intento, servidor, s.revision)?;
        let suyas: Vec<EscuadraEnBatalla> = self.participante(s.heroe).ok_or(ErrorBatalla::NoCombate(s.heroe))?.escuadras.clone();
        let antes_de_empezar = s.motivo == MotivoSalida::NoConectado;
        if antes_de_empezar != (self.estado == EstadoBatalla::Asignada) || (!antes_de_empezar && self.estado != EstadoBatalla::EnCurso) {
            return Err(ErrorBatalla::EstadoInvalido);
        }
        let mut bajas = vec![];
        if !antes_de_empezar {
            for (i, e) in s.escuadras.iter().enumerate() {
                let autorizada = suyas.iter().find(|x| x.id == e.escuadra).ok_or(ErrorBatalla::SalidaInvalida)?;
                if s.escuadras[..i].iter().any(|x| x.escuadra == e.escuadra) || e.supervivientes < 0 || e.muertos < 0 || e.supervivientes + e.muertos != autorizada.efectivos {
                    return Err(ErrorBatalla::SalidaInvalida);
                }
                bajas.push((e.escuadra, e.supervivientes));
            }
            if bajas.len() != suyas.len() {
                return Err(ErrorBatalla::SalidaIncompleta);
            }
        }
        let herido = !antes_de_empezar && s.derrotado;
        let mut aplicada = self.anotar_salida(r, ahora, s.heroe, s.motivo, s.derrotado, &suyas);
        aplicada.bajas = bajas;
        aplicada.herido = herido;
        Ok(Efecto::Aplicado(aplicada))
    }

    pub fn bajarse(&mut self, r: &Reglas, ahora: Instante, heroe: HeroeId) -> Result<SalidaAplicada, ErrorBatalla> {
        if !self.activa(ahora) {
            return Err(ErrorBatalla::NoActiva);
        }
        if self.salio(heroe) {
            return Err(ErrorBatalla::YaSalio(heroe));
        }
        let suyas: Vec<EscuadraEnBatalla> = self.participante(heroe).ok_or(ErrorBatalla::NoCombate(heroe))?.escuadras.clone();
        if self.estado == EstadoBatalla::EnCurso {
            return Err(ErrorBatalla::YaEmpezada);
        }
        Ok(self.anotar_salida(r, ahora, heroe, MotivoSalida::Bajada, false, &suyas))
    }

    pub fn cambiar_escuadras(&mut self, r: &Reglas, ahora: Instante, heroe: HeroeId, nuevas: Vec<EscuadraEnBatalla>) -> Result<Efecto<(Vec<EscuadraId>, bool)>, ErrorBatalla> {
        if !self.activa(ahora) {
            return Err(ErrorBatalla::NoActiva);
        }
        if self.salio(heroe) {
            return Err(ErrorBatalla::YaSalio(heroe));
        }
        let antes: Vec<EscuadraId> = self.participante(heroe).ok_or(ErrorBatalla::NoCombate(heroe))?.escuadras.iter().map(|e| e.id).collect();
        if self.estado == EstadoBatalla::EnCurso {
            return Err(ErrorBatalla::YaEmpezada);
        }
        let mut viejas = antes.clone();
        viejas.sort_unstable();
        let mut ids: Vec<EscuadraId> = nuevas.iter().map(|e| e.id).collect();
        ids.sort_unstable();
        if viejas == ids {
            return Ok(Efecto::SinCambios);
        }
        let t = &mut self.ticket;
        let p = t
            .atacante
            .participantes
            .iter_mut()
            .chain(t.defensor.participantes.iter_mut())
            .chain(self.incorporaciones.iter_mut().map(|i| &mut i.participante))
            .find(|p| p.heroe == heroe)
            .expect("combate en ella");
        p.escuadras = nuevas;
        let liberar = antes.into_iter().filter(|e| ids.binary_search(e).is_err()).collect();
        let reabierta = self.estado == EstadoBatalla::Asignada || !self.en_convocatoria(ahora);
        if reabierta {
            self.ticket.revision += 1;
            if self.estado == EstadoBatalla::Asignada {
                self.estado = EstadoBatalla::Convocando;
                self.asignacion = None;
                self.expira_en = ahora + r.batalla.plazo_asignacion;
            }
        }
        Ok(Efecto::Aplicado((liberar, reabierta)))
    }

    fn anotar_salida(&mut self, r: &Reglas, ahora: Instante, heroe: HeroeId, motivo: MotivoSalida, derrotado: bool, suyas: &[EscuadraEnBatalla]) -> SalidaAplicada {
        let antes_de_empezar = matches!(motivo, MotivoSalida::NoConectado | MotivoSalida::Bajada);
        let liberar: Vec<EscuadraId> = suyas.iter().map(|e| e.id).collect();
        let atacaba = self.lado_de(heroe) == Some(Lado::Atacante);
        self.salidas.push(Salida { heroe, motivo, derrotado, en: ahora });
        if self.iniciada_por == heroe {
            let primero = self.participantes().find(|(l, _)| *l == Lado::Atacante).map(|(_, p)| p.heroe);
            if let Some(h) = primero {
                self.iniciada_por = h;
            }
        }
        let mut aplicada = SalidaAplicada { liberar, bajas: vec![], herido: false, cancelada: false, reabierta: false };
        if antes_de_empezar {
            self.ticket.atacante.participantes.retain(|p| p.heroe != heroe);
            self.ticket.defensor.participantes.retain(|p| p.heroe != heroe);
            self.incorporaciones.retain(|i| i.participante.heroe != heroe);
            let del_asalto = matches!(self.ticket.contexto, Contexto::Asedio { .. });
            let sin_humanos = self.humanos() == 0 && !del_asalto && !matches!(self.ticket.contexto, Contexto::SaqueoCaravana { .. } | Contexto::IntentoOcupacion { .. } | Contexto::Levantamiento { .. });
            if sin_humanos || (!del_asalto && atacaba && self.en_el_lado(Lado::Atacante) == 0) {
                aplicada.cancelada = true;
                aplicada.liberar = self.escuadras_con_candado();
                aplicada.liberar.extend(suyas.iter().map(|e| e.id));
                self.cerrar(EstadoBatalla::Cancelada, ahora);
            } else if self.estado == EstadoBatalla::Asignada || !self.en_convocatoria(ahora) {
                aplicada.reabierta = true;
                self.ticket.revision += 1;
                if self.estado == EstadoBatalla::Asignada {
                    self.estado = EstadoBatalla::Convocando;
                    self.asignacion = None;
                    self.expira_en = ahora + r.batalla.plazo_asignacion;
                }
            }
        }
        aplicada
    }

    pub fn aplicar_resultado(&mut self, ahora: Instante, servidor: &str, res: Resultado) -> Result<Efecto<Efectos>, ErrorBatalla> {
        if self.estado == EstadoBatalla::Aplicada {
            return if self.resultado.as_ref() == Some(&res) { Ok(Efecto::SinCambios) } else { Err(ErrorBatalla::OtroResultado) };
        }
        if self.estado != EstadoBatalla::EnCurso {
            return Err(ErrorBatalla::EstadoInvalido);
        }
        if !self.activa(ahora) {
            return Err(ErrorBatalla::NoActiva);
        }
        self.validar_resultado(servidor, &res).map_err(ErrorBatalla::Resultado)?;
        let efectos = self.efectos_del_resultado(&res);
        self.resultado = Some(res);
        self.aplicada_en = Some(ahora);
        self.cerrar(EstadoBatalla::Aplicada, ahora);
        Ok(Efecto::Aplicado(efectos))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bloqueos {
    pub heroes: BTreeSet<HeroeId>,
    pub ejercitos: BTreeSet<ColumnaId>,
    pub caravanas: BTreeSet<CaravanaId>,
    pub asentamientos: BTreeSet<AsentamientoId>,
    pub campamentos: BTreeSet<CampamentoId>,
    pub pueblos: BTreeSet<u64>,
    pub avanzadas: BTreeSet<u64>,
    pub cercos: BTreeSet<u64>,
}

impl Bloqueos {
    pub fn heroe_bloqueado(&self, heroe: HeroeId, plaza_donde_esta: Option<AsentamientoId>) -> bool {
        self.heroes.contains(&heroe) || plaza_donde_esta.is_some_and(|p| self.asentamientos.contains(&p))
    }
}

pub fn bloqueos_de<'a>(batallas: impl IntoIterator<Item = &'a Batalla>, ahora: Instante) -> Bloqueos {
    let mut b = Bloqueos::default();
    for x in batallas.into_iter().filter(|x| x.activa(ahora)) {
        b.heroes.extend(x.heroes_que_combaten());
        b.ejercitos.extend(&x.bloqueo.ejercitos);
        b.caravanas.extend(&x.bloqueo.caravanas);
        b.asentamientos.extend(x.bloqueo.asentamiento);
        b.campamentos.extend(x.bloqueo.campamento);
        b.pueblos.extend(x.bloqueo.pueblo);
        b.avanzadas.extend(x.bloqueo.avanzada);
        b.cercos.extend(x.bloqueo.cerco);
    }
    b
}

pub fn candados_vencidos(batallas: &[Batalla], ahora: Instante) -> Vec<EscuadraId> {
    batallas.iter().filter(|b| !b.cerrada() && ahora >= b.expira_en).flat_map(|b| b.escuadras_con_candado()).collect()
}

pub fn uuid_de_batalla(game_id: &str, n: u64) -> String {
    let resumen = |semilla: u32| {
        let h = game_id.encode_utf16().fold(semilla, |h, c| (h ^ c as u32).wrapping_mul(0x0100_0193));
        format!("{h:08x}")
    };
    let (a, b, c) = (resumen(0x811c_9dc5), resumen(0x0100_0193), format!("{n:016x}"));
    format!("{a}-{}-{}-{}-{}", &b[0..4], &b[4..8], &c[0..4], &c[4..16])
}

#[cfg(test)]
mod pruebas;

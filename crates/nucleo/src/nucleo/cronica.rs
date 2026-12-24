use super::*;
use crate::estado::Dato;
use crate::proyeccion::{eventos::evento_dominio, ids};
use contrato::v1 as pb;
use prost::Message;
use std::collections::BTreeSet;

pub(super) const DIRECTORIO: &str = "cronica";
pub const LIMITE_POR_DEFECTO: u32 = 200;
pub const LIMITE_MAXIMO: u32 = 1_000;

pub(super) type Apunte = (u64, Instante, Vec<u8>);
pub type Responder = Box<dyn FnOnce(pb::Cronica) + Send>;

const NIVEL_MINIMO_CANTADO: i64 = 3;

impl Nucleo {
    pub(super) fn cronica(&mut self, hechos: &[EventoNucleo]) -> Vec<EventoNucleo> {
        let plaza = |h: &EventoNucleo| h.asentamientos.first().copied();
        let datos = |h: &EventoNucleo, claves: &[&str]| claves.iter().filter_map(|k| h.dato(k)).filter_map(|f| u32::try_from(f).ok()).collect::<Vec<u32>>();
        let mut entradas = Vec::new();
        for h in hechos {
            let facciones = match h.codigo.as_ref() {
                "asentamiento.conquistada" => datos(h, &["faccion", "faccionAnterior"]),
                "fundacion.asentamiento_fundado" => datos(h, &["faccion"]),
                "diplomacia.guerra_declarada" => datos(h, &["atacante", "contra"]),
                "diplomacia.rebelion_vasallo" | "diplomacia.vasallo_liberado" | "diplomacia.vasallo_conquistado" | "diplomacia.anexion" => datos(h, &["faccionA", "faccionB"]),
                "diplomacia.fusion" => datos(h, &["faccionA", "faccionB", "faccion"]),
                "titulo.nace" | "titulo.cambia_manos" => datos(h, &["faccion", "faccionAnterior"]),
                "tecnologia.logro" | "era.comienza" => Vec::new(),
                "aedas.canta_descubrimiento" | "aedas.epica_cumplida" => datos(h, &["faccion"]),
                "cerco.plantado" | "cerco.turno_cerrado" | "cerco.asalto_convocado" | "cerco.asalto_aplazado" | "cerco.brecha_abierta" | "cerco.eleccion" | "cerco.acabado" => datos(h, &["faccionAtacante", "faccionDefensora"]),
                "asentamiento.ruinas" => h.facciones.clone(),
                "asentamiento.nivel_subio" => match h.dato("nivel") {
                    Some(n) if n >= NIVEL_MINIMO_CANTADO && self.primera_en_llegar(hechos, plaza(h), n) && self.estado.niveles_cantados.insert(n) => h.facciones.clone(),
                    _ => continue,
                },
                _ => continue,
            };
            entradas.push(entrada(h, facciones, plaza(h)));
        }
        entradas
    }

    fn primera_en_llegar(&self, hechos: &[EventoNucleo], plaza: Option<u64>, nivel: i64) -> bool {
        let suben: BTreeSet<u64> = hechos.iter().filter(|h| h.codigo == "asentamiento.nivel_subio" && h.dato("nivel") == Some(nivel)).filter_map(|h| h.asentamientos.first().copied()).collect();
        let suben_con_el_nivel = suben.iter().filter(|p| self.estado.asentamientos.get(p).is_some_and(|a| i64::from(a.nivel()) >= nivel)).count() as u32;
        plaza.is_some() && self.plazas_con_alcanzado(nivel as u32) == suben_con_el_nivel
    }
}

impl Nucleo {
    pub(super) fn apuntar_cronica(&mut self, v: u64, entradas: &[EventoNucleo]) {
        if entradas.is_empty() || self.cronica.is_none() {
            return;
        }
        let apuntes: Vec<Apunte> = entradas.iter().map(|e| (v, e.en, evento_dominio(self, e, v).encode_to_vec())).collect();
        self.cronica.as_mut().expect("mirado").extend(apuntes);
    }

    pub(super) fn volcar_cronica(&mut self) {
        if let (Some(p), Some(c)) = (&self.persist, &mut self.cronica) {
            if !c.is_empty() && p.fotos.send(MsgFoto::Cronica(std::mem::take(c))).is_err() {
                eprintln!("nucleo: AVISO el hilo de fotos terminó: la crónica no se guarda hasta reiniciar el servidor");
                self.cronica = None;
            }
        }
    }

    pub fn pedir_cronica(&mut self, pedir: pb::PedirCronica, responder: Responder) {
        self.volcar_cronica();
        let version = self.estado.version;
        let vacia = |pedir: &pb::PedirCronica| pb::Cronica { peticion_id: pedir.peticion_id.clone(), version, ..Default::default() };
        let Some(p) = &self.persist else { return responder(vacia(&pedir)) };
        if let Err(mpsc::SendError(MsgFoto::PedirCronica { pedir, responder, .. })) = p.fotos.send(MsgFoto::PedirCronica { pedir, version, responder }) {
            responder(vacia(&pedir));
        }
    }
}

pub(super) fn pagina(diario: Option<&Diario>, pedir: &pb::PedirCronica, version: u64) -> pb::Cronica {
    let limite = match pedir.limite {
        0 => LIMITE_POR_DEFECTO,
        l => l.min(LIMITE_MAXIMO),
    };
    let mut c = pb::Cronica { peticion_id: pedir.peticion_id.clone(), version, ..Default::default() };
    let Some(d) = diario else { return c };
    let leida = d.pagina(pedir.desde_version, pedir.hasta_version, u64::from(limite)).and_then(|p| {
        let entradas = p.apuntes.iter().map(|a| pb::EventoDominio::decode(a.datos.as_slice()).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))).collect::<io::Result<_>>()?;
        Ok((entradas, p.mas_antiguas, p.mas_recientes))
    });
    match leida {
        Ok((entradas, antiguas, recientes)) => (c.entradas, c.mas_antiguas, c.mas_recientes) = (entradas, antiguas, recientes),
        Err(e) => eprintln!("nucleo: no se pudo leer la crónica: {e}"),
    }
    c
}

fn entrada(h: &EventoNucleo, facciones: Vec<u32>, plaza: Option<u64>) -> EventoNucleo {
    let mut valores = vec![("tipo", Dato::Texto(h.codigo.to_string())), ("faccionIds", Dato::Lista(facciones.iter().map(|&f| Dato::Texto(ids::faccion(f))).collect()))];
    valores.extend(plaza.map(|p| ("asentamientoId", Dato::Texto(ids::asentamiento(p)))));
    valores.extend(h.valores.iter().filter(|(k, _)| matches!(*k, "titulo" | "contador" | "era" | "tecnologia" | "motivo" | "primeros") || (*k == "nombre" && h.codigo == "asentamiento.ruinas")).cloned());
    let datos = match h.codigo.as_ref() {
        "asentamiento.nivel_subio" => h.datos.iter().filter(|(k, _)| *k == "nivel").copied().collect(),
        "cerco.acabado" => h.datos.iter().filter(|(k, _)| *k == "motivo").copied().collect(),
        "asentamiento.ruinas" => h.datos.iter().filter(|(k, _)| matches!(*k, "por" | "faccion")).copied().collect(),
        "tecnologia.logro" | "era.comienza" => h.datos.clone(),
        _ => Vec::new(),
    };
    EventoNucleo { valores, publico: true, ..EventoNucleo::nuevo("cronica.entrada", h.en, datos) }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sin_hilo_de_fotos_la_cronica_deja_de_apuntarse() {
        let reglas = Reglas::default();
        let rutas = Arc::new(Rutas::desde_grafo(&Default::default()));
        let dir = tempfile::tempdir().unwrap();
        let a = Arranque { reglas, ajustes: Ajustes::default(), semilla: 1, inicio: 0, rutas, mundo_hash: "h".into(), mundo: None };
        let mut n = Nucleo::con_persistencia(a, dir.path(), persistencia::Config::default()).unwrap();
        let (sin_hilo, _) = mpsc::channel();
        let vivo = std::mem::replace(&mut n.persist.as_mut().unwrap().fotos, sin_hilo);
        n.cronica.as_mut().unwrap().push((1, 0, vec![1]));
        n.volcar_cronica();
        assert!(n.cronica.is_none());
        n.persist.as_mut().unwrap().fotos = vivo;
    }
}

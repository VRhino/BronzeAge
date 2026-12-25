use super::contratos::puerta::Desenlace;
use super::*;
use militar::heroe::{Controlador, Residencia};
use serde_json::{json, Map, Value};

pub const FICHERO: &str = "medidas.jsonl";

const HECHOS: [&str; 8] = ["heroe.creado", "mision.cumplida", "mision.saltada", "mercado.", "cerco.", "batalla.aplicada", "combate.asedio_conquista", "combate.asedio_resistido"];

struct Orden {
    nombre: String,
    actor: String,
    cerco: Option<u64>,
    en_plaza: Option<u64>,
}

#[derive(Default)]
pub(super) struct Medidas {
    orden: Option<Orden>,
    batallas: Vec<Value>,
    lineas: String,
}

fn ayuda(c: &Comando) -> (Option<u64>, Option<u64>) {
    match c {
        Comando::EntrarEnCerco { cerco, .. } | Comando::GuarnecerCerco { cerco, .. } | Comando::DepositarEnCerco { cerco, .. } | Comando::AmpliarAlmacenDeCerco { cerco, .. } | Comando::ArmarEnCerco { cerco, .. } => (Some(*cerco), None),
        Comando::Guarnecer { asentamiento, .. } | Comando::DejarEnPlaza { asentamiento, .. } | Comando::RepararBrecha { asentamiento, .. } => (None, Some(*asentamiento)),
        _ => (None, None),
    }
}

fn medido(h: &EventoNucleo) -> Value {
    let mut m: Map<String, Value> = h.datos.iter().map(|&(k, v)| (k.to_owned(), json!(v))).collect();
    m.extend(h.valores.iter().filter_map(|(k, v)| if let crate::estado::Dato::Texto(s) = v { Some((k.to_string(), json!(s))) } else { None }));
    json!({ "codigo": h.codigo, "heroes": h.heroes, "plazas": h.asentamientos, "datos": m })
}

impl Nucleo {
    pub(super) fn medir_orden(&mut self, p: &Peticion) {
        if let Some(m) = &mut self.medidas {
            let nombre = format!("{:?}", p.comando).split(|c: char| !c.is_alphanumeric()).next().unwrap_or_default().to_owned();
            let (cerco, en_plaza) = ayuda(&p.comando);
            m.orden = Some(Orden { nombre, actor: p.actor.clone(), cerco, en_plaza });
        }
    }

    pub(super) fn olvidar_medida(&mut self) {
        if let Some(m) = &mut self.medidas {
            m.orden = None;
            m.batallas.clear();
        }
    }

    pub(in crate::nucleo) fn medir_batalla(&mut self, d: &Desenlace) {
        if let Some(m) = &mut self.medidas {
            m.batallas.push(json!({ "atacantes": d.atacantes, "defensores": d.defensores, "ganaAtacante": d.gana_atacante, "empate": d.empate, "bandidos": d.nivel_bandidos }));
        }
    }

    pub(super) fn apuntar_medidas(&mut self, v: u64, t: Instante, eventos: &[EventoNucleo]) {
        let Some(m) = &mut self.medidas else { return };
        let (orden, batallas) = (m.orden.take(), std::mem::take(&mut m.batallas));
        let orden = orden.and_then(|Orden { nombre, actor, cerco, en_plaza }| {
            let h = self.heroe_de_cuenta(&actor).filter(|h| h.heroe.controlador == Controlador::Humano)?;
            let plaza = if let Some(Residencia::Asentamiento(a)) = h.heroe.residencia { Some(u64::from(a)) } else { None };
            Some(json!({ "nombre": nombre, "heroe": h.heroe.id, "cerco": cerco, "enPlaza": en_plaza, "plaza": plaza, "faccion": h.faccion, "cargo": !self.puestos_de(h.heroe.id).is_empty() }))
        });
        let hechos: Vec<Value> = eventos.iter().filter(|h| HECHOS.iter().any(|c| h.codigo.starts_with(c))).map(medido).collect();
        if orden.is_none() && batallas.is_empty() && hechos.is_empty() {
            return;
        }
        let linea = json!({ "v": v, "t": t, "orden": orden, "batallas": batallas, "hechos": hechos });
        let m = self.medidas.as_mut().expect("mirado");
        m.lineas.push_str(&linea.to_string());
        m.lineas.push('\n');
    }

    pub(super) fn volcar_medidas(&mut self) {
        if let (Some(p), Some(m)) = (&self.persist, &mut self.medidas) {
            if !m.lineas.is_empty() {
                p.fotos.send(MsgFoto::Medidas(std::mem::take(&mut m.lineas))).ok();
            }
        }
    }
}

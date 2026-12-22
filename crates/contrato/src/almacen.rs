use crate::v1::{self as pb, entidad::Cuerpo, mensaje_de_servidor as ms, TipoCambio, TipoCliente, TipoEntidad};
use std::collections::BTreeMap;

pub type Clave = (i32, String);

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Ambito {
    pub version: u64,
    pub entidades: BTreeMap<Clave, Cuerpo>,
    pub niebla: Option<pb::NieblaProyectada>,
}

#[derive(Clone, Default, Debug)]
pub struct Almacen {
    pub ambitos: BTreeMap<String, Ambito>,
    pub hechos: Vec<(String, pb::EventoDominio)>,
}

pub fn clave_de_ambito(a: &Option<pb::Ambito>) -> String {
    let a = a.as_ref().expect("un ámbito");
    format!("{}:{}", pb::AmbitoTipo::try_from(a.tipo).unwrap().as_str_name().trim_start_matches("AMBITO_"), a.id)
}

pub fn clave(c: &Cuerpo) -> Clave {
    let (t, id) = match c {
        Cuerpo::Ejercito(x) => (TipoEntidad::Ejercito, x.id.clone()),
        Cuerpo::Asentamiento(x) => (TipoEntidad::Asentamiento, x.id.clone()),
        Cuerpo::Faccion(x) => (TipoEntidad::Faccion, x.id.clone()),
        Cuerpo::Tecnologias(x) => (TipoEntidad::TecnologiaFaccion, x.faccion_id.clone()),
        Cuerpo::Heroe(x) => (TipoEntidad::Heroe, x.id.clone()),
        Cuerpo::InformeInspeccion(x) => (TipoEntidad::InformeInspeccion, x.id.clone()),
        Cuerpo::Escuadron(x) => (TipoEntidad::Escuadron, x.id.clone()),
        Cuerpo::Caravana(x) => (TipoEntidad::Caravana, x.id.clone()),
        Cuerpo::Convocatoria(x) => (TipoEntidad::Convocatoria, x.id.clone()),
        Cuerpo::AcuerdoTrueque(x) => (TipoEntidad::AcuerdoTrueque, x.id.clone()),
        Cuerpo::OrdenMercado(x) => (TipoEntidad::OrdenMercado, x.id.clone()),
        Cuerpo::Batalla(x) => (TipoEntidad::Batalla, x.id.clone()),
        Cuerpo::Relacion(x) => (TipoEntidad::RelacionPolitica, x.id.clone()),
        Cuerpo::Propuesta(x) => (TipoEntidad::Propuesta, x.id.clone()),
        Cuerpo::Titulo(x) => (TipoEntidad::Titulo, x.titulo_id.clone()),
        Cuerpo::Grupo(x) => (TipoEntidad::Grupo, x.id.clone()),
        Cuerpo::Pueblo(x) => (TipoEntidad::Pueblo, x.id.clone()),
        Cuerpo::Obra(x) => (TipoEntidad::ObraDeMapa, x.id.clone()),
        Cuerpo::Avanzada(x) => (TipoEntidad::Avanzada, x.id.clone()),
        Cuerpo::CampamentoMercenarios(x) => (TipoEntidad::CampamentoMercenarios, x.id.clone()),
        Cuerpo::CampamentoBandidos(x) => (TipoEntidad::CampamentoBandidos, x.id.clone()),
        Cuerpo::FichaConocida(x) => (TipoEntidad::FichaConocida, x.asentamiento_id.clone()),
        Cuerpo::ZonaFaccion(x) => (TipoEntidad::ZonaFaccion, x.faccion_id.clone()),
        Cuerpo::RedCaminos(_) => (TipoEntidad::RedCaminos, "red".into()),
        Cuerpo::Mirada(x) => (TipoEntidad::MiradaIntel, x.id.clone()),
        Cuerpo::Informe(x) => (TipoEntidad::InformePlaza, x.asentamiento_id.clone()),
        Cuerpo::EstadoTecnologia(_) => (TipoEntidad::EstadoTecnologia, "tecnologia".into()),
        Cuerpo::FaccionDelDirectorio(x) => (TipoEntidad::FaccionDelDirectorio, x.id.clone()),
        Cuerpo::AedaItinerante(x) => (TipoEntidad::Aeda, x.id.clone()),
        Cuerpo::AedaResidente(x) => (TipoEntidad::Aeda, x.id.clone()),
        Cuerpo::Alijo(x) => (TipoEntidad::Alijo, x.id.clone()),
        Cuerpo::Nodo(x) => (TipoEntidad::NodoRecurso, x.id.clone()),
        Cuerpo::Memoria(x) => (TipoEntidad::MemoriaFaccion, x.faccion_id.clone()),
        Cuerpo::Cerco(x) => (TipoEntidad::Cerco, x.id.clone()),
    };
    (t as i32, id)
}

impl Almacen {
    pub fn aplicar(&mut self, m: &ms::Cuerpo) -> bool {
        match m {
            ms::Cuerpo::Foto(f) => {
                if f.niebla.as_ref().is_some_and(|n| n.parcial) { return false; }
                let entidades = f.entidades.iter().filter_map(|e| e.cuerpo.clone()).map(|c| (clave(&c), c)).collect();
                self.ambitos.insert(clave_de_ambito(&f.ambito), Ambito { version: f.version, entidades, niebla: f.niebla.clone() });
            }
            ms::Cuerpo::Delta(d) => {
                let k = clave_de_ambito(&d.ambito);
                let Some(a) = self.ambitos.get_mut(&k) else {
                    if d.niebla.as_ref().is_some_and(|n| n.parcial) { return false; }
                    panic!("una Delta de {k}, que el cliente no tiene");
                };
                assert_eq!(d.desde, a.version, "la Delta de {k} no empieza donde acabó la anterior (hueco)");
                assert!(d.hasta >= d.desde, "la Delta de {k} va hacia atrás");
                if let Some(x) = &d.niebla {
                    if !crate::niebla::aplicar_niebla(&mut a.niebla, x) { return false; }
                }
                for c in &d.cambios {
                    let e = (c.entidad, c.id.clone());
                    let datos = c.datos.clone().and_then(|x| x.cuerpo);
                    if c.tipo == TipoCambio::CambioQuita as i32 {
                        a.entidades.remove(&e);
                    } else if c.reemplaza {
                        a.entidades.insert(e, datos.expect("ACTUALIZA con datos"));
                    } else {
                        let destino = a.entidades.get_mut(&e).unwrap_or_else(|| panic!("en {k}, un parcial sobre una entidad que el cliente no tiene: {e:?}"));
                        assert!(crate::parcial::aplicar(destino, &datos.expect("un parcial con datos"), &c.campos), "en {k}, un parcial de otra clase: {e:?}");
                    }
                }
                a.version = d.hasta;
                self.hechos.extend(d.eventos.iter().map(|ev| (k.clone(), ev.clone())));
            }
            ms::Cuerpo::Revocado(r) => {
                let k = clave_de_ambito(&r.ambito);
                assert!(self.ambitos.remove(&k).is_some(), "Revocado de {k}, que el cliente no tenía");
            }
            _ => {}
        }
        true
    }

    pub fn aplicar_todo<'a>(&mut self, mensajes: impl IntoIterator<Item = &'a ms::Cuerpo>) -> bool {
        mensajes.into_iter().all(|m| self.aplicar(m))
    }

    pub fn hola(&self, token: &str, tipo: TipoCliente) -> pb::Hola {
        let mut h = pb::Hola { version_protocolo: 1, cliente: tipo as i32, version_cliente: "prueba".into(), token: token.into(), partida_id: "p1".into(), ..Default::default() };
        for (k, a) in self.ambitos.iter().filter(|(k, _)| !k.starts_with("VISTA:")) {
            h.versiones_conocidas.insert(k.clone(), a.version);
            if k.starts_with("ASENTAMIENTO:") || k == "ADMIN:" {
                for c in a.entidades.values() {
                    if let Cuerpo::Asentamiento(p) = c {
                        h.versiones_interiores_conocidas.insert(format!("ASENTAMIENTO:{}", p.id), p.version_interior);
                    }
                }
            }
            if k.starts_with("FACCION:") {
                for c in a.entidades.values() {
                    if let Cuerpo::Asentamiento(p) = c {
                        h.versiones_interiores_conocidas.insert(format!("PROPIA:{}", p.id), p.version_interior);
                    }
                }
            }
        }
        h
    }

    pub fn contenido(&self) -> BTreeMap<String, (BTreeMap<Clave, Cuerpo>, Option<pb::NieblaProyectada>)> {
        self.ambitos
            .iter()
            .map(|(k, a)| {
                let vista = k.starts_with("VISTA:");
                let entidades = a.entidades.iter().map(|(c, e)| (c.clone(), normalizada(e.clone(), vista))).collect();
                (k.clone(), (entidades, a.niebla.clone()))
            })
            .collect()
    }
}

fn normalizada(mut e: Cuerpo, vista: bool) -> Cuerpo {
    if vista {
        crate::parcial::sin_version(&mut e);
    }
    match &mut e {
        Cuerpo::Asentamiento(x) => (x.version, x.version_interior) = (0, 0),
        Cuerpo::Pueblo(x) => x.version_interior = 0,
        Cuerpo::CampamentoMercenarios(x) => x.version = 0,
        Cuerpo::Ejercito(x) if vista && x.lider_id.is_empty() => (x.plan, x.posicion) = (None, None),
        Cuerpo::Caravana(x) if vista && x.contenido.is_none() => (x.plan, x.posicion) = (None, None),
        _ => {}
    }
    e
}

#[test]
fn con_08_rechazar_la_niebla_conserva_el_ambito_y_sus_hechos() {
    let mut cliente = Almacen::default();
    let ambito = Some(pb::Ambito { tipo: pb::AmbitoTipo::AmbitoVista as i32, ..Default::default() });
    let parcial = Some(pb::NieblaProyectada { parcial: true, ..Default::default() });
    let delta = ms::Cuerpo::Delta(pb::Delta {
        ambito: ambito.clone(), hasta: 1, niebla: parcial.clone(), eventos: vec![Default::default()], ..Default::default()
    });
    assert!(!cliente.aplicar(&delta));
    assert!(!cliente.aplicar(&ms::Cuerpo::Foto(pb::Foto { ambito: ambito.clone(), niebla: parcial, ..Default::default() })));
    assert!(cliente.ambitos.is_empty());
    let foto = ms::Cuerpo::Foto(pb::Foto { ambito, ..Default::default() });
    assert!(!cliente.aplicar_todo([&delta, &foto]));
    assert!(cliente.ambitos.is_empty());
    assert!(cliente.aplicar(&foto));
    let antes = cliente.ambitos.clone();
    assert!(!cliente.aplicar(&delta));
    assert_eq!(cliente.ambitos, antes);
    assert!(cliente.hechos.is_empty());
}

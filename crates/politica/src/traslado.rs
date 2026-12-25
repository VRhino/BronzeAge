use crate::faccion::{Derrota, Faccion};
use crate::propuestas::Union;
use crate::relaciones::TipoRelacion;
use crate::tipos::{FaccionId, HeroeId, PropuestaId, RelacionId};
use crate::{Politica, Reglas};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cambio {
    Heredado { relacion: RelacionId, vasalla: FaccionId },
    Rota { relacion: RelacionId },
    AcuerdoRoto { con: FaccionId },
    Descartada { propuesta: PropuestaId },
    Ciudadanos { nuevos: Vec<HeroeId> },
    Derrota { faccion: FaccionId },
    Desaparece,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub origen: FaccionId,
    pub destino: FaccionId,
    pub cambios: Vec<Cambio>,
}

pub fn planificar(p: &Politica, origen: FaccionId, destino: FaccionId) -> Plan {
    let mut cambios = vec![];
    for r in p.relaciones.activas().filter(|r| r.incluye(origen)) {
        let hereda = r.tipo == TipoRelacion::Vasallaje && r.a == origen && r.b != destino && p.relaciones.activa_entre(destino, r.b).is_none();
        cambios.push(if hereda { Cambio::Heredado { relacion: r.id, vasalla: r.b } } else { Cambio::Rota { relacion: r.id } });
    }
    cambios.extend(p.relaciones.acuerdos_de(origen).map(|(con, _)| Cambio::AcuerdoRoto { con }));
    cambios.extend(p.propuestas.iter().filter(|x| x.clase.nombra(origen)).map(|x| Cambio::Descartada { propuesta: x.id }));
    if let (Some(o), Some(d)) = (p.facciones.get(origen), p.facciones.get(destino)) {
        let nuevos: Vec<_> = o.sin_marca().filter(|&h| p.facciones.faccion_de(h) != Some(d.id)).collect();
        if !nuevos.is_empty() {
            cambios.push(Cambio::Ciudadanos { nuevos });
        }
    }
    cambios.extend(p.facciones.iter().filter(|f| f.derrota == Some(Derrota::Por(origen))).map(|f| Cambio::Derrota { faccion: f.id }));
    cambios.push(Cambio::Desaparece);
    Plan { origen, destino, cambios }
}

pub fn aplicar(p: &mut Politica, plan: &Plan) {
    for c in &plan.cambios {
        if let Cambio::Rota { relacion } = c {
            p.relaciones.terminar(*relacion);
        }
    }
    for c in &plan.cambios {
        match c {
            Cambio::Heredado { relacion, .. } => p.relaciones.cambiar_senora(*relacion, plan.destino),
            Cambio::Descartada { propuesta } => {
                p.propuestas.quitar(*propuesta);
            }
            Cambio::Derrota { faccion } => {
                if let Some(f) = p.facciones.get_mut(*faccion) {
                    f.derrota = (*faccion != plan.destino).then_some(Derrota::Por(plan.destino));
                }
            }
            Cambio::Desaparece => {
                p.facciones.eliminar(plan.origen);
                p.mayor_desaparecida = p.mayor_desaparecida.max(plan.origen);
            }
            Cambio::AcuerdoRoto { con } => {
                p.relaciones.romper_acuerdo(plan.origen, *con);
            }
            Cambio::Ciudadanos { nuevos } => p.facciones.unir_ciudadanos(plan.destino, nuevos),
            Cambio::Rota { .. } => {}
        }
    }
}

pub fn disolver(p: &mut Politica, f: FaccionId) -> bool {
    let Some(x) = p.facciones.get(f) else { return false };
    if !x.ciudadanos.is_empty() || p.relaciones.activas().any(|r| r.incluye(f)) || p.relaciones.acuerdos_de(f).next().is_some() {
        return false;
    }
    let propuestas: Vec<PropuestaId> = p.propuestas.iter().filter(|x| x.clase.nombra(f)).map(|x| x.id).collect();
    for id in propuestas {
        p.propuestas.quitar(id);
    }
    p.facciones.eliminar(f);
    p.mayor_desaparecida = p.mayor_desaparecida.max(f);
    true
}

pub fn anexionar(p: &mut Politica, absorbente: FaccionId, absorbida: FaccionId) -> Plan {
    let plan = planificar(p, absorbida, absorbente);
    aplicar(p, &plan);
    plan
}

pub fn fusionar(p: &mut Politica, r: &Reglas, id: FaccionId, union: &Union) -> Option<[Plan; 2]> {
    let Union::Fusion { a, b, nombre, rey } = union else { return None };
    let (fa, fb) = (p.facciones.get(*a)?.clone(), p.facciones.get(*b)?.clone());
    let c = Faccion {
        id,
        nombre: nombre.clone(),
        sigilo: fa.sigilo.clone(),
        rey: Some(*rey),
        embajador: None,
        capital_designada_en: None,
        experiencia: fa.experiencia.max(fb.experiencia),
        ciudadanos: vec![],
        solicitudes: vec![],
        derrota: None,
        admite_otras_en_ataques: false,
        marcas: Default::default(),
        prestigio: fa.prestigio.max(fb.prestigio),
        reclutas: Default::default(),
        admision: Default::default(),
        busca: String::new(),
    };
    debug_assert!(c.nivel(r) >= fa.nivel(r).max(fb.nivel(r)));
    p.facciones.insertar(c);
    let pa = planificar(p, *a, id);
    aplicar(p, &pa);
    let pb = planificar(p, *b, id);
    aplicar(p, &pb);
    p.facciones.asignar_rey(id, *rey).ok();
    Some([pa, pb])
}

pub fn marca_tras_fusion(marca: Option<FaccionId>, a: FaccionId, b: FaccionId, de_rey_electo: FaccionId, c: FaccionId) -> Option<FaccionId> {
    match marca {
        Some(m) if m == a || m == b => (m == de_rey_electo).then_some(c),
        otra => otra,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::propuestas::{Pacto, Union};
    use crate::relaciones::pruebas::facciones;
    use crate::relaciones::Tributo;
    use asentamiento::Recurso;

    fn mundo(n: FaccionId) -> Politica {
        Politica { facciones: facciones(n), ..Default::default() }
    }

    #[test]
    fn la_anexion_hereda_vasallas_rompe_lo_demas_y_une_ciudadanos() {
        let mut m = mundo(7);
        m.facciones.otorgar(2, 21).unwrap();
        let t = Tributo { recurso: Recurso::Madera, cantidad_por_minuto: 3_000 };
        let fs = m.facciones.clone();
        m.relaciones.crear(&fs, 1, TipoRelacion::Vasallaje, 2, 3, Some(t), 0).unwrap();
        m.relaciones.crear(&fs, 2, TipoRelacion::Vasallaje, 2, 4, None, 0).unwrap();
        m.relaciones.crear(&fs, 3, TipoRelacion::Alianza, 2, 5, None, 0).unwrap();
        m.relaciones.crear(&fs, 4, TipoRelacion::Guerra, 6, 2, None, 0).unwrap();
        m.relaciones.crear(&fs, 5, TipoRelacion::Alianza, 1, 4, None, 0).unwrap();
        m.facciones.registrar_derrota(7, Some(2));
        let r = Reglas::default();
        let rr = comercio::datos::Reglas::cargar().reputacion;
        m.facciones.get_mut(1).unwrap().prestigio = r.prestigio.alianza_cada;
        m.proponer_anexion(&r, 30, 2, 7, 20, 0).unwrap();
        m.proponer_relacion(&r, &rr, 31, Pacto::Alianza, 6, 1, None, 60, 0, 0).unwrap();

        let plan = anexionar(&mut m, 1, 2);
        assert_eq!(
            plan.cambios,
            vec![
                Cambio::Heredado { relacion: 1, vasalla: 3 },
                Cambio::Rota { relacion: 2 },
                Cambio::Rota { relacion: 3 },
                Cambio::Rota { relacion: 4 },
                Cambio::Descartada { propuesta: 30 },
                Cambio::Ciudadanos { nuevos: vec![20, 21] },
                Cambio::Derrota { faccion: 7 },
                Cambio::Desaparece,
            ]
        );
        assert_eq!(m.relaciones.senora_de(3), Some(1));
        assert_eq!(m.relaciones.get(1).unwrap().tributo, Some(t), "mismo tributo");
        assert_eq!(m.relaciones.senora_de(4), None, "1 ya era aliada de 4: queda libre");
        assert!(m.relaciones.estan_aliadas(1, 4) && !m.relaciones.en_guerra(6, 2));
        assert!(m.facciones.get(2).is_none());
        assert_eq!(m.facciones.get(1).unwrap().ciudadanos, vec![10, 20, 21]);
        assert_eq!((m.facciones.faccion_de(20), m.facciones.get(1).unwrap().rey), (Some(1), Some(10)), "A conserva su Rey");
        assert_eq!(m.facciones.get(7).unwrap().derrota, Some(Derrota::Por(1)));
        assert!(m.propuestas.get(30).is_none() && m.propuestas.get(31).is_some(), "lo que otros ofrecen al destino sigue");
    }

    #[test]
    fn la_anexion_rompe_los_acuerdos_comerciales_del_origen_y_con_uno_no_se_disuelve() {
        let mut m = mundo(3);
        m.relaciones.firmar_acuerdo(2, 3, 0);
        m.relaciones.firmar_acuerdo(1, 3, 0);
        m.facciones.dejar(20, 77, false).unwrap();
        assert!(!disolver(&mut m, 2), "el acuerdo la mantiene, como una relación activa");
        let plan = anexionar(&mut m, 1, 2);
        assert!(plan.cambios.contains(&Cambio::AcuerdoRoto { con: 3 }));
        assert_eq!((m.relaciones.acuerdo_entre(2, 3), m.relaciones.acuerdo_entre(1, 3)), (None, Some(0)), "el del destino sigue");
    }

    #[test]
    fn el_destino_derrotado_por_el_origen_deja_de_estar_derrotado() {
        let mut m = mundo(2);
        m.facciones.registrar_derrota(1, Some(2));
        let plan = anexionar(&mut m, 1, 2);
        assert!(plan.cambios.contains(&Cambio::Derrota { faccion: 1 }));
        assert_eq!(m.facciones.get(1).unwrap().derrota, None);
    }

    #[test]
    fn los_marcados_del_origen_no_pasan_al_destino_y_pierden_la_ciudadania() {
        let mut m = mundo(2);
        m.facciones.otorgar_marcado(2, 25, crate::faccion::Marca::Permanente).unwrap();
        let plan = anexionar(&mut m, 1, 2);
        assert!(plan.cambios.contains(&Cambio::Ciudadanos { nuevos: vec![20] }));
        assert_eq!((m.facciones.faccion_de(25), m.facciones.marca_de(25)), (None, None));
        assert_eq!(m.facciones.get(1).unwrap().ciudadanos, vec![10, 20]);
    }

    #[test]
    fn la_vasalla_absorbida_por_su_senora_termina_el_vasallaje() {
        let mut m = mundo(2);
        let fs = m.facciones.clone();
        m.relaciones.crear(&fs, 1, TipoRelacion::Vasallaje, 1, 2, None, 0).unwrap();
        let plan = anexionar(&mut m, 1, 2);
        assert_eq!(plan.cambios[0], Cambio::Rota { relacion: 1 });
        assert!(m.relaciones.activas().next().is_none());
    }

    #[test]
    fn la_fusion_hace_nacer_c_con_lo_de_a_y_la_experiencia_mayor() {
        let r = Reglas::default();
        let mut m = mundo(3);
        m.facciones.get_mut(2).unwrap().experiencia = 400_000;
        m.facciones.asignar_embajador(1, 10).unwrap();
        let fs = m.facciones.clone();
        m.relaciones.crear(&fs, 1, TipoRelacion::Alianza, 1, 2, None, 0).unwrap();
        m.relaciones.crear(&fs, 2, TipoRelacion::Vasallaje, 2, 3, None, 0).unwrap();
        let sigilo_a = m.facciones.get(1).unwrap().sigilo.clone();
        let planes = fusionar(&mut m, &r, 9, &Union::Fusion { a: 1, b: 2, nombre: "Delta".into(), rey: 20 }).unwrap();
        assert_eq!(planes[0].cambios.last(), Some(&Cambio::Desaparece));
        let c = m.facciones.get(9).unwrap();
        assert_eq!((c.nombre.as_str(), c.rey, c.embajador, c.experiencia, c.nivel(&r)), ("Delta", Some(20), None, 400_000, 4));
        assert_eq!(c.sigilo, sigilo_a);
        assert_eq!(c.ciudadanos, vec![10, 20], "primero los de A, luego los de B; el otro Rey queda de ciudadano");
        assert!(m.facciones.get(1).is_none() && m.facciones.get(2).is_none());
        assert_eq!(m.relaciones.senora_de(3), Some(9), "las vasallas pasan a C");
        assert!(!m.relaciones.estan_aliadas(1, 2));
    }

    #[test]
    fn la_anexion_y_la_fusion_conservan_el_rango_de_cada_uno() {
        let mut m = mundo(2);
        for h in [21, 22] {
            m.facciones.otorgar(2, h).unwrap();
        }
        m.facciones.get_mut(2).unwrap().reclutas.insert(21);
        anexionar(&mut m, 1, 2);
        assert_eq!(m.facciones.get(1).unwrap().reclutas.iter().copied().collect::<Vec<_>>(), [21]);

        let mut m = mundo(2);
        for (f, h) in [(1, 11), (2, 21)] {
            m.facciones.otorgar(f, h).unwrap();
            m.facciones.get_mut(f).unwrap().reclutas.insert(h);
        }
        fusionar(&mut m, &Reglas::default(), 9, &Union::Fusion { a: 1, b: 2, nombre: "Delta".into(), rey: 20 }).unwrap();
        let c = m.facciones.get(9).unwrap();
        assert_eq!((c.reclutas.iter().copied().collect::<Vec<_>>(), c.rey), (vec![11, 21], Some(20)));
    }

    #[test]
    fn solo_la_marca_del_rey_electo_pasa_a_c() {
        assert_eq!(marca_tras_fusion(Some(1), 1, 2, 1, 9), Some(9));
        assert_eq!(marca_tras_fusion(Some(2), 1, 2, 1, 9), None);
        assert_eq!(marca_tras_fusion(Some(5), 1, 2, 1, 9), Some(5));
        assert_eq!(marca_tras_fusion(None, 1, 2, 1, 9), None);
    }
}

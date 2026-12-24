use crate::asentamiento::Asentamiento;
use crate::datos::{por, Decision, Reglas, UNO};
use crate::recurso::Costo;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorDecision {
    Desconocida,
    NivelNoAlcanzado,
    YaTomada,
}

impl Asentamiento {
    fn vigentes<'a>(&'a self, r: &'a Reglas) -> impl Iterator<Item = &'a Decision> {
        let ids = self.decisiones.values().filter(|_| self.tomada.is_none());
        ids.filter_map(|id| r.decisiones.decision(id))
    }

    pub fn factor(&self, r: &Reglas, nombre: &str) -> i64 {
        self.vigentes(r).filter_map(|d| d.factores.get(nombre).copied()).fold(UNO, por)
    }

    pub fn factor_de_obra(&self, r: &Reglas) -> i64 {
        if self.via_rapida { r.decisiones.factor_via_rapida } else { UNO }
    }

    pub fn coste_de_muralla(&self, r: &Reglas, base: Costo) -> Costo {
        let factor = self.factor(r, "factorCosteMuralla");
        base.into_iter().map(|(rec, n)| (rec, por(n, factor))).collect()
    }

    pub fn perfil_trazado<'r>(&self, r: &'r Reglas) -> Option<&'r str> {
        let id = self.decisiones.get(&1).filter(|_| self.tomada.is_none())?;
        r.decisiones.decision(id)?.perfil_trazado.as_deref()
    }

    pub fn elegibles<'a>(&'a self, r: &'a Reglas) -> impl Iterator<Item = &'a Decision> {
        r.decisiones.catalogo.iter().filter(|d| d.nivel <= self.nivel && !self.decisiones.contains_key(&d.nivel))
    }

    pub fn elegir_decision<'a>(&mut self, r: &'a Reglas, id: &str) -> Result<&'a Decision, ErrorDecision> {
        let d = r.decisiones.decision(id).ok_or(ErrorDecision::Desconocida)?;
        if d.nivel > self.nivel {
            return Err(ErrorDecision::NivelNoAlcanzado);
        }
        if self.decisiones.contains_key(&d.nivel) {
            return Err(ErrorDecision::YaTomada);
        }
        self.decisiones.insert(d.nivel, d.id.clone());
        Ok(d)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::Reglas;

    fn plaza(r: &Reglas, nivel: u32) -> Asentamiento {
        let mut a = Asentamiento::fundar(r, 0, &[], 0);
        (a.nivel, a.medidor.nivel_actual) = (nivel, nivel);
        a
    }

    fn con(r: &Reglas, ids: &[&str]) -> Asentamiento {
        let mut a = plaza(r, 5);
        ids.iter().for_each(|id| {
            a.elegir_decision(r, id).unwrap();
        });
        a
    }

    #[test]
    fn una_ciudad_de_nivel_3_tiene_tres_decisiones_y_ninguna_caduca() {
        let r = Reglas::cargar();
        let mut a = plaza(&r, 3);
        for id in ["compacta", "cosecha", "leva"] {
            a.elegir_decision(&r, id).unwrap();
        }
        assert_eq!(a.elegibles(&r).count(), 0);
        assert_eq!(a.elegir_decision(&r, "flota").map(|_| ()), Err(ErrorDecision::NivelNoAlcanzado));
        assert_eq!(a.elegir_decision(&r, "gremial").map(|_| ()), Err(ErrorDecision::YaTomada));
        assert_eq!(a.elegir_decision(&r, "via_rapida").map(|_| ()), Err(ErrorDecision::Desconocida));
        assert_eq!(a.decisiones.len(), 3);
    }

    #[test]
    fn las_trece_opciones_dan_y_cobran_lo_de_la_tabla_del_diseno() {
        let r = Reglas::cargar();
        assert_eq!(r.decisiones.catalogo.len(), 13);
        let f = |ids: &[&str], nombre: &str| con(&r, ids).factor(&r, nombre);
        assert_eq!((f(&["compacta"], "factorCosteMuralla"), f(&["compacta"], "factorTiempoMuralla"), f(&["compacta"], "factorCrecimientoPoblacion")), (700_000, 700_000, 850_000));
        assert_eq!((f(&["plazas_mayores"], "factorCrecimientoPoblacion"), f(&["plazas_mayores"], "factorProduccionTalleres")), (1_250_000, 900_000));
        assert_eq!((f(&["gremial"], "factorProduccionTalleres"), f(&["gremial"], "factorEspacioComercio")), (1_150_000, 850_000));
        assert_eq!((f(&["caminera"], "factorEspacioComercio"), f(&["caminera"], "factorCosteMuralla")), (1_250_000, 1_300_000));
        assert_eq!((f(&["cosecha"], "factorProduccionTrigo"), f(&["cosecha"], "factorRecaudacion")), (1_400_000, 700_000));
        assert_eq!((f(&["recaudacion"], "factorRecaudacion"), f(&["recaudacion"], "factorProduccionTrigo")), (1_600_000, 850_000));
        assert_eq!((f(&["leva"], "factorCostoReclutamiento"), f(&["leva"], "factorCupoGuarnicion")), (750_000, 800_000));
        assert_eq!((f(&["guarnicion"], "factorCupoGuarnicion"), f(&["guarnicion"], "factorCostoReclutamiento")), (1_300_000, 1_150_000));
        assert_eq!(f(&["flota"], "factorFlota"), 1_500_000);
        assert_eq!((f(&["carga"], "factorCapacidadCaravana"), f(&["carga"], "factorVelocidadCaravana")), (1_750_000, 850_000));
        assert_eq!((f(&["rutas"], "factorVelocidadCaravana"), f(&["rutas"], "factorCapacidadCaravana")), (1_600_000, 850_000));
        assert_eq!((f(&["puerto_franco"], "factorEspacioComercio"), f(&["puerto_franco"], "factorComisionExterna")), (2 * UNO, 600_000));
        assert_eq!((f(&["aranceles"], "factorComisionExterna"), f(&["aranceles"], "factorEspacioComercio")), (1_500_000, 750_000));
        assert_eq!(f(&["caminera", "puerto_franco"], "factorEspacioComercio"), 2_500_000, "los efectos que tocan lo mismo se multiplican");
    }

    #[test]
    fn salen_96_ciudades_distintas() {
        let r = Reglas::cargar();
        let por_nivel = |n| r.decisiones.catalogo.iter().filter(|d| d.nivel == n).count();
        assert_eq!((1..=5).map(por_nivel).collect::<Vec<_>>(), [4, 2, 2, 3, 2]);
        assert_eq!((1..=5).map(por_nivel).product::<usize>(), 96);
    }

    #[test]
    fn perder_un_nivel_borra_las_decisiones_de_ese_nivel_para_arriba() {
        let r = Reglas::cargar();
        let mut a = con(&r, &["compacta", "cosecha", "leva", "flota", "aranceles"]);
        assert!(a.bajar_nivel(&r, 3));
        assert_eq!(a.decisiones.keys().copied().collect::<Vec<_>>(), [1, 2, 3], "arrasada de 5 a 3, pierde las de los niveles 4 y 5");
        assert_eq!(a.elegibles(&r).count(), 0);
        a.nivel = 4;
        assert_eq!(a.elegibles(&r).map(|d| d.nivel).collect::<Vec<_>>(), [4, 4, 4], "al volver a subir se eligen otra vez");
    }

    #[test]
    fn bajar_solo_el_nivel_operativo_no_quita_ninguna() {
        let r = Reglas::cargar();
        let mut a = con(&r, &["compacta", "cosecha", "leva"]);
        a.medidor.nivel_actual = 1;
        assert_eq!(a.decisiones.len(), 3);
        assert_eq!(a.factor(&r, "factorProduccionTrigo"), 1_400_000);
    }

    #[test]
    fn tomada_las_conserva_sin_efecto_hasta_la_retoma() {
        let r = Reglas::cargar();
        let mut a = con(&r, &["gremial", "cosecha"]);
        a.quedar_tomada(&r, 0);
        assert_eq!((a.factor(&r, "factorProduccionTrigo"), a.perfil_trazado(&r), a.decisiones.len()), (UNO, None, 2));
        a.retomar(&r, 1);
        assert_eq!((a.factor(&r, "factorProduccionTrigo"), a.perfil_trazado(&r)), (1_400_000, Some("gremial")));
    }

    #[test]
    fn el_trazado_es_el_de_la_decision_de_nivel_1() {
        let r = Reglas::cargar();
        assert_eq!(plaza(&r, 1).perfil_trazado(&r), None, "hasta elegir, el de la tradición");
        for (id, perfil) in [("compacta", "compacta"), ("plazas_mayores", "nucleos"), ("gremial", "gremial"), ("caminera", "caminera")] {
            let a = con(&r, &[id]);
            assert_eq!((a.perfil_trazado(&r), a.urbano(&r).perfil), (Some(perfil), Some(perfil)), "{id}");
        }
    }
}

use crate::datos::{Condicion, Reglas};
use crate::estado::{EstadoTecnologia, TecnologiasFaccion};
use crate::{FaccionId, TecId};
use asentamiento::{Recurso, Tipo};
use base::Instante;

pub trait VistaFaccion {
    fn edificio_activo(&self, tipo: Tipo, nivel: u8) -> bool;
    fn recurso_en_capital(&self, r: Recurso) -> bool;
    fn capital_en_nivel(&self, nivel: u8, con: Tipo) -> bool;
    fn yacimiento_en_territorio(&self, r: Recurso) -> bool;
    fn escuadras_vivas(&self) -> u32;
    fn heroes(&self) -> u32;
    fn plaza_en_nivel(&self, nivel: u8) -> bool;
    fn nivel(&self) -> u32;
    fn columnas_en_marcha(&self) -> u32;
    fn edificio_en_plaza_de_nivel(&self, tipo: Tipo, nivel_interno: u8, nivel_plaza: u8) -> bool;
}

pub fn cumple(c: &Condicion, propias: &TecnologiasFaccion, v: &impl VistaFaccion) -> bool {
    match *c {
        Condicion::Edificio { tipo, nivel } => v.edificio_activo(tipo, nivel),
        Condicion::Tecnologia(t) => propias.adoptadas.contiene(t),
        Condicion::RecursoEnCapital(r) => v.recurso_en_capital(r),
        Condicion::CapitalEnNivel { nivel, con } => v.capital_en_nivel(nivel, con),
        Condicion::YacimientoEnTerritorio(r) => v.yacimiento_en_territorio(r),
        Condicion::EscuadrasVivas(n) => v.escuadras_vivas() >= n,
        Condicion::HeroesEnFaccion(n) => v.heroes() >= n,
        Condicion::PlazaEnNivel(nivel) => v.plaza_en_nivel(nivel),
        Condicion::NivelFaccion(nivel) => v.nivel() >= u32::from(nivel),
        Condicion::ColumnasEnMarcha(n) => v.columnas_en_marcha() >= n,
        Condicion::EdificioEnPlazaDeNivel { tipo, nivel_interno, nivel_plaza } => v.edificio_en_plaza_de_nivel(tipo, nivel_interno, nivel_plaza),
    }
}

pub fn faltan(r: &Reglas, t: TecId, propias: &TecnologiasFaccion, v: &impl VistaFaccion) -> Vec<u8> {
    r.def(t).hito.iter().enumerate().filter(|(_, c)| !cumple(c, propias, v)).map(|(i, _)| i as u8).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aparicion {
    pub tec: TecId,
    pub primera: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Revelacion {
    pub tec: TecId,
    pub descubridora: FaccionId,
    pub faltan: Vec<u8>,
}

impl EstadoTecnologia {
    pub fn aparecer_por_hito(&mut self, r: &Reglas, f: FaccionId, v: &impl VistaFaccion, ahora: Instante) -> Vec<Aparicion> {
        let listas = self.listas_por_hito(r, f, v, r.todas());
        listas.into_iter().filter_map(|t| self.hacer_aparecer(r, f, t, ahora).map(|primera| Aparicion { tec: t, primera })).collect()
    }

    pub fn listas_por_hito(&self, r: &Reglas, f: FaccionId, v: &impl VistaFaccion, entre: crate::Conjunto) -> Vec<TecId> {
        let propias = self.de(r, f);
        entre.iter().filter(|&t| self.es_candidata(r, &propias, t) && r.def(t).hito.iter().all(|c| cumple(c, &propias, v))).collect()
    }

    pub fn pide_paso_de_capital(&self, r: &Reglas, f: FaccionId) -> bool {
        let propias = self.de(r, f);
        r.piden_capital.iter().any(|t| self.es_candidata(r, &propias, t))
    }

    pub fn revelar(&mut self, r: &Reglas, f: FaccionId, v: &impl VistaFaccion, ahora: Instante) -> Vec<Revelacion> {
        let nuevas = self.por_revelar(r, f, v, ahora);
        if !nuevas.is_empty() {
            let e = self.de_mut(r, f);
            nuevas.iter().for_each(|x| e.reveladas.poner(x.tec));
        }
        nuevas
    }

    pub fn por_revelar(&self, r: &Reglas, f: FaccionId, v: &impl VistaFaccion, ahora: Instante) -> Vec<Revelacion> {
        let propias = self.de(r, f);
        (0..r.catalogo.len() as TecId)
            .filter(|&t| !propias.aparecidas.contiene(t) && !propias.reveladas.contiene(t) && self.conocida_por_aedas(r, t, ahora))
            .map(|t| Revelacion { tec: t, descubridora: self.primeros[t as usize].expect("conocida").faccion, faltan: faltan(r, t, &propias, v) })
            .collect()
    }
}

#[cfg(test)]
pub(crate) mod pruebas {
    use super::*;
    use crate::contador::Contador;
    use crate::estado::pruebas::{r, t};
    use crate::estado::Primero;

    #[derive(Default)]
    pub struct Vista {
        pub edificios: Vec<(Tipo, u8)>,
        pub capital: Vec<Recurso>,
        pub nivel_capital: u8,
        pub yacimientos: Vec<Recurso>,
        pub escuadras: u32,
        pub heroes: u32,
        pub plazas: Vec<(u8, Tipo, u8)>,
        pub nivel: u32,
        pub columnas: u32,
        pub miradas: std::cell::Cell<u32>,
    }

    impl Vista {
        fn mirada<T>(&self, x: T) -> T {
            self.miradas.set(self.miradas.get() + 1);
            x
        }
    }

    impl VistaFaccion for Vista {
        fn edificio_activo(&self, tipo: Tipo, nivel: u8) -> bool {
            self.edificios.iter().any(|&(t, n)| t == tipo && n >= nivel)
        }
        fn recurso_en_capital(&self, r: Recurso) -> bool {
            self.capital.contains(&r)
        }
        fn capital_en_nivel(&self, nivel: u8, con: Tipo) -> bool {
            self.nivel_capital >= nivel && self.edificio_activo(con, 1)
        }
        fn yacimiento_en_territorio(&self, r: Recurso) -> bool {
            self.yacimientos.contains(&r)
        }
        fn escuadras_vivas(&self) -> u32 {
            self.mirada(self.escuadras)
        }
        fn heroes(&self) -> u32 {
            self.mirada(self.heroes)
        }
        fn plaza_en_nivel(&self, nivel: u8) -> bool {
            self.plazas.iter().any(|&(n, _, _)| n >= nivel)
        }
        fn nivel(&self) -> u32 {
            self.mirada(self.nivel)
        }
        fn columnas_en_marcha(&self) -> u32 {
            self.mirada(self.columnas)
        }
        fn edificio_en_plaza_de_nivel(&self, tipo: Tipo, nivel_interno: u8, nivel_plaza: u8) -> bool {
            self.plazas.iter().any(|&(n, t, i)| n >= nivel_plaza && t == tipo && i >= nivel_interno)
        }
    }

    pub fn con_fundicion() -> Vista {
        Vista { edificios: vec![(Tipo::Fundicion, 1)], ..Vista::default() }
    }

    pub fn con_cobre_desbloqueado() -> EstadoTecnologia {
        let r = r();
        let mut e = EstadoTecnologia::nuevo(&r, 0);
        let cobre = t(&r, "metalurgia_cobre");
        e.logros[cobre as usize] = Some(0);
        e.primeros[cobre as usize] = Some(Primero { faccion: 1, en: 0 });
        e
    }

    #[test]
    fn sin_logro_no_aparece_nada_con_logro_solo_a_quien_cumple_el_hito_y_el_logro_queda_fijado() {
        let r = r();
        let cobre = t(&r, "metalurgia_cobre");
        let (f1, f2) = (con_fundicion(), Vista::default());
        let mut e = EstadoTecnologia::nuevo(&r, 0);
        assert!(e.aparecer_por_hito(&r, 1, &f1, 1).is_empty());
        assert!(e.logros[cobre as usize].is_none());

        e.sumar(&r, Contador::ExtraidoCobre, 41_000, 2);
        assert_eq!(e.aparecer_por_hito(&r, 1, &f1, 2), vec![Aparicion { tec: cobre, primera: true }]);
        assert!(e.aparecer_por_hito(&r, 2, &f2, 2).is_empty());
        assert_eq!(e.logros[cobre as usize], Some(2));
        assert!(e.de(&r, 1).aparecidas.contiene(cobre) && !e.de(&r, 1).adoptadas.contiene(cobre));
        assert!(!e.de(&r, 2).aparecidas.contiene(cobre));
        assert_eq!(e.primeros[cobre as usize], Some(Primero { faccion: 1, en: 2 }));
        assert!(e.aparecer_por_hito(&r, 1, &f1, 3).is_empty(), "otra evaluación no repite");
    }

    #[test]
    fn una_tecnologia_de_una_era_aun_cerrada_no_aparece_aunque_su_logro_y_su_hito_se_cumplan() {
        let r = r();
        let civicas = t(&r, "instituciones_civicas");
        let mut e = EstadoTecnologia::nuevo(&r, 0);
        e.subir_record(&r, Contador::PlazasEnNivel3, 99, 0);
        let v = Vista { edificios: vec![(Tipo::Mercado, 1)], nivel_capital: 3, ..Vista::default() };
        assert!(e.aparecer_por_hito(&r, 1, &v, 1).is_empty());
        assert_eq!(e.era, 0);
        e.era = 2;
        assert_eq!(e.aparecer_por_hito(&r, 1, &v, 2), vec![Aparicion { tec: civicas, primera: true }]);
    }

    #[test]
    fn una_condicion_tecnologia_mira_las_adoptadas() {
        let r = r();
        let (cobre, palacial) = (t(&r, "metalurgia_cobre"), t(&r, "armamento_palacial"));
        let mut e = EstadoTecnologia::nuevo(&r, 0);
        e.subir_record(&r, Contador::PlazasEnNivel2, 12, 0);
        e.hacer_aparecer(&r, 1, cobre, 0);
        let v = Vista { edificios: vec![(Tipo::Armeria, 1)], ..Vista::default() };
        assert!(e.aparecer_por_hito(&r, 1, &v, 1).is_empty(), "aparecida no basta");
        e.de_mut(&r, 1).adoptadas.poner(cobre);
        assert_eq!(e.aparecer_por_hito(&r, 1, &v, 2), vec![Aparicion { tec: palacial, primera: true }]);
    }

    #[test]
    fn el_recurso_en_capital_solo_se_mira_si_una_candidata_lo_pide() {
        let r = r();
        let mut e = EstadoTecnologia::nuevo(&r, 0);
        assert!(!e.pide_paso_de_capital(&r, 1));
        e.sumar(&r, Contador::ExtraidoEstano, 1_000, 0);
        assert!(!e.pide_paso_de_capital(&r, 1), "la aleación pide también el cobre");
        e.sumar(&r, Contador::ExtraidoCobre, 2_000, 0);
        assert!(e.pide_paso_de_capital(&r, 1));
        let v = Vista { edificios: vec![(Tipo::Fundicion, 2)], capital: vec![Recurso::Estano], ..Vista::default() };
        let cobre = t(&r, "metalurgia_cobre");
        assert!(e.listas_por_hito(&r, 1, &v, r.piden_capital).is_empty(), "la aleación pide la metalurgia del cobre adoptada");
        let f1 = e.de_mut(&r, 1);
        f1.aparecidas.poner(cobre);
        f1.adoptadas.poner(cobre);
        let bronce = t(&r, "aleacion_bronce");
        let piden: Vec<_> = r.piden_capital.iter().collect();
        assert_eq!(piden, vec![bronce, t(&r, "ejercito_permanente"), t(&r, "cuerpo_oficiales"), t(&r, "logistica_campana")]);
        assert!(e.listas_por_hito(&r, 1, &Vista { edificios: vec![(Tipo::Fundicion, 2)], ..Vista::default() }, r.piden_capital).is_empty());
        assert_eq!(e.listas_por_hito(&r, 1, &v, r.piden_capital), vec![bronce]);
        assert_eq!(r.todas().len(), r.catalogo.len());
        assert_eq!(e.aparecer_por_hito(&r, 1, &v, 1), vec![Aparicion { tec: bronce, primera: true }]);
        assert!(!e.pide_paso_de_capital(&r, 1));
    }

    fn era_v_con_logro(r: &Reglas, id: &str) -> (EstadoTecnologia, TecId) {
        let mut e = EstadoTecnologia::nuevo(r, 0);
        e.era = 4;
        let x = t(r, id);
        e.logros[x as usize] = Some(0);
        (e, x)
    }

    #[test]
    fn las_escuadras_vivas_y_los_heroes_piden_esa_cantidad_a_la_vez() {
        let r = r();
        let (e, permanente) = era_v_con_logro(&r, "ejercito_permanente");
        let v = Vista { edificios: vec![(Tipo::Barracon, 3)], escuadras: 9, ..Vista::default() };
        assert!(e.listas_por_hito(&r, 1, &v, r.todas()).is_empty(), "9 escuadras no bastan");
        let v = Vista { escuadras: 10, ..v };
        assert_eq!(e.listas_por_hito(&r, 1, &v, r.todas()), vec![permanente]);
        let (e, oficiales) = era_v_con_logro(&r, "cuerpo_oficiales");
        assert!(e.listas_por_hito(&r, 1, &Vista { heroes: 4, ..Vista::default() }, r.todas()).is_empty());
        assert_eq!(e.listas_por_hito(&r, 1, &Vista { heroes: 5, ..Vista::default() }, r.todas()), vec![oficiales]);
    }

    #[test]
    fn la_logistica_pide_una_plaza_de_nivel_4_la_faccion_en_nivel_5_y_3_columnas_en_marcha() {
        let r = r();
        let (e, logistica) = era_v_con_logro(&r, "logistica_campana");
        let v = Vista { plazas: vec![(4, Tipo::Mercado, 1)], nivel: 5, columnas: 3, ..Vista::default() };
        assert_eq!(e.listas_por_hito(&r, 1, &v, r.todas()), vec![logistica]);
        for (falta, x) in [("la plaza", Vista { plazas: vec![(3, Tipo::Mercado, 1)], nivel: 5, columnas: 3, ..Vista::default() }), ("el nivel", Vista { plazas: vec![(4, Tipo::Mercado, 1)], nivel: 4, columnas: 3, ..Vista::default() }), ("las columnas", Vista { plazas: vec![(4, Tipo::Mercado, 1)], nivel: 5, columnas: 2, ..Vista::default() })] {
            assert!(e.listas_por_hito(&r, 1, &x, r.todas()).is_empty(), "sin {falta}");
        }
    }

    #[test]
    fn el_edificio_en_una_plaza_de_nivel_pide_los_dos_niveles_en_la_misma_plaza() {
        let r = r();
        let (mut e, infanteria) = era_v_con_logro(&r, "infanteria_profesional");
        e.de_mut(&r, 1).adoptadas.poner(t(&r, "ejercito_permanente"));
        let separadas = Vista { plazas: vec![(4, Tipo::Barracon, 2), (3, Tipo::Barracon, 3)], ..Vista::default() };
        assert!(e.listas_por_hito(&r, 1, &separadas, r.todas()).is_empty(), "el Barracón 3 en una plaza de nivel 3 y la de nivel 4 con el 2");
        let juntas = Vista { plazas: vec![(5, Tipo::Barracon, 3)], ..Vista::default() };
        assert_eq!(e.listas_por_hito(&r, 1, &juntas, r.todas()), vec![infanteria]);
    }

    #[test]
    fn el_paso_de_minuto_de_la_capital_no_mira_las_cifras_si_ninguna_candidata_las_pide() {
        let r = r();
        let v = Vista { edificios: vec![(Tipo::Barracon, 3)], escuadras: 10, heroes: 5, plazas: vec![(4, Tipo::Mercado, 1)], nivel: 5, columnas: 3, ..Vista::default() };
        let mut e = EstadoTecnologia::nuevo(&r, 0);
        e.era = 4;
        assert!(!e.pide_paso_de_capital(&r, 1));
        assert!(e.listas_por_hito(&r, 1, &v, r.piden_capital).is_empty());
        assert_eq!(v.miradas.get(), 0);
        let (mut e, oficiales) = era_v_con_logro(&r, "cuerpo_oficiales");
        assert!(e.pide_paso_de_capital(&r, 1));
        assert_eq!(e.listas_por_hito(&r, 1, &v, r.piden_capital), vec![oficiales]);
        assert_eq!(v.miradas.get(), 1);
        e.hacer_aparecer(&r, 1, oficiales, 0);
        assert!(!e.pide_paso_de_capital(&r, 1));
        assert!(e.listas_por_hito(&r, 1, &v, r.piden_capital).is_empty());
        assert_eq!(v.miradas.get(), 1);
    }

    #[test]
    fn la_ventaja_del_primero_hasta_que_pasa_el_retraso_no_la_conocen_y_entonces_se_la_revelan_a_quien_aun_no_la_tiene() {
        let r = r();
        let cobre = t(&r, "metalurgia_cobre");
        let retraso = r.aedas.retraso_conocimiento;
        let mut e = con_cobre_desbloqueado();
        assert!(e.revelar(&r, 2, &Vista::default(), retraso - 1).is_empty());
        assert_eq!(e.revelar(&r, 2, &Vista::default(), retraso), vec![Revelacion { tec: cobre, descubridora: 1, faltan: vec![0] }], "le falta la fundición");
        assert!(e.de(&r, 2).reveladas.contiene(cobre) && !e.de(&r, 2).aparecidas.contiene(cobre));
    }

    #[test]
    fn se_revela_una_sola_vez_y_no_a_quien_ya_la_tiene_aparecida() {
        let r = r();
        let retraso = r.aedas.retraso_conocimiento;
        let mut e = con_cobre_desbloqueado();
        assert_eq!(e.revelar(&r, 2, &Vista::default(), retraso).len(), 1);
        assert!(e.revelar(&r, 2, &Vista::default(), retraso + 10).is_empty());
        let mut ya = con_cobre_desbloqueado();
        ya.hacer_aparecer(&r, 2, t(&r, "metalurgia_cobre"), 0);
        assert!(ya.revelar(&r, 2, &Vista::default(), retraso).is_empty());
    }

    #[test]
    fn una_revelada_aparece_al_cumplir_el_hito_y_sale_de_las_reveladas() {
        let r = r();
        let cobre = t(&r, "metalurgia_cobre");
        let mut e = con_cobre_desbloqueado();
        e.revelar(&r, 2, &Vista::default(), r.aedas.retraso_conocimiento);
        assert_eq!(e.aparecer_por_hito(&r, 2, &con_fundicion(), r.aedas.retraso_conocimiento + 1), vec![Aparicion { tec: cobre, primera: false }]);
        assert!(!e.de(&r, 2).reveladas.contiene(cobre));
    }
}

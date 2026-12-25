use crate::datos::Reglas;
use crate::tipos::{AsentamientoId, AvanzadaId, CampamentoId, ColumnaId};
use base::{Instante, Punto};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ubicacion {
    Asentamiento(AsentamientoId),
    Columna(ColumnaId),
    Mercenarios(CampamentoId),
    Pueblo(u64),
    Avanzada(AvanzadaId),
    Cerco(u64),
    Caravana(u64),
    Desconectado(Punto),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conexion {
    CancelaLaSalida,
    Vuelve,
    SinCambios,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Salida {
    Sale,
    EsperaAlFinDeLaBatalla,
    AplazadaHasta(Instante),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Presencia {
    pub ubicacion: Ubicacion,
    pub desconecta_en: Option<Instante>,
    pub fuera_desde: Option<Instante>,
}

impl Presencia {
    pub fn nueva(ubicacion: Ubicacion) -> Self {
        Self { ubicacion, desconecta_en: None, fuera_desde: None }
    }

    pub fn fuera(&self) -> bool {
        self.fuera_desde.is_some()
    }

    pub fn ausente(&self) -> bool {
        self.fuera() || self.desconecta_en.is_some()
    }

    pub fn desconectarse(&mut self, r: &Reglas, ahora: Instante) -> Option<Instante> {
        if self.fuera() || self.desconecta_en.is_some() {
            return None;
        }
        let sale_en = ahora + r.presencia.retardo_desconexion;
        self.desconecta_en = Some(sale_en);
        Some(sale_en)
    }

    pub fn conectarse(&mut self) -> Conexion {
        if self.fuera_desde.take().is_some() {
            Conexion::Vuelve
        } else if self.desconecta_en.take().is_some() {
            Conexion::CancelaLaSalida
        } else {
            Conexion::SinCambios
        }
    }

    pub fn cerrar_sesion(&mut self, ahora: Instante, combate: bool) -> Option<Salida> {
        if self.fuera() {
            return None;
        }
        if !combate {
            return Some(Salida::Sale);
        }
        if self.desconecta_en.is_some_and(|s| s <= ahora) {
            return None;
        }
        self.desconecta_en = Some(ahora);
        Some(Salida::EsperaAlFinDeLaBatalla)
    }

    pub fn al_vencer_la_salida(&self, r: &Reglas, ahora: Instante, combate: bool, perseguido: bool) -> Option<Salida> {
        let sale_en = self.desconecta_en.filter(|_| !self.fuera())?;
        if combate {
            return Some(Salida::EsperaAlFinDeLaBatalla);
        }
        let pedido = sale_en - r.presencia.retardo_desconexion;
        let tope = pedido + r.presencia.tope_aplazamiento;
        Some(if perseguido && ahora < tope { Salida::AplazadaHasta(tope) } else { Salida::Sale })
    }

    pub fn salir_del_mundo(&mut self, punto: Punto, ahora: Instante) {
        self.fuera_desde.get_or_insert(ahora);
        self.desconecta_en = None;
        if matches!(self.ubicacion, Ubicacion::Columna(_)) {
            self.ubicacion = Ubicacion::Desconectado(punto);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn en_la_columna() -> Presencia {
        Presencia::nueva(Ubicacion::Columna(9))
    }

    #[test]
    fn desconectarse_programa_la_salida_a_dos_minutos_y_medio() {
        let r = Reglas::cargar();
        let mut p = en_la_columna();
        assert_eq!(p.desconectarse(&r, 1_000), Some(151_000));
        assert_eq!(p.desconecta_en, Some(151_000));
        assert_eq!(p.desconectarse(&r, 2_000), None, "pedirlo dos veces no cambia nada");
        assert_eq!(p.desconecta_en, Some(151_000));
    }

    #[test]
    fn conectarse_antes_de_la_salida_la_cancela_y_conectado_no_hace_nada() {
        let r = Reglas::cargar();
        let mut p = en_la_columna();
        assert_eq!(p.conectarse(), Conexion::SinCambios);
        p.desconectarse(&r, 0);
        assert_eq!(p.conectarse(), Conexion::CancelaLaSalida);
        assert_eq!(p.desconecta_en, None);
        assert_eq!(p.al_vencer_la_salida(&r, 150_000, false, false), None, "cancelada: el evento ya no hace nada");
    }

    #[test]
    fn al_vencer_sale_si_no_combate_y_no_le_persiguen() {
        let r = Reglas::cargar();
        let mut p = en_la_columna();
        p.desconectarse(&r, 0);
        assert_eq!(p.al_vencer_la_salida(&r, 150_000, false, false), Some(Salida::Sale));
        assert_eq!(p.al_vencer_la_salida(&r, 150_000, true, false), Some(Salida::EsperaAlFinDeLaBatalla), "quien combate no sale hasta que acaba");
        assert_eq!(p.desconecta_en, Some(150_000), "la petición sigue anotada");
    }

    #[test]
    fn quien_huye_desconectandose_no_gana_nada_aplazamiento_de_cinco_minutos() {
        let r = Reglas::cargar();
        let mut p = en_la_columna();
        p.desconectarse(&r, 10_000);
        assert_eq!(p.al_vencer_la_salida(&r, 160_000, false, true), Some(Salida::AplazadaHasta(310_000)));
        assert_eq!(p.desconecta_en, Some(160_000));
        assert_eq!(p.al_vencer_la_salida(&r, 310_000, false, true), Some(Salida::Sale));
    }

    #[test]
    fn cerrar_sesion_sale_ya_y_en_batalla_queda_anotada_para_el_fin_de_la_batalla() {
        let r = Reglas::cargar();
        let mut p = en_la_columna();
        p.desconectarse(&r, 0);
        assert_eq!(p.cerrar_sesion(10_000, false), Some(Salida::Sale));
        p.salir_del_mundo(Punto::default(), 10_000);
        assert_eq!(p.cerrar_sesion(11_000, false), None, "fuera no sale otra vez");
        let mut b = en_la_columna();
        b.desconectarse(&r, 0);
        assert_eq!(b.cerrar_sesion(20_000, true), Some(Salida::EsperaAlFinDeLaBatalla));
        assert_eq!(b.desconecta_en, Some(20_000), "adelanta la de 2:30 que tenía pedida");
        assert_eq!(b.cerrar_sesion(30_000, true), None, "pedirla otra vez no cambia nada");
        assert_eq!(b.al_vencer_la_salida(&r, 60_000, true, false), Some(Salida::EsperaAlFinDeLaBatalla));
        assert_eq!(b.al_vencer_la_salida(&r, 90_000, false, false), Some(Salida::Sale));
    }

    #[test]
    fn salir_con_la_columna_anota_donde_reaparece_y_en_una_plaza_solo_se_pierde_el_control() {
        let r = Reglas::cargar();
        let mut c = en_la_columna();
        c.desconectarse(&r, 0);
        c.salir_del_mundo(Punto::new(5_000, 7_000), 150_000);
        assert_eq!((c.fuera_desde, c.desconecta_en, c.ubicacion), (Some(150_000), None, Ubicacion::Desconectado(Punto::new(5_000, 7_000))));
        assert_eq!(c.desconectarse(&r, 1), None, "fuera no se desconecta otra vez");
        assert_eq!(c.conectarse(), Conexion::Vuelve);
        assert!(!c.fuera());

        let mut d = Presencia::nueva(Ubicacion::Asentamiento(4));
        d.desconectarse(&r, 0);
        d.salir_del_mundo(Punto::default(), 1);
        assert_eq!((d.fuera(), d.ubicacion), (true, Ubicacion::Asentamiento(4)), "dentro de una plaza no se mueve nada");
        assert_eq!(d.al_vencer_la_salida(&r, 150_000, false, false), None, "ya está fuera");
    }

    #[test]
    fn quien_ya_esta_fuera_conserva_desde_cuando_aunque_se_le_vuelva_a_sacar() {
        let mut p = en_la_columna();
        p.salir_del_mundo(Punto::default(), 100);
        p.salir_del_mundo(Punto::default(), 500);
        assert_eq!(p.fuera_desde, Some(100));
        p.conectarse();
        assert_eq!(p.fuera_desde, None);
    }
}

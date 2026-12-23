use crate::datos::{ReglasReputacion, PUNTO};
use base::{Instante, Ritmo};

pub const MAXIMO: i64 = 100 * PUNTO;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Suceso {
    TruequeCumplido,
    TruequeIncumplido { fraccion: i64 },
    LiberarVasalloVoluntario,
    RebelionParaSenora,
    RomperAlianza,
    AtacarAliado,
    DefenderVasallo,
    NoDefenderVasallo,
    GuerraTrasRomperAlianza,
    NoPresentarseAlAsalto { puntos: i64 },
}

impl Suceso {
    pub fn delta(self, r: &ReglasReputacion) -> i64 {
        match self {
            Suceso::TruequeCumplido => r.bonus_trueque_cumplido,
            Suceso::TruequeIncumplido { fraccion } => asentamiento::datos::por(r.penalizacion_trueque_incumplido, fraccion),
            Suceso::LiberarVasalloVoluntario => r.bonus_liberar_vasallo_voluntario,
            Suceso::RebelionParaSenora => r.penalizacion_rebelion_para_senora,
            Suceso::RomperAlianza => r.penalizacion_romper_alianza,
            Suceso::AtacarAliado => r.penalizacion_atacar_aliado,
            Suceso::DefenderVasallo => r.bonus_defender_vasallo,
            Suceso::NoDefenderVasallo => r.penalizacion_no_defender_vasallo,
            Suceso::GuerraTrasRomperAlianza => r.penalizacion_guerra_tras_romper_alianza,
            Suceso::NoPresentarseAlAsalto { puntos } => puntos * PUNTO,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reputacion {
    ritmo: Ritmo,
    alianzas: u32,
}

impl Reputacion {
    pub fn nueva(t0: Instante) -> Self {
        Self { ritmo: Ritmo::constante(0, t0), alianzas: 0 }
    }

    pub fn desde(r: &ReglasReputacion, valor: i64, t0: Instante, alianzas: u32) -> Self {
        Self::anclada(r, valor.clamp(-MAXIMO, MAXIMO), t0, alianzas)
    }

    fn anclada(r: &ReglasReputacion, valor: i64, t0: Instante, alianzas: u32) -> Self {
        let bonus = r.bonus_por_minuto_alianza_activa * alianzas as i64;
        let ritmo = if valor >= 0 {
            Ritmo { valor_en_t0: valor, t0, por_minuto: bonus - r.decaimiento_por_minuto, maximo: Some(MAXIMO), minimo: Some(0) }
        } else {
            Ritmo { valor_en_t0: valor, t0, por_minuto: bonus + r.decaimiento_por_minuto, maximo: Some(0), minimo: Some(-MAXIMO) }
        };
        Self { ritmo, alianzas }
    }

    pub fn valor_en(&self, t: Instante) -> i64 {
        self.ritmo.valor_en(t)
    }

    pub fn alianzas(&self) -> u32 {
        self.alianzas
    }

    pub fn ritmo(&self) -> Ritmo {
        self.ritmo
    }

    pub fn ancla(&self) -> (i64, Instante) {
        (self.ritmo.valor_en_t0, self.ritmo.t0)
    }

    pub fn ajustar(&mut self, r: &ReglasReputacion, t: Instante, delta: i64) {
        let v = (self.valor_en(t) + delta).clamp(-MAXIMO, MAXIMO);
        *self = Self::anclada(r, v, t, self.alianzas);
    }

    pub fn aplicar(&mut self, r: &ReglasReputacion, t: Instante, s: Suceso) {
        self.ajustar(r, t, s.delta(r));
    }

    pub fn con_alianzas(&mut self, r: &ReglasReputacion, t: Instante, n: u32) {
        *self = Self::anclada(r, self.valor_en(t), t, n);
    }

    pub fn reanclar(&mut self, r: &ReglasReputacion, t: Instante) {
        *self = Self::anclada(r, self.valor_en(t), t, self.alianzas);
    }

    pub fn proximo_cambio(&self, desde: Instante) -> Option<Instante> {
        (self.valor_en(desde) < 0).then(|| self.ritmo.instante_de_valor(0, desde)).flatten()
    }

    pub fn esta_bajo(&self, umbral: i64, t: Instante) -> bool {
        self.valor_en(t) <= umbral
    }

    pub fn cruce_de(&self, umbral: i64, desde: Instante) -> Option<Instante> {
        self.ritmo.instante_de_valor(umbral, desde)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::Reglas;
    use base::MS_POR_MINUTO;

    fn r() -> ReglasReputacion {
        Reglas::cargar().reputacion
    }

    #[test]
    fn los_sucesos_usan_las_cifras_del_bloque() {
        let r = r();
        assert_eq!(Suceso::TruequeCumplido.delta(&r), 5 * PUNTO);
        assert_eq!(Suceso::TruequeIncumplido { fraccion: 1_000_000 }.delta(&r), -8 * PUNTO);
        assert_eq!(Suceso::TruequeIncumplido { fraccion: 250_000 }.delta(&r), -2 * PUNTO);
        assert_eq!(Suceso::AtacarAliado.delta(&r), -25 * PUNTO);
        assert_eq!(Suceso::DefenderVasallo.delta(&r), 15 * PUNTO);
    }

    #[test]
    fn decae_lentamente_hacia_cero_sin_pasarse() {
        let r = r();
        let mut rep = Reputacion::nueva(0);
        rep.aplicar(&r, 0, Suceso::TruequeCumplido);
        assert_eq!(rep.valor_en(1_000 * MS_POR_MINUTO), 3 * PUNTO);
        assert_eq!(rep.valor_en(30 * MS_POR_MINUTO), 5 * PUNTO - 60_000);
        assert_eq!(rep.valor_en(100_000 * MS_POR_MINUTO), 0, "suelo en 0");
    }

    #[test]
    fn una_reputacion_negativa_sube_hasta_cero_y_avisa_del_cruce() {
        let r = r();
        let mut rep = Reputacion::nueva(0);
        rep.aplicar(&r, 0, Suceso::TruequeIncumplido { fraccion: 1_000_000 });
        assert_eq!(rep.valor_en(0), -8 * PUNTO);
        let cruce = rep.proximo_cambio(0).unwrap();
        assert_eq!(cruce, 4_000 * MS_POR_MINUTO, "8 puntos a 0,002 por minuto");
        assert_eq!(rep.valor_en(cruce + 10 * MS_POR_MINUTO), 0, "sin la cita, el techo en 0 la sujeta");
        rep.reanclar(&r, cruce);
        assert_eq!(rep.proximo_cambio(cruce), None);
    }

    #[test]
    fn el_umbral_bajo_se_alcanza_y_se_recupera_despacio() {
        let r = r();
        let mut rep = Reputacion::nueva(0);
        rep.aplicar(&r, 0, Suceso::AtacarAliado);
        rep.aplicar(&r, 0, Suceso::RomperAlianza);
        rep.aplicar(&r, 0, Suceso::RomperAlianza);
        assert_eq!(rep.valor_en(0), -49 * PUNTO);
        assert!(rep.esta_bajo(r.umbral_bajo_para_comision, 0));
        let sale = rep.cruce_de(r.umbral_bajo_para_comision + 1, 0).unwrap();
        assert!(rep.esta_bajo(r.umbral_bajo_para_comision, sale - MS_POR_MINUTO));
        assert!(!rep.esta_bajo(r.umbral_bajo_para_comision, sale + MS_POR_MINUTO));
    }

    #[test]
    fn el_bonus_de_alianza_por_si_solo_no_la_sube() {
        let r = r();
        let mut rep = Reputacion::nueva(0);
        rep.con_alianzas(&r, 0, 1);
        assert_eq!(rep.valor_en(1_000_000 * MS_POR_MINUTO), 0, "0,0005 < 0,002: no se sostiene por encima de 0");
        let mut rep = Reputacion::desde(&r, PUNTO, 0, 5);
        assert_eq!(rep.valor_en(1_000 * MS_POR_MINUTO), PUNTO + 500_000);
        assert_eq!(rep.valor_en(1_000_000_000 * MS_POR_MINUTO), MAXIMO);
        rep.con_alianzas(&r, 1_000 * MS_POR_MINUTO, 0);
        assert_eq!(rep.valor_en(1_000 * MS_POR_MINUTO), PUNTO + 500_000, "cambiar el ritmo no salta");
    }

    #[test]
    fn recorta_a_mas_menos_cien() {
        let r = r();
        let mut rep = Reputacion::nueva(0);
        for _ in 0..30 {
            rep.aplicar(&r, 0, Suceso::AtacarAliado);
        }
        assert_eq!(rep.valor_en(0), -MAXIMO);
        for _ in 0..30 {
            rep.aplicar(&r, 0, Suceso::DefenderVasallo);
        }
        assert_eq!(rep.valor_en(0), MAXIMO);
    }

    #[test]
    fn es_determinista() {
        let r = r();
        let hacer = || {
            let mut x = Reputacion::nueva(7);
            x.aplicar(&r, 1_000, Suceso::TruequeCumplido);
            x.con_alianzas(&r, 50_000, 2);
            x.aplicar(&r, 90_000, Suceso::TruequeIncumplido { fraccion: 333_333 });
            x.valor_en(7_000_000)
        };
        assert_eq!(hacer(), hacer());
    }
}

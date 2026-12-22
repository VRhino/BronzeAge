use asentamiento::datos::{mil, ppm};
use asentamiento::{Costo, Recurso};
use base::{Instante, Mil, MS_POR_MINUTO};
use militar::datos::{bloque, entero, entero_como, num};

pub(crate) const CERCO: &str = include_str!("../../../Docs/Mechanics/Cerco.md");
const HORA: i64 = 60 * MS_POR_MINUTO;
const DIA: i64 = 24 * HORA;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasCerco {
    pub hora_minima: u8,
    pub hora_maxima: u8,
    pub hora_de_partida: u8,
    pub cambio_de_hora: i64,
    pub aviso_minimo: i64,
    pub coste_por_nivel: Costo,
    pub comida_del_campamento: i64,
    pub prestigio_minimo: i64,
    pub divisor_de_reputacion: i64,
    pub espera_por_dia: i64,
    pub espera_maxima: i64,
    pub lazo_roto: i64,
    pub cierre_de_turno: i64,
    pub descanso: i64,
    pub descanso_heroes: usize,
    pub descanso_batalla: i64,
    pub brecha_cada: i64,
    pub brechas_abiertas: usize,
    pub brecha_madera: Mil,
    pub brecha_celdas: u32,
    pub brecha_obra: i64,
    pub salida_cada: i64,
    pub salida_viveres: i64,
    pub no_presentarse_reputacion: i64,
    pub veto: i64,
    pub reembolso: i64,
    pub botin_del_defensor: i64,
    pub tributo_maximo: i64,
    pub sin_rebelion: i64,
    pub saqueo_oro: i64,
    pub saqueo_almacen_protegido: i64,
    pub duracion_sin_muralla: i64,
    pub duracion_con_muralla: i64,
    pub bloqueo: i64,
    pub convocatoria: i64,
    pub eleccion: i64,
    pub hambre_esperando_turno: i64,
}

impl ReglasCerco {
    pub fn cargar() -> Self {
        let v = bloque(CERCO, "CERCO");
        let minutos = |k: &str| entero(&v, k) * MS_POR_MINUTO;
        let hora = |k: &str| entero_como::<u8>(&v, k);
        ReglasCerco {
            hora_minima: hora("horaMinima"),
            hora_maxima: hora("horaMaxima"),
            hora_de_partida: hora("horaDePartida"),
            cambio_de_hora: minutos("cambioDeHoraMinutos"),
            aviso_minimo: minutos("avisoMinimoMinutos"),
            coste_por_nivel: vec![(Recurso::Madera, mil(num(&v, "costePorNivel.madera"))), (Recurso::Oro, mil(num(&v, "costePorNivel.oro")))],
            comida_del_campamento: entero(&v, "comidaDelCampamento"),
            prestigio_minimo: entero(&v, "prestigioMinimo"),
            divisor_de_reputacion: entero(&v, "divisorDeReputacion"),
            espera_por_dia: ppm(num(&v, "esperaPorDia")),
            espera_maxima: ppm(num(&v, "esperaMaxima")),
            lazo_roto: minutos("lazoRotoMinutos"),
            cierre_de_turno: minutos("cierreDeTurnoMinutos"),
            descanso: minutos("descansoMinutos"),
            descanso_heroes: entero_como(&v, "descansoHeroes"),
            descanso_batalla: minutos("descansoBatallaMinutos"),
            brecha_cada: minutos("brechaCadaMinutos"),
            brechas_abiertas: entero_como(&v, "brechasAbiertas"),
            brecha_madera: mil(num(&v, "brechaMadera")),
            brecha_celdas: entero_como(&v, "brechaCeldas"),
            brecha_obra: minutos("brechaObraMinutos"),
            salida_cada: minutos("salidaCadaMinutos"),
            salida_viveres: ppm(num(&v, "fraccionSalidaViveres")),
            no_presentarse_reputacion: entero(&v, "noPresentarseReputacion"),
            veto: minutos("vetoMinutos"),
            reembolso: ppm(num(&v, "fraccionReembolso")),
            botin_del_defensor: ppm(num(&v, "fraccionBotinDelDefensor")),
            tributo_maximo: ppm(num(&v, "tributoMaximo")),
            sin_rebelion: minutos("sinRebelionMinutos"),
            saqueo_oro: ppm(num(&v, "fraccionSaqueoOro")),
            saqueo_almacen_protegido: ppm(num(&v, "fraccionAlmacenProtegido")),
            duracion_sin_muralla: minutos("duracionSinMurallaMinutos"),
            duracion_con_muralla: minutos("duracionConMurallaMinutos"),
            bloqueo: minutos("bloqueoMinutos"),
            convocatoria: minutos("convocatoriaMinutos"),
            eleccion: minutos("eleccionMinutos"),
            hambre_esperando_turno: minutos("hambreEsperandoTurnoMinutos"),
        }
    }
}

pub fn dia_local(t: Instante, desfase: i64) -> i64 {
    (t + desfase).div_euclid(DIA)
}

pub fn hora_local(t: Instante, desfase: i64) -> u8 {
    u8::try_from((t + desfase).rem_euclid(DIA) / HORA).expect("una hora del día")
}

pub fn instante_de(dia: i64, hora: u8, desfase: i64) -> Instante {
    dia * DIA + i64::from(hora) * HORA - desfase
}

pub fn primera_hora(desde: Instante, hora: u8, desfase: i64) -> Instante {
    let ese_dia = instante_de(dia_local(desde, desfase), hora, desfase);
    if ese_dia >= desde {
        ese_dia
    } else {
        ese_dia + DIA
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_cifras_del_cerco_son_las_del_bloque() {
        let r = ReglasCerco::cargar();
        assert_eq!((r.hora_minima, r.hora_maxima, r.hora_de_partida), (18, 23, 21));
        assert_eq!((r.cambio_de_hora, r.aviso_minimo, r.cierre_de_turno), (7 * DIA, 2 * DIA, DIA));
        assert_eq!(r.coste_por_nivel, vec![(Recurso::Madera, 750_000), (Recurso::Oro, 300_000)]);
        assert_eq!((r.comida_del_campamento, r.prestigio_minimo, r.divisor_de_reputacion), (4, 50, 200));
        assert_eq!((r.espera_por_dia, r.espera_maxima, r.lazo_roto, r.descanso), (250_000, 2_000_000, 7 * DIA, 3 * DIA));
        assert_eq!((r.descanso_heroes, r.descanso_batalla), (5, 10 * MS_POR_MINUTO));
        assert_eq!((r.brecha_cada, r.brechas_abiertas, r.brecha_madera, r.brecha_celdas, r.brecha_obra), (DIA, 3, 200_000, 4, DIA));
        assert_eq!((r.salida_cada, r.salida_viveres), (DIA, 300_000));
        assert_eq!((r.no_presentarse_reputacion, r.veto, r.reembolso, r.botin_del_defensor), (-25, 7 * DIA, 500_000, 500_000));
        assert_eq!((r.tributo_maximo, r.sin_rebelion, r.saqueo_oro, r.saqueo_almacen_protegido), (100_000, 7 * DIA, 300_000, 500_000));
        assert_eq!((r.duracion_sin_muralla, r.duracion_con_muralla), (30 * MS_POR_MINUTO, 45 * MS_POR_MINUTO));
        assert_eq!((r.bloqueo, r.convocatoria, r.eleccion, r.hambre_esperando_turno), (HORA, 10 * MS_POR_MINUTO, 10 * MS_POR_MINUTO, DIA));
    }

    #[test]
    fn la_hora_local_sale_del_desfase() {
        let desfase = 2 * HORA;
        assert_eq!((dia_local(0, 0), hora_local(0, 0)), (0, 0));
        assert_eq!((dia_local(-1, 0), hora_local(-1, 0)), (-1, 23), "antes del instante 0 sigue siendo un día entero");
        assert_eq!((dia_local(23 * HORA, desfase), hora_local(23 * HORA, desfase)), (1, 1));
        assert_eq!(instante_de(1, 21, desfase), DIA + 19 * HORA);
        assert_eq!(hora_local(instante_de(3, 21, desfase), desfase), 21);
    }

    #[test]
    fn la_primera_hora_es_la_primera_que_no_queda_atras() {
        let desfase = HORA;
        let en_punto = instante_de(2, 21, desfase);
        assert_eq!(primera_hora(en_punto, 21, desfase), en_punto);
        assert_eq!(primera_hora(en_punto - 1, 21, desfase), en_punto);
        assert_eq!(primera_hora(en_punto + 1, 21, desfase), en_punto + DIA);
    }
}

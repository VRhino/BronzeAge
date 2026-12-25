use asentamiento::datos::{mil, ppm, UNO};
use asentamiento::catalogo::Tipo;
use asentamiento::{Costo, Recurso};
use base::{Instante, Mil, MS_POR_MINUTO, UNIDAD};
use comercio::datos::PUNTO;
use militar::datos::{bloque, entero, entero_como, num};
use std::cmp::Reverse;

pub(crate) const CERCO: &str = include_str!("../../../Docs/Mechanics/Cerco.md");
const HORA: i64 = 60 * MS_POR_MINUTO;
pub const DIA: i64 = 24 * HORA;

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
    pub nivel_tras_arrasar: [u32; 5],
    pub se_salvan: Vec<Tipo>,
    pub descanso_arrasada: i64,
    pub sin_mantenimiento_arrasada: i64,
    pub plazo_reconquista: i64,
    pub coste_reconquista: i64,
    pub duracion_sin_muralla: i64,
    pub duracion_con_muralla: i64,
    pub bloqueo: i64,
    pub convocatoria: i64,
    pub eleccion: i64,
    pub hambre_esperando_turno: i64,
    pub almacen_inicial: Mil,
    pub almacen_ampliaciones: Vec<Ampliacion>,
    pub armas: [ReglaDeArma; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arma {
    Escalas,
    Ariete,
    Torre,
}

impl Arma {
    pub const TODAS: [Arma; 3] = [Arma::Escalas, Arma::Ariete, Arma::Torre];

    pub fn nombre(self) -> &'static str {
        ["escalas", "ariete", "torre"][self as usize]
    }
}

pub type Armas = [u32; 3];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglaDeArma {
    pub madera: Mil,
    pub obra: i64,
    pub tecnologia: String,
    pub muralla_minima: u8,
    pub tope: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ampliacion {
    pub tope: Mil,
    pub coste: Costo,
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
            nivel_tras_arrasar: std::array::from_fn(|i| v["nivelTrasArrasar"][i].as_u64().and_then(|n| u32::try_from(n).ok()).expect("CERCO.nivelTrasArrasar")),
            se_salvan: v["edificiosQueSeSalvan"].as_array().expect("CERCO.edificiosQueSeSalvan").iter().map(|x| x.as_str().and_then(Tipo::desde_nombre).expect("tipo de edificiosQueSeSalvan")).collect(),
            descanso_arrasada: minutos("descansoArrasadaMinutos"),
            sin_mantenimiento_arrasada: minutos("sinMantenimientoArrasadaMinutos"),
            plazo_reconquista: minutos("plazoReconquistaMinutos"),
            coste_reconquista: ppm(num(&v, "fraccionCosteReconquista")),
            duracion_sin_muralla: minutos("duracionSinMurallaMinutos"),
            duracion_con_muralla: minutos("duracionConMurallaMinutos"),
            bloqueo: minutos("bloqueoMinutos"),
            convocatoria: minutos("convocatoriaMinutos"),
            eleccion: minutos("eleccionMinutos"),
            hambre_esperando_turno: minutos("hambreEsperandoTurnoMinutos"),
            almacen_inicial: mil(num(&v, "almacenInicial")),
            almacen_ampliaciones: v["almacenAmpliaciones"]
                .as_array()
                .expect("CERCO.almacenAmpliaciones")
                .iter()
                .map(|x| Ampliacion { tope: mil(num(x, "tope")), coste: vec![(Recurso::Madera, mil(num(x, "madera"))), (Recurso::Piedra, mil(num(x, "piedra")))] })
                .collect(),
            armas: Arma::TODAS.map(|a| {
                let x = &v["armas"][a.nombre()];
                ReglaDeArma {
                    madera: mil(num(x, "madera")),
                    obra: entero(x, "minutos") * MS_POR_MINUTO,
                    tecnologia: x["tecnologia"].as_str().expect("CERCO.armas.tecnologia").to_owned(),
                    muralla_minima: entero_como(x, "murallaMinima"),
                    tope: x.get("tope").map(|_| entero_como(x, "tope")),
                }
            }),
        }
    }

    pub fn tope_de_almacen(&self, ampliaciones: u8) -> Mil {
        self.almacen_ampliaciones.iter().take(usize::from(ampliaciones)).next_back().map_or(self.almacen_inicial, |a| a.tope)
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

pub fn peso(prestigio: i64, reputacion: i64, r: &ReglasCerco) -> i64 {
    let base = i128::from(r.divisor_de_reputacion) * i128::from(PUNTO);
    i64::try_from(i128::from(prestigio) * i128::from(UNIDAD) * (base + i128::from(reputacion)) / base).unwrap_or(i64::MAX)
}

pub fn peso_con_espera(peso: i64, dias: i64, r: &ReglasCerco) -> i64 {
    let factor = i128::from(UNO) + i128::from(dias.max(0)) * i128::from(r.espera_por_dia);
    i64::try_from(i128::from(peso).saturating_mul(factor).saturating_add(i128::from(UNO / 2)) / i128::from(UNO)).unwrap_or(i64::MAX)
}

pub fn dias_de_espera(primera_hora: Instante, en: Instante) -> i64 {
    (en - primera_hora + HORA).div_euclid(DIA).max(0)
}

#[derive(Clone, Copy, Debug)]
pub struct Aspirante {
    pub cerco: u64,
    pub asalto: Instante,
    pub peso_de_turno: i64,
    pub lazo_roto: bool,
    pub plantado_en: Instante,
    pub puede: bool,
    pub reconquista: bool,
}

impl Aspirante {
    pub fn clave(&self) -> (bool, bool, Reverse<i64>, Instante, u64) {
        (!self.reconquista, self.lazo_roto && !self.reconquista, Reverse(self.peso_de_turno), self.plantado_en, self.cerco)
    }
}

pub fn elegir_turno(t: Instante, aspirantes: &[Aspirante], r: &ReglasCerco) -> Option<Option<Aspirante>> {
    let primero = aspirantes.iter().map(|a| a.asalto).min()?;
    (t >= primero - r.cierre_de_turno).then(|| aspirantes.iter().filter(|a| a.puede).min_by_key(|a| a.clave()).copied())
}

pub fn frena_el_descanso(hasta: Instante, peso_del_descanso: i64, peso: i64, asalto: Instante, desfase: i64) -> bool {
    peso <= peso_del_descanso && dia_local(asalto, desfase) < dia_local(hasta, desfase)
}

pub fn recitar(viejo: Instante, desfase_viejo: i64, desfase_nuevo: i64, t: Instante) -> Instante {
    let nuevo = viejo + desfase_viejo - desfase_nuevo;
    if viejo <= t || nuevo >= t + HORA {
        return nuevo;
    }
    nuevo + (t + HORA - nuevo + DIA - 1).div_euclid(DIA) * DIA
}

fn dias_hasta(anio: i64, mes: i64, dia: i64) -> i64 {
    let anio = if mes <= 2 { anio - 1 } else { anio };
    let (era, de_la_era) = (anio.div_euclid(400), anio.rem_euclid(400));
    let del_anio = (153 * ((mes + 9) % 12) + 2) / 5 + dia - 1;
    era * 146_097 + de_la_era * 365 + de_la_era / 4 - de_la_era / 100 + del_anio - 719_468
}

pub fn horario_de_madrid(utc_ms: i64) -> i64 {
    let hoy = utc_ms.div_euclid(DIA);
    let mut anio = 1970 + hoy * 400 / 146_097;
    while dias_hasta(anio, 1, 1) > hoy {
        anio -= 1;
    }
    while dias_hasta(anio + 1, 1, 1) <= hoy {
        anio += 1;
    }
    let cambio = |mes| {
        let fin = dias_hasta(anio, mes, 31);
        (fin - (fin + 4).rem_euclid(7)) * DIA + HORA
    };
    if (cambio(3)..cambio(10)).contains(&utc_ms) {
        2 * HORA
    } else {
        HORA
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
        assert_eq!((r.espera_por_dia, r.lazo_roto, r.descanso), (250_000, 7 * DIA, 3 * DIA));
        assert_eq!((r.descanso_heroes, r.descanso_batalla), (5, 10 * MS_POR_MINUTO));
        assert_eq!((r.brecha_cada, r.brechas_abiertas, r.brecha_madera, r.brecha_celdas, r.brecha_obra), (DIA, 3, 200_000, 4, DIA));
        assert_eq!((r.salida_cada, r.salida_viveres), (DIA, 300_000));
        assert_eq!((r.no_presentarse_reputacion, r.veto, r.reembolso, r.botin_del_defensor), (-25, 7 * DIA, 500_000, 500_000));
        assert_eq!((r.tributo_maximo, r.sin_rebelion), (100_000, 7 * DIA));
        assert_eq!((r.nivel_tras_arrasar, r.descanso_arrasada, r.sin_mantenimiento_arrasada), ([0, 1, 2, 2, 3], 7 * DIA, DIA));
        assert_eq!((r.plazo_reconquista, r.coste_reconquista), (7 * DIA, 500_000));
        assert_eq!(r.se_salvan, [Tipo::CentroUrbano, Tipo::Vivienda, Tipo::Granja, Tipo::Lenera, Tipo::Almacen, Tipo::Granero]);
        assert_eq!((r.duracion_sin_muralla, r.duracion_con_muralla), (30 * MS_POR_MINUTO, 45 * MS_POR_MINUTO));
        assert_eq!((r.bloqueo, r.convocatoria, r.eleccion, r.hambre_esperando_turno), (HORA, 10 * MS_POR_MINUTO, 10 * MS_POR_MINUTO, DIA));
        assert_eq!([0, 1, 2, 3, 9].map(|n| r.tope_de_almacen(n)), [1_500_000, 3_000_000, 4_500_000, 6_000_000, 6_000_000]);
        let armas = r.armas.each_ref().map(|a| (a.madera, a.obra / MS_POR_MINUTO, a.tecnologia.as_str(), a.muralla_minima, a.tope));
        assert_eq!(armas, [(100_000, 15, "carpinteria_militar", 2, None), (400_000, 60, "carpinteria_militar", 1, Some(2)), (1_200_000, 240, "trabajos_asedio", 2, Some(4))]);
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

    #[test]
    fn el_ejemplo_del_diseno_pesa_462_180_315_y_282() {
        let r = ReglasCerco::cargar();
        assert_eq!(peso(420, 20 * PUNTO, &r), 462_000);
        assert_eq!(peso(180, 0, &r), 180_000);
        assert_eq!(peso_con_espera(peso(180, 0, &r), 3, &r), 315_000);
        assert_eq!(peso(300, -12 * PUNTO, &r), 282_000);
        assert_eq!(peso(0, 0, &r), 0);
        assert_eq!((peso(100, -100 * PUNTO, &r), peso(100, 100 * PUNTO, &r)), (50_000, 150_000));
        assert_eq!(peso_con_espera(100_000, 9, &r), 325_000, "sin tope");
        assert_eq!(peso_con_espera(i64::MAX / 2, i64::MAX, &r), i64::MAX, "sin tope y sin desbordar");
    }

    #[test]
    fn la_espera_cuenta_dias_enteros_aunque_cambie_la_hora() {
        let desde = 10 * DIA;
        assert_eq!(dias_de_espera(desde, desde - 1), 0);
        assert_eq!(dias_de_espera(desde, desde + 3 * DIA - HORA), 3, "el día que se adelanta el reloj dura 23 h");
        assert_eq!(dias_de_espera(desde, desde + 3 * DIA + HORA), 3);
        assert_eq!(dias_de_espera(desde, desde + 3 * DIA - 2 * HORA), 2);
    }

    #[test]
    fn recitar_conserva_la_hora_y_salta_de_dia_si_queda_a_menos_de_una_hora() {
        let viejo = 10 * DIA + 21 * HORA;
        assert_eq!(recitar(viejo, HORA, 2 * HORA, 0), viejo - HORA);
        assert_eq!(recitar(viejo, 0, 5 * HORA, viejo - HORA), viejo - 5 * HORA + DIA);
        assert_eq!(recitar(viejo, 0, 3 * DIA + 5 * HORA, viejo - HORA), viejo - 5 * HORA + DIA, "parado días: la siguiente vez que dé esa hora");
        assert_eq!(recitar(viejo, 0, 5 * HORA, viejo + 1), viejo - 5 * HORA, "lo ya pasado solo se mueve con el reloj");
    }

    #[test]
    fn madrid_adelanta_el_ultimo_domingo_de_marzo_y_atrasa_el_de_octubre() {
        for (cambio, antes, despues) in [(1_774_746_000_000, HORA, 2 * HORA), (1_792_890_000_000, 2 * HORA, HORA)] {
            assert_eq!((horario_de_madrid(cambio - 1), horario_de_madrid(cambio)), (antes, despues));
        }
        assert_eq!(horario_de_madrid(1_767_225_600_000), HORA);
    }

    #[test]
    fn quien_reconquista_va_primero_aunque_rompiera_el_lazo_y_pese_menos() {
        let otro = Aspirante { cerco: 1, asalto: 0, peso_de_turno: 900, lazo_roto: false, plantado_en: 0, puede: true, reconquista: false };
        let mio = Aspirante { cerco: 2, peso_de_turno: 1, lazo_roto: true, plantado_en: 9, reconquista: true, ..otro };
        assert!(mio.clave() < otro.clave());
    }
}

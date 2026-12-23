use crate::catalogo::{DefTropa, Origen, Tropa};
use crate::datos::Reglas;
use crate::escuadra::{Contenedor, Escuadra};
use crate::heroe::Heroe;
use crate::liderazgo;
use crate::tipos::{AsentamientoId, ColumnaId, EscuadraId};
use asentamiento::datos::por;
use asentamiento::edificio::Edificio;
use asentamiento::{Almacen, Costo, Poblacion, Recurso, Tipo};
use base::{Instante, Mil};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permiso {
    Todo,
    Ciudadano,
    SoloReponer,
    No,
}

pub fn permiso(reside: bool, de_la_faccion: bool, vetado: bool, cerrado_a_ciudadanos: bool) -> Permiso {
    if reside {
        Permiso::Todo
    } else if !de_la_faccion || vetado {
        Permiso::No
    } else if cerrado_a_ciudadanos {
        Permiso::SoloReponer
    } else {
        Permiso::Ciudadano
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorReclutamiento {
    NoPuedes,
    SinTecnologia,
    Reservada,
    YaLaTienesFuera(Contenedor),
    SoloReponer,
    SinColumna,
    SuperaLiderazgo,
    AlTope,
    SinPoblacion { origen: Origen, hacen_falta: i64, disponibles: i64 },
    SinEdificio,
    SinRecursos,
}

pub struct Plaza<'a> {
    pub id: AsentamientoId,
    pub edificios: &'a [Edificio],
    pub almacen: &'a mut Almacen,
    pub poblacion: &'a mut Poblacion,
    pub disponibles: [i64; 3],
    pub factor_costo: i64,
}

pub struct Pedido<'a> {
    pub heroe: &'a mut Heroe,
    pub tropa: Tropa,
    pub permiso: Permiso,
    pub reside: bool,
    pub tecnologia_adoptada: bool,
    pub distancia_de_columna: &'a dyn Fn(ColumnaId) -> Option<Mil>,
    pub columna: Option<ColumnaId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reclutado {
    pub escuadra: EscuadraId,
    pub cantidad: i64,
    pub nueva: bool,
    pub origen: Origen,
    pub costo: Costo,
    pub columna: Option<ColumnaId>,
}

pub fn costo(r: &Reglas, def: &DefTropa, cantidad: i64, factor_costo: i64) -> Costo {
    let mut c: Costo = def.costo_equipo.iter().map(|&(rec, n)| (rec, por(n * cantidad, factor_costo))).filter(|&(_, n)| n > 0).collect();
    if def.edificio != Tipo::CentroUrbano {
        let oro = (r.reclutamiento.oro_por_banda[def.banda as usize - 1] + def.caballos * r.reclutamiento.oro_por_caballo) * cantidad;
        if oro > 0 {
            c.push((Recurso::Oro, oro));
        }
    }
    c.sort();
    c
}

pub fn sueldo_del_minuto(r: &Reglas, soldados: impl Iterator<Item = (Tropa, i64)>, minuto: i64) -> Mil {
    const MINUTOS_POR_DIA: i64 = 1_440;
    let al_dia: i64 = soldados.map(|(t, n)| por(r.reclutamiento.oro_por_banda[r.tropas.tropa(t).banda as usize - 1], r.reclutamiento.sueldo_por_dia) * n).sum();
    let m = minuto.rem_euclid(MINUTOS_POR_DIA);
    ((al_dia as i128 * (m + 1) as i128) / MINUTOS_POR_DIA as i128 - (al_dia as i128 * m as i128) / MINUTOS_POR_DIA as i128) as Mil
}

pub fn edificio_basta(def: &DefTropa, edificios: &[Edificio]) -> bool {
    edificios.iter().find(|e| e.tipo == def.edificio && e.activo()).is_some_and(|e| e.nivel_interno >= def.nivel_requerido)
}

pub fn reserva_de_trigo(r: &Reglas, trigo_que_come: Mil) -> Mil {
    trigo_que_come * r.reclutamiento.horizonte_comida
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reposicion {
    pub cantidad: i64,
    pub origen: Origen,
    pub costo: Costo,
}

pub fn reponer_a_distancia(r: &Reglas, tropa: Tropa, cantidad: i64, tecnologia_adoptada: bool, edificios: &[Edificio], disponibles: [i64; 3], factor_costo: i64) -> Result<Reposicion, ErrorReclutamiento> {
    let def = r.tropas.tropa(tropa);
    if !tecnologia_adoptada {
        return Err(ErrorReclutamiento::SinTecnologia);
    }
    let origen = def.origen();
    let disponibles = disponibles[origen as usize];
    if disponibles < cantidad {
        return Err(ErrorReclutamiento::SinPoblacion { origen, hacen_falta: cantidad, disponibles });
    }
    if !edificio_basta(def, edificios) {
        return Err(ErrorReclutamiento::SinEdificio);
    }
    Ok(Reposicion { cantidad, origen, costo: costo(r, def, cantidad, factor_costo) })
}

pub fn reclutar(r: &Reglas, plaza: Plaza, pedido: Pedido, nuevo_id: impl FnOnce() -> EscuadraId, ahora: Instante) -> Result<Reclutado, ErrorReclutamiento> {
    let Pedido { heroe, tropa, permiso, reside, tecnologia_adoptada, distancia_de_columna, columna } = pedido;
    let def = r.tropas.tropa(tropa);
    if permiso == Permiso::No {
        return Err(ErrorReclutamiento::NoPuedes);
    }
    if !tecnologia_adoptada {
        return Err(ErrorReclutamiento::SinTecnologia);
    }
    let existente = heroe.escuadra_de(tropa);
    if let Some(e) = existente {
        if e.reserva_batalla.is_some() {
            return Err(ErrorReclutamiento::Reservada);
        }
        let aqui = match e.contenedor {
            Contenedor::Campamento => reside,
            Contenedor::Ejercito(c) => distancia_de_columna(c).is_some_and(|d| d <= r.movimiento.radio_puerta),
            Contenedor::Escolta(_) | Contenedor::Fuera | Contenedor::Avanzada(_) | Contenedor::Cerco(_) | Contenedor::Pueblo(_) | Contenedor::Plaza(_) => false,
        };
        if !aqui {
            return Err(ErrorReclutamiento::YaLaTienesFuera(e.contenedor));
        }
    } else if permiso == Permiso::SoloReponer {
        return Err(ErrorReclutamiento::SoloReponer);
    }
    let a_la_columna = match (existente, permiso) {
        (None, Permiso::Ciudadano) => {
            let c = columna.ok_or(ErrorReclutamiento::SinColumna)?;
            let fuera = heroe.escuadras.iter().filter(|e| matches!(e.contenedor, Contenedor::Ejercito(_)));
            if liderazgo::comprometido(r, fuera) + liderazgo::coste(r, tropa) > heroe.liderazgo_base {
                return Err(ErrorReclutamiento::SuperaLiderazgo);
            }
            Some(c)
        }
        _ => None,
    };
    let cantidad = def.unidades - existente.map_or(0, |e| e.cantidad);
    if cantidad <= 0 {
        return Err(ErrorReclutamiento::AlTope);
    }
    let origen = def.origen();
    let disponibles = plaza.disponibles[origen as usize];
    if disponibles < cantidad {
        return Err(ErrorReclutamiento::SinPoblacion { origen, hacen_falta: cantidad, disponibles });
    }
    if !edificio_basta(def, plaza.edificios) {
        return Err(ErrorReclutamiento::SinEdificio);
    }
    let costo = costo(r, def, cantidad, plaza.factor_costo);
    if !plaza.almacen.tiene(&costo) {
        return Err(ErrorReclutamiento::SinRecursos);
    }
    assert!(plaza.almacen.pagar(&costo), "el coste se comprobó");
    let clase = match origen {
        Origen::Pesants => &mut plaza.poblacion.pesants,
        Origen::Artesanos => &mut plaza.poblacion.artesanos,
        Origen::Nobleza => &mut plaza.poblacion.nobleza,
    };
    *clase -= cantidad;
    let (escuadra, nueva) = match heroe.escuadras.iter_mut().find(|e| e.tropa == tropa) {
        Some(e) => {
            e.cantidad += cantidad;
            (e.id, false)
        }
        None => {
            let id = nuevo_id();
            let mut e = Escuadra::nueva(r, id, heroe.id, tropa, cantidad, Some(plaza.id), ahora);
            if let Some(c) = a_la_columna {
                e.contenedor = Contenedor::Ejercito(c);
            }
            heroe.escuadras.push(e);
            (id, true)
        }
    };
    Ok(Reclutado { escuadra, cantidad, nueva, origen, costo, columna: a_la_columna })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::heroe::{Controlador, Residencia};
    use asentamiento::datos::UNO;
    use asentamiento::edificio::Estado;

    fn r() -> Reglas {
        Reglas::cargar()
    }

    fn edificio(id: u32, tipo: Tipo, nivel: u8) -> Edificio {
        Edificio { nivel_interno: nivel, ..Edificio::nuevo(id, tipo, Estado::Activo) }
    }

    struct Mundo {
        edificios: Vec<Edificio>,
        almacen: Almacen,
        poblacion: Poblacion,
        heroe: Heroe,
        disponibles: [i64; 3],
        factor_costo: i64,
        adoptada: bool,
        columnas: Vec<(ColumnaId, Mil)>,
        reside: bool,
        permiso: Permiso,
        columna: Option<ColumnaId>,
    }

    fn mundo() -> Mundo {
        let r = r();
        let mut almacen = Almacen::nuevo(1_000_000_000);
        for rec in asentamiento::recurso::TODOS {
            almacen.poner(rec, 10_000_000);
        }
        let mut heroe = Heroe::nuevo(&r, 1, Controlador::Humano, 1, 1, "espada_escudo_mediano").expect("una clase del catálogo");
        heroe.residencia = Some(Residencia::Asentamiento(4));
        Mundo {
            edificios: vec![edificio(0, Tipo::CentroUrbano, 1), edificio(1, Tipo::Barracon, 2), edificio(2, Tipo::GaleriaDeTiro, 1), edificio(3, Tipo::Caballerizas, 2)],
            almacen,
            poblacion: Poblacion { pesants: 200, artesanos: 100, nobleza: 50, restos: [0; 3], nutricion: 100_000, recuperando: false, historial: vec![], cesta: vec![] },
            heroe,
            disponibles: [200, 100, 50],
            factor_costo: UNO,
            adoptada: true,
            columnas: vec![],
            reside: true,
            permiso: Permiso::Todo,
            columna: None,
        }
    }

    fn reclutar_de(m: &mut Mundo, tropa: Tropa) -> Result<Reclutado, ErrorReclutamiento> {
        let r = r();
        let columnas = m.columnas.clone();
        let busca = move |c: ColumnaId| columnas.iter().find(|(k, _)| *k == c).map(|x| x.1);
        let plaza = Plaza {
            id: 4,
            edificios: &m.edificios,
            almacen: &mut m.almacen,
            poblacion: &mut m.poblacion,
            disponibles: m.disponibles,
            factor_costo: m.factor_costo,
        };
        let pedido = Pedido { heroe: &mut m.heroe, tropa, permiso: m.permiso, reside: m.reside, tecnologia_adoptada: m.adoptada, distancia_de_columna: &busca, columna: m.columna };
        reclutar(&r, plaza, pedido, || 77, 5_000)
    }

    #[test]
    fn los_permisos_residir_manda_luego_la_faccion_y_el_veto() {
        assert_eq!(permiso(true, false, true, true), Permiso::Todo, "un residente recluta aunque no lo parezca");
        assert_eq!(permiso(false, true, false, false), Permiso::Ciudadano, "un ciudadano recluta con la plaza abierta");
        assert_eq!(permiso(false, true, false, true), Permiso::SoloReponer, "con el reclutamiento cerrado a los ciudadanos, solo repone");
        assert_eq!(permiso(false, false, false, false), Permiso::No, "otra Facción no recluta");
        assert_eq!(permiso(false, true, true, false), Permiso::No, "el veto");
    }

    #[test]
    fn un_ciudadano_que_no_reside_recluta_una_escuadra_nueva_a_su_columna_si_cabe_en_su_liderazgo() {
        let r = r();
        let mut m = mundo();
        (m.permiso, m.reside) = (Permiso::Ciudadano, false);
        assert_eq!(reclutar_de(&mut m, Tropa::MiliciaLanceros), Err(ErrorReclutamiento::SinColumna), "entró sin columna");
        m.columna = Some(9);
        m.almacen.poner(Recurso::Trigo, 16_000);
        let res = reclutar_de(&mut m, Tropa::MiliciaLanceros).unwrap();
        assert_eq!((res.escuadra, res.nueva, res.columna), (77, true, Some(9)));
        let e = m.heroe.escuadra(77).unwrap();
        assert_eq!((e.contenedor, e.plaza_origen, e.cantidad), (Contenedor::Ejercito(9), Some(4), 25), "a la columna, con la plaza como origen");
        m.heroe.escuadra_mut(77).unwrap().cantidad = 5;
        m.columnas = vec![(9, 1_000)];
        assert_eq!(reclutar_de(&mut m, Tropa::MiliciaLanceros).map(|x| (x.cantidad, x.nueva, x.columna)), Ok((20, false, None)));
        m.heroe.liderazgo_base = liderazgo::coste(&r, Tropa::MiliciaLanceros) + liderazgo::coste(&r, Tropa::Lenadores) - 1;
        assert_eq!(reclutar_de(&mut m, Tropa::Lenadores), Err(ErrorReclutamiento::SuperaLiderazgo));
        for prestada in [Contenedor::Plaza(8), Contenedor::Avanzada(3), Contenedor::Cerco(6), Contenedor::Pueblo(5), Contenedor::Escolta(2), Contenedor::Plaza(4)] {
            m.heroe.escuadra_mut(77).unwrap().contenedor = prestada;
            assert!(reclutar_de(&mut m, Tropa::Lenadores).is_ok_and(|x| x.columna == Some(9)), "{prestada:?}");
            m.heroe.escuadras.truncate(1);
        }
    }

    #[test]
    fn la_milicia_del_centro_urbano_cuesta_solo_equipo_sin_oro() {
        let r = r();
        let c = costo(&r, r.tropas.tropa(Tropa::MiliciaLanceros), 25, UNO);
        assert_eq!(c, vec![(Recurso::Madera, 50_000)], "2 de madera × 25: 50 madera");
        assert_eq!(costo(&r, r.tropas.tropa(Tropa::Mineros), 30, UNO), vec![(Recurso::Piedra, 30_000)], "los mineros: 1 de piedra por soldado, sin oro");
        assert_eq!(costo(&r, r.tropas.tropa(Tropa::Granjeros), 30, UNO), Costo::new(), "los granjeros no cuestan nada");
    }

    #[test]
    fn el_oro_va_por_banda_y_soldado_y_la_caballeria_paga_cinco_por_caballo() {
        let r = r();
        let oro = |t, n| costo(&r, r.tropas.tropa(t), n, UNO).into_iter().find(|&(rec, _)| rec == Recurso::Oro).map(|(_, o)| o);
        assert_eq!(oro(Tropa::LancerosMimbre, 1), Some(4_000));
        assert_eq!(oro(Tropa::Espartiatas, 1), Some(80_000));
        assert_eq!(oro(Tropa::EspadachinesBronce, 18), Some(180_000));
        let carros = costo(&r, r.tropas.tropa(Tropa::CarrosGuerra), 15, UNO);
        assert!(carros.contains(&(Recurso::Oro, 450_000)));
        assert!(carros.contains(&(Recurso::ArmaBronce, 15_000)) && carros.contains(&(Recurso::CarroGuerra, 15_000)) && carros.contains(&(Recurso::ArmaduraBronce, 15_000)));
        assert_eq!(oro(Tropa::JinetesAsirios, 20), Some(180_000));
    }

    #[test]
    fn el_sueldo_del_dia_es_un_cuarto_del_precio_por_soldado_y_banda_y_se_reparte_por_minutos() {
        let r = r();
        let guarnicion = || [(Tropa::HacherosLigeros, 18), (Tropa::Espartiatas, 16)].into_iter();
        assert_eq!((0..1_440).map(|m| sueldo_del_minuto(&r, guarnicion(), m)).sum::<Mil>(), (18 + 16 * 20) * 1_000);
        assert_eq!((0..1_440).map(|m| sueldo_del_minuto(&r, [(Tropa::Arqueros, 1)].into_iter(), m)).sum::<Mil>(), 2_500);
        assert_eq!(sueldo_del_minuto(&r, std::iter::empty(), 7), 0);
    }

    #[test]
    fn la_leva_forzosa_rebaja_el_equipo_pero_no_el_oro() {
        let r = r();
        let normal = costo(&r, r.tropas.tropa(Tropa::EspadachinesBronce), 18, UNO);
        let leva = costo(&r, r.tropas.tropa(Tropa::EspadachinesBronce), 18, 700_000);
        assert!(normal.contains(&(Recurso::ArmaBronce, 36_000)) && normal.contains(&(Recurso::ArmaduraIntermedia, 18_000)));
        assert!(leva.contains(&(Recurso::ArmaBronce, 25_200)) && leva.contains(&(Recurso::ArmaduraIntermedia, 12_600)));
        assert!(normal.contains(&(Recurso::Oro, 180_000)) && leva.contains(&(Recurso::Oro, 180_000)), "no se conscribe moneda");
    }

    #[test]
    fn recluta_una_escuadra_nueva_paga_resta_poblacion_y_la_deja_en_el_campamento() {
        let mut m = mundo();
        let trigo0 = m.almacen.cantidad(Recurso::Trigo);
        let res = reclutar_de(&mut m, Tropa::MiliciaLanceros).unwrap();
        assert_eq!((res.escuadra, res.cantidad, res.nueva, res.origen), (77, 25, true, Origen::Pesants));
        assert_eq!(res.costo, vec![(Recurso::Madera, 50_000)]);
        assert_eq!(m.almacen.cantidad(Recurso::Madera), 10_000_000 - 50_000);
        assert_eq!(m.almacen.cantidad(Recurso::Trigo), trigo0, "reclutar no gasta el trigo: solo exige la reserva");
        assert_eq!(m.poblacion.pesants, 200 - 25);
        let e = m.heroe.escuadra(77).unwrap();
        assert_eq!((e.cantidad, e.nivel, e.experiencia, e.contenedor, e.en_guarnicion, e.plaza_origen), (25, 1, 0, Contenedor::Campamento, false, Some(4)));
        assert_eq!(e.moral_en(5_000), 100_000);
        assert_eq!(e.tropa, Tropa::MiliciaLanceros);
    }

    #[test]
    fn el_edificio_basta_si_esta_activo_y_con_el_nivel_que_pide_la_tropa() {
        let r = r();
        let mundo = mundo();
        let lanceros = r.tropas.tropa(Tropa::LancerosMimbre);
        assert!(edificio_basta(r.tropas.tropa(Tropa::MiliciaLanceros), &mundo.edificios), "el Centro Urbano nace activo");
        assert!(edificio_basta(lanceros, &mundo.edificios));
        assert!(!edificio_basta(lanceros, &mundo.edificios[..1]), "sin el barracón");
        let mut en_obra = mundo.edificios.clone();
        en_obra[1].estado = Estado::EnConstruccion;
        assert!(!edificio_basta(lanceros, &en_obra), "un barracón en obra no recluta");
        let carros = r.tropas.tropa(Tropa::CarrosGuerra);
        assert!(edificio_basta(carros, &mundo.edificios));
        let mut bajo = mundo.edificios;
        bajo[3].nivel_interno = 1;
        assert!(!edificio_basta(carros, &bajo), "por debajo del nivel que pide la tropa no basta");
    }

    #[test]
    fn la_poblacion_sale_de_la_clase_del_escalon() {
        let mut m = mundo();
        reclutar_de(&mut m, Tropa::HacherosLigeros).unwrap();
        assert_eq!((m.poblacion.pesants, m.poblacion.artesanos, m.poblacion.nobleza), (200 - 18, 100, 50));
        reclutar_de(&mut m, Tropa::HacherosArmados).unwrap();
        assert_eq!(m.poblacion.artesanos, 100 - 15);
        reclutar_de(&mut m, Tropa::CarrosGuerra).unwrap();
        assert_eq!(m.poblacion.nobleza, 50 - 15);
    }

    #[test]
    fn reclutar_de_nuevo_repone_hasta_el_tope_sin_cambiar_moral_nivel_ni_experiencia() {
        let mut m = mundo();
        reclutar_de(&mut m, Tropa::MiliciaLanceros).unwrap();
        {
            let e = m.heroe.escuadra_mut(77).unwrap();
            e.cantidad = 10;
            e.nivel = 4;
            e.experiencia = 40_000;
            e.moral = base::Ritmo::constante(30_000, 0);
        }
        let res = reclutar_de(&mut m, Tropa::MiliciaLanceros).unwrap();
        assert_eq!((res.cantidad, res.nueva, res.escuadra), (15, false, 77), "añade los 15 que faltan, a su coste");
        assert_eq!(res.costo, vec![(Recurso::Madera, 30_000)]);
        let e = m.heroe.escuadra(77).unwrap();
        assert_eq!((e.cantidad, e.nivel, e.experiencia, e.moral_en(0), m.heroe.escuadras.len()), (25, 4, 40_000, 30_000, 1));
        assert_eq!(reclutar_de(&mut m, Tropa::MiliciaLanceros), Err(ErrorReclutamiento::AlTope));
    }

    #[test]
    fn una_escuadra_reservada_no_se_repone() {
        let mut m = mundo();
        reclutar_de(&mut m, Tropa::MiliciaLanceros).unwrap();
        m.heroe.escuadra_mut(77).unwrap().cantidad = 5;
        m.heroe.escuadra_mut(77).unwrap().reserva_batalla = Some(3);
        assert_eq!(reclutar_de(&mut m, Tropa::MiliciaLanceros), Err(ErrorReclutamiento::Reservada));
    }

    #[test]
    fn solo_se_repone_donde_esta_la_escuadra() {
        let mut m = mundo();
        reclutar_de(&mut m, Tropa::MiliciaLanceros).unwrap();
        m.heroe.escuadra_mut(77).unwrap().cantidad = 5;
        m.heroe.escuadra_mut(77).unwrap().contenedor = Contenedor::Ejercito(9);
        assert_eq!(reclutar_de(&mut m, Tropa::MiliciaLanceros), Err(ErrorReclutamiento::YaLaTienesFuera(Contenedor::Ejercito(9))), "la columna ni existe");
        m.columnas = vec![(9, 1_001)];
        assert!(matches!(reclutar_de(&mut m, Tropa::MiliciaLanceros), Err(ErrorReclutamiento::YaLaTienesFuera(_))));
        m.columnas = vec![(9, 1_000)];
        assert_eq!(reclutar_de(&mut m, Tropa::MiliciaLanceros).map(|x| x.cantidad), Ok(20), "con la columna a la puerta sí");
        m.heroe.escuadra_mut(77).unwrap().cantidad = 5;
        for c in [Contenedor::Escolta(3), Contenedor::Fuera] {
            m.heroe.escuadra_mut(77).unwrap().contenedor = c;
            assert_eq!(reclutar_de(&mut m, Tropa::MiliciaLanceros), Err(ErrorReclutamiento::YaLaTienesFuera(c)));
        }
        m.heroe.escuadra_mut(77).unwrap().contenedor = Contenedor::Campamento;
        m.reside = false;
        assert!(matches!(reclutar_de(&mut m, Tropa::MiliciaLanceros), Err(ErrorReclutamiento::YaLaTienesFuera(Contenedor::Campamento))));
    }

    #[test]
    fn un_ciudadano_que_no_reside_solo_repone_y_nunca_crea_una_escuadra_nueva() {
        let mut m = mundo();
        m.permiso = Permiso::SoloReponer;
        m.reside = false;
        assert_eq!(reclutar_de(&mut m, Tropa::MiliciaLanceros), Err(ErrorReclutamiento::SoloReponer));
        let mut e = Escuadra::nueva(&r(), 50, 1, Tropa::MiliciaLanceros, 10, None, 0);
        e.contenedor = Contenedor::Ejercito(9);
        m.heroe.escuadras.push(e);
        m.columnas = vec![(9, 500)];
        assert_eq!(reclutar_de(&mut m, Tropa::MiliciaLanceros).map(|x| (x.escuadra, x.cantidad, x.nueva)), Ok((50, 15, false)));
        m.permiso = Permiso::No;
        assert_eq!(reclutar_de(&mut m, Tropa::Lenadores), Err(ErrorReclutamiento::NoPuedes));
    }

    #[test]
    fn las_condiciones_en_su_orden() {
        let mut m = mundo();
        m.adoptada = false;
        m.disponibles = [0; 3];
        assert_eq!(reclutar_de(&mut m, Tropa::ArquerosCompuesto), Err(ErrorReclutamiento::SinTecnologia));
        m.adoptada = true;
        assert_eq!(reclutar_de(&mut m, Tropa::MiliciaLanceros), Err(ErrorReclutamiento::SinPoblacion { origen: Origen::Pesants, hacen_falta: 25, disponibles: 0 }));
        m.disponibles = [200, 100, 50];
        assert_eq!(reclutar_de(&mut m, Tropa::ArquerosCompuesto), Err(ErrorReclutamiento::SinEdificio));
        m.edificios.retain(|e| e.tipo != Tipo::Barracon);
        assert_eq!(reclutar_de(&mut m, Tropa::LancerosMimbre), Err(ErrorReclutamiento::SinEdificio), "sin Barracón no se recluta lo suyo");
        let mut m = mundo();
        m.almacen.poner(Recurso::Oro, 10_000);
        assert_eq!(reclutar_de(&mut m, Tropa::LancerosMimbre), Err(ErrorReclutamiento::SinRecursos));
        assert_eq!(m.heroe.escuadras.len(), 0, "un rechazo no deja rastro");
        assert_eq!(m.poblacion.pesants, 200);
        assert_eq!(m.almacen.cantidad(Recurso::Madera), 10_000_000);
    }

    #[test]
    fn la_reserva_de_trigo_es_lo_que_come_la_plaza_ocho_minutos_y_reclutar_no_la_pide() {
        let r = r();
        assert_eq!(reserva_de_trigo(&r, 17_000), 136_000);
        assert_eq!(reserva_de_trigo(&r, 0), 0, "con el trigo pausado y sin guarnición no hay reserva de trigo");
        let mut m = mundo();
        m.almacen.quitar(Recurso::Trigo, m.almacen.cantidad(Recurso::Trigo));
        assert!(reclutar_de(&mut m, Tropa::MiliciaLanceros).is_ok());
    }

    #[test]
    fn el_id_solo_se_gasta_al_crear_una_escuadra() {
        let mut m = mundo();
        let r = r();
        let mut llamadas = 0;
        let busca = |_: ColumnaId| -> Option<Mil> { None };
        let plaza = Plaza {
            id: 4,
            edificios: &m.edificios,
            almacen: &mut m.almacen,
            poblacion: &mut m.poblacion,
            disponibles: [0; 3],
            factor_costo: UNO,
        };
        let pedido = Pedido { heroe: &mut m.heroe, tropa: Tropa::MiliciaLanceros, permiso: Permiso::Todo, reside: true, tecnologia_adoptada: true, distancia_de_columna: &busca, columna: None };
        assert!(reclutar(&r, plaza, pedido, || { llamadas += 1; 1 }, 0).is_err());
        assert_eq!(llamadas, 0);
    }
}

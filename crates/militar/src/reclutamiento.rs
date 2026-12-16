//! Reclutar tropa en una plaza (Doc 5.7-5.8, Heroe_Y_Tropa §10-§11): la cadena de condiciones, el coste y el efecto. Es el único origen de
//! escuadras fuera del préstamo y el recluta de un campamento de mercenarios (`mercenarios`).
//!
//! Una escuadra por (héroe, tropa) en toda la partida: reclutar la que ya se tiene **repone** hasta el tope (`unidades`) y solo donde está.
//! Reclutar no exige cargo: manda la residencia. Todo sale del **almacén de la plaza** y de su población, no del héroe.
//!
//! Desde el 2026-11-10 (decisión del autor) un ciudadano de la Facción de la plaza que no reside en ella recluta también escuadras nuevas, que se van a la columna con la que
//! entró (sin pasar de su Liderazgo), salvo que el Gobernador o un General lo haya cerrado a los ciudadanos: entonces, como antes, solo repone.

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

/// Qué puede hacer un héroe en una plaza (`puedeReclutarEn`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permiso {
    /// Reside en ella: escuadra nueva, reposición y cualquier tropa que el edificio permita.
    Todo,
    /// Ciudadano de la Facción de la plaza, sin residir, sin veto y con el reclutamiento abierto a los ciudadanos: escuadra nueva, que se va a la columna con la que entró, y
    /// reposición de las que tiene **aquí**.
    Ciudadano,
    /// Ciudadano de la Facción de la plaza, sin residir y sin veto, con el reclutamiento cerrado a los ciudadanos: solo repone una escuadra que ya tiene **aquí**.
    SoloReponer,
    No,
}

/// Residir manda; si no, hay que ser de la Facción de la plaza y no estar vetado, y la plaza decide si sus ciudadanos reclutan escuadras nuevas (`cerrado_a_ciudadanos`).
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
    /// Ni resides ni es una plaza de tu Facción que lo permita.
    NoPuedes,
    /// La Facción de la plaza no ha adoptado la tecnología de la tropa.
    SinTecnologia,
    /// La escuadra está reservada para una batalla: no se repone hasta que acabe.
    Reservada,
    /// Ya tienes una escuadra de esa tropa y no está aquí: solo se repone donde está (en escolta o fuera del mundo, nunca).
    YaLaTienesFuera(Contenedor),
    /// Fuera de tu residencia, con el reclutamiento cerrado a los ciudadanos, solo se repone lo que ya tienes aquí.
    SoloReponer,
    /// Una escuadra nueva fuera de tu residencia va a la columna con la que entraste, y el héroe entró sin columna.
    SinColumna,
    /// Una escuadra nueva fuera de tu residencia va a la columna con la que entraste, y no cabe en el Liderazgo del héroe.
    SuperaLiderazgo,
    AlTope,
    /// El pool de reclutamiento (la población que no hace falta para producir) no llega.
    SinPoblacion { origen: Origen, hacen_falta: i64, disponibles: i64 },
    SinEdificio,
    SinRecursos,
}

/// Lo que reclutar mira de la plaza y lo que cambia en ella.
pub struct Plaza<'a> {
    pub id: AsentamientoId,
    pub edificios: &'a [Edificio],
    pub almacen: &'a mut Almacen,
    pub poblacion: &'a mut Poblacion,
    /// El pool de reclutamiento por clase (enteros): pesants y artesanos sin los que hacen falta para producir (`disponibles_para_reclutar`)
    /// y toda la nobleza.
    pub disponibles: [i64; 3],
    /// «Leva Forzosa» (ppm; `UNO` si no hay): toca solo el equipo, no el oro.
    pub factor_costo: i64,
}

pub struct Pedido<'a> {
    pub heroe: &'a mut Heroe,
    pub tropa: Tropa,
    pub permiso: Permiso,
    /// Reside en esta plaza: reponer una escuadra del campamento exige residir aquí.
    pub reside: bool,
    pub tecnologia_adoptada: bool,
    /// A cuánto de la puerta de la plaza está una columna (`None` si no existe): una escuadra que va en una se repone con la columna a la puerta.
    pub distancia_de_columna: &'a dyn Fn(ColumnaId) -> Option<Mil>,
    /// La columna con la que entró el héroe, si no reside aquí: a ella va la escuadra nueva de un [`Permiso::Ciudadano`].
    pub columna: Option<ColumnaId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reclutado {
    pub escuadra: EscuadraId,
    /// Soldados añadidos.
    pub cantidad: i64,
    /// `true` si la escuadra es nueva (cuenta para `reclutados.escuadrones`).
    pub nueva: bool,
    pub origen: Origen,
    /// Lo que se pagó del almacén (equipo y oro).
    pub costo: Costo,
    /// La columna a la que se fue la escuadra nueva de un [`Permiso::Ciudadano`] (quien llama la apunta en la columna); `None` = al campamento, o se repuso.
    pub columna: Option<ColumnaId>,
}

/// Qué cuesta reclutar `cantidad` soldados de esta tropa en una plaza: el equipo por soldado (× «Leva Forzosa») y, salvo en el Centro Urbano,
/// el oro de su banda más el de sus caballos (que la Leva Forzosa **no** toca: no se conscribe moneda).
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

/// El sueldo de la guarnición en el minuto `minuto` (contado desde el origen del mundo), en milésimas de oro: cada soldado cobra al día `sueldoPorDia` de lo que costó reclutarlo
/// (el oro de su banda, sin caballos). El día se reparte exacto: lo que toca hasta este minuto menos lo que tocó hasta el anterior, así que un soldado suelto tampoco cobra 0 por redondeo.
pub fn sueldo_del_minuto(r: &Reglas, soldados: impl Iterator<Item = (Tropa, i64)>, minuto: i64) -> Mil {
    const MINUTOS_POR_DIA: i64 = 1_440;
    let al_dia: i64 = soldados.map(|(t, n)| por(r.reclutamiento.oro_por_banda[r.tropas.tropa(t).banda as usize - 1], r.reclutamiento.sueldo_por_dia) * n).sum();
    let m = minuto.rem_euclid(MINUTOS_POR_DIA);
    ((al_dia as i128 * (m + 1) as i128) / MINUTOS_POR_DIA as i128 - (al_dia as i128 * m as i128) / MINUTOS_POR_DIA as i128) as Mil
}

/// ¿Tiene la plaza activo el edificio que pide la tropa, al nivel que pide? Es la infraestructura de las cuatro puertas (Doc 6.1): la única condición de plaza de
/// reclutar que no depende del stock del momento.
pub fn edificio_basta(def: &DefTropa, edificios: &[Edificio]) -> bool {
    edificios.iter().find(|e| e.tipo == def.edificio && e.activo()).is_some_and(|e| e.nivel_interno >= def.nivel_requerido)
}

/// Trigo que la plaza no deja sacar para víveres ni carros: lo que come en trigo su gente (`trigo_que_come`: población y guarnición) durante `horizonteMinutosComida`
/// minutos. Reclutar ya no la pide (2026-12-02, decisión del autor): la tropa nueva va a la base del héroe, que no come de la plaza.
pub fn reserva_de_trigo(r: &Reglas, trigo_que_come: Mil) -> Mil {
    trigo_que_come * r.reclutamiento.horizonte_comida
}

/// Lo que cuesta reponer a distancia una escuadra cedida: los soldados que faltan, la clase de población que los da y lo que se paga.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reposicion {
    pub cantidad: i64,
    pub origen: Origen,
    pub costo: Costo,
}

/// Reponer hasta completa una escuadra propia **cedida** (en una guarnición o de escolta) desde la residencia del héroe, sin estar dentro ni con la columna a la puerta (playtest del 2026-12-07, §4):
/// las mismas condiciones de plaza que [`reclutar`] (tecnología, población, edificio) y el mismo precio para los `cantidad` soldados que faltan. Quien llama ya comprobó que la escuadra no está
/// reservada ni completa, paga `costo` de donde toque, resta la población y suma los soldados; aquí no se cambia nada.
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

/// `reclutarTropa`: comprueba las condiciones en su orden y, si todas se cumplen, paga del almacén, resta la población de su clase y añade la
/// escuadra (o repone la que hay: moral, nivel y experiencia no cambian). Un rechazo no deja rastro y no gasta ids (`nuevo_id` solo se llama
/// al crear una escuadra).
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
            Contenedor::Escolta(_) | Contenedor::Fuera | Contenedor::Avanzada(_) | Contenedor::Pueblo(_) | Contenedor::Plaza(_) => false,
        };
        if !aqui {
            return Err(ErrorReclutamiento::YaLaTienesFuera(e.contenedor));
        }
    } else if permiso == Permiso::SoloReponer {
        return Err(ErrorReclutamiento::SoloReponer);
    }
    // La escuadra nueva de un ciudadano que no reside aquí se va a la columna con la que entró: tiene que haberla y caber en su Liderazgo (contando las escuadras que ya lleva
    // en una columna, como al recogerlas; lo prestado a guarniciones o escoltas no cuenta).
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
    // Todo en regla: ahora sí se cambia el mundo.
    assert!(plaza.almacen.pagar(&costo), "el coste se comprobó");
    let clase = match origen {
        Origen::Pesants => &mut plaza.poblacion.pesants,
        Origen::Artesanos => &mut plaza.poblacion.artesanos,
        Origen::Nobleza => &mut plaza.poblacion.nobleza,
    };
    *clase -= cantidad;
    let (escuadra, nueva) = match heroe.escuadras.iter_mut().find(|e| e.tropa == tropa && e.prestada.is_none()) {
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

    /// Una plaza con Centro Urbano, Barracón 2, Galería 1 y Caballerizas 2; todo el equipo y 10.000 de trigo.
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
            poblacion: Poblacion { pesants: 200, artesanos: 100, nobleza: 50, restos: [0; 3], nutricion: 100_000, recuperando: false, historial: vec![] },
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
        // La reserva de trigo no cuenta a la escuadra que se va a la columna: con el campamento vacío basta la de la población (2 × 8 = 16).
        m.almacen.poner(Recurso::Trigo, 16_000);
        let res = reclutar_de(&mut m, Tropa::MiliciaLanceros).unwrap();
        assert_eq!((res.escuadra, res.nueva, res.columna), (77, true, Some(9)));
        let e = m.heroe.escuadra(77).unwrap();
        assert_eq!((e.contenedor, e.plaza_origen, e.cantidad), (Contenedor::Ejercito(9), Some(4), 25), "a la columna, con la plaza como origen");
        // Reponerla vale con su columna a la puerta, como siempre.
        m.heroe.escuadra_mut(77).unwrap().cantidad = 5;
        m.columnas = vec![(9, 1_000)];
        assert_eq!(reclutar_de(&mut m, Tropa::MiliciaLanceros).map(|x| (x.cantidad, x.nueva, x.columna)), Ok((20, false, None)));
        // El Liderazgo: lo que ya lleva fuera del campamento más la nueva no puede pasar de su base.
        m.heroe.liderazgo_base = liderazgo::coste(&r, Tropa::MiliciaLanceros) + liderazgo::coste(&r, Tropa::Lenadores) - 1;
        assert_eq!(reclutar_de(&mut m, Tropa::Lenadores), Err(ErrorReclutamiento::SuperaLiderazgo));
        // Solo cuenta lo que va en la columna: lo prestado a cualquier guarnición, avanzada, pueblo o escolta no gasta Liderazgo (Víctor, 2026-11-18).
        for prestada in [Contenedor::Plaza(8), Contenedor::Avanzada(3), Contenedor::Pueblo(5), Contenedor::Escolta(2), Contenedor::Plaza(4)] {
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
        // Un soldado de banda 1 cuesta 4 y uno de banda 5 cuesta 80 (los espartiatas, de a 16).
        assert_eq!(oro(Tropa::LancerosMimbre, 1), Some(4_000));
        assert_eq!(oro(Tropa::Espartiatas, 1), Some(80_000));
        // Espadachines de bronce (banda 2): 10 por soldado.
        assert_eq!(oro(Tropa::EspadachinesBronce, 18), Some(180_000));
        // Carros de guerra (banda 3: 20 de oro + 2 caballos × 5): 15 soldados → 30 × 15 = 450 de oro.
        let carros = costo(&r, r.tropas.tropa(Tropa::CarrosGuerra), 15, UNO);
        assert!(carros.contains(&(Recurso::Oro, 450_000)));
        assert!(carros.contains(&(Recurso::ArmaBronce, 15_000)) && carros.contains(&(Recurso::CarroGuerra, 15_000)) && carros.contains(&(Recurso::ArmaduraBronce, 15_000)));
        // Jinetes asirios (banda 1: 4 de oro + 1 caballo): 9 por soldado, 20 soldados.
        assert_eq!(oro(Tropa::JinetesAsirios, 20), Some(180_000));
    }

    #[test]
    fn el_sueldo_del_dia_es_un_cuarto_del_precio_por_soldado_y_banda_y_se_reparte_por_minutos() {
        let r = r();
        // 1.440 minutos suman justo el día: 18 hacheros ligeros (banda 1: 1 de oro al día) y 16 espartiatas (banda 5: 20 al día).
        let guarnicion = || [(Tropa::HacherosLigeros, 18), (Tropa::Espartiatas, 16)].into_iter();
        assert_eq!((0..1_440).map(|m| sueldo_del_minuto(&r, guarnicion(), m)).sum::<Mil>(), (18 + 16 * 20) * 1_000);
        // Un soldado suelto de banda 2 (2,5 al día) tampoco cobra 0 por redondeo, y la guarnición vacía no cobra nada.
        assert_eq!((0..1_440).map(|m| sueldo_del_minuto(&r, [(Tropa::Arqueros, 1)].into_iter(), m)).sum::<Mil>(), 2_500);
        assert_eq!(sueldo_del_minuto(&r, std::iter::empty(), 7), 0);
    }

    #[test]
    fn la_leva_forzosa_rebaja_el_equipo_pero_no_el_oro() {
        let r = r();
        let normal = costo(&r, r.tropas.tropa(Tropa::EspadachinesBronce), 18, UNO);
        let leva = costo(&r, r.tropas.tropa(Tropa::EspadachinesBronce), 18, 700_000);
        // 2 armas de bronce + 1 armadura intermedia por soldado, 18 soldados: 36 y 18; con 0,7: 25,2 y 12,6. Oro: banda 2 → 10 × 18 = 180, intacto.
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
        // Los carros de guerra piden Caballerizas de nivel 2.
        let carros = r.tropas.tropa(Tropa::CarrosGuerra);
        assert!(edificio_basta(carros, &mundo.edificios));
        let mut bajo = mundo.edificios;
        bajo[3].nivel_interno = 1;
        assert!(!edificio_basta(carros, &bajo), "por debajo del nivel que pide la tropa no basta");
    }

    #[test]
    fn la_poblacion_sale_de_la_clase_del_escalon() {
        let mut m = mundo();
        reclutar_de(&mut m, Tropa::HacherosLigeros).unwrap(); // escalón 2: 18 campesinos
        assert_eq!((m.poblacion.pesants, m.poblacion.artesanos, m.poblacion.nobleza), (200 - 18, 100, 50));
        reclutar_de(&mut m, Tropa::HacherosArmados).unwrap(); // escalón 3: 15 artesanos
        assert_eq!(m.poblacion.artesanos, 100 - 15);
        reclutar_de(&mut m, Tropa::CarrosGuerra).unwrap(); // escalón 4: 15 nobles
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
        // En una columna: solo con la columna a la puerta (a 1 o menos del borde del campamento).
        m.heroe.escuadra_mut(77).unwrap().contenedor = Contenedor::Ejercito(9);
        assert_eq!(reclutar_de(&mut m, Tropa::MiliciaLanceros), Err(ErrorReclutamiento::YaLaTienesFuera(Contenedor::Ejercito(9))), "la columna ni existe");
        m.columnas = vec![(9, 1_001)];
        assert!(matches!(reclutar_de(&mut m, Tropa::MiliciaLanceros), Err(ErrorReclutamiento::YaLaTienesFuera(_))));
        m.columnas = vec![(9, 1_000)];
        assert_eq!(reclutar_de(&mut m, Tropa::MiliciaLanceros).map(|x| x.cantidad), Ok(20), "con la columna a la puerta sí");
        // En escolta o fuera del mundo: nunca. En el campamento de otra residencia: tampoco.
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
        // Su columna a la puerta sí se repone.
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
        // 1. Tecnología (antes que el pool, el edificio o el coste).
        let mut m = mundo();
        m.adoptada = false;
        m.disponibles = [0; 3];
        assert_eq!(reclutar_de(&mut m, Tropa::ArquerosCompuesto), Err(ErrorReclutamiento::SinTecnologia));
        // 2. Pool de población.
        m.adoptada = true;
        assert_eq!(reclutar_de(&mut m, Tropa::MiliciaLanceros), Err(ErrorReclutamiento::SinPoblacion { origen: Origen::Pesants, hacen_falta: 25, disponibles: 0 }));
        // 3. Edificio y nivel (la Galería es de nivel 1 y el arco compuesto pide 3; no hay otro con más).
        m.disponibles = [200, 100, 50];
        assert_eq!(reclutar_de(&mut m, Tropa::ArquerosCompuesto), Err(ErrorReclutamiento::SinEdificio));
        m.edificios.retain(|e| e.tipo != Tipo::Barracon);
        assert_eq!(reclutar_de(&mut m, Tropa::LancerosMimbre), Err(ErrorReclutamiento::SinEdificio), "sin Barracón no se recluta lo suyo");
        // 4. Coste.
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
        // 2026-12-02 (decisión del autor): la tropa nueva va a la base del héroe y no come de la plaza; sin trigo se recluta igual.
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

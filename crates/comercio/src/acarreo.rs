//! El carro de acarreo (Comercio_Caravanas, segunda §12; Doc 3.13.8): cada pueblo extractor tiene un carro propio, una caravana de tipo
//! `acarreo` con **un carro básico y un buey** (500 de capacidad, velocidad 24; reforzado, 800, tras [`mejorar`]) y una **ruta fija** pueblo ↔ plaza madre. Es una [`Caravana`] más
//! de la flota (la plaza madre es su origen); lo que la distingue lo dice este módulo y la llegada ([`crate::caravana::Llegada::Acarreo`]).
//!
//! - **Se puede mejorar a reforzado** ([`mejorar`]): se paga el coste del carro reforzado y la capacidad pasa a 800; `capacidad` y `debe_salir`
//!   leen la del carro de cada pueblo, no un 500 fijo.
//! - **Sale lleno o a la espera cumplida** ([`debe_salir`]): con el carro en casa y algo en el almacén local, cuando este alcanza la capacidad
//!   del carro o cuando han pasado `ACARREO.esperaMinutos` desde su última salida (o desde que el carro quedó disponible). Vuelca en el almacén
//!   de la madre y vuelve vacío.
//! - **No cuenta** contra los cupos de caravanas ni de carros, ni exige Mercado, ni entra en el reparto automático ni en el trueque.
//! - **No le afectan** "Carga Ampliada" ni "Rutas Rápidas" (decidido el 2026-10-18): con ×1,5 de capacidad el carro de 750 superaría el
//!   almacén de 500 del pueblo y «sale lleno» no se dispararía nunca. Por eso las funciones de aquí usan siempre factor `UNO`.
//! - **Si se destruye**, se compra otro en la plaza madre solo si el pueblo no tiene ninguno ([`reponer`]), al coste de carro + buey; mientras
//!   no tenga, el pueblo acumula hasta llenar su almacén y la extracción para.

use crate::caravana::{Animal, Carro, Caravana, ErrorCaravana, EstadoCaravana, TipoCarro, TipoCaravana};
use crate::datos::ReglasFlota;
use crate::tipos::{AsentamientoId, CaravanaId, Carga};
use crate::viaje::Peaje;
use asentamiento::datos::UNO;
use asentamiento::{Almacen, Costo};
use base::{Instante, Mil, Plan, Punto};

/// Capacidad del carro de acarreo `c` (500 el básico con buey, 800 el reforzado), sin factores de política.
pub fn capacidad(c: &Caravana, r: &ReglasFlota) -> Mil {
    c.capacidad_efectiva(r, UNO)
}

/// Lo que cuesta mejorar el carro a reforzado: el coste del carro reforzado del catálogo (el buey se queda).
pub fn coste_mejora(r: &ReglasFlota) -> Costo {
    r.reforzado.costo.clone()
}

/// Cambia el carro básico por uno reforzado (con su buey), pagando [`coste_mejora`] del almacén de la madre. Sin cobrar nada si falla.
pub fn mejorar(c: &mut Caravana, r: &ReglasFlota, madre: &mut Almacen) -> Result<(), ErrorCaravana> {
    if !madre.pagar(&coste_mejora(r)) {
        return Err(ErrorCaravana::SinRecursos);
    }
    c.carros[0].tipo = TipoCarro::Reforzado;
    Ok(())
}

/// Velocidad del carro de acarreo: la del buey, sin «Rutas Rápidas».
pub fn velocidad(r: &ReglasFlota) -> Mil {
    nuevo_carro(0, 0, Punto::default(), 0).velocidad(r)
}

/// Lo que cuesta comprar otro carro: carro básico + buey (20 madera y 12 de oro con las cifras actuales).
pub fn coste_reposicion(r: &ReglasFlota) -> Costo {
    let mut c: Costo = r.basico.costo.iter().chain(&r.buey.costo).copied().collect();
    c.sort();
    c
}

/// El carro de un pueblo recién levantado: un carro básico con buey, parado en el pueblo. `madre` es su origen.
pub fn nuevo_carro(id: CaravanaId, madre: AsentamientoId, posicion_pueblo: Punto, t: Instante) -> Caravana {
    let mut c = Caravana::nueva(id, madre, posicion_pueblo);
    c.tipo = TipoCaravana::Acarreo;
    c.ultima_salida = t;
    c.carros = vec![Carro { tipo: TipoCarro::Basico, animal: Some(Animal::Buey) }];
    c
}

/// ¿Debe salir ya (en `t`)? Con el carro parado en el pueblo y algo en el almacén local (`stock_local`): si llena el carro o si ya pasó la espera.
pub fn debe_salir(c: &Caravana, r: &ReglasFlota, stock_local: Mil, t: Instante) -> bool {
    c.estado == EstadoCaravana::Disponible && stock_local > 0 && (stock_local >= capacidad(c, r) || t - c.ultima_salida >= r.espera_acarreo)
}

/// Sale en `t`: lleva `carga` (lo que quien llama ya sacó del almacén local, hasta la capacidad) hacia la plaza madre (`destino`) por
/// la ruta fija pueblo → madre con su `plan` de ida y los `peajes` que cruza.
#[allow(clippy::too_many_arguments)]
pub fn salir(c: &mut Caravana, t: Instante, destino: AsentamientoId, carga: Carga, ruta: Vec<Punto>, costes: Vec<i64>, peajes: Vec<Peaje>, plan: Plan) -> Result<(), ErrorCaravana> {
    if c.tipo != TipoCaravana::Acarreo {
        return Err(ErrorCaravana::EstadoInvalido);
    }
    if c.estado != EstadoCaravana::Disponible {
        return Err(ErrorCaravana::NoDisponible);
    }
    c.pasar(EstadoCaravana::EnTransito)?;
    c.ultima_salida = t;
    c.destino = Some(destino);
    c.contenido = carga;
    c.posicion = ruta.first().copied().unwrap_or(c.posicion);
    c.ruta = ruta;
    c.costes = costes;
    c.peajes = peajes;
    c.plan = Some(plan);
    Ok(())
}

/// Repone el carro de un pueblo que no tiene ninguno, comprándolo en la plaza madre (`madre`, su almacén) al coste de carro + buey. El carro
/// nace parado en el pueblo, en `t`, y su espera cuenta desde ahí; si el almacén local ya está lleno, [`debe_salir`] lo dirá al instante. Si la
/// madre no puede pagarlo no se toca nada.
pub fn reponer(r: &ReglasFlota, madre: &mut Almacen, id: CaravanaId, madre_id: AsentamientoId, posicion_pueblo: Punto, t: Instante) -> Result<Caravana, ErrorCaravana> {
    if !madre.pagar(&coste_reposicion(r)) {
        return Err(ErrorCaravana::SinRecursos);
    }
    Ok(nuevo_carro(id, madre_id, posicion_pueblo, t))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::caravana::Llegada;
    use crate::datos::Reglas;
    use crate::flota::FactoresPolitica;
    use crate::viaje::plan_uniforme;
    use asentamiento::Recurso;

    const MIN: Instante = 60_000;

    fn flota() -> ReglasFlota {
        Reglas::cargar().flota
    }

    fn ruta() -> Vec<Punto> {
        vec![Punto::new(0, 0), Punto::new(48_000, 0)] // 48 unidades: 2 min a 24
    }

    fn carro() -> Caravana {
        nuevo_carro(100, 3, Punto::new(0, 0), 0)
    }

    fn carga(n: Mil) -> Carga {
        [(Recurso::Cobre, n)].into_iter().collect()
    }

    /// El carro sale con 500 de cobre por la ruta de prueba (llega a los 2 minutos).
    fn en_marcha(r: &ReglasFlota) -> Caravana {
        let mut c = carro();
        salir(&mut c, 0, 3, carga(500_000), ruta(), vec![1, 1], vec![], plan_uniforme(&ruta(), 0, velocidad(r), 1).unwrap()).unwrap();
        c
    }

    #[test]
    fn el_carro_es_un_basico_con_buey_de_500_a_velocidad_24_sin_politicas() {
        let r = flota();
        assert_eq!((capacidad(&carro(), &r), velocidad(&r)), (500_000, 24_000));
        let c = carro();
        assert_eq!((c.tipo, c.estado, c.origen, c.carros.len()), (TipoCaravana::Acarreo, EstadoCaravana::Disponible, 3, 1));
        // «Carga Ampliada» y «Rutas Rápidas» no le afectan: la capacidad de acarreo ignora el factor de política del origen.
        let p = FactoresPolitica { capacidad: 1_500_000, velocidad: 1_500_000, ..FactoresPolitica::NINGUNO };
        assert_eq!(capacidad(&c, &r), 500_000, "aunque la madre tenga {p:?}");
        assert_eq!(c.velocidad_efectiva(&r, p.velocidad), 24_000);
        assert!(c.candidata_de_reparto(&r, 3, UNO).is_none(), "no entra en el reparto automático (no es comercial)");
    }

    #[test]
    fn sale_lleno_y_no_sale_dos_veces() {
        let r = flota();
        let mut c = carro();
        assert!(!debe_salir(&c, &r, 499_999, 0) && debe_salir(&c, &r, 500_000, 0));
        salir(&mut c, 0, 3, carga(500_000), ruta(), vec![1, 1], vec![], plan_uniforme(&ruta(), 0, velocidad(&r), 1).unwrap()).unwrap();
        assert_eq!((c.estado, c.destino, c.contenido[&Recurso::Cobre]), (EstadoCaravana::EnTransito, Some(3), 500_000));
        assert!(!debe_salir(&c, &r, 900_000, 99 * MIN), "en ruta no sale otra vez");
        assert_eq!(salir(&mut c, 0, 3, carga(1), ruta(), vec![], vec![], Default::default()), Err(ErrorCaravana::NoDisponible));
        let mut otra = Caravana::nueva(1, 3, Punto::default());
        assert_eq!(salir(&mut otra, 0, 3, carga(1), ruta(), vec![], vec![], Default::default()), Err(ErrorCaravana::EstadoInvalido), "solo el carro de acarreo");
    }

    #[test]
    fn con_poco_no_sale_antes_de_30_minutos_y_a_los_30_si() {
        let r = flota();
        let c = nuevo_carro(100, 3, Punto::new(0, 0), 10 * MIN);
        assert_eq!(r.espera_acarreo, 30 * MIN);
        assert!(!debe_salir(&c, &r, 1_000, 40 * MIN - 1), "a 1 ms de cumplirse la espera");
        assert!(debe_salir(&c, &r, 1_000, 40 * MIN), "el carro nuevo cuenta desde que está disponible");
        assert!(!debe_salir(&c, &r, 0, 99 * MIN), "sin mercancía no sale, pasen los minutos que pasen");
    }

    #[test]
    fn la_espera_vencida_con_el_carro_fuera_se_atiende_al_volver() {
        let r = flota();
        let mut c = en_marcha(&r);
        assert_eq!(c.ultima_salida, 0);
        let fin = c.llegada_en().unwrap();
        c.llegar(fin).unwrap();
        c.llegar(c.llegada_en().unwrap()).unwrap();
        assert!(!debe_salir(&c, &r, 1_000, 29 * MIN), "recién salió hace menos de 30 minutos");
        assert!(debe_salir(&c, &r, 1_000, 30 * MIN), "al volver con la espera cumplida y algo de mercancía, sale");
        salir(&mut c, 31 * MIN, 3, carga(1_000), ruta(), vec![1, 1], vec![], plan_uniforme(&ruta(), 0, velocidad(&r), 1).unwrap()).unwrap();
        assert_eq!(c.ultima_salida, 31 * MIN, "cada salida reinicia la cuenta");
    }

    #[test]
    fn llega_a_la_madre_con_su_carga_y_vuelve_vacio_por_la_misma_ruta() {
        let r = flota();
        let mut c = en_marcha(&r);
        let fin = c.llegada_en().unwrap();
        assert_eq!(fin, 2 * 60_000);
        assert_eq!(c.llegar(fin - 1), Err(ErrorCaravana::NoHaLlegado));
        let Llegada::Acarreo { destino, contenido } = c.llegar(fin).unwrap() else { panic!("debía llegar como acarreo") };
        assert_eq!((destino, contenido[&Recurso::Cobre]), (3, 500_000));
        assert_eq!((c.estado, c.contenido.is_empty(), c.ruta[0], c.costes.clone()), (EstadoCaravana::Retornando, true, Punto::new(48_000, 0), vec![1, 1]));
        let vuelta = c.llegada_en().unwrap();
        assert_eq!(vuelta, fin + 2 * 60_000);
        let Llegada::Casa { contenido, .. } = c.llegar(vuelta).unwrap() else { panic!("debía llegar a casa") };
        assert!(contenido.is_empty());
        assert_eq!((c.estado, c.posicion, c.destino), (EstadoCaravana::Disponible, Punto::new(0, 0), None));
        assert!(debe_salir(&c, &r, 500_000, fin), "listo para el próximo viaje");
    }

    #[test]
    fn mejorado_se_paga_entero_y_sale_lleno_a_800() {
        let r = flota();
        let mut madre = Almacen::nuevo(1_000_000);
        madre.poner(Recurso::Madera, 39_000);
        let mut c = carro();
        assert_eq!(mejorar(&mut c, &r, &mut madre), Err(ErrorCaravana::SinRecursos));
        assert_eq!((madre.cantidad(Recurso::Madera), capacidad(&c, &r)), (39_000, 500_000), "no cobra ni cambia si falla");
        madre.poner(Recurso::Madera, 40_000);
        mejorar(&mut c, &r, &mut madre).unwrap();
        assert_eq!((madre.cantidad(Recurso::Madera), capacidad(&c, &r), c.carros[0].animal), (0, 800_000, Some(Animal::Buey)));
        assert!(!debe_salir(&c, &r, 799_999, 0) && debe_salir(&c, &r, 800_000, 0));
    }

    #[test]
    fn si_se_repone_se_paga_carro_mas_buey_y_sin_recursos_no_se_toca_nada() {
        let r = flota();
        let mut madre = Almacen::nuevo(1_000_000);
        madre.poner(Recurso::Madera, 100_000);
        madre.poner(Recurso::Oro, 11_999);
        assert_eq!(coste_reposicion(&r), vec![(Recurso::Madera, 20_000), (Recurso::Oro, 12_000)]);
        assert_eq!(reponer(&r, &mut madre, 101, 3, Punto::default(), 0), Err(ErrorCaravana::SinRecursos));
        assert_eq!(madre.cantidad(Recurso::Madera), 100_000, "no cobra si falla");
        madre.poner(Recurso::Oro, 12_000);
        let nuevo = reponer(&r, &mut madre, 101, 3, Punto::default(), 0).unwrap();
        assert_eq!((madre.cantidad(Recurso::Madera), madre.cantidad(Recurso::Oro)), (80_000, 0));
        assert_eq!((nuevo.id, nuevo.tipo, nuevo.origen), (101, TipoCaravana::Acarreo, 3));
        assert!(debe_salir(&nuevo, &r, 500_000, 0), "con el almacén local ya lleno sale al reponerse");
    }

    #[test]
    fn no_cuenta_para_los_cupos_de_la_flota_comercial() {
        use crate::caravana::{caravanas_comerciales_de, carros_en_uso};
        let v = vec![carro(), Caravana::nueva(1, 3, Punto::default())];
        assert_eq!(caravanas_comerciales_de(&v, 3), 1);
        assert_eq!(carros_en_uso(&v, 3), 0);
    }

    #[test]
    fn la_escolta_del_acarreo_se_cede_con_el_cupo_de_la_madre() {
        use crate::caravana::Escuadra;
        let r = flota();
        let mut c = carro();
        let cupo = crate::flota::cupo_escolta_de_acarreo(&r, None);
        c.asignar_escolta(vec![Escuadra { id: 1, heroe: 1, liderazgo: 60 }], cupo).unwrap();
        assert_eq!(c.asignar_escolta(vec![Escuadra { id: 2, heroe: 1, liderazgo: 50 }], cupo), Err(ErrorCaravana::CupoDeEscolta), "100 sin Mercado");
        assert!(c.asignar_escolta(vec![Escuadra { id: 2, heroe: 1, liderazgo: 50 }], crate::flota::cupo_escolta_de_acarreo(&r, Some(2))).is_ok());
    }
}

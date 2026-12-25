use crate::caravana::{Caravana, EstadoCaravana, Escuadra, TipoCaravana};
use crate::encargo::Punta;
use crate::tipos::{AsentamientoId, CaravanaId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motivo {
    Ruina,
    Conquista,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accion {
    Pierde,
    Vuelve,
    Regresa,
    Destruye,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccionCaravana {
    pub caravana: CaravanaId,
    pub accion: Accion,
    pub escolta: Vec<Escuadra>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CierrePlaza {
    pub caravanas: Vec<AccionCaravana>,
    pub flota_traspasada: Vec<CaravanaId>,
}

pub fn cerrar_dependientes(
    motivo: Motivo,
    plaza: AsentamientoId,
    caravanas: &[Caravana],
    origen_existe: &dyn Fn(AsentamientoId) -> bool,
    hay_camino_a_origen: &dyn Fn(&Caravana) -> bool,
) -> CierrePlaza {
    let mut cierre = CierrePlaza::default();
    for c in caravanas.iter().filter(|c| c.tipo != TipoCaravana::Construccion) {
        let mut accion = |accion| cierre.caravanas.push(AccionCaravana { caravana: c.id, accion, escolta: c.escolta.clone() });
        if c.estado == EstadoCaravana::Adjunta {
            if c.origen == plaza && motivo == Motivo::Ruina {
                accion(Accion::Pierde);
            }
            continue;
        }
        if c.origen == plaza {
            match motivo {
                Motivo::Ruina => accion(Accion::Pierde),
                Motivo::Conquista => cierre.flota_traspasada.push(c.id),
            }
            continue;
        }
        match (c.estado, c.destino) {
            (EstadoCaravana::Preparando, Some(d)) if d == plaza => accion(Accion::Vuelve),
            (EstadoCaravana::EnTransito, Some(d)) if d == plaza => {
                accion(if origen_existe(c.origen) && hay_camino_a_origen(c) { Accion::Regresa } else { Accion::Pierde });
            }
            (EstadoCaravana::Aparcada, _) if c.anfitriona == Some(plaza) => accion(Accion::Destruye),
            (EstadoCaravana::Esperando, _) if c.encargo.as_ref().is_some_and(|e| e.punta == Punta::Destino && e.plaza_fuera() == plaza) => accion(Accion::Destruye),
            _ => {}
        }
    }
    cierre
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::caravana::{Animal, Carro, TipoCarro};
    use crate::datos::Reglas;
    use crate::encargo::{Encargo, Modo, Parada};
    use asentamiento::Recurso;
    use base::Punto;

    fn car(id: u64, origen: u32, estado: EstadoCaravana, destino: Option<u32>) -> Caravana {
        let mut c = Caravana::nueva(id, origen, Punto::default());
        c.carros = vec![Carro { tipo: TipoCarro::Basico, animal: Some(Animal::Buey) }];
        c.estado = estado;
        c.destino = destino;
        c.contenido.insert(Recurso::Madera, 1_000);
        c
    }

    fn cerrar(motivo: Motivo, plaza: u32, cs: &[Caravana]) -> CierrePlaza {
        cerrar_dependientes(motivo, plaza, cs, &|o| o != plaza, &|_| true)
    }

    fn accion_de(c: &CierrePlaza, id: u64) -> Option<Accion> {
        c.caravanas.iter().find(|a| a.caravana == id).map(|a| a.accion)
    }

    #[test]
    fn la_ruina_pierde_las_que_salian_de_la_plaza_y_hace_volver_las_que_iban() {
        let mut escoltada = car(1, 5, EstadoCaravana::EnTransito, Some(9));
        escoltada.escolta = vec![Escuadra { id: 3, heroe: 4, liderazgo: 10 }];
        let cs = vec![
            escoltada,
            car(2, 5, EstadoCaravana::Disponible, None),
            car(3, 6, EstadoCaravana::Preparando, Some(5)),
            car(4, 6, EstadoCaravana::EnTransito, Some(5)),
            car(5, 6, EstadoCaravana::Retornando, Some(5)),
            car(6, 6, EstadoCaravana::EnTransito, Some(9)),
            car(7, 6, EstadoCaravana::Disponible, None),
        ];
        let c = cerrar(Motivo::Ruina, 5, &cs);
        assert_eq!(accion_de(&c, 1), Some(Accion::Pierde));
        assert_eq!(c.caravanas[0].escolta.len(), 1, "su escolta vuelve al campamento");
        assert_eq!(accion_de(&c, 2), Some(Accion::Pierde));
        assert_eq!(accion_de(&c, 3), Some(Accion::Vuelve));
        assert_eq!(accion_de(&c, 4), Some(Accion::Regresa));
        for id in [5, 6, 7] {
            assert_eq!(accion_de(&c, id), None, "las demás siguen como estaban ({id})");
        }
        assert!(c.flota_traspasada.is_empty());
    }

    #[test]
    fn sin_camino_de_vuelta_o_sin_origen_la_que_iba_a_la_ruina_se_pierde() {
        let cs = vec![car(1, 6, EstadoCaravana::EnTransito, Some(5)), car(2, 7, EstadoCaravana::EnTransito, Some(5))];
        let sin_camino = cerrar_dependientes(Motivo::Ruina, 5, &cs, &|_| true, &|c| c.id != 1);
        assert_eq!((accion_de(&sin_camino, 1), accion_de(&sin_camino, 2)), (Some(Accion::Pierde), Some(Accion::Regresa)));
        let sin_origen = cerrar_dependientes(Motivo::Ruina, 5, &cs, &|o| o != 7, &|_| true);
        assert_eq!((accion_de(&sin_origen, 1), accion_de(&sin_origen, 2)), (Some(Accion::Regresa), Some(Accion::Pierde)));
    }

    #[test]
    fn la_aparcada_en_la_plaza_que_cae_se_destruye_sin_captura_en_la_ruina_y_en_la_conquista() {
        let mut ap = car(1, 6, EstadoCaravana::Aparcada, None);
        ap.anfitriona = Some(5);
        let mut ap_otra = car(2, 6, EstadoCaravana::Aparcada, None);
        ap_otra.anfitriona = Some(99);
        for motivo in [Motivo::Ruina, Motivo::Conquista] {
            let c = cerrar(motivo, 5, &[ap.clone(), ap_otra.clone()]);
            assert_eq!(accion_de(&c, 1), Some(Accion::Destruye), "{motivo:?}");
            assert_eq!(accion_de(&c, 2), None, "la aparcada en otra plaza no se toca");
        }
    }

    fn con_encargo(mut c: Caravana, destino: u32, punta: Punta) -> Caravana {
        let mut e = Encargo::nuevo(Modo::Ruta, destino, None, Parada::default(), Parada::default());
        e.punta = punta;
        c.encargo = Some(e);
        c
    }

    #[test]
    fn la_esperando_en_el_destino_que_cae_se_destruye_en_la_ruina_y_en_la_conquista() {
        let cs = vec![
            con_encargo(car(1, 6, EstadoCaravana::Esperando, Some(5)), 5, Punta::Destino),
            con_encargo(car(2, 6, EstadoCaravana::Esperando, Some(5)), 5, Punta::Origen),
            con_encargo(car(3, 6, EstadoCaravana::Esperando, Some(9)), 9, Punta::Destino),
            con_encargo(car(4, 5, EstadoCaravana::Esperando, Some(9)), 9, Punta::Origen),
        ];
        let ruina = cerrar(Motivo::Ruina, 5, &cs);
        assert_eq!((accion_de(&ruina, 1), accion_de(&ruina, 2), accion_de(&ruina, 3), accion_de(&ruina, 4)), (Some(Accion::Destruye), None, None, Some(Accion::Pierde)));
        let conquista = cerrar(Motivo::Conquista, 5, &cs);
        assert_eq!((accion_de(&conquista, 1), accion_de(&conquista, 2), accion_de(&conquista, 3), accion_de(&conquista, 4)), (Some(Accion::Destruye), None, None, None));
        assert_eq!(conquista.flota_traspasada, vec![4], "la que espera en su origen pasa con la flota");
    }

    #[test]
    fn la_en_transito_con_encargo_hacia_la_plaza_que_cae_regresa() {
        let cs = vec![con_encargo(car(1, 6, EstadoCaravana::EnTransito, Some(5)), 5, Punta::Destino)];
        for motivo in [Motivo::Ruina, Motivo::Conquista] {
            assert_eq!(accion_de(&cerrar(motivo, 5, &cs), 1), Some(Accion::Regresa), "{motivo:?}");
        }
        let sin_camino = cerrar_dependientes(Motivo::Ruina, 5, &cs, &|_| true, &|_| false);
        assert_eq!(accion_de(&sin_camino, 1), Some(Accion::Pierde), "sin camino de vuelta se pierde");
    }

    #[test]
    fn las_de_fundacion_siguen_su_propio_camino_y_la_adjunta_solo_cae_con_la_ruina_de_su_origen() {
        let mut fundacion = car(1, 5, EstadoCaravana::EnTransito, Some(5));
        fundacion.tipo = TipoCaravana::Construccion;
        let adjunta = car(2, 5, EstadoCaravana::Adjunta, None);
        let ajena = car(3, 6, EstadoCaravana::Adjunta, None);
        let c = cerrar(Motivo::Ruina, 5, &[fundacion.clone(), adjunta.clone(), ajena.clone()]);
        assert_eq!(c.caravanas.iter().map(|a| (a.caravana, a.accion)).collect::<Vec<_>>(), vec![(2, Accion::Pierde)], "P7: la adjunta de la plaza arruinada se pierde con ella");
        let c = cerrar(Motivo::Conquista, 5, &[fundacion, adjunta, ajena]);
        assert!(c.caravanas.is_empty() && c.flota_traspasada.is_empty(), "en la conquista la adjunta sigue con su columna");
    }

    #[test]
    fn la_conquista_traspasa_la_flota_y_hace_regresar_a_las_que_iban() {
        let mut ap_ajena = car(5, 6, EstadoCaravana::Aparcada, None);
        ap_ajena.anfitriona = Some(5);
        let cs = vec![
            car(1, 5, EstadoCaravana::EnTransito, Some(9)),
            car(2, 5, EstadoCaravana::Disponible, None),
            car(3, 6, EstadoCaravana::Preparando, Some(5)),
            car(4, 6, EstadoCaravana::EnTransito, Some(5)),
            ap_ajena,
        ];
        let c = cerrar(Motivo::Conquista, 5, &cs);
        assert_eq!(c.flota_traspasada, vec![1, 2], "la flota de la plaza no se pierde: pasa al conquistador");
        assert_eq!(accion_de(&c, 1), None);
        assert_eq!(accion_de(&c, 3), Some(Accion::Vuelve));
        assert_eq!(accion_de(&c, 4), Some(Accion::Regresa), "regresan con su carga");
        assert_eq!(accion_de(&c, 5), Some(Accion::Destruye), "la aparcada en la plaza conquistada se destruye (Doc 3.13.7)");
    }

    #[test]
    fn aplicar_las_acciones_deja_a_las_caravanas_en_estados_validos() {
        use crate::viaje::plan_uniforme;
        let r = Reglas::cargar();
        let mut alm = asentamiento::Almacen::nuevo(1_000_000);
        let mut prep = car(3, 6, EstadoCaravana::Preparando, Some(5));
        prep.cancelar(&mut alm).unwrap();
        assert_eq!((prep.estado, alm.cantidad(Recurso::Madera)), (EstadoCaravana::Disponible, 1_000));
        let mut camino = car(4, 6, EstadoCaravana::EnTransito, Some(5));
        let plan = plan_uniforme(&[Punto::new(0, 0), Punto::new(10_000, 0)], 0, r.flota.buey.velocidad, 2).unwrap();
        camino.regresar_a_origen(5, plan).unwrap();
        assert_eq!((camino.estado, camino.destino), (EstadoCaravana::Retornando, Some(5)));
        assert_eq!(camino.contenido[&Recurso::Madera], 1_000, "con su carga");
        assert!(car(1, 6, EstadoCaravana::Disponible, None).regresar_a_origen(5, Default::default()).is_err());
    }
}

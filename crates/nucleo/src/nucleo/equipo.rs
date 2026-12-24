use super::*;
use militar::heroe::Residencia;
use militar::presencia::Ubicacion;
use objetos::equipo::ErrorEquipo;
use objetos::inventario::ErrorInventario;

pub(super) fn rechazo_de_inventario(e: ErrorInventario, lleno: &'static str) -> (&'static str, &'static str) {
    use rechazos::*;
    match e {
        ErrorInventario::Cantidad => (INVENTARIO_CANTIDAD_INVALIDA, "la cantidad es 0 o la pila pasaría del máximo"),
        ErrorInventario::Desconocido => (OBJETO_DESCONOCIDO, "la pieza no está en el catálogo"),
        ErrorInventario::NoCabe => (lleno, "no cabe: no cambia nada"),
        ErrorInventario::SinCasilla => (INVENTARIO_CASILLA_VACIA, "esa casilla está vacía"),
        ErrorInventario::PocaCantidad => (INVENTARIO_POCA_CANTIDAD, "la casilla tiene menos de lo que pides"),
    }
}

pub(super) fn rechazo_de_equipo(e: ErrorEquipo) -> (&'static str, &'static str) {
    use rechazos::*;
    match e {
        ErrorEquipo::Inventario(e) => rechazo_de_inventario(e, MOCHILA_LLENA),
        ErrorEquipo::ClaseDesconocida => (HEROE_CLASE_DESCONOCIDA, "esa clase no existe"),
        ErrorEquipo::Desconocido => (OBJETO_DESCONOCIDO, "la pieza no está en el catálogo"),
        ErrorEquipo::NoEquipable => (EQUIPO_NO_EQUIPABLE, "un material o un consumible no se equipa"),
        ErrorEquipo::Incompatible => (EQUIPO_INCOMPATIBLE, "la clase de tu arma no admite el peso de esa armadura"),
        ErrorEquipo::ArmaFija => (EQUIPO_ARMA_FIJA, "el arma no se quita: se cambia por otra"),
        ErrorEquipo::HuecoVacio => (EQUIPO_HUECO_VACIO, "no llevas nada en ese hueco"),
    }
}

impl Nucleo {
    pub(super) fn ejecutar_equipo(&mut self, t: Instante, p: &Peticion) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let rechazo = |(c, m): (&'static str, &'static str)| Respuesta::rechazo(c, m, v);
        let mr = self.estado.reglas.economia.militar.clone();
        match &p.comando {
            Comando::EquiparObjeto { heroe, casilla } => {
                self.exigir_lugar_de_equipar(p, *heroe)?;
                let h = self.heroe_mut(*heroe);
                let clase = h.heroe.clase(&mr).to_owned();
                h.heroe.equipo.equipar(&mut h.heroe.mochila, &mr.objetos, *casilla).map_err(|e| rechazo(rechazo_de_equipo(e)))?;
                if let Some(f) = h.faccion.filter(|_| h.heroe.clase(&mr) != clase) {
                    self.tr.tocar(Clase::Faccion, u64::from(f));
                }
                self.tocar_tablon_de(*heroe);
                self.emitir_propio(t, "heroe.equipo_cambiado", vec![], vec![("heroe", *heroe as i64)]);
            }
            Comando::DesequiparObjeto { heroe, hueco } => {
                self.exigir_lugar_de_equipar(p, *heroe)?;
                let h = &mut self.heroe_mut(*heroe).heroe;
                h.equipo.quitar(&mut h.mochila, &mr.objetos, *hueco).map_err(|e| rechazo(rechazo_de_equipo(e)))?;
                self.tocar_tablon_de(*heroe);
                self.emitir_propio(t, "heroe.equipo_cambiado", vec![], vec![("heroe", *heroe as i64)]);
            }
            Comando::GuardarObjeto { heroe, casilla, cantidad } => {
                self.exigir_dentro_de_su_residencia(p, *heroe)?;
                let h = &mut self.heroe_mut(*heroe).heroe;
                h.mochila.pasar(&mut h.almacen_objetos, &mr.objetos, *casilla, *cantidad).map_err(|e| rechazo(rechazo_de_inventario(e, rechazos::ALMACEN_OBJETOS_LLENO)))?;
            }
            Comando::SacarObjeto { heroe, casilla, cantidad } => {
                self.exigir_dentro_de_su_residencia(p, *heroe)?;
                let h = &mut self.heroe_mut(*heroe).heroe;
                h.almacen_objetos.pasar(&mut h.mochila, &mr.objetos, *casilla, *cantidad).map_err(|e| rechazo(rechazo_de_inventario(e, rechazos::MOCHILA_LLENA)))?;
            }
            _ => unreachable!("solo se llama con las órdenes del equipo, la mochila y el almacén de objetos"),
        }
        Ok(())
    }

    pub(super) fn exigir_lugar_de_equipar(&self, p: &Peticion, heroe: u64) -> Result<(), Respuesta> {
        self.autorizar_heroe(p, heroe, false)?;
        self.lugar_de_equipar(heroe)
    }

    pub(in crate::nucleo) fn lugar_de_equipar(&self, heroe: u64) -> Result<(), Respuesta> {
        let (v, h) = (self.estado.version, &self.heroe(heroe).expect("existe").heroe);
        match h.presencia.ubicacion {
            Ubicacion::Asentamiento(_) | Ubicacion::Pueblo(_) | Ubicacion::Mercenarios(_) => {}
            Ubicacion::Columna(_) | Ubicacion::Avanzada(_) | Ubicacion::Cerco(_) | Ubicacion::Caravana(_) | Ubicacion::Desconectado(_) => {
                return Err(Respuesta::rechazo(rechazos::EQUIPO_FUERA_DE_LUGAR, "el equipo se cambia dentro de una plaza, un pueblo o un campamento", v));
            }
        }
        if h.escuadras.iter().any(|e| e.reserva_batalla.is_some()) {
            return Err(Respuesta::rechazo(rechazos::EQUIPO_EN_BATALLA, "tienes una escuadra reservada para una batalla", v));
        }
        Ok(())
    }

    fn exigir_dentro_de_su_residencia(&self, p: &Peticion, heroe: u64) -> Result<(), Respuesta> {
        self.autorizar_heroe(p, heroe, false)?;
        let (v, h) = (self.estado.version, &self.heroe(heroe).expect("existe").heroe);
        let dentro = match h.residencia {
            Some(Residencia::Asentamiento(a)) => h.presencia.ubicacion == Ubicacion::Asentamiento(a),
            Some(Residencia::Campamento(c)) => h.presencia.ubicacion == Ubicacion::Mercenarios(c),
            None => return Err(Respuesta::rechazo(rechazos::HEROE_SIN_RESIDENCIA, "sin residencia no hay almacén de objetos", v)),
        };
        if !dentro {
            return Err(Respuesta::rechazo(rechazos::ALMACEN_OBJETOS_FUERA_DE_TU_RESIDENCIA, "el almacén de objetos está en tu residencia: hay que estar dentro", v));
        }
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::estado_militar::HeroeNucleo;
    use crate::{Ajustes, Arranque, Reglas, Resultado};
    use contrato::v1::GrafoNavegacion;
    use militar::escuadra::Escuadra;
    use militar::heroe::{Controlador, Heroe};
    use objetos::datos::Hueco;
    use objetos::{Inventario, Pieza};
    use rutas::Rutas;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;

    const HEROE: u64 = 7;

    fn nucleo(piezas: &[&str]) -> Nucleo {
        let reglas = Reglas::default();
        let rutas = Arc::new(Rutas::desde_grafo(&GrafoNavegacion::default()));
        let mut n = Nucleo::nuevo(Arranque { reglas: reglas.clone(), ajustes: Ajustes::default(), semilla: 1, inicio: 0, rutas, mundo_hash: "h".into(), mundo: None });
        let mr = &reglas.economia.militar;
        let mut h = Heroe::nuevo(mr, HEROE, Controlador::Humano, 0, 1, "espada_escudo_mediano").expect("una clase del catálogo");
        for p in piezas {
            h.mochila.meter(&mr.objetos, Pieza::del_catalogo(p), 1).unwrap();
        }
        n.estado.militar.insertar(HeroeNucleo::nuevo(h, "ana", None));
        n
    }

    fn heroe(n: &mut Nucleo) -> &mut Heroe {
        &mut n.estado.militar.heroes.get_mut(&HEROE).unwrap().heroe
    }

    fn orden(n: &mut Nucleo, c: Comando) -> Result<(), &'static str> {
        static ID: AtomicU64 = AtomicU64::new(0);
        let r = n.aplicar_en(0, Peticion::nueva("ana", &format!("o{}", ID.fetch_add(1, Ordering::Relaxed)), c));
        match r.resultado {
            Resultado::Aceptada => Ok(()),
            Resultado::Rechazada { codigo, .. } => Err(codigo),
            otro => panic!("{otro:?}"),
        }
    }

    fn equipar(casilla: u32) -> Comando {
        Comando::EquiparObjeto { heroe: HEROE, casilla }
    }

    fn quitar(hueco: Hueco) -> Comando {
        Comando::DesequiparObjeto { heroe: HEROE, hueco }
    }

    #[test]
    fn equipar_y_quitar_siguen_las_reglas_de_la_clase_del_arma() {
        let mut n = nucleo(&["dagas_cobre", "casco_pesada_cobre", "torso_ligera_cobre", "crisol"]);
        let mr = n.estado.reglas.economia.militar.clone();
        assert_eq!(orden(&mut n, quitar(Hueco::Arma)), Err(rechazos::EQUIPO_ARMA_FIJA));
        assert_eq!(orden(&mut n, quitar(Hueco::Casco)), Err(rechazos::EQUIPO_HUECO_VACIO));
        assert_eq!(orden(&mut n, equipar(2)), Err(rechazos::EQUIPO_INCOMPATIBLE), "la espada no admite la ligera");
        assert_eq!(orden(&mut n, equipar(3)), Err(rechazos::EQUIPO_NO_EQUIPABLE));
        assert_eq!(orden(&mut n, equipar(9)), Err(rechazos::INVENTARIO_CASILLA_VACIA));
        assert_eq!(orden(&mut n, equipar(1)), Ok(()), "la pesada, sí");
        assert_eq!(heroe(&mut n).equipo.casco, Some(Pieza::del_catalogo("casco_pesada_cobre")));
        assert_eq!(orden(&mut n, equipar(0)), Ok(()));
        let h = heroe(&mut n);
        assert_eq!((h.clase(&mr), h.equipo.casco.is_none(), h.equipo.torso.is_none(), h.equipo.montura.is_some()), ("dagas", true, true, true));
        assert_eq!(h.mochila.casillas.len(), 3 + 5, "el torso ligero y el crisol, más la espada, el casco y tres piezas medias (la cuarta ocupa la casilla 1)");
        assert_eq!(h.atributos(&mr), mr.objetos.clases["dagas"].atributos_base, "los atributos, los de la base nueva");
        assert_eq!(orden(&mut n, equipar(2)), Ok(()), "ahora la ligera, sí");
        assert_eq!(n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == "heroe.equipo_cambiado").count(), 3, "un hecho por cada orden aceptada");
        heroe(&mut n).mochila = Inventario::vacio(0);
        assert_eq!(orden(&mut n, quitar(Hueco::Montura)), Err(rechazos::MOCHILA_LLENA));
        assert!(heroe(&mut n).equipo.montura.is_some());
    }

    #[test]
    fn cambiar_a_un_arma_de_otra_clase_llega_a_su_faccion_y_a_su_grupo() {
        let mut n = nucleo(&["dagas_cobre", "casco_ligera_cobre"]);
        let r = n.aplicar_en(0, Peticion::nueva("admin", "f", Comando::FijarFaccionDeHeroe { heroe: HEROE, faccion: Some(1) }).de_admin());
        assert!(r.aceptada(), "{r:?}");
        n.estado.grupos.grupos.insert(3, crate::grupos::Grupo { id: 3, jefe: HEROE, miembros: vec![HEROE] });
        let clases = |n: &Nucleo| {
            use crate::proyeccion::propios::{faccion, proyectar, Espectador};
            let Some(contrato::v1::entidad::Cuerpo::Grupo(g)) = proyectar(n, Espectador::Heroe(Some(HEROE)), Clase::Grupo, 3).existen.into_iter().next().map(|x| x.2) else { panic!("sin grupo") };
            [faccion(n, 1).miembros[0].clase.clone(), g.miembros[0].clase.clone()]
        };
        assert_eq!(clases(&n), ["espada_escudo_mediano"; 2]);
        assert_eq!(orden(&mut n, equipar(0)), Ok(()));
        assert_eq!(clases(&n), ["dagas"; 2]);
        let v = n.estado.version;
        assert_eq!((n.version_de(Clase::Faccion, 1), n.version_de(Clase::Grupo, 3)), (v, v));
        assert_eq!(orden(&mut n, equipar(1)), Ok(()));
        assert_eq!(n.version_de(Clase::Faccion, 1), v, "un casco no cambia la clase");
    }

    #[test]
    fn se_equipa_dentro_de_una_plaza_un_pueblo_o_un_campamento_y_sin_escuadras_reservadas() {
        let mut n = nucleo(&[]);
        for (ubicacion, codigo) in [
            (Ubicacion::Columna(3), Some(rechazos::EQUIPO_FUERA_DE_LUGAR)),
            (Ubicacion::Avanzada(4), Some(rechazos::EQUIPO_FUERA_DE_LUGAR)),
            (Ubicacion::Asentamiento(5), None),
            (Ubicacion::Pueblo(6), None),
            (Ubicacion::Mercenarios(0), None),
        ] {
            heroe(&mut n).presencia.ubicacion = ubicacion;
            assert_eq!(orden(&mut n, quitar(Hueco::Montura)).err(), codigo, "quitar en {ubicacion:?}");
            if codigo.is_none() {
                assert_eq!(orden(&mut n, equipar(0)), Ok(()), "y ponérsela otra vez en {ubicacion:?}");
            }
        }
        let mr = n.estado.reglas.economia.militar.clone();
        let mut e = Escuadra::nueva(&mr, 20, HEROE, militar::catalogo::Tropa::MiliciaLanceros, 10, None, 0);
        e.reserva_batalla = Some(1);
        heroe(&mut n).escuadras.push(e);
        assert_eq!(orden(&mut n, quitar(Hueco::Montura)), Err(rechazos::EQUIPO_EN_BATALLA));
    }

    #[test]
    fn guardar_y_sacar_solo_dentro_de_su_residencia() {
        let mut n = nucleo(&["crisol", "dagas_cobre"]);
        let mr = n.estado.reglas.economia.militar.clone();
        heroe(&mut n).mochila.meter(&mr.objetos, Pieza::del_catalogo("crisol"), 4).unwrap();
        let guardar = |casilla, cantidad| Comando::GuardarObjeto { heroe: HEROE, casilla, cantidad };
        let sacar = |casilla, cantidad| Comando::SacarObjeto { heroe: HEROE, casilla, cantidad };
        assert_eq!(orden(&mut n, guardar(0, 3)), Ok(()), "dentro del campamento donde reside");
        assert_eq!(orden(&mut n, guardar(1, 1)), Ok(()));
        let h = heroe(&mut n);
        assert_eq!((h.mochila.casillas[&0].cantidad, h.mochila.casillas.len(), h.almacen_objetos.casillas[&0].cantidad, h.almacen_objetos.casillas[&1].pieza.objeto.as_str()), (2, 1, 3, "dagas_cobre"));
        assert_eq!(orden(&mut n, sacar(0, 4)), Err(rechazos::INVENTARIO_POCA_CANTIDAD));
        assert_eq!(orden(&mut n, sacar(0, 0)), Err(rechazos::INVENTARIO_CANTIDAD_INVALIDA));
        assert_eq!(orden(&mut n, sacar(5, 1)), Err(rechazos::INVENTARIO_CASILLA_VACIA));
        assert_eq!(orden(&mut n, sacar(1, 1)), Ok(()));
        assert_eq!(heroe(&mut n).mochila.casillas[&1].pieza.objeto, "dagas_cobre", "vuelve a la casilla libre más baja");
        heroe(&mut n).almacen_objetos = Inventario::vacio(1);
        heroe(&mut n).almacen_objetos.meter(&mr.objetos, Pieza::del_catalogo("plano_2"), 1).unwrap();
        assert_eq!(orden(&mut n, guardar(1, 1)), Err(rechazos::ALMACEN_OBJETOS_LLENO));
        heroe(&mut n).mochila = Inventario::vacio(0);
        assert_eq!(orden(&mut n, sacar(0, 1)), Err(rechazos::MOCHILA_LLENA));
        heroe(&mut n).presencia.ubicacion = Ubicacion::Asentamiento(5);
        assert_eq!(orden(&mut n, sacar(0, 1)), Err(rechazos::ALMACEN_OBJETOS_FUERA_DE_TU_RESIDENCIA), "en una plaza donde no reside");
        heroe(&mut n).residencia = Some(Residencia::Asentamiento(5));
        heroe(&mut n).mochila = Inventario::vacio(72);
        assert_eq!(orden(&mut n, sacar(0, 1)), Ok(()), "ya reside en ella");
        heroe(&mut n).residencia = None;
        assert_eq!(orden(&mut n, guardar(0, 1)), Err(rechazos::HEROE_SIN_RESIDENCIA));
    }
}

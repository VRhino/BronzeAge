use super::*;
use crate::estado::Dato;
use objetos::{entregar, Destino, Pieza};

#[derive(Clone, Copy)]
pub(super) enum Fuente {
    Unity { gana: bool },
    Bandidos(u8),
    Encargo,
    Alijo,
}

impl Fuente {
    fn origen(self) -> &'static str {
        match self {
            Fuente::Unity { .. } => "unity",
            Fuente::Bandidos(_) => "bandidos",
            Fuente::Encargo => "encargo",
            Fuente::Alijo => "alijo",
        }
    }
}

impl Nucleo {
    pub(super) fn botin_de_objetos(&mut self, t: Instante, heroe: u64, fuente: Fuente) {
        let mr = self.estado.reglas.economia.militar.clone();
        let b = &mr.objetos.botin;
        let (tabla, gana) = match fuente {
            Fuente::Unity { gana } => (Some(&b.unity), gana),
            Fuente::Bandidos(nivel) => (b.bandidos.get(&nivel), false),
            Fuente::Encargo => (Some(&b.primer_encargo), false),
            Fuente::Alijo => (Some(&b.alijo), false),
        };
        let Some((tabla, h)) = tabla.zip(self.heroe(heroe)) else { return };
        let clase = h.heroe.clase(&mr);
        let mut sale = tabla.tirar(gana, &mut self.estado.rng);
        if let Fuente::Bandidos(nivel) = fuente {
            sale.extend(mr.objetos.pieza_de_bandidos(nivel, clase, &mut self.estado.rng).map(|p| (p, 1)));
        }
        self.entregar_objetos(t, heroe, fuente.origen(), sale);
    }

    pub(super) fn entregar_objetos(&mut self, t: Instante, heroe: u64, origen: &'static str, objetos: Vec<(String, u32)>) {
        if objetos.is_empty() || self.heroe(heroe).is_none() || self.es_mercenario(heroe) {
            return;
        }
        let mr = self.estado.reglas.economia.militar.clone();
        let h = &mut self.heroe_mut(heroe).heroe;
        let (mut mochila, mut almacen, mut perdido) = (Vec::new(), Vec::new(), Vec::new());
        for (objeto, cantidad) in objetos {
            let destino = entregar(&mut h.mochila, &mut h.almacen_objetos, &mr.objetos, Pieza::del_catalogo(&objeto), cantidad).unwrap_or(Destino::Perdido);
            let lista = match destino {
                Destino::Mochila => &mut mochila,
                Destino::Almacen => &mut almacen,
                Destino::Perdido => &mut perdido,
            };
            lista.push(Dato::Lista(vec![Dato::Texto(objeto), Dato::Numero(i64::from(cantidad))]));
        }
        let valores = vec![("origen", Dato::Texto(origen.into())), ("mochila", Dato::Lista(mochila)), ("almacen", Dato::Lista(almacen)), ("perdido", Dato::Lista(perdido))];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![heroe], valores, ..EventoNucleo::nuevo("heroe.botin", t, vec![("heroe", heroe as i64)]) });
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::estado_militar::HeroeNucleo;
    use crate::{Ajustes, Arranque, Reglas};
    use base::Rng;
    use contrato::v1::GrafoNavegacion;
    use militar::heroe::{Controlador, Heroe};
    use objetos::Inventario;
    use rutas::Rutas;
    use std::sync::Arc;

    const HEROE: u64 = 7;

    fn nucleo() -> Nucleo {
        let reglas = Reglas::default();
        let rutas = Arc::new(Rutas::desde_grafo(&GrafoNavegacion::default()));
        let mut n = Nucleo::nuevo(Arranque { reglas: reglas.clone(), ajustes: Ajustes::default(), semilla: 1, inicio: 0, rutas, mundo_hash: "h".into(), mundo: None });
        let h = Heroe::nuevo(&reglas.economia.militar, HEROE, Controlador::Humano, 0, 1, "espada_escudo_mediano").expect("una clase del catálogo");
        n.estado.militar.insertar(HeroeNucleo::nuevo(h, "ana", None));
        n
    }

    fn heroe(n: &mut Nucleo) -> &mut Heroe {
        &mut n.estado.militar.heroes.get_mut(&HEROE).unwrap().heroe
    }

    type Hecho = (String, Vec<(String, i64)>, Vec<(String, i64)>, Vec<(String, i64)>);

    fn botines(n: &Nucleo) -> Vec<Hecho> {
        let lista = |d: &Dato| match d {
            Dato::Lista(l) => l
                .iter()
                .map(|x| match x {
                    Dato::Lista(par) => match par.as_slice() {
                        [Dato::Texto(o), Dato::Numero(c)] => (o.clone(), *c),
                        otro => panic!("{otro:?}"),
                    },
                    otro => panic!("{otro:?}"),
                })
                .collect(),
            otro => panic!("{otro:?}"),
        };
        n.tr.eventos
            .iter()
            .filter(|e| e.codigo == "heroe.botin")
            .map(|e| {
                assert_eq!((e.dato("heroe"), e.heroes.as_slice()), (Some(HEROE as i64), &[HEROE][..]), "lo oye solo el héroe");
                let v = |k: &str| &e.valores.iter().find(|(c, _)| *c == k).unwrap().1;
                let Dato::Texto(origen) = v("origen") else { panic!() };
                (origen.clone(), lista(v("mochila")), lista(v("almacen")), lista(v("perdido")))
            })
            .collect()
    }

    #[test]
    fn cada_fuente_tira_su_tabla_con_el_rng_del_estado_y_lo_da_a_la_mochila() {
        let mut n = nucleo();
        let b = n.estado.reglas.economia.militar.objetos.botin.clone();
        let fuentes = [
            (Fuente::Unity { gana: true }, Some(&b.unity), "unity"),
            (Fuente::Bandidos(3), Some(&b.bandidos[&3]), "bandidos"),
            (Fuente::Encargo, Some(&b.primer_encargo), "encargo"),
            (Fuente::Alijo, Some(&b.alijo), "alijo"),
            (Fuente::Bandidos(9), None, "bandidos"),
        ];
        let mut esperado = Vec::new();
        for (fuente, tabla, origen) in fuentes {
            let mut rng = Rng::nuevo(n.estado.rng.estado());
            let sale = tabla.map(|t| {
                let mut sale = t.tirar(matches!(fuente, Fuente::Unity { gana: true }), &mut rng);
                if let Fuente::Bandidos(nivel) = fuente {
                    let objetos = &n.estado.reglas.economia.militar.objetos;
                    sale.extend(objetos.pieza_de_bandidos(nivel, "espada_escudo_mediano", &mut rng).map(|p| (p, 1)));
                }
                sale
            });
            if let Some(sale) = sale.filter(|s| !s.is_empty()) {
                esperado.push((origen.to_owned(), sale.into_iter().map(|(o, c)| (o, i64::from(c))).collect(), vec![], vec![]));
            }
            n.botin_de_objetos(0, HEROE, fuente);
            assert_eq!(n.estado.rng.estado(), rng.estado(), "{origen}: una tirada por entrada de su tabla; sin tabla, ninguna");
        }
        assert_eq!(botines(&n), esperado);
        let piezas: u32 = heroe(&mut n).mochila.casillas.values().map(|c| c.cantidad).sum();
        assert_eq!(i64::from(piezas), esperado.iter().flat_map(|h| &h.1).map(|(_, c)| c).sum::<i64>(), "todo en la mochila");
        let antes = n.estado.rng.estado();
        n.botin_de_objetos(0, 99, Fuente::Alijo);
        assert_eq!(n.estado.rng.estado(), antes);
    }

    #[test]
    fn en_unity_lo_de_solo_si_gana_solo_va_al_que_gana() {
        let mut n = nucleo();
        for _ in 0..50 {
            n.botin_de_objetos(0, HEROE, Fuente::Unity { gana: false });
        }
        let crisoles = |n: &mut Nucleo| heroe(n).mochila.casillas.values().filter(|c| c.pieza.objeto == "crisol").map(|c| c.cantidad).sum::<u32>();
        assert_eq!(crisoles(&mut n), 50, "un crisol por batalla perdida");
        assert!(!heroe(&mut n).mochila.casillas.values().any(|c| c.pieza.objeto.starts_with("medalla") || c.pieza.objeto == "cofre_monturas"), "ni medallas ni cofre");
        n.botin_de_objetos(0, HEROE, Fuente::Unity { gana: true });
        assert_eq!(crisoles(&mut n), 52, "dos si gana");
    }

    #[test]
    fn lo_que_no_cabe_en_la_mochila_va_al_almacen_de_objetos_y_si_tampoco_se_pierde() {
        let mut n = nucleo();
        let tabla = n.estado.reglas.economia.militar.objetos.botin.alijo.clone();
        while tabla.tirar(false, &mut Rng::nuevo(n.estado.rng.estado())).iter().filter(|(o, _)| o.starts_with("plano_")).count() != 1 {
            n.estado.rng.siguiente();
        }
        let cat = n.estado.reglas.economia.militar.objetos.clone();
        let h = heroe(&mut n);
        (h.mochila, h.almacen_objetos) = (Inventario::vacio(1), Inventario::vacio(1));
        h.mochila.meter(&cat, Pieza::del_catalogo("crisol"), 1).unwrap();
        n.botin_de_objetos(0, HEROE, Fuente::Alijo);
        let [(origen, mochila, almacen, perdido)] = botines(&n).try_into().unwrap();
        assert_eq!((origen.as_str(), mochila), ("alijo", vec![("crisol".into(), 3)]), "a su pila, aunque la mochila esté llena");
        assert_eq!((almacen.len(), perdido.len()), (1, 1), "el plano, al almacén; la medalla ya no cabe en ninguno");
        assert!(almacen[0].0.starts_with("plano_") && perdido[0] == ("medalla_tropa_grande".into(), 1));
        let h = heroe(&mut n);
        assert_eq!((h.mochila.casillas[&0].cantidad, h.almacen_objetos.casillas[&0].pieza.objeto.clone()), (4, almacen[0].0.clone()));
    }
}

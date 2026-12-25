use super::*;
use comercio::caravana::Caravana;
use militar::escuadra::Contenedor;
use militar::heroe::Residencia;
use militar::presencia::Ubicacion;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Estancia {
    dentro: Option<u64>,
    en_campamento: Option<u32>,
    reside: Option<u64>,
    guarnicion: Vec<(u64, i64)>,
    guarnece: Vec<u64>,
    campamentos: Vec<u32>,
}

fn estancia(h: &HeroeNucleo) -> Estancia {
    let reside = match h.heroe.residencia {
        Some(Residencia::Asentamiento(a)) => Some(u64::from(a)),
        _ => None,
    };
    let de_guarnicion = |s: &&militar::escuadra::Escuadra| s.con_soldados() && (reside.is_some() && s.contenedor == Contenedor::Campamento && s.en_guarnicion || matches!(s.contenedor, Contenedor::Plaza(_)));
    let guarnicion = h.heroe.escuadras.iter().filter(de_guarnicion).map(|s| (s.id, s.cantidad)).collect();
    let mut guarnece: Vec<u64> = h.heroe.escuadras.iter().filter_map(|s| if let Contenedor::Plaza(x) = s.contenedor { Some(x) } else { None }).collect();
    guarnece.sort_unstable();
    guarnece.dedup();
    let en_campamento = if let Ubicacion::Mercenarios(c) = h.heroe.presencia.ubicacion { Some(c) } else { None };
    let mut campamentos: Vec<u32> = en_campamento.into_iter().collect();
    campamentos.extend(if let Some(Residencia::Campamento(c)) = h.heroe.residencia { Some(c) } else { None });
    campamentos.sort_unstable();
    campamentos.dedup();
    Estancia { dentro: if let Ubicacion::Asentamiento(a) = h.heroe.presencia.ubicacion { Some(u64::from(a)) } else { None }, en_campamento, reside, guarnicion, guarnece, campamentos }
}

fn sitio(c: &Caravana) -> (u64, Option<u64>) {
    (u64::from(c.origen), c.anfitriona.filter(|_| c.estado == EstadoCaravana::Aparcada).map(u64::from))
}

#[derive(Clone)]
pub(super) struct Interiores {
    heroes: BTreeMap<u64, Estancia>,
    caravanas: BTreeMap<u64, (u64, Option<u64>)>,
}

impl Interiores {
    pub(super) fn de(e: &Estado) -> Self {
        Interiores { heroes: e.militar.heroes.iter().map(|(&id, h)| (id, estancia(h))).collect(), caravanas: e.comercio.flota.iter().map(|c| (c.id, sitio(c))).collect() }
    }
}

impl Nucleo {
    pub(super) fn seguir_interiores(&mut self) {
        self.interiores = Some(Interiores::de(&self.estado));
    }

    pub(super) fn marcar_interiores(&mut self) {
        let Nucleo { estado, interiores, tr, .. } = self;
        let Some(vistos) = interiores else { return };
        let plazas = |a: &Estancia| [a.dentro, a.reside].into_iter().flatten().chain(a.guarnece.iter().copied()).collect::<Vec<_>>();
        let mut heroes: Vec<u64> = tr.tocados.de(Clase::Heroe).to_vec();
        for s in tr.tocados.de(Clase::Escuadra) {
            heroes.extend(estado.militar.heroes.values().find(|h| h.heroe.escuadra(*s).is_some()).map(|h| h.heroe.id));
        }
        for h in heroes {
            let ahora = estado.militar.heroes.get(&h).map(estancia);
            let antes = match &ahora {
                Some(a) => vistos.heroes.insert(h, a.clone()),
                None => vistos.heroes.remove(&h),
            };
            if antes != ahora {
                tr.tocar_todos(Clase::Interior, antes.iter().chain(&ahora).flat_map(plazas));
                tr.tocar_todos(Clase::Campamento, antes.iter().chain(&ahora).flat_map(|a| a.campamentos.iter().map(|&c| u64::from(c))));
            }
        }
        for c in tr.tocados.de(Clase::Caravana).to_vec() {
            let ahora = estado.comercio.caravana(c).map(sitio);
            let antes = match ahora {
                Some(a) => vistos.caravanas.insert(c, a),
                None => vistos.caravanas.remove(&c),
            };
            if antes != ahora {
                tr.tocar_todos(Clase::Interior, antes.iter().chain(&ahora).flat_map(|&(origen, aparcada)| [Some(origen), aparcada]).flatten());
            }
        }
    }
}

#[cfg(test)]
mod pruebas_campamento {
    use super::*;
    use crate::proyeccion::interior::CampamentosRepartidos;
    use crate::proyeccion::propios::Espectador;

    #[test]
    fn el_campamento_se_comparte_entre_quienes_no_tienen_tutorial_pendiente() {
        use crate::misiones::{DeDueno, Dueno};
        let rutas = Arc::new(rutas::Rutas::desde_grafo(&contrato::v1::GrafoNavegacion::default()));
        let mut n = Nucleo::nuevo(crate::Arranque { reglas: crate::Reglas::default(), ajustes: crate::Ajustes::default(), semilla: 1, inicio: 0, rutas, mundo_hash: "h".into(), mundo: None });
        let mr = n.estado.reglas.economia.militar.clone();
        for id in [7, 8, 9] {
            let heroe = militar::heroe::Heroe::nuevo(&mr, id, militar::heroe::Controlador::Humano, 0, id, "dagas").expect("una clase del catálogo");
            n.estado.militar.insertar(crate::estado_militar::HeroeNucleo::nuevo(heroe, "ana", Some(1)));
        }
        let todas = 0..n.estado.misiones.catalogo.misiones.len() as u16;
        for id in [8, 9] {
            n.estado.misiones.duenos.insert(Dueno::Heroe(id), DeDueno { reclamadas: todas.clone().collect(), ..Default::default() });
        }
        let mut r = CampamentosRepartidos::default();
        let [nuevo, a, b] = [7, 8, 9].map(|h| r.suyo(&n, 0, Espectador::Heroe(Some(h))));
        assert!(Arc::ptr_eq(&a, &b), "misma Facción y sin tutorial: la misma copia");
        assert!(a.encargos.is_empty() && !nuevo.encargos.is_empty());
    }
}

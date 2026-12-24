use super::zonas::Geografia;
use super::Nucleo;
use crate::estado::{Clase, EventoNucleo, ReglasTerritorio};
use base::{Instante, Mil, Punto};
use std::collections::BTreeSet;
use std::sync::{Arc, LazyLock};
use territorio::{Friccion, Pieza, Plaza, ReglasTierra, Tierra};

const LADO_SIN_MUNDO: Mil = 8_000_000;
static LLANA: LazyLock<Arc<Friccion>> = LazyLock::new(|| Arc::new(Friccion::llana(LADO_SIN_MUNDO, LADO_SIN_MUNDO)));
pub(super) const SUPUESTA: u64 = u64::MAX;
const HOLGURA_DE_EMPATES: Mil = 1_000;

pub(super) fn reglas_de(r: &ReglasTerritorio) -> ReglasTierra {
    ReglasTierra {
        exponente_coste: r.exponente_coste,
        bosque: Mil::from(r.friccion_bosque_centesimas) * 10,
        rio: Mil::from(r.friccion_rio_centesimas) * 10,
        nucleo: r.nucleo_ciudad,
        sitio: r.sitio,
        bolsa_maxima: r.bolsa_maxima as usize,
    }
}

pub(super) fn vacia(geografia: Option<&Geografia>, r: &ReglasTerritorio) -> Tierra {
    let friccion = geografia.map_or_else(|| LLANA.clone(), |g| g.friccion.clone());
    Tierra::nueva(friccion, reglas_de(r))
}

impl Nucleo {
    fn pieza_de_ciudad(&self, pos: Punto, radio: Mil, funciona: bool) -> Pieza {
        Pieza { pos, radio, techo: self.estado.reglas.territorio.techo(u32::MAX).max(radio), funciona }
    }

    fn plaza_en_tierra(&self, id: u64) -> Option<Plaza> {
        let a = self.estado.asentamientos.get(&id)?;
        let r = &self.estado.reglas.territorio;
        let libre = a.economia.tomada.is_none();
        let obra = |pos, radio, funciona| Pieza { pos, radio, techo: radio, funciona: libre && funciona };
        let pueblos = a.economia.pueblos.iter().filter_map(|p| Some(obra(self.posicion_del_pueblo_en(p)?, if p.es_aldea() { r.empuje_aldea } else { r.empuje_pueblo }, p.funciona())));
        let avanzadas = a.economia.avanzadas.iter().map(|v| obra(v.posicion, r.empuje_avanzada[v.etapa.indice()], v.funciona()));
        Some(Plaza { faccion: a.faccion, ciudad: self.pieza_de_ciudad(a.posicion, a.radio, libre), obras: pueblos.chain(avanzadas).collect() })
    }

    fn posicion_del_pueblo_en(&self, p: &asentamiento::pueblos::Pueblo) -> Option<Punto> {
        let nodos = self.geografia.as_ref().map_or(&[][..], |g| &g.mapa.nodos[..]);
        crate::economia::posicion_de_pueblo(nodos, p)
    }

    pub(super) fn rehacer_tierra(&mut self) {
        let cambios: Vec<(u64, Option<Plaza>)> = self.estado.asentamientos.keys().map(|&id| (id, self.plaza_en_tierra(id))).collect();
        self.tierra.actualizar(&cambios);
        cambios.iter().for_each(|&(id, _)| self.fijar_bases(id));
    }

    fn fijar_bases(&mut self, id: u64) {
        let Some(a) = self.estado.asentamientos.get(&id) else { return };
        let r = &self.estado.reglas.territorio;
        let radios: Vec<Mil> = (1..=a.nivel()).map(|n| r.techo(n)).collect();
        self.tierra.fijar_bases(id, &radios);
    }

    pub(super) fn actualizar_tierra(&mut self, t: Instante) {
        let mut ids: BTreeSet<u64> = self.tr.tocados.de(Clase::Asentamiento).iter().copied().collect();
        ids.extend(self.tr.tocados.de(Clase::Pueblo).iter().filter_map(|&p| self.pueblo(p).map(|(madre, _)| madre)));
        ids.extend(self.tr.tocados.de(Clase::Avanzada).iter().filter_map(|&v| self.avanzada(v).and_then(|(madre, _)| madre)));
        ids.extend(self.tr.arruinadas.iter().map(|&(id, _)| id));
        if ids.is_empty() {
            return;
        }
        let cambios: Vec<(u64, Option<Plaza>)> = ids.into_iter().map(|id| (id, self.plaza_en_tierra(id))).collect();
        let tocadas = self.tierra.actualizar(&cambios);
        cambios.iter().for_each(|&(id, _)| self.fijar_bases(id));
        for id in tocadas {
            if self.estado.asentamientos.contains_key(&id) {
                self.tr.tocar(Clase::Asentamiento, id);
                self.anunciar_contactos(id, t);
            }
        }
    }

    fn anunciar_contactos(&mut self, id: u64, t: Instante) {
        for (otra, punto) in self.tierra.linderos(id) {
            let (Some(a), Some(b)) = (self.estado.asentamientos.get(&id), self.estado.asentamientos.get(&otra)) else { continue };
            let datos = vec![("faccionA", i64::from(a.faccion)), ("faccionB", i64::from(b.faccion))];
            let par = (id.min(otra), id.max(otra));
            if !self.estado.contactos.insert(par) {
                continue;
            }
            self.tr.tocar_todos(Clase::Asentamiento, [id, otra]);
            self.tr.emitir(&self.estado, EventoNucleo { codigo: "zona.frontera".into(), en: t, ejercitos: vec![], asentamientos: vec![par.0, par.1], punto: Some(punto), datos, ..Default::default() });
        }
    }

    pub(super) fn radio_que_cubre(&self, id: u64) -> Mil {
        self.tierra.radio_que_cubre(id)
    }

    pub(crate) fn bases_de_la_ciudad(&self, id: u64) -> impl Iterator<Item = &[Vec<Punto>]> {
        self.tierra.bases(id)
    }

    pub(crate) fn contorno_de_faccion(&self, faccion: u32) -> Vec<Vec<Punto>> {
        self.tierra.contorno_de_faccion(faccion)
    }

    pub(super) fn suponer(&self, tierra: &mut Tierra, p: Punto, radio: Mil, faccion: u32) {
        tierra.actualizar(&[(SUPUESTA, Some(Plaza { faccion, ciudad: Pieza { techo: self.estado.reglas.territorio.techo(1) + HOLGURA_DE_EMPATES, ..self.pieza_de_ciudad(p, radio, true) }, obras: vec![] }))]);
    }

    pub(super) fn supuesta(&self, p: Punto, radio: Mil, faccion: u32) -> Tierra {
        let mut tierra = self.tierra.clone();
        self.suponer(&mut tierra, p, radio, faccion);
        tierra
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::estado::{Asentamiento, Forja};
    use crate::proyeccion::propios::{proyectar, Espectador};
    use crate::{Ajustes, Arranque, Reglas};
    use contrato::v1 as pb;
    use asentamiento::avanzadas::{Avanzada, Estado as EstadoAvanzada, Etapa};
    use asentamiento::Almacen;
    use base::Rng;
    use contrato::v1::GrafoNavegacion;
    use mundo::{Mundo, OpcionesValidacion};
    use rutas::Rutas;

    fn nucleo(mundo: Option<Arc<Mundo>>) -> Nucleo {
        let rutas = Arc::new(mundo.as_ref().map_or_else(|| Rutas::desde_grafo(&GrafoNavegacion::default()), |m| Rutas::desde_mundo(m)));
        let mundo_hash = mundo.as_ref().map_or_else(|| "h".to_string(), |m| m.hash().to_string());
        Nucleo::nuevo(Arranque { reglas: Reglas::default(), ajustes: Ajustes::default(), semilla: 1, inicio: 0, rutas, mundo_hash, mundo })
    }

    fn poner(n: &mut Nucleo, id: u64, faccion: u32, posicion: Punto) {
        let reglas = n.estado.reglas.clone();
        let eco = &reglas.economia.datos;
        let economia = asentamiento::asentamiento::Asentamiento::fundar(eco, 0, &eco.materiales_iniciales, eco.viviendas_iniciales);
        let urbe = crate::urbanismo::Urbe::fundar(&reglas.economia, 1, id);
        let radio = reglas.territorio.radio_inicial;
        n.estado.asentamientos.insert(id, Asentamiento { id, faccion, posicion, fundado_en: 0, radio, parcelas: Default::default(), version: 0, economia, urbe, protegida_hasta: None, conquistada_hasta: None, ocupada_hasta: None, puerta: Default::default(), cargos: Default::default(), nombre: String::new(), capital_de: None, de_la_faccion_desde: 0, resto_tributo: 0, permite_reabastecer_aliados: false, almacen_cerrado_a_ciudadanos: false, reclutamiento_cerrado_a_ciudadanos: false, fundadores: Vec::new(), forja: Forja::de_partida(&reglas.economia.militar.objetos.forja), estilo: tecnologia::estilo::Estilo::BASE });
        n.tr.tocar(Clase::Asentamiento, id);
    }

    fn avanzada(id: u64, posicion: Punto) -> Avanzada {
        Avanzada { id, posicion, etapa: Etapa::Ciudadela, estado: EstadoAvanzada::Operativa, obra: None, almacen: Almacen::nuevo(0), incidente: None }
    }

    fn fronteras(n: &Nucleo) -> usize {
        n.tr.eventos.iter().filter(|e| e.codigo == "zona.frontera").count()
    }

    fn contornos(n: &Nucleo) -> Vec<Vec<Vec<Punto>>> {
        n.estado.asentamientos.keys().map(|&id| n.lazos_zona(id)).collect()
    }

    #[test]
    fn la_tierra_del_nucleo_sigue_a_lo_que_cambia_en_cada_plaza() {
        let mut n = nucleo(None);
        let (pa, pb) = (Punto::new(100_000, 100_000), Punto::new(140_000, 100_000));
        poner(&mut n, 1, 1, pa);
        n.actualizar_tierra(0);
        assert_eq!(fronteras(&n), 0);
        poner(&mut n, 2, 2, pb);
        n.actualizar_tierra(0);
        assert_eq!(fronteras(&n), 1, "las tierras de dos Facciones se tocan");
        assert_eq!(n.estado.contactos.iter().copied().collect::<Vec<_>>(), [(1, 2)]);
        let medio = Punto::new(121_000, 100_000);
        assert_eq!(n.tierra.dueno_de(medio), Some(2));

        n.estado.asentamientos.get_mut(&1).unwrap().economia.avanzadas.push(avanzada(9, Punto::new(117_000, 100_000)));
        n.tr.eventos.clear();
        n.tr.tocados = Default::default();
        n.tr.tocar(Clase::Avanzada, 9);
        assert!(n.cerrar_version(0, false), "la avanzada empuja al cerrar la versión");
        assert_eq!(n.tierra.dueno_de(medio), Some(1));
        let ultima = n.registro.back().unwrap();
        assert!([1, 2].iter().all(|id| ultima.tocados.de(Clase::Asentamiento).contains(id)), "quien gana y quien pierde quedan tocadas");
        assert!(ultima.eventos.iter().all(|e| e.codigo != "zona.frontera"), "cada pareja se anuncia una sola vez");
        let cargada = {
            let mut tierra = vacia(None, &n.estado.reglas.territorio);
            std::mem::swap(&mut n.tierra, &mut tierra);
            n.rehacer_tierra();
            let c = contornos(&n);
            n.tierra = tierra;
            c
        };
        assert_eq!(contornos(&n), cargada, "por partes o desde cero, la misma tierra");

        let eco = n.estado.reglas.economia.datos.clone();
        n.estado.asentamientos.get_mut(&1).unwrap().economia.quedar_tomada(&eco, 0);
        n.tr.tocar(Clase::Asentamiento, 1);
        n.actualizar_tierra(0);
        assert!(n.en_zona(1, Punto::new(86_000, 100_000)) && !n.en_zona(1, Punto::new(80_000, 100_000)), "tomada, se queda en sus 15");
        assert_eq!((n.tierra.dueno_de(Punto::new(117_000, 100_000)), n.tierra.dueno_de(Punto::new(123_000, 100_000))), (Some(1), Some(2)), "y su avanzada solo guarda su sitio");

        let antes = n.radio_que_cubre(2);
        n.estado.asentamientos.remove(&1);
        n.tr.arruinadas.push((1, 1));
        n.actualizar_tierra(0);
        assert_eq!((n.tierra.dueno_de(pa), n.lazos_zona(1).len()), (None, 0));
        assert!(n.radio_que_cubre(2) >= antes);
    }

    #[test]
    fn la_base_por_nivel_no_viaja_a_un_rival() {
        let Some((mut n, plaza, _)) = crate::nucleo::tomada::pruebas::dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        let posicion = n.estado.asentamientos[&plaza].posicion;
        let mut heroe = |cuenta: &str, faccion| {
            let col = n.crear_ejercito(0, cuenta, faccion, posicion, 500, 100_000).unwrap();
            n.ejercito(col).unwrap().columna.lider
        };
        let (propio, rival) = (heroe("propio", 1), heroe("rival", 2));
        let de = |n: &Nucleo, quien: u64| match proyectar(n, Espectador::Heroe(Some(quien)), Clase::Asentamiento, plaza).existen.into_iter().next() {
            Some((_, _, pb::entidad::Cuerpo::Asentamiento(a))) => a,
            _ => panic!("la plaza se proyecta"),
        };
        assert!(!de(&n, propio).base_por_nivel.is_empty(), "la dueña la recibe");
        assert!(de(&n, rival).base_por_nivel.is_empty() && !de(&n, rival).zona.is_empty());
        assert!(crate::proyeccion::vista::plaza_avistada(&n, plaza).base_por_nivel.is_empty());
    }

    #[test]
    #[ignore = "mide: actualizar_tierra con el núcleo entero; necesita el mundo"]
    fn medicion_actualizar_tierra() {
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../generador");
        let hash = mundo::hash_acordado(&raiz).expect("mundo acordado");
        let m = Mundo::cargar(&std::fs::read(raiz.join(format!("salida/mundo/mundo-{hash}.bin"))).expect("artefacto"), &OpcionesValidacion::default()).expect("mundo válido");
        let mut n = nucleo(Some(Arc::new(m)));
        let m = n.geografia.as_ref().unwrap().clone();
        let (ancho, alto) = m.tamano();
        let mut rng = Rng::nuevo(42);
        let primera = std::iter::repeat_with(|| Punto::new(rng.por_debajo(ancho as u64) as i64, rng.por_debajo(alto as u64) as i64)).find(|&p| m.es_tierra_firme(p)).unwrap();
        let mut puestas: Vec<Punto> = vec![primera];
        while puestas.len() < 134 {
            let base = puestas[rng.por_debajo(puestas.len() as u64) as usize];
            let p = Punto::new(base.x - 100_000 + rng.por_debajo(200_001) as i64, base.y - 100_000 + rng.por_debajo(200_001) as i64);
            if m.es_tierra_firme(p) && puestas.iter().all(|q| q.dist(p) >= 60_000) {
                puestas.push(p);
            }
        }
        for (i, &p) in puestas.iter().enumerate() {
            let id = i as u64 + 1;
            poner(&mut n, id, 1 + (i % 12) as u32, p);
            let a = n.estado.asentamientos.get_mut(&id).unwrap();
            a.radio = 50_000;
            for k in 0..11 {
                let q = Punto::new(p.x - 40_000 + rng.por_debajo(80_001) as i64, p.y - 40_000 + rng.por_debajo(80_001) as i64);
                a.economia.avanzadas.push(avanzada(1000 * id + k, q));
            }
        }
        let t = std::time::Instant::now();
        n.rehacer_tierra();
        println!("carga de 134 plazas con 11 construcciones: {:?}", t.elapsed());
        let mut tiempos: Vec<_> = (0..200)
            .map(|_| {
                let id = 1 + rng.por_debajo(134);
                n.tr = Default::default();
                n.estado.asentamientos.get_mut(&id).unwrap().radio += 2_000;
                n.tr.tocar(Clase::Asentamiento, id);
                let t = std::time::Instant::now();
                n.actualizar_tierra(0);
                t.elapsed()
            })
            .collect();
        tiempos.sort();
        println!("actualizar_tierra al crecer una ciudad: mediana {:?}, p99 {:?}", tiempos[100], tiempos[198]);
    }
}

use super::contratos::puerta::Desenlace;
use super::*;
use super::progresion::Rival;
use super::botin_de_objetos::Fuente;
use crate::estado::{SucesoCombate, PRIO_BANDIDOS};
use crate::estado_combate::{entidad_anillo, entidad_bandidos, entidad_descontento, es_entidad_bandidos, CampamentoBandidos, OrigenBandidos};
use crate::estado_comercio::es_entidad_caravana;
use crate::estado_fundacion::{es_entidad_fundacion, Origen as OrigenFundacion, Situacion as SituacionFundacion};
use ::encuentros::{plan_quieto, Entradas};
use ::mercenarios::Objetivo;
use combate::bandidos::{cuantos_crear_en_el_anillo, faltan_junto_a_plaza, nivel_al_azar, nivel_maximo, proxima_aparicion_en_el_anillo, punto_del_anillo, puede_acosar, reaparece_en, resolver_acoso, resolver_emboscada};
use combate::ciclo::{Batalla, ClaseCaravana, Contexto};
use combate::resolucion::{Bando, Lado};
use super::combates::caidos;
use crate::proyeccion::vista::{Mirada, Perspectiva};
use asentamiento::orden::Robo;
use asentamiento::Recurso;
use comercio::caravana::Caravana;
use comercio::total;
use militar::Carga as Mercancia;

#[derive(Clone, Copy)]
pub(super) enum Botin {
    Columna(u64),
    Caravana(u64),
}
enum Saqueado {
    Suelta(u64),
    Columna(u64),
}

struct Decision {
    gana_el_bandido: bool,
    directo: bool,
    poder_bandido: Mil,
    defensa: Mil,
    bajas: i64,
    defensores: Vec<u64>,
    botin: Botin,
    faccion: Option<u32>,
    avisados: Vec<u64>,
}

use combate::caravana::{Defensa, Zona};
use militar::escuadra::Escuadra;
use std::collections::BTreeSet;

pub(super) fn datos_del_botin(cogido: &Mercancia, monedas: i64) -> [(&'static str, i64); 4] {
    let de = |r| cogido.get(&r).copied().unwrap_or(0);
    [("madera", de(Recurso::Madera)), ("piedra", de(Recurso::Piedra)), ("trigo", de(Recurso::Trigo)), ("monedas", monedas)]
}

impl Nucleo {
    pub fn campamento_de_bandidos(&self, id: u64) -> Option<&CampamentoBandidos> {
        self.estado.combate.bandidos.get(&id)
    }

    pub fn campamentos_de_bandidos(&self) -> impl Iterator<Item = &CampamentoBandidos> {
        self.estado.combate.bandidos.values()
    }

    pub(super) fn sembrar_el_mundo(&mut self) {
        let Some(geo) = &self.geografia else { return };
        let (t, n) = (self.estado.ahora, geo.mapa.campamentos.len() as u32);
        let del_artefacto: Vec<(Punto, u8)> = geo.bandidos_del_artefacto();
        for (i, (p, nivel)) in del_artefacto.into_iter().enumerate() {
            if self.hay_bandidos_cerca(p) {
                continue;
            }
            self.poner_bandidos(p, nivel, OrigenBandidos::Veta(i as u32), None, t);
        }
        for c in 0..n {
            self.programar_anillo(c, t);
        }
        self.arranca_la_partida(t);
    }

    fn hay_bandidos_cerca(&self, p: Punto) -> bool {
        let separacion = self.estado.reglas.economia.combate.bandidos.separacion;
        self.estado.combate.bandidos.values().any(|b| b.posicion.dist(p) < separacion)
    }

    fn poner_bandidos(&mut self, posicion: Punto, nivel: u8, origen: OrigenBandidos, bosque: Option<u32>, t: Instante) -> u64 {
        let id = self.estado.combate.siguiente_bandidos;
        self.estado.combate.siguiente_bandidos += 1;
        self.estado.combate.bandidos.insert(id, CampamentoBandidos { id, posicion, nivel, origen, bosque, ultimo_saqueo: None });
        self.tr.tocar(Clase::Bandidos, id);
        let entidad = entidad_bandidos(id);
        let plan = plan_quieto(posicion, t, 0);
        self.espacio.rejilla.apuntar(entidad, self.estado.generaciones.actual(entidad), &plan);
        self.programar_acosos(entidad, &plan, Entradas::Todas);
        id
    }

    pub(super) fn destruir_bandidos(&mut self, id: u64, t: Instante) {
        let Some(b) = self.estado.combate.bandidos.remove(&id) else { return };
        self.tr.tocar(Clase::Bandidos, id);
        let entidad = entidad_bandidos(id);
        self.estado.generaciones.subir(entidad);
        self.espacio.rejilla.quitar(entidad);
        match b.origen {
            OrigenBandidos::Plaza(plaza) if !self.estado.combate.reaparecen.contains_key(&plaza) => {
                let en = reaparece_en(&self.estado.reglas.economia.combate, t);
                self.estado.combate.reaparecen.insert(plaza, en);
                self.tr.tocar(Clase::Asentamiento, plaza);
                self.programar_bandidos_de_plaza(plaza, en);
            }
            OrigenBandidos::Plaza(_) => {}
            OrigenBandidos::Anillo(c) => {
                let desde = self.estado.combate.anillos.get(&c).copied().unwrap_or(t).max(t);
                self.programar_anillo(c, desde);
            }
            OrigenBandidos::Veta(_) | OrigenBandidos::Admin | OrigenBandidos::Fundacional(_) => {}
            OrigenBandidos::Descontento(plaza) => {
                if let Some(d) = self.estado.combate.descontento.get_mut(&plaza).filter(|d| d.aparece_en.is_none()) {
                    d.ancla = d.ancla.map(|_| t);
                }
                self.sincronizar_descontento(plaza, t);
            }
        }
        if b.bosque.is_some() {
            self.plazas_sin_bosque_buscan(t);
        }
    }

    fn punto_si_lo_ve(&self, faccion: u32, p: Punto) -> Option<Punto> {
        Mirada::de(self, Perspectiva::Faccion(faccion)).ve(p).then_some(p)
    }

    pub(super) fn bandidos_de_plaza_arruinada(&mut self, plaza: u64, faccion: u32, t: Instante) {
        let suyos: Vec<(u64, Punto, OrigenBandidos)> = self
            .estado
            .combate
            .bandidos
            .values()
            .filter(|b| matches!(b.origen, OrigenBandidos::Plaza(p) | OrigenBandidos::Fundacional(p) | OrigenBandidos::Descontento(p) if p == plaza))
            .map(|b| (b.id, b.posicion, b.origen))
            .collect();
        for (id, punto, origen) in suyos {
            let punto = if let OrigenBandidos::Descontento(_) = origen { self.punto_si_lo_ve(faccion, punto) } else { Some(punto) };
            let datos = vec![("campamento", id as i64), ("asentamientoArruinado", plaza as i64)];
            self.tr.emitir(&self.estado, EventoNucleo { asentamientos: vec![plaza], punto, ..EventoNucleo::nuevo("bandidos.campamento_disperso", t, datos) });
            self.estado.combate.bandidos.remove(&id);
            self.tr.tocar(Clase::Bandidos, id);
            self.estado.generaciones.subir(entidad_bandidos(id));
            self.espacio.rejilla.quitar(entidad_bandidos(id));
        }
        self.estado.combate.reaparecen.remove(&plaza);
        if self.estado.combate.descontento.remove(&plaza).is_some() {
            self.estado.generaciones.subir(entidad_descontento(plaza));
        }
        self.plazas_sin_bosque_buscan(t);
    }

    pub(super) fn programar_bandidos_de_plaza(&mut self, plaza: u64, en: Instante) {
        let clave = self.estado.generaciones.clave(plaza);
        self.estado.cola.programar(en, PRIO_BANDIDOS, clave, Carga::Combate(SucesoCombate::BandidosDeLaPlaza));
    }

    fn programar_anillo(&mut self, c: u32, en: Instante) {
        let clave = self.estado.generaciones.clave(entidad_anillo(c));
        self.estado.cola.programar(en, PRIO_BANDIDOS, clave, Carga::Combate(SucesoCombate::BandidosDelAnillo));
    }

    pub(super) fn reprogramar_anillo(&mut self, c: u32, t: Instante) {
        self.estado.generaciones.subir(entidad_anillo(c));
        if self.faltan_en_el_anillo(c) > 0 {
            let desde = self.estado.combate.anillos.get(&c).copied().unwrap_or(t).max(t);
            self.programar_anillo(c, desde);
        }
    }

    pub(super) fn reprogramar_anillos(&mut self, t: Instante) {
        let n = self.geografia.as_ref().map_or(0, |g| g.mapa.campamentos.len() as u32);
        for c in 0..n {
            self.reprogramar_anillo(c, t);
        }
    }

    fn residentes_sin_plaza(&self, c: u32) -> i64 {
        self.heroes().filter(|h| !h.del_motor() && h.heroe.residencia == Some(militar::heroe::Residencia::Campamento(c)) && self.sin_plaza(h)).count() as i64
    }

    fn sin_plaza(&self, h: &crate::estado_militar::HeroeNucleo) -> bool {
        matches!(h.heroe.residencia, Some(militar::heroe::Residencia::Campamento(_))) && h.faccion.is_none_or(|f| self.plazas_de(f).next().is_none())
    }

    pub(super) fn botin_de_bandidos_para(&mut self, heroe: u64, origen: OrigenBandidos, nivel: u8, t: Instante) -> (Mercancia, i64) {
        let reglas = &self.estado.reglas.economia.combate;
        let (recursos, monedas, completa) = if matches!(origen, OrigenBandidos::Anillo(_)) && !self.heroe(heroe).is_some_and(|h| self.sin_plaza(h)) {
            (Mercancia::new(), combate::bandidos::monedas_de_bandidos(reglas, nivel), false)
        } else {
            let mut recientes = self.estado.combate.destruidos.get(&heroe).cloned().unwrap_or_default();
            let (recursos, monedas) = combate::bandidos::botin_de_bandidos(reglas, &mut recientes, nivel, t);
            let completa = recientes.len() as i64 <= reglas.bandidos.completas;
            self.estado.combate.destruidos.insert(heroe, recientes);
            (recursos, monedas, completa)
        };
        if self.heroe(heroe).is_some() {
            let h = &mut self.heroe_mut(heroe).heroe;
            h.monedas = h.monedas.saturating_add(monedas);
        }
        if completa {
            self.botin_de_objetos(t, heroe, Fuente::Bandidos(nivel));
        }
        (recursos, monedas)
    }

    pub(super) fn botin_de_los_heroes(&mut self, heroes: impl IntoIterator<Item = u64>, origen: OrigenBandidos, nivel: u8, t: Instante) -> (Mercancia, i64) {
        let (mut recursos, mut monedas) = (Mercancia::new(), 0);
        for h in heroes {
            let (r, m) = self.botin_de_bandidos_para(h, origen, nivel, t);
            r.into_iter().for_each(|(recurso, n)| militar::sumar(&mut recursos, recurso, n));
            monedas += m;
        }
        (recursos, monedas)
    }

    fn de_nivel_1_en_el_anillo(&self, c: u32) -> i64 {
        self.estado.combate.bandidos.values().filter(|b| b.origen == OrigenBandidos::Anillo(c) && b.nivel == 1).count() as i64
    }

    fn faltan_en_el_anillo(&self, c: u32) -> i64 {
        let existentes = self.estado.combate.bandidos.values().filter(|b| b.origen == OrigenBandidos::Anillo(c)).count() as i64;
        cuantos_crear_en_el_anillo(&self.estado.reglas.economia.combate, existentes, self.de_nivel_1_en_el_anillo(c), self.residentes_sin_plaza(c))
    }

    fn bandidos_de(&self, plaza: u64) -> i64 {
        self.estado.combate.bandidos.values().filter(|b| b.origen == OrigenBandidos::Plaza(plaza)).count() as i64
    }

    fn plazas_sin_bosque_buscan(&mut self, t: Instante) {
        let cr = &self.estado.reglas.economia.combate;
        let primera = self.estado.asentamientos.keys().copied().find(|&p| faltan_junto_a_plaza(cr, self.bandidos_de(p), self.estado.combate.reaparecen.get(&p).copied(), t) > 0);
        if let Some(plaza) = primera {
            self.programar_bandidos_de_plaza(plaza, t);
        }
    }

    fn bosque_libre_mas_cercano(&self, desde: Punto) -> Option<(u32, Punto)> {
        let geo = self.geografia.as_ref()?;
        let mut candidatos: Vec<(i128, u32, Punto)> = geo.bosques().iter().enumerate().filter_map(|(i, b)| b.centro.as_ref().map(|c| (Punto::new(c.x, c.y).dist2(desde), i as u32, Punto::new(c.x, c.y)))).collect();
        candidatos.sort_by_key(|&(d, i, _)| (d, i));
        let margen = self.estado.reglas.economia.combate.bandidos.margen_zona_plaza;
        let ocupados: BTreeSet<u32> = self.estado.combate.bandidos.values().filter_map(|b| b.bosque).collect();
        candidatos.into_iter().find(|&(_, i, centro)| !ocupados.contains(&i) && !self.hay_bandidos_cerca(centro) && !self.en_proteccion_de_avanzada(centro) && !self.tierra.hay_tierra_a_menos_de(centro, margen)).map(|(_, i, c)| (i, c))
    }

    pub(super) fn bandidos_de_la_plaza(&mut self, plaza: u64, t: Instante) {
        let Some(posicion) = self.estado.asentamientos.get(&plaza).map(|a| a.posicion) else { return };
        let cr = self.estado.reglas.economia.combate.clone();
        let faltan = faltan_junto_a_plaza(&cr, self.bandidos_de(plaza), self.estado.combate.reaparecen.get(&plaza).copied(), t);
        if faltan == 0 {
            return;
        }
        if self.estado.combate.reaparecen.remove(&plaza).is_some() {
            self.tr.tocar(Clase::Asentamiento, plaza);
        }
        for _ in 0..faltan {
            let Some((bosque, centro)) = self.bosque_libre_mas_cercano(posicion) else { return };
            let nivel = nivel_al_azar(&cr, nivel_maximo(&cr, self.orden_era()), &mut self.estado.rng);
            let id = self.poner_bandidos(centro, nivel, OrigenBandidos::Plaza(plaza), Some(bosque), t);
            self.aparecio(id, t, vec![plaza]);
        }
        self.plazas_sin_bosque_buscan(t);
    }

    // shortcut: un sector sin sitio válido se queda sin campamento y sin reintento, mejorar si el mundo real lo muestra.
    pub(super) fn fundacionales_de(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        let (centro, o) = (a.posicion, &self.estado.reglas.economia.datos.orden);
        let (cantidad, nivel, distancia) = (o.fundacionales_cantidad, o.fundacionales_nivel, asentamiento::datos::por(a.radio, o.fundacionales_radio));
        for k in 0..cantidad {
            let sector = 360 / cantidad;
            let Some(p) = (0..sector / 10).map(|j| 90 + k * sector + j * 10).map(|g| trazado::cos_sen_1000(g as i32)).map(|(cos, sen)| Punto::new(centro.x + distancia * cos as i64 / 1000, centro.y + distancia * sen as i64 / 1000)).find(|&p| self.es_sitio_de_bandidos_interiores(plaza, p)) else { continue };
            let id = self.poner_bandidos(p, nivel, OrigenBandidos::Fundacional(plaza), None, t);
            self.aparecio(id, t, vec![plaza]);
        }
    }

    fn es_sitio_de_bandidos_interiores(&self, plaza: u64, p: Punto) -> bool {
        let orilla = self.estado.reglas.economia.datos.orilla;
        self.geografia.as_ref().is_some_and(|g| g.es_tierra_firme(p) && !g.junto_al_rio(p, orilla.bandidos, &orilla)) && self.en_zona(plaza, p) && !self.en_proteccion_de_campamento(p) && !self.en_proteccion_de_avanzada(p) && !self.hay_bandidos_cerca(p)
    }

    fn en_proteccion_de_avanzada(&self, p: Punto) -> bool {
        let radios = self.estado.reglas.economia.combate.avanzada.radio_proteccion_bandidos;
        let de_las_plazas = self.estado.asentamientos.values().flat_map(|a| &a.economia.avanzadas);
        de_las_plazas.chain(self.estado.combate.huerfanas.values()).any(|v| v.funciona() && v.posicion.dist(p) <= radios[v.etapa.indice()])
    }

    // shortcut: recorre todos los campamentos del mundo en cada paso de minuto de cada plaza, llevar un contador por plaza si las partidas grandes lo notan.
    pub(super) fn descontentos_de(&self, plaza: u64) -> impl Iterator<Item = u64> + '_ {
        self.estado.combate.bandidos.values().filter(move |b| b.origen == OrigenBandidos::Descontento(plaza)).map(|b| b.id)
    }

    pub(super) fn sincronizar_descontento(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        if a.economia.tomada.is_some() {
            if self.estado.combate.descontento.remove(&plaza).is_some() {
                self.estado.generaciones.subir(entidad_descontento(plaza));
            }
            return;
        }
        let (ro, vivos) = (&self.estado.reglas.economia.datos.orden, self.descontentos_de(plaza).count() as u32);
        let (tramo, dispersion) = (*ro.tramo_descontento(a.economia.orden.efectivo), ro.dispersion_minutos * base::MS_POR_MINUTO);
        let antes = self.estado.combate.descontento.get(&plaza).cloned();
        if tramo.tope == 0 && vivos == 0 && antes.is_none() {
            return;
        }
        let mut d = antes.clone().unwrap_or_default();
        d.ancla = if tramo.tope == 0 { None } else { d.ancla.or(Some(t)) };
        d.aparece_en = d.ancla.filter(|_| vivos < tramo.tope).map(|ancla| (ancla + tramo.intervalo_minutos * base::MS_POR_MINUTO).max(d.reintento_en.unwrap_or(0)));
        if d.aparece_en.is_none() {
            d.reintento_en = None;
        }
        d.dispersa_en = (vivos > tramo.tope).then(|| d.dispersa_en.unwrap_or(t + dispersion));
        let citas = |x: Option<&crate::estado_combate::PlazosDeDescontento>| x.map_or((None, None), |x| (x.aparece_en, x.dispersa_en));
        let cambian = citas(antes.as_ref()) != citas(Some(&d));
        if d.ancla.is_none() && d.dispersa_en.is_none() {
            self.estado.combate.descontento.remove(&plaza);
        } else {
            self.estado.combate.descontento.insert(plaza, d.clone());
        }
        if cambian {
            let entidad = entidad_descontento(plaza);
            self.estado.generaciones.subir(entidad);
            let clave = self.estado.generaciones.clave(entidad);
            for (en, suceso) in [(d.aparece_en, SucesoCombate::DescontentoAparece), (d.dispersa_en, SucesoCombate::DescontentoDispersa)] {
                if let Some(en) = en {
                    self.estado.cola.programar(en.max(t), PRIO_BANDIDOS, clave, Carga::Combate(suceso));
                }
            }
        }
    }

    // shortcut: no mira la distancia a pueblos ni aldeas ni nodos, añadirla cuando el autor dé la cifra.
    fn sitio_de_descontento(&mut self, plaza: u64) -> Option<Punto> {
        let a = &self.estado.asentamientos[&plaza];
        let (centro, u) = (a.posicion, self.estado.reglas.economia.datos.orden.ubicacion);
        let (alcance, borde) = (self.radio_que_cubre(plaza), self.tierra.contorno(plaza));
        let vertices = borde.iter().map(Vec::len).sum::<usize>() as u64;
        if vertices == 0 {
            return None;
        }
        let cerca = |p: Punto| p.dist(centro) <= alcance + u.camino_max;
        let de_la_red = self.estado.comercio.red.aristas().map(|&((x1, y1), (x2, y2))| (Punto::new(x1 * 1000, y1 * 1000), Punto::new(x2 * 1000, y2 * 1000)));
        let de_acarreo = a.economia.pueblos.iter().filter_map(|p| self.estado.comercio.rutas_acarreo.get(&p.id)).flat_map(|r| r.trazado.puntos.windows(2).map(|w| (w[0], w[1])));
        let tramos: Vec<(Punto, Punto)> = de_la_red.chain(de_acarreo).filter(|&(p, q)| p != q && (cerca(p) || cerca(q))).collect();
        for _ in 0..u.intentos {
            let rng = &mut self.estado.rng;
            let punto = if tramos.is_empty() {
                let v = *borde.iter().flatten().nth(rng.por_debajo(vertices) as usize).expect("hay vértices");
                let hacia = rng.por_debajo(u.corona as u64 + 1) as i64;
                let largo = v.dist(centro).max(1);
                Punto::new(v.x + (centro.x - v.x) * hacia / largo, v.y + (centro.y - v.y) * hacia / largo)
            } else {
                let (p, q) = tramos[rng.por_debajo(tramos.len() as u64) as usize];
                let (a_lo_largo, lado, distancia) = (rng.por_debajo(1001) as i64, 2 * rng.por_debajo(2) as i64 - 1, u.camino_min + rng.por_debajo((u.camino_max - u.camino_min + 1) as u64) as i64);
                let largo = p.dist(q);
                let (sobre_x, sobre_y) = (p.x + (q.x - p.x) * a_lo_largo / 1000, p.y + (q.y - p.y) * a_lo_largo / 1000);
                Punto::new(sobre_x - lado * (q.y - p.y) * distancia / largo, sobre_y + lado * (q.x - p.x) * distancia / largo)
            };
            if punto.dist(centro) >= u.distancia_plaza && self.es_sitio_de_bandidos_interiores(plaza, punto) {
                return Some(punto);
            }
        }
        None
    }

    pub(super) fn descontento_aparece(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        if a.economia.tomada.is_some() {
            return self.sincronizar_descontento(plaza, t);
        }
        let ro = &self.estado.reglas.economia.datos.orden;
        let ((minimo, maximo), reintento, tope) = (ro.niveles_de_descontento(a.economia.nivel), ro.reintento_minutos * base::MS_POR_MINUTO, ro.tramo_descontento(a.economia.orden.efectivo).tope);
        if self.descontentos_de(plaza).count() as u32 >= tope {
            return self.sincronizar_descontento(plaza, t);
        }
        let sitio = self.sitio_de_descontento(plaza);
        let Some(d) = self.estado.combate.descontento.get_mut(&plaza) else { return };
        match sitio {
            None => d.reintento_en = Some(t + reintento),
            Some(punto) => {
                (d.ancla, d.reintento_en) = (Some(t), None);
                let nivel = if maximo > minimo { minimo + self.estado.rng.por_debajo(u64::from(maximo - minimo) + 1) as u8 } else { minimo };
                let nivel = nivel.min(nivel_maximo(&self.estado.reglas.economia.combate, self.orden_era()));
                let id = self.poner_bandidos(punto, nivel, OrigenBandidos::Descontento(plaza), None, t);
                self.aparecio(id, t, vec![plaza]);
            }
        }
        self.sincronizar_descontento(plaza, t);
    }

    pub(super) fn descontento_dispersa(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        if a.economia.tomada.is_some() {
            return self.sincronizar_descontento(plaza, t);
        }
        let (tope, en_batalla) = (self.estado.reglas.economia.datos.orden.tramo_descontento(a.economia.orden.efectivo).tope, self.bloqueos().campamentos);
        if let Some(d) = self.estado.combate.descontento.get_mut(&plaza) {
            d.dispersa_en = None;
        }
        let sobran = (self.descontentos_de(plaza).count() as u32).saturating_sub(tope);
        let cuantos = if tope == 0 { sobran } else { sobran.min(1) };
        let dispersados: Vec<u64> = self.descontentos_de(plaza).filter(|&id| !en_batalla.contains(&(id as _))).take(cuantos as usize).collect();
        for id in dispersados {
            self.dispersar_descontento(plaza, id, t);
        }
        self.sincronizar_descontento(plaza, t);
    }

    fn dispersar_descontento(&mut self, plaza: u64, id: u64, t: Instante) {
        let punto = self.punto_si_lo_ve(self.estado.asentamientos[&plaza].faccion, self.estado.combate.bandidos[&id].posicion);
        self.tr.emitir(&self.estado, EventoNucleo { asentamientos: vec![plaza], punto, ..EventoNucleo::nuevo("bandidos.campamento_disperso", t, vec![("campamento", id as i64)]) });
        self.destruir_bandidos(id, t);
    }

    pub(super) fn descontento_tras_conquista(&mut self, plaza: u64, t: Instante) {
        let en_batalla = self.bloqueos().campamentos;
        let suyos: Vec<u64> = self.descontentos_de(plaza).filter(|&id| !en_batalla.contains(&(id as _))).collect();
        for id in suyos {
            self.dispersar_descontento(plaza, id, t);
        }
        if self.estado.combate.descontento.remove(&plaza).is_some() {
            self.estado.generaciones.subir(entidad_descontento(plaza));
        }
        self.sincronizar_descontento(plaza, t);
    }

    pub(super) fn descontento_tras_retoma(&mut self, plaza: u64, t: Instante) {
        if self.estado.combate.descontento.remove(&plaza).is_some() {
            self.estado.generaciones.subir(entidad_descontento(plaza));
        }
        self.sincronizar_descontento(plaza, t);
    }

    pub(super) fn bandidos_del_anillo(&mut self, c: u32, t: Instante) {
        let Some(centro) = self.geografia.as_ref().and_then(|g| g.mapa.campamentos.get(c as usize).copied()) else { return };
        if self.estado.combate.anillos.get(&c).is_some_and(|&desde| t < desde) {
            return;
        }
        let cr = self.estado.reglas.economia.combate.clone();
        let cuantos = self.faltan_en_el_anillo(c);
        if cuantos == 0 {
            return;
        }
        let orilla = self.estado.reglas.economia.datos.orilla;
        let valido = |s: &Self, p: Punto| {
            s.geografia.as_ref().is_some_and(|g| g.es_tierra_firme(p) && !g.junto_al_rio(p, orilla.bandidos, &orilla)) && s.zona_en(p, None) == Zona::Ninguna && !s.en_proteccion_de_campamento(p) && !s.en_proteccion_de_avanzada(p) && !s.hay_bandidos_cerca(p)
        };
        let mut creados = vec![];
        for _ in 0..cuantos {
            let mut rng = std::mem::replace(&mut self.estado.rng, base::Rng::nuevo(0));
            let punto = punto_del_anillo(&cr, centro, &mut rng, |p| valido(self, p));
            self.estado.rng = rng;
            let Some(punto) = punto else { break };
            let nivel = if self.de_nivel_1_en_el_anillo(c) < cr.bandidos.anillo_nivel_1_minimo { 1 } else { nivel_al_azar(&cr, cr.bandidos.anillo_nivel_maximo, &mut self.estado.rng) };
            creados.push(self.poner_bandidos(punto, nivel, OrigenBandidos::Anillo(c), None, t));
        }
        let siguiente = proxima_aparicion_en_el_anillo(&cr, t);
        if !creados.is_empty() {
            self.estado.combate.anillos.insert(c, siguiente);
            self.tr.tocar(Clase::Campamento, u64::from(c));
        }
        self.programar_anillo(c, siguiente);
        for id in creados {
            self.aparecio(id, t, vec![]);
        }
    }

    fn aparecio(&mut self, id: u64, t: Instante, plazas: Vec<u64>) {
        let b = &self.estado.combate.bandidos[&id];
        let (origen, posicion, nivel) = (b.origen, b.posicion, b.nivel);
        let punto = match origen {
            OrigenBandidos::Descontento(p) => self.estado.asentamientos.get(&p).and_then(|a| self.punto_si_lo_ve(a.faccion, posicion)),
            _ => Some(posicion),
        };
        self.tr.emitir(&self.estado, EventoNucleo { codigo: Cow::Borrowed("bandidos.campamento_aparece"), en: t, ejercitos: vec![], asentamientos: plazas, punto, datos: vec![("campamento", id as i64), ("nivel", nivel as i64)], ..Default::default() });
    }

    pub(super) fn programar_acosos(&mut self, entidad: u64, plan: &Plan, entradas: Entradas) {
        let (t, radio) = (self.estado.ahora, self.estado.reglas.economia.combate.bandidos.radio_ataque_caravana);
        let es_campamento = es_entidad_bandidos(entidad);
        let clave = cola::Clave { entidad, generacion: self.estado.generaciones.actual(entidad) };
        for e in self.espacio.rejilla.encuentros_de(entidad, plan, radio, entradas, t) {
            let pareja = if es_campamento { self.atrae_bandidos(e.otra) } else { es_entidad_bandidos(e.otra) };
            if pareja {
                self.estado.cola.programar(e.instante, PRIO_BANDIDOS, clave, Carga::Encuentro { otra: e.otra, otra_generacion: e.otra_generacion });
            }
        }
    }

    pub(super) fn atrae_bandidos(&self, entidad: u64) -> bool {
        match self.cosa(entidad) {
            Some(Cosa::Caravana(k)) => matches!(k.estado, EstadoCaravana::EnTransito | EstadoCaravana::Retornando),
            Some(Cosa::Fundacion(k)) => matches!(k.situacion, SituacionFundacion::Retornando(_)),
            Some(Cosa::Columna(e)) => !e.caravanas_adjuntas.is_empty() || self.estado.fundacion.de_columna(e.id).is_some(),
            _ => false,
        }
    }

    pub(super) fn acoso_vence(&mut self, entidad: u64, otra: u64, otra_generacion: u32, t: Instante) {
        if self.estado.generaciones.actual(otra) != otra_generacion {
            return;
        }
        let (camp, presa) = if es_entidad_bandidos(entidad) { (entidad, otra) } else { (otra, entidad) };
        let idc = crate::estado_comercio::id_de_entidad(camp);
        if !es_entidad_bandidos(camp) || !self.estado.combate.bandidos.contains_key(&idc) {
            return;
        }
        if self.bloqueos().campamentos.contains(&(idc as _)) {
            return;
        }
        if es_entidad_caravana(presa) {
            let idk = crate::estado_comercio::id_de_entidad(presa);
            self.saquear(idc, Saqueado::Suelta(idk), t);
        } else if es_entidad_fundacion(presa) {
            self.acosar_fundacion(idc, crate::estado_comercio::id_de_entidad(presa), t);
        } else if self.estado.ejercitos.get(&presa).is_some_and(|e| self.columna_en_el_mapa(e) && !self.acoso_ya_jugado(idc, e.id)) {
            self.saquear(idc, Saqueado::Columna(presa), t);
        }
    }

    pub(super) fn es_presa_de_bandidos(&self, origen: OrigenBandidos, estado: EstadoCaravana, donde: Punto) -> bool {
        let inmune = match origen {
            OrigenBandidos::Fundacional(plaza) | OrigenBandidos::Descontento(plaza) => !self.en_zona(plaza, donde),
            _ => self.zona_en(donde, None) != Zona::Ninguna,
        };
        puede_acosar(&self.estado.reglas.economia.combate, estado, 0, inmune || self.en_proteccion_de_avanzada(donde), self.en_proteccion_de_campamento(donde))
    }

    pub(super) fn es_saqueable(&self, origen: OrigenBandidos, k: &Caravana, donde: Punto, t: Instante) -> bool {
        k.estado != EstadoCaravana::EnBatalla && self.es_presa_de_bandidos(origen, k.estado, donde) && total(&k.contenido) > 0 && k.protegida_hasta.is_none_or(|h| t >= h)
    }

    fn robo_de(&self, idc: u64, t: Instante) -> Option<Robo> {
        let b = self.estado.combate.bandidos.get(&idc)?;
        let saqueo = &self.estado.reglas.economia.datos.orden.saqueo;
        let robo = match b.origen {
            OrigenBandidos::Fundacional(plaza) => {
                let a = self.estado.asentamientos.get(&plaza)?;
                (t >= a.fundado_en + saqueo.fundacional_inactivo).then(|| saqueo.interiores[0].1)?
            }
            OrigenBandidos::Descontento(plaza) => {
                let efectivo = self.estado.asentamientos.get(&plaza)?.economia.orden.efectivo;
                saqueo.interiores.iter().rev().find(|(bajo_de, _)| efectivo < *bajo_de)?.1
            }
            _ => saqueo.exteriores[b.nivel.clamp(1, 5) as usize - 1],
        };
        b.ultimo_saqueo.is_none_or(|u| t >= u + robo.intervalo).then_some(robo)
    }

    fn saquear(&mut self, idc: u64, objetivo: Saqueado, t: Instante) {
        let (Some(b), Some(_)) = (self.estado.combate.bandidos.get(&idc), self.robo_de(idc, t)) else { return };
        let (nivel, origen) = (b.nivel, b.origen);
        let (donde, columna, adjuntas) = match objetivo {
            Saqueado::Suelta(k) => {
                let Some(c) = self.estado.comercio.caravana(k) else { return };
                (self.posicion_de_caravana(k, t).unwrap_or(c.posicion), None, vec![k])
            }
            Saqueado::Columna(c) => (self.estado.ejercitos[&c].posicion_en(t), Some(c), self.estado.ejercitos[&c].caravanas_adjuntas.to_vec()),
        };
        let caravanas: Vec<u64> = adjuntas.into_iter().filter(|&k| self.estado.comercio.caravana(k).is_some_and(|c| self.es_saqueable(origen, c, donde, t))).collect();
        let fundacion = self.fundacion_saqueable(origen, columna, donde);
        if caravanas.is_empty() && fundacion.is_none() {
            return;
        }
        let ap = self.apertura_de_saqueo(t, idc, columna, &caravanas, fundacion, donde);
        let batalla = self.abrir_batalla(t, ap);
        let (faccion, empieza) = (self.estado.batallas.batallas[&batalla].ticket.defensor.faccion, self.estado.batallas.batallas[&batalla].convocatoria_hasta.unwrap_or(t));
        for k in caravanas.iter().copied().chain(fundacion) {
            let origen = match self.estado.comercio.caravana(k) {
                Some(c) => c.origen as u64,
                None => match self.estado.fundacion.caravanas.get(&k).map(|x| x.origen) {
                    Some(OrigenFundacion::Plaza(a)) => a,
                    _ => 0,
                },
            };
            let plazas = vec![origen].into_iter().filter(|o| self.estado.asentamientos.contains_key(o)).collect();
            let datos = vec![("campamento", idc as i64), ("caravana", k as i64), ("origen", origen as i64), ("nivel", nivel as i64), ("batalla", batalla as i64), ("empiezaEn", empieza)];
            self.tr.emitir(&self.estado, EventoNucleo { codigo: Cow::Borrowed("bandidos.saqueo_convocado"), en: t, ejercitos: columna.into_iter().collect(), asentamientos: plazas, punto: Some(donde), datos, facciones: faccion.into_iter().collect(), ..Default::default() });
        }
    }

    fn fundacion_saqueable(&self, origen: OrigenBandidos, columna: Option<u64>, donde: Punto) -> Option<u64> {
        columna.and_then(|c| self.estado.fundacion.de_columna(c)).filter(|_| self.es_presa_de_bandidos(origen, EstadoCaravana::Adjunta, donde))
    }

    fn objetivo_del_saqueo(&self, b: &Batalla) -> (Option<u64>, Vec<u64>) {
        let caravanas: Vec<u64> = b.bloqueo.caravanas.iter().copied().filter(|&k| self.estado.comercio.caravana(k).is_some()).collect();
        let lleva = |c: u64| self.estado.ejercitos.get(&c).is_some_and(|e| caravanas.iter().any(|k| e.caravanas_adjuntas.contains(k))) || self.estado.fundacion.de_columna(c).is_some_and(|x| b.bloqueo.caravanas.contains(&x));
        let columna = b.bloqueo.ejercitos.iter().copied().find(|&c| lleva(c));
        (columna, caravanas)
    }

    // shortcut: si al acabar el campamento ya no puede robar el saqueo se anula sin consecuencias, mejorar si pasa a menudo.
    pub(super) fn saqueo_con_numeros(&mut self, t: Instante, b: &Batalla) -> bool {
        let Some(idc) = b.bloqueo.campamento.map(u64::from).filter(|i| self.estado.combate.bandidos.contains_key(i)) else { return false };
        let (columna, caravanas) = self.objetivo_del_saqueo(b);
        let Some(robo) = self.robo_de(idc, t) else { return false };
        let (nivel, origen) = (self.estado.combate.bandidos[&idc].nivel, self.estado.combate.bandidos[&idc].origen);
        let (objetivo, propias) = match (columna, caravanas.first()) {
            (Some(c), _) => (Saqueado::Columna(c), vec![c]),
            (None, Some(&k)) => (Saqueado::Suelta(k), self.columnas_de_la_escolta(k)),
            (None, None) => return false,
        };
        let unidas: Vec<u64> = b.bloqueo.ejercitos.iter().copied().filter(|c| !propias.contains(c)).collect();
        let fundacion = self.fundacion_saqueable(origen, columna, b.punto);
        let d = self.decidir_el_saqueo(nivel, &objetivo, &caravanas, &unidas, t);
        let gana_el_bandido = d.gana_el_bandido;
        self.cerrar_el_saqueo(idc, columna, &caravanas, fundacion, b.punto, Some(robo), d, t);
        gana_el_bandido
    }

    // shortcut: si se agota el tiempo y el campamento ya no puede robar el saqueo se anula sin consecuencias, mejorar si pasa a menudo.
    pub(super) fn cerrar_saqueo_de_batalla(&mut self, t: Instante, b: &Batalla, gana_el_bandido: bool, defensores: Vec<u64>, bajas: i64, carros: Option<&[(u64, usize, Lado)]>) {
        let Some(idc) = b.bloqueo.campamento.map(u64::from).filter(|i| self.estado.combate.bandidos.contains_key(i)) else { return };
        let (columna, caravanas) = self.objetivo_del_saqueo(b);
        if let Some(carros) = carros {
            let botin = columna.map_or(Botin::Caravana(caravanas.first().copied().unwrap_or(0)), Botin::Columna);
            let d = Decision { gana_el_bandido, directo: false, poder_bandido: 0, defensa: 0, bajas, defensores, botin, faccion: b.ticket.defensor.faccion, avisados: vec![] };
            return self.cerrar_saqueo_por_carros(idc, b, columna, carros, d, t);
        }
        let robo = self.robo_de(idc, t);
        if gana_el_bandido && robo.is_none() {
            return;
        }
        let fundacion = self.fundacion_saqueable(self.estado.combate.bandidos[&idc].origen, columna, b.punto);
        let botin = columna.map_or(Botin::Caravana(caravanas.first().copied().unwrap_or(0)), Botin::Columna);
        let d = Decision { gana_el_bandido, directo: false, poder_bandido: 0, defensa: 0, bajas, defensores, botin, faccion: b.ticket.defensor.faccion, avisados: vec![] };
        self.cerrar_el_saqueo(idc, columna, &caravanas, fundacion, b.punto, robo, d, t);
    }

    fn cerrar_saqueo_por_carros(&mut self, idc: u64, b: &Batalla, columna: Option<u64>, carros: &[(u64, usize, Lado)], d: Decision, t: Instante) {
        let Contexto::SaqueoCaravana { nivel, caravanas, .. } = &b.ticket.contexto else { return };
        let proteccion = self.estado.reglas.economia.datos.orden.saqueo.proteccion;
        for k in caravanas {
            let perdidos = carros.iter().filter(|&&(c, _, l)| c == k.id && l != k.lado).count() as i64;
            let (codigo, plazas, mut datos) = if k.clase == ClaseCaravana::Fundacion {
                let plazas = match self.estado.fundacion.caravanas.get(&k.id).map(|x| x.origen) {
                    Some(OrigenFundacion::Plaza(a)) if self.estado.asentamientos.contains_key(&a) => vec![a],
                    _ => vec![],
                };
                if perdidos > 0 {
                    self.contar(t, tecnologia::contador::Delta::uno(tecnologia::Contador::CaravanasDestruidasOCapturadas));
                }
                (if perdidos > 0 { "bandidos.caravana_interceptada" } else { "bandidos.caravana_escapa" }, plazas, vec![])
            } else {
                let origen = self.estado.comercio.caravana(k.id).map_or(0, |c| c.origen as u64);
                if perdidos > 0 {
                    self.agraviar(origen, asentamiento::orden::Agravio::CaravanaDestruida, t);
                }
                if let Some(i) = self.estado.comercio.posicion_caravana(k.id).filter(|_| d.gana_el_bandido) {
                    self.estado.comercio.flota[i].protegida_hasta = Some(t + proteccion);
                    self.tr.tocar(Clase::Caravana, k.id);
                }
                let plazas = vec![origen].into_iter().filter(|o| self.estado.asentamientos.contains_key(o)).collect();
                (if d.gana_el_bandido { "bandidos.caravana_saqueada" } else { "bandidos.saqueo_rechazado" }, plazas, vec![("origen", origen as i64), ("nivel", i64::from(*nivel))])
            };
            datos.splice(0..0, [("campamento", idc as i64), ("caravana", k.id as i64)]);
            datos.extend([("carrosPerdidos", perdidos), ("bajasEscolta", d.bajas)]);
            let ev = EventoNucleo { codigo: Cow::Borrowed(codigo), en: t, ejercitos: columna.into_iter().collect(), asentamientos: plazas, punto: Some(b.punto), datos, ..Default::default() };
            self.tr.emitir(&self.estado, ev);
        }
        if d.gana_el_bandido {
            self.saqueo_resuelto(idc, t);
        } else {
            self.bandidos_vencidos(t, idc, &d.defensores, d.botin, d.faccion, b.punto);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn cerrar_el_saqueo(&mut self, idc: u64, columna: Option<u64>, caravanas: &[u64], fundacion: Option<u64>, donde: Punto, robo: Option<Robo>, d: Decision, t: Instante) {
        let Some(nivel) = self.estado.combate.bandidos.get(&idc).map(|b| b.nivel) else { return };
        for &k in caravanas {
            let origen = self.estado.comercio.caravana(k).map_or(0, |c| c.origen as u64);
            let plazas = vec![origen].into_iter().filter(|o| self.estado.asentamientos.contains_key(o)).collect();
            let mut datos = vec![("campamento", idc as i64), ("caravana", k as i64), ("origen", origen as i64), ("nivel", nivel as i64)];
            let codigo = if let (true, Some(robo)) = (d.gana_el_bandido, robo) {
                let robado = self.robar(t, k, robo);
                datos.extend([("porcentaje", robo.porcentaje), ("robado", robado), ("directo", i64::from(d.directo)), ("bajasEscolta", d.bajas)]);
                "bandidos.caravana_saqueada"
            } else {
                datos.extend([("poderBandido", d.poder_bandido), ("defensa", d.defensa), ("bajasEscolta", d.bajas)]);
                "bandidos.saqueo_rechazado"
            };
            let ev = EventoNucleo { codigo: Cow::Borrowed(codigo), en: t, ejercitos: columna.into_iter().collect(), asentamientos: plazas, punto: Some(donde), datos, heroes: d.avisados.clone(), ..Default::default() };
            self.tr.emitir(&self.estado, ev);
        }
        if let (Some(x), Some(columna)) = (fundacion, columna) {
            let plazas = match self.estado.fundacion.caravanas.get(&x).map(|k| k.origen) {
                Some(OrigenFundacion::Plaza(a)) if self.estado.asentamientos.contains_key(&a) => vec![a],
                _ => vec![],
            };
            let datos = vec![("campamento", idc as i64), ("caravana", x as i64), ("poderBandido", d.poder_bandido), ("defensa", d.defensa), ("bajasEscolta", d.bajas)];
            let codigo = if d.gana_el_bandido { "bandidos.caravana_interceptada" } else { "bandidos.caravana_escapa" };
            self.tr.emitir(&self.estado, EventoNucleo { codigo: Cow::Borrowed(codigo), en: t, ejercitos: vec![columna], asentamientos: plazas, punto: Some(donde), datos, ..Default::default() });
            if d.gana_el_bandido {
                self.contar(t, tecnologia::contador::Delta::uno(tecnologia::Contador::CaravanasDestruidasOCapturadas));
                let antes = self.velocidad_antes(columna);
                self.caer_fundacion(t, x, combate::caravana::Modalidad::Disputa);
                self.recomponer_por_fundacion(columna, t, antes);
            }
        }
        if d.gana_el_bandido {
            self.saqueo_resuelto(idc, t);
        } else {
            self.bandidos_vencidos(t, idc, &d.defensores, d.botin, d.faccion, donde);
        }
    }

    fn decidir_el_saqueo(&mut self, nivel: u8, objetivo: &Saqueado, caravanas: &[u64], unidas: &[u64], t: Instante) -> Decision {
        let cr = self.estado.reglas.economia.combate.clone();
        match *objetivo {
            Saqueado::Suelta(idk) => {
                let origen = self.estado.comercio.caravana(idk).map_or(0, |k| k.origen as u64);
                let faccion = self.estado.asentamientos.get(&origen).map(|a| a.faccion);
                let mut escolta = self.escolta_en_combate(idk);
                let unidos = self.tropa_de_columnas(unidas, t, cr.batalla.capacidad_resto);
                escolta.extend(unidos.escuadras);
                let mut defensores = self.defensores_de_la_caravana(idk, &escolta);
                defensores.extend(unidos.heroes.iter().copied());
                defensores.sort_unstable();
                defensores.dedup();
                if !escolta.iter().any(Escuadra::con_soldados) {
                    return Decision { gana_el_bandido: true, directo: true, poder_bandido: 0, defensa: 0, bajas: 0, defensores, botin: Botin::Caravana(idk), faccion, avisados: vec![] };
                }
                let a = resolver_acoso(&cr, nivel, Defensa::Escolta(&mut escolta), &mut self.estado.rng);
                self.experiencia_de_bando(t, &mut escolta, &a.bajas_escolta, &unidos.heroes, Rival::Bandidos(nivel), !a.gana_el_bandido);
                let columnas = self.columnas_de(&escolta);
                self.participacion_de_batalla(&[origen], &unidos.heroes, &[]);
                self.participacion_sin_heroe(t, origen, &defensores, &unidos.heroes);
                self.tras_batalla(t, &Desenlace { atacados: &[Objetivo::Caravana(idk)], atacantes: &[], defensores: &defensores, tropa_defensora: &[], gana_atacante: a.gana_el_bandido, empate: false, jugada: false, nivel_bandidos: Some(nivel) });
                self.volcar_escuadras(&escolta);
                self.recomponer_tras_bajas(&columnas, t);
                let avisados = std::mem::take(&mut self.tr.duenos_de_cedidas);
                let bajas = a.bajas_escolta.iter().map(|b| b.antes - b.despues).sum();
                Decision { gana_el_bandido: a.gana_el_bandido, directo: false, poder_bandido: a.poder_bandido, defensa: a.defensa, bajas, defensores, botin: Botin::Caravana(idk), faccion, avisados }
            }
            Saqueado::Columna(columna) => {
                let todas: Vec<u64> = std::iter::once(columna).chain(unidas.iter().copied()).collect();
                let mut tropa = self.tropa_de_columnas(&todas, t, cr.batalla.capacidad_resto);
                let columnas = self.columnas_de(&tropa.escuadras);
                let participantes: Vec<u64> = todas.iter().flat_map(|c| Self::participantes_de(&self.estado.ejercitos[c])).collect();
                let e = resolver_emboscada(&cr, nivel, Bando { escuadras: &mut tropa.escuadras, heroes: &tropa.heroes }, &mut self.estado.rng);
                self.experiencia_de_bando(t, &mut tropa.escuadras, &e.bajas, &tropa.heroes, Rival::Bandidos(nivel), !e.gana_el_bandido);
                self.volcar_escuadras(&tropa.escuadras);
                self.recomponer_tras_bajas(&columnas, t);
                let origenes: Vec<u64> = caravanas.iter().filter_map(|&k| self.estado.comercio.caravana(k)).map(|k| k.origen as u64).collect();
                self.participacion_de_batalla(&origenes, &participantes, &[]);
                self.avance_de_heroes(t, &participantes, "batallas", 1);
                let atacados: Vec<Objetivo> = caravanas.iter().map(|&k| Objetivo::Caravana(k)).collect();
                self.tras_batalla(t, &Desenlace { atacados: &atacados, atacantes: &[], defensores: &participantes, tropa_defensora: &[], gana_atacante: e.gana_el_bandido, empate: false, jugada: false, nivel_bandidos: Some(nivel) });
                let faccion = self.estado.ejercitos[&columna].columna.faccion;
                Decision { gana_el_bandido: e.gana_el_bandido, directo: false, poder_bandido: e.poder_bandido, defensa: e.defensa, bajas: caidos(&e.bajas), defensores: tropa.heroes, botin: Botin::Columna(columna), faccion, avisados: vec![] }
            }
        }
    }

    fn robar(&mut self, t: Instante, k: u64, robo: Robo) -> Mil {
        let proteccion = self.estado.reglas.economia.datos.orden.saqueo.proteccion;
        let Some(i) = self.estado.comercio.posicion_caravana(k) else { return 0 };
        let c = &mut self.estado.comercio.flota[i];
        let origen = c.origen as u64;
        let robado = c.perder_fraccion_de_carga(robo.porcentaje);
        c.protegida_hasta = Some(t + proteccion);
        c.apuntar_robo(t, &robado);
        self.tr.tocar(Clase::Caravana, k);
        if total(&robado) > 0 {
            self.agraviar(origen, asentamiento::orden::Agravio::CaravanaSaqueada, t);
        }
        total(&robado)
    }

    fn saqueo_resuelto(&mut self, idc: u64, t: Instante) {
        if let Some(b) = self.estado.combate.bandidos.get_mut(&idc) {
            b.ultimo_saqueo = Some(t);
            self.tr.tocar(Clase::Bandidos, idc);
        }
    }

    pub(super) fn bandidos_vencidos(&mut self, t: Instante, idc: u64, heroes: &[u64], botin: Botin, faccion: Option<u32>, donde: Punto) {
        let Some((nivel, origen)) = self.estado.combate.bandidos.get(&idc).map(|b| (b.nivel, b.origen)) else { return };
        let (recursos, monedas) = self.botin_de_los_heroes(heroes.iter().copied(), origen, nivel, t);
        let cogido = match botin {
            Botin::Columna(c) => self.cargar_botin_en(c, &recursos),
            Botin::Caravana(k) => self.cargar_botin_en_caravana(k, &recursos),
        };
        self.destruir_bandidos(idc, t);
        self.experiencia_de_bandidos(t, faccion);
        self.contar(t, tecnologia::contador::Delta::uno(tecnologia::Contador::BandidosCampamentosDestruidos));
        self.avance_de_bandidos(t, idc, heroes);
        if let Some(f) = faccion {
            self.avance(t, Dueno::Faccion(f), "bandidos", 1);
        }
        let ejercitos = match botin {
            Botin::Columna(c) => vec![c],
            Botin::Caravana(_) => vec![],
        };
        self.tr.emitir(&self.estado, EventoNucleo { codigo: Cow::Borrowed("bandidos.campamento_vencido"), en: t, ejercitos, asentamientos: vec![], punto: Some(donde), datos: [("campamento", idc as i64), ("nivel", nivel as i64)].into_iter().chain(datos_del_botin(&cogido, monedas)).collect(), ..Default::default() });
    }

    fn cargar_botin_en_caravana(&mut self, k: u64, botin: &Mercancia) -> Mercancia {
        let flota = self.estado.reglas.economia.comercio.flota.clone();
        let Some(i) = self.estado.comercio.posicion_caravana(k) else { return Mercancia::new() };
        let c = &mut self.estado.comercio.flota[i];
        let capacidad = c.capacidad(&flota);
        let cogido = combate::botin::cargar_botin(&mut c.contenido, botin, capacidad);
        self.tr.tocar(Clase::Caravana, k);
        cogido
    }

    fn acosar_fundacion(&mut self, idc: u64, x: u64, t: Instante) {
        let (Some(b), Some(k)) = (self.estado.combate.bandidos.get(&idc), self.estado.fundacion.caravanas.get(&x)) else { return };
        let (nivel, origen, de_bandidos) = (b.nivel, k.origen, b.origen);
        let SituacionFundacion::Retornando(_) = k.situacion else { return };
        let donde = k.posicion_en(t);
        if !self.es_presa_de_bandidos(de_bandidos, EstadoCaravana::Retornando, donde) || self.robo_de(idc, t).is_none() {
            return;
        }
        let cr = self.estado.reglas.economia.combate.clone();
        let acoso = resolver_acoso(&cr, nivel, Defensa::Base, &mut self.estado.rng);
        let plazas = match origen {
            OrigenFundacion::Plaza(a) if self.estado.asentamientos.contains_key(&a) => vec![a],
            _ => vec![],
        };
        let datos = vec![("campamento", idc as i64), ("caravana", x as i64), ("poderBandido", acoso.poder_bandido), ("defensa", acoso.defensa), ("bajasEscolta", 0)];
        self.tr.emitir(&self.estado, EventoNucleo { codigo: Cow::Borrowed(if acoso.gana_el_bandido { "bandidos.caravana_interceptada" } else { "bandidos.caravana_escapa" }), en: t, ejercitos: vec![], asentamientos: plazas, punto: Some(donde), datos, ..Default::default() });
        if acoso.gana_el_bandido {
            self.contar(t, tecnologia::contador::Delta::uno(tecnologia::Contador::CaravanasDestruidasOCapturadas));
            self.caer_fundacion(t, x, combate::caravana::Modalidad::Disputa);
        }
        self.saqueo_resuelto(idc, t);
    }

    pub(super) fn colocar_bandidos(&mut self, t: Instante, posicion: Punto, nivel: u8) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        if !(1..=5).contains(&nivel) {
            return Err(Respuesta::rechazo(rechazos::BANDIDOS_NIVEL_INVALIDO, "el nivel de un campamento de bandidos va de 1 a 5", v));
        }
        if self.zona_en(posicion, None) != Zona::Ninguna || self.en_proteccion_de_campamento(posicion) || self.en_proteccion_de_avanzada(posicion) {
            return Err(Respuesta::rechazo(rechazos::BANDIDOS_SOBRE_UNA_ZONA, "los bandidos no actúan dentro de una zona de influencia ni junto a un campamento de mercenarios o una avanzada", v));
        }
        let id = self.poner_bandidos(posicion, nivel, OrigenBandidos::Admin, None, t);
        self.aparecio(id, t, vec![]);
        Ok(vec![id])
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use super::super::pueblos::pruebas::alrededor;
    use super::super::tomada::pruebas::dos_plazas;
    use crate::{Ajustes, Arranque, Reglas};
    use asentamiento::avanzadas::{Avanzada, Estado, Etapa};
    use asentamiento::orden::Incidente;
    use contrato::v1::GrafoNavegacion;
    use rutas::Rutas;
    use std::sync::Arc;

    #[test]
    fn una_avanzada_protege_su_radio_de_los_bandidos_salvo_ocupada() {
        let rutas = Arc::new(Rutas::desde_grafo(&GrafoNavegacion::default()));
        let mut n = Nucleo::nuevo(Arranque { reglas: Reglas::default(), ajustes: Ajustes::default(), semilla: 1, inicio: 0, rutas, mundo_hash: "h".into(), mundo: None });
        let donde = Punto::new(100_000, 100_000);
        let a_tantas = |u: i64| Punto::new(donde.x + u * 1000, donde.y);
        let presa = |n: &Nucleo, p: Punto| n.es_presa_de_bandidos(OrigenBandidos::Admin, EstadoCaravana::EnTransito, p);
        for (etapa, radio) in [(Etapa::Atalaya, 5), (Etapa::Fuerte, 7), (Etapa::Ciudadela, 10)] {
            let avanzada = Avanzada { id: 1, posicion: donde, etapa, estado: Estado::Operativa, obra: None, almacen: asentamiento::Almacen::nuevo(0), incidente: None };
            n.estado.combate.huerfanas.insert(1, avanzada);
            assert_eq!((presa(&n, a_tantas(radio)), presa(&n, a_tantas(radio + 1))), (false, true), "{etapa:?}");
            assert!(n.colocar_bandidos(0, a_tantas(radio), 1).is_err(), "ahí no nace ninguno");
        }
        n.estado.combate.huerfanas.get_mut(&1).unwrap().incidente = Some(Incidente::Ocupacion { desde: 0, gravedad: 1, nivel_plaza: 2 });
        assert!(presa(&n, donde) && n.colocar_bandidos(0, donde, 1).is_ok(), "ocupada por los rebeldes no protege");
    }

    #[test]
    fn los_bandidos_de_fuera_nacen_lejos_de_la_tierra_de_una_ciudad_y_no_de_su_radio() {
        let Some((mut n, a, _)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        let centro = n.estado.asentamientos[&a].posicion;
        n.estado.asentamientos.get_mut(&a).expect("existe").radio = 1_000;
        n.estado.combate.bandidos.clear();
        let margen = n.estado.reglas.economia.combate.bandidos.margen_zona_plaza;
        let (_, bosque) = n.bosque_libre_mas_cercano(centro).expect("hay bosques");
        assert!(alrededor(bosque, 0, margen - 1_000).all(|p| !n.en_zona(a, p)), "a {} de la ciudad", bosque.dist(centro));
    }

    #[test]
    fn el_descontento_encuentra_sitio_aunque_la_provincia_no_llegue_a_su_radio() {
        let Some((mut n, a, _)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        n.estado.combate.bandidos.clear();
        n.estado.asentamientos.get_mut(&a).expect("existe").radio = 200_000;
        let p = n.sitio_de_descontento(a).expect("hay sitio");
        assert!(n.en_zona(a, p));
    }

    #[test]
    fn el_campamento_de_descontento_solo_dice_donde_esta_si_la_duena_lo_ve() {
        let Some((mut n, a, _)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        let centro = n.estado.asentamientos[&a].posicion;
        for (distancia, se_ve) in [(10_000, true), (90_000, false)] {
            let donde = alrededor(centro, distancia, distancia).find(|&p| Mirada::de(&n, Perspectiva::Faccion(1)).ve(p) == se_ve).expect("sitio");
            n.tr.eventos.clear();
            let id = n.poner_bandidos(donde, 1, OrigenBandidos::Descontento(a), None, 0);
            n.aparecio(id, 0, vec![a]);
            n.dispersar_descontento(a, id, 0);
            let puntos: Vec<_> = n.tr.eventos.iter().map(|e| e.punto).collect();
            assert_eq!(puntos, [se_ve.then_some(donde); 2], "{distancia}");
            n.tr.eventos.clear();
            n.estado.combate.bandidos.clear();
            n.poner_bandidos(donde, 1, OrigenBandidos::Descontento(a), None, 0);
            n.bandidos_de_plaza_arruinada(a, 1, 0);
            assert_eq!(n.tr.eventos.iter().map(|e| e.punto).collect::<Vec<_>>(), [se_ve.then_some(donde)], "{distancia}");
        }
    }
}

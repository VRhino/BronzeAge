use super::*;
use asentamiento::avanzadas::Avanzada;
use asentamiento::pueblos::{Pueblo, Sitio};
use militar::convocatoria::Lugar;
use crate::estado_comercio::Trazado;

const DIRECCIONES: [(i64, i64); 16] = [
    (0, -1000), (-383, -924), (-707, -707), (-924, -383), (-1000, 0), (-924, 383), (-707, 707), (-383, 924),
    (0, 1000), (383, 924), (707, 707), (924, 383), (1000, 0), (924, -383), (707, -707), (383, -924),
];

impl Nucleo {
    pub fn radio_de_plaza(&self, a: &crate::estado::Asentamiento) -> Mil {
        self.estado.reglas.economia.datos.tamanos.plaza(a.nivel(), !a.economia.recintos.is_empty())
    }

    pub(crate) fn radio_de_pueblo(&self, p: &Pueblo) -> Mil {
        let t = &self.estado.reglas.economia.datos.tamanos;
        match p.sitio {
            Sitio::Nodo(_) => t.pueblo,
            Sitio::Punto { .. } => t.aldea(p.nivel),
        }
    }

    pub(crate) fn radio_de_avanzada(&self, v: &Avanzada) -> Mil {
        self.estado.reglas.economia.datos.tamanos.avanzada(v.etapa.indice() as u32 + 1)
    }

    pub(crate) fn radio_de_campamento(&self) -> Mil {
        self.estado.reglas.economia.datos.tamanos.campamento_mercenarios
    }

    pub(crate) fn huella_de(&self, lugar: Lugar) -> Option<(Punto, Mil)> {
        match lugar {
            Lugar::Asentamiento(a) => self.estado.asentamientos.get(&(a as u64)).map(|a| (a.posicion, self.radio_de_plaza(a))),
            Lugar::Campamento(c) => self.puerta_de_campamento(c).map(|p| (p, self.radio_de_campamento())),
        }
    }

    pub(crate) fn a_la_puerta(&self, centro: Punto, radio: Mil, pos: Punto) -> bool {
        pos.dist(centro) <= radio + self.radio_puerta() && !self.otra_orilla(centro)(pos)
    }

    pub(crate) fn a_la_puerta_de(&self, lugar: Lugar, pos: Punto) -> bool {
        self.huella_de(lugar).is_some_and(|(c, r)| self.a_la_puerta(c, r, pos))
    }

    pub(crate) fn en_la_puerta_de_plaza(&self, a: &crate::estado::Asentamiento, pos: Punto) -> bool {
        self.a_la_puerta(a.posicion, self.radio_de_plaza(a), pos)
    }

    pub(crate) fn desde_el_borde(centro: Punto, radio: Mil, pos: Punto) -> Mil {
        (pos.dist(centro) - radio).max(0)
    }

    pub fn radio_en(&self, centro: Punto) -> Mil {
        self.huellas_del_mapa().find(|&(c, _)| c == centro).map_or(0, |(_, r)| r)
    }

    fn huellas_del_mapa(&self) -> impl Iterator<Item = (Punto, Mil)> + '_ {
        let nodos = self.geografia.as_ref().map_or(&[][..], |g| &g.mapa.nodos[..]);
        let plazas = self.estado.asentamientos.values().map(|a| (a.posicion, self.radio_de_plaza(a)));
        let pueblos = self.estado.asentamientos.values().flat_map(|a| a.economia.pueblos.iter()).filter_map(move |p| crate::economia::posicion_de_pueblo(nodos, p).map(|pos| (pos, self.radio_de_pueblo(p))));
        let avanzadas = self.estado.asentamientos.values().flat_map(|a| a.economia.avanzadas.iter()).chain(self.estado.combate.huerfanas.values()).map(|v| (v.posicion, self.radio_de_avanzada(v)));
        let campamentos = self.geografia.iter().flat_map(|g| g.mapa.campamentos.iter().map(|&c| (c, self.radio_de_campamento())));
        plazas.chain(pueblos).chain(avanzadas).chain(campamentos)
    }

    pub(crate) fn huella_que_contiene(&self, p: Punto) -> Option<(Punto, Mil)> {
        self.huellas_del_mapa().filter(|&(c, r)| p.dist2(c) <= (r as i128) * (r as i128)).min_by_key(|&(c, _)| (p.dist2(c), c.x, c.y))
    }

    pub(crate) fn destino_de_marcha(&self, destino: Punto) -> Punto {
        match self.huella_que_contiene(destino) {
            Some((c, r)) if c != destino => {
                let d = destino.dist(c).max(1);
                Punto::new(c.x + (destino.x - c.x) * r / d, c.y + (destino.y - c.y) * r / d)
            }
            _ => destino,
        }
    }

    pub(crate) fn cortar_en_el_contorno(&self, camino: rutas::Camino, destino: Punto) -> rutas::Camino {
        let Some((c, r)) = self.huella_que_contiene(destino) else { return camino };
        let otra = self.otra_orilla(c);
        let desde = camino.puntos.iter().rposition(|&p| otra(p)).map_or(0, |k| k + 1);
        let se_pisa = |k: &rutas::Camino| self.geografia.as_ref().is_none_or(|g| k.puntos.last().is_some_and(|&p| g.transitable(p)));
        let en_la_puerta = (r..=r + self.radio_puerta()).step_by(50).map(|r| camino.clone().hasta_el_contorno_desde(desde, c, r)).find(se_pisa);
        en_la_puerta.unwrap_or_else(|| camino.hasta_el_contorno_desde(desde, c, r))
    }

    pub(crate) fn salida_de(&self, lugar: Lugar) -> Option<Punto> {
        self.huella_de(lugar).map(|(c, r)| self.salida_en(c, r))
    }

    pub(crate) fn salida_en(&self, c: Punto, r: Mil) -> Punto {
        let en = |&(dx, dy): &(i64, i64)| Punto::new(c.x + dx * r / 1000, c.y + dy * r / 1000);
        let otra = self.otra_orilla(c);
        DIRECCIONES.iter().map(en).find(|&p| self.geografia.as_ref().is_none_or(|g| g.transitable(p)) && !otra(p)).unwrap_or_else(|| en(&DIRECCIONES[0]))
    }

    pub fn al_borde(&self, centro: Punto) -> Punto {
        self.salida_en(centro, self.radio_en(centro))
    }

    pub(crate) fn opciones_de_columna(&self, faccion: Option<u32>, origen: Punto, destino: Punto) -> rutas::Opciones {
        let factor = self.estado.reglas.economia.militar.movimiento.factor_paso_por_plaza;
        let discos = self.estado.asentamientos.values().map(|a| (a.posicion, self.radio_de_plaza(a))).filter(|&(_, r)| r > 0).collect();
        // shortcut: la atracción de los caminos se rehace en cada marcha, guardarla en la caché si la red crece y pesa.
        let camino = self.estado.reglas.economia.comercio.navegacion.factor_camino;
        let red = &self.estado.comercio.red;
        let atraccion = red.aristas().next().map(|_| std::sync::Arc::new(rutas::Atraccion { pesos: red.aristas().map(|&a| (a, 1)).collect(), por_peso: asentamiento::datos::UNO - camino, minimo: camino }));
        rutas::Opciones { puentes: self.puentes_para(faccion, false, origen, destino), atraccion, estorbos: Some(std::sync::Arc::new(rutas::Estorbos { discos, factor })), ..rutas::Opciones::de_columna() }
    }

    pub(crate) fn trazado_entre_contornos(&self, tz: &Trazado, inicio: (Punto, Mil), fin: (Punto, Mil)) -> Trazado {
        let espaciado = 1;
        let camino = rutas::Camino { puntos: tz.puntos.clone(), costes: tz.costes.clone(), nodos: Vec::new(), espaciado };
        let ultimo_de_la_otra = |puntos: &[Punto], centro| {
            let otra = self.otra_orilla(centro);
            puntos.iter().rposition(|&p| otra(p)).map_or(0, |k| k + 1)
        };
        let k = ultimo_de_la_otra(&camino.puntos, fin.0);
        let hasta_fin = camino.hasta_el_contorno_desde(k, fin.0, fin.1);
        let mut al_reves = rutas::Camino { puntos: hasta_fin.puntos.iter().rev().copied().collect(), costes: hasta_fin.costes.iter().rev().copied().collect(), nodos: Vec::new(), espaciado };
        let k = ultimo_de_la_otra(&al_reves.puntos, inicio.0);
        al_reves = al_reves.hasta_el_contorno_desde(k, inicio.0, inicio.1);
        let (puntos, costes): (Vec<Punto>, Vec<i64>) = (al_reves.puntos.into_iter().rev().collect(), al_reves.costes.into_iter().rev().collect());
        if puntos.len() < 2 {
            return tz.clone();
        }
        let quitado = comercio::viaje::longitud_ruta(&hasta_fin.puntos) - comercio::viaje::longitud_ruta(&puntos);
        let largo = comercio::viaje::longitud_ruta(&puntos);
        let paradas = tz.paradas.iter().map(|&(c, d)| (c, d - quitado)).filter(|&(_, d)| (0..=largo).contains(&d)).collect();
        Trazado { puntos, costes, paradas }
    }

    pub(crate) fn estancia_en_plaza(&self, carros_con_animal: usize) -> i64 {
        let e = &self.estado.reglas.economia.comercio.encargo;
        (e.tiempo_descarga * carros_con_animal as i64).max(e.parada_minima)
    }
}

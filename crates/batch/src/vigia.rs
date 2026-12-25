use base::Instante;
use nucleo::Nucleo;
use std::collections::BTreeMap;

const DIA: i64 = 24 * 60 * base::MS_POR_MINUTO;

#[derive(Clone, Copy, Debug)]
pub struct Viaje {
    pub origen: u64,
    pub destino: u64,
    pub dura_ms: i64,
    pub carga: i64,
    pub peajes: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Compra {
    pub veces: u64,
    pub unidades: i64,
    pub oro: i64,
}

#[derive(Default)]
pub struct Vigia {
    visto: u64,
    pub huecos: u64,
    pub hechos: BTreeMap<String, u64>,
    pub envios_dados: Vec<Instante>,
    pub envios_cumplidos: Vec<(Instante, Instante)>,
    pub envios_entre_facciones: u64,
    pub tratos_de_caravana: u64,
    abiertos: BTreeMap<u64, (Instante, bool)>,
    pub viajes: Vec<Viaje>,
    en_ruta: BTreeMap<u64, (Instante, u64, u64, u32)>,
    pub peajes_pagados: BTreeMap<u32, (u64, i64)>,
    pub peajes_cobrados: BTreeMap<u32, (u64, i64)>,
    pub peajes_oro: i64,
    pub comision: i64,
    pub valor_entregado: i64,
    pub recargo: i64,
    pub carga_entregada: i64,
    pub perdido_en_entrega: i64,
    pub volcado_en_casa: i64,
    pub perdido_en_casa: i64,
    pub compras: BTreeMap<usize, Compra>,
    pub compras_residente: u64,
    pub oro_de_compras: i64,
    pub acarreo_sacado: i64,
    pub acarreo_carga: i64,
    pub acarreo_perdido: i64,
    pub pueblos_marcados: BTreeMap<u64, Instante>,
    pub pueblos_completados: BTreeMap<u64, Instante>,
    acarreo_de_pueblo: std::collections::BTreeSet<u64>,
    pub ruinas: BTreeMap<u64, Instante>,
    pub compras_de_residentes: BTreeMap<(u64, i64, usize), i64>,
    pub animales_comprados: u64,
}

fn dato(datos: &[(&'static str, i64)], clave: &str) -> i64 {
    datos.iter().find(|(k, _)| *k == clave).map_or(0, |&(_, v)| v)
}

impl Vigia {
    pub fn n(&self, codigo: &str) -> u64 {
        self.hechos.get(codigo).copied().unwrap_or(0)
    }

    pub fn leer(&mut self, n: &Nucleo, faccion_de: &dyn Fn(u64) -> Option<u32>) {
        let Some(cambios) = n.cambios_desde(self.visto) else {
            self.huecos += n.version() - self.visto;
            self.visto = n.version();
            return;
        };
        for c in cambios {
            for e in &c.eventos {
                self.hecho(&e.codigo, e.en, &e.asentamientos, &e.datos, faccion_de);
            }
            self.visto = c.version;
        }
    }

    fn hecho(&mut self, codigo: &str, t: Instante, plazas: &[u64], datos: &[(&'static str, i64)], faccion_de: &dyn Fn(u64) -> Option<u32>) {
        *self.hechos.entry(codigo.to_string()).or_insert(0) += 1;
        let caravana = dato(datos, "caravana") as u64;
        match codigo {
            "comercio.encargo_dado" => {
                let entre = plazas.first().and_then(|&p| faccion_de(p)) != plazas.get(1).and_then(|&p| faccion_de(p));
                self.envios_dados.push(t);
                self.abiertos.insert(caravana, (t, entre));
            }
            "comercio.encargo_terminado" => {
                if let Some((dado, entre)) = self.abiertos.remove(&caravana).filter(|_| dato(datos, "motivo") == 0) {
                    self.envios_cumplidos.push((dado, t));
                    self.envios_entre_facciones += entre as u64;
                }
            }
            "mercado.comercio_en_plaza" => self.tratos_de_caravana += datos.iter().any(|(k, _)| *k == "caravana") as u64,
            "comercio.caravana_descarga" => {
                let entra: i64 = datos.iter().filter(|(k, _)| !["caravana", "plaza", "tirado", "aBordo", "carros", "finPaso"].contains(k)).map(|&(_, v)| v).sum();
                self.carga_entregada += entra;
                self.perdido_en_entrega += dato(datos, "tirado");
                if let Some((sale, origen, destino, peajes)) = self.en_ruta.remove(&caravana) {
                    self.viajes.push(Viaje { origen, destino, dura_ms: t - sale, carga: entra, peajes });
                }
            }
            "comercio.caravana_sale" => {
                self.en_ruta.insert(caravana, (t, plazas[0], plazas.get(1).copied().unwrap_or(plazas[0]), 0));
            }
            "comercio.caravana_llega" => {
                self.comision += dato(datos, "comision");
                self.valor_entregado += dato(datos, "valor");
                self.recargo += dato(datos, "recargo");
                self.carga_entregada += dato(datos, "carga");
                self.perdido_en_entrega += dato(datos, "perdido");
                if let Some((sale, origen, destino, peajes)) = self.en_ruta.remove(&caravana) {
                    self.viajes.push(Viaje { origen, destino, dura_ms: t - sale, carga: dato(datos, "carga"), peajes });
                }
            }
            "comercio.caravana_en_casa" => {
                self.volcado_en_casa += dato(datos, "volcado");
                self.perdido_en_casa += dato(datos, "perdido");
            }
            "comercio.caravana_perdida" => drop(self.en_ruta.remove(&caravana)),
            "comercio.caravana_animal_comprado" => self.animales_comprados += 1,
            "comercio.peaje_paso" => {
                let unidades: i64 = datos.iter().filter(|(k, _)| !["caravana", "ciudad", "oroPagado"].contains(k)).map(|&(_, v)| v).sum();
                let (origen, ciudad) = (self.en_ruta.get(&caravana).map(|x| x.1), Some(dato(datos, "ciudad") as u64));
                self.peajes_oro += dato(datos, "oroPagado");
                if let Some(x) = self.en_ruta.get_mut(&caravana) {
                    x.3 += 1;
                }
                if let (Some(p), Some(c)) = (origen.and_then(faccion_de), ciudad.and_then(faccion_de)) {
                    for (mapa, f) in [(&mut self.peajes_pagados, p), (&mut self.peajes_cobrados, c)] {
                        let e = mapa.entry(f).or_insert((0, 0));
                        *e = (e.0 + 1, e.1 + unidades);
                    }
                }
            }
            "mercenarios.comprado" => {
                let c = self.compras.entry(dato(datos, "recurso") as usize).or_default();
                *c = Compra { veces: c.veces + 1, unidades: c.unidades + dato(datos, "cantidad"), oro: c.oro + dato(datos, "oro") };
                if dato(datos, "residente") == 1 {
                    self.compras_residente += 1;
                    *self.compras_de_residentes.entry((dato(datos, "heroe") as u64, t.div_euclid(DIA), dato(datos, "recurso") as usize)).or_insert(0) += dato(datos, "cantidad");
                }
                self.oro_de_compras += dato(datos, "oro");
            }
            "pueblo.marcado" => drop(self.pueblos_marcados.insert(dato(datos, "pueblo") as u64, t)),
            "pueblo.completado" if self.pueblos_marcados.contains_key(&(dato(datos, "pueblo") as u64)) => drop(self.pueblos_completados.insert(dato(datos, "pueblo") as u64, t)),
            "acarreo.sale" => {
                if self.pueblos_marcados.contains_key(&(dato(datos, "pueblo") as u64)) {
                    self.acarreo_sacado += dato(datos, "carga");
                    self.acarreo_de_pueblo.insert(caravana);
                }
                self.en_ruta.insert(caravana, (t, plazas[0], plazas[0], 0));
            }
            "acarreo.llega" => {
                if self.acarreo_de_pueblo.remove(&caravana) {
                    self.acarreo_carga += dato(datos, "carga");
                    self.acarreo_perdido += dato(datos, "perdido");
                }
                self.en_ruta.remove(&caravana);
            }
            "asentamiento.ruinas" => drop(self.ruinas.insert(plazas[0], t)),
            _ => {}
        }
    }
}

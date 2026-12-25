use crate::asentamiento::{Asentamiento, Evento, Exterior};
use crate::datos::{mil, por, ppm, UNO};
use crate::recurso::{Costo, Recurso, N};
use base::{Instante, Mil, MS_POR_MINUTO};
use serde_json::Value;
use trazado::{Celda, CeldaDeRed, CeldaMuro, ClaseCelda, ParametrosMuralla};

const NIVELES: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasMuralla {
    pub nivel_de_plaza: [u32; NIVELES],
    pub nivel_maximo: u8,
    pub franja_de_ronda: i32,
    pub paso_torres: [i32; NIVELES],
    pub puertas_maximas: usize,
    pub ancho_maximo_puerta: usize,
    pub desplazamiento_maximo_puerta: usize,
    pub separacion_de_puertas: i32,
    pub puertas_normales: [usize; 2],
    pub arrabal_minimo: usize,
    pub minutos_por_celda: [i64; NIVELES],
    pub factor_puerta: i64,
    pub factor_torre: i64,
    pub tarifa_por_celda: [Costo; NIVELES],
    pub upkeep_por_celda: [Costo; NIVELES],
    pub bono_defensa: [i64; NIVELES],
}

fn por_nivel<T: Default>(v: &Value, f: impl Fn(&Value) -> T) -> [T; NIVELES] {
    std::array::from_fn(|i| v.get((i + 1).to_string()).map_or_else(T::default, &f))
}

fn costo_de(v: &Value) -> Costo {
    let mut c: Costo = v.as_object().expect("un coste es un objeto").iter().map(|(k, n)| (Recurso::desde_nombre(k).unwrap_or_else(|| panic!("recurso «{k}» de MURALLA")), mil(n.as_f64().expect("cantidad")))).collect();
    c.sort_by_key(|&(r, _)| r.indice());
    c
}

fn entero(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_f64).unwrap_or_else(|| panic!("falta «{k}» en MURALLA")) as i64
}

fn sumar(total: &mut Costo, r: Recurso, n: Mil) {
    match total.iter_mut().find(|(x, _)| *x == r) {
        Some(f) => f.1 += n,
        None => total.push((r, n)),
    }
}

impl ReglasMuralla {
    pub fn de(b: &Value) -> Self {
        let numero = |v: &Value| v.as_f64().expect("número") as i64;
        Self {
            nivel_de_plaza: por_nivel(&b["nivelAsentamientoPorNivelDeRecinto"], |v| numero(v) as u32),
            nivel_maximo: entero(b, "nivelMaximo") as u8,
            franja_de_ronda: entero(b, "franjaDeRonda") as i32,
            paso_torres: por_nivel(&b["pasoTorres"], |v| numero(v) as i32),
            puertas_maximas: entero(b, "puertasMaximas") as usize,
            ancho_maximo_puerta: {
                let x = entero(b, "anchoMaximoPuerta");
                assert!(x >= 1, "MURALLA.anchoMaximoPuerta ha de ser al menos 1: {x}");
                x as usize
            },
            desplazamiento_maximo_puerta: entero(b, "desplazamientoMaximoPuerta") as usize,
            separacion_de_puertas: entero(b, "separacionDePuertas") as i32,
            puertas_normales: [0, 1].map(|i| b["puertasNormales"][i].as_u64().expect("puertasNormales: [mínimo, máximo]") as usize),
            arrabal_minimo: entero(b, "arrabalMinimo") as usize,
            minutos_por_celda: por_nivel(&b["minutosPorCelda"], numero),
            factor_puerta: entero(b, "factorPuerta"),
            factor_torre: entero(b, "factorTorre"),
            tarifa_por_celda: por_nivel(&b["tarifaPorCelda"], costo_de),
            upkeep_por_celda: por_nivel(&b["upkeepPorCelda"], costo_de),
            bono_defensa: por_nivel(&b["bonoDefensaPorNivel"], |v| ppm(v.as_f64().expect("bono"))),
        }
    }

    pub fn parametros_de_trazo(&self) -> ParametrosMuralla {
        ParametrosMuralla { franja_de_ronda: self.franja_de_ronda, paso_torres: self.paso_torres, puertas_maximas: self.puertas_maximas, ancho_maximo_puerta: self.ancho_maximo_puerta, desplazamiento_maximo_puerta: self.desplazamiento_maximo_puerta, separacion_de_puertas: self.separacion_de_puertas }
    }

    pub fn existe(&self, nivel: u8) -> bool {
        (1..=self.nivel_maximo.min(NIVELES as u8)).contains(&nivel)
    }

    fn factor(&self, clase: ClaseCelda) -> i64 {
        match clase {
            ClaseCelda::Muro => 1,
            ClaseCelda::Puerta => self.factor_puerta,
            ClaseCelda::Torre => self.factor_torre,
        }
    }

    fn escalar(tarifa: &Costo, veces: i64) -> Costo {
        tarifa.iter().filter(|&&(_, n)| n * veces != 0).map(|&(r, n)| (r, n * veces)).collect()
    }

    pub fn coste_de_celda(&self, clase: ClaseCelda, nivel: u8) -> Costo {
        Self::escalar(&self.tarifa_por_celda[nivel as usize - 1], self.factor(clase))
    }

    pub fn coste_de_mejora_de_celda(&self, clase: ClaseCelda, destino: u8) -> Costo {
        self.coste_de_sustituir((clase, destino - 1), (clase, destino))
    }

    fn coste_de_sustituir(&self, vieja: (ClaseCelda, u8), nueva: (ClaseCelda, u8)) -> Costo {
        let ya_puesto = self.coste_de_celda(vieja.0, vieja.1);
        let de = |r: Recurso| ya_puesto.iter().find(|&&(x, _)| x == r).map_or(0, |&(_, n)| n);
        self.coste_de_celda(nueva.0, nueva.1).into_iter().map(|(r, n)| (r, n - de(r))).filter(|&(_, n)| n > 0).collect()
    }

    pub fn coste_de_trazo(&self, celdas: &[CeldaMuro], nivel: u8) -> Costo {
        let veces: i64 = celdas.iter().map(|c| self.factor(c.clase)).sum();
        Self::escalar(&self.tarifa_por_celda[nivel as usize - 1], veces)
    }

    pub fn arrabal_suficiente(&self, extramuros: usize) -> Result<(), ErrorRecinto> {
        if extramuros >= self.arrabal_minimo {
            Ok(())
        } else {
            Err(ErrorRecinto::Arrabal { extramuros, minimo: self.arrabal_minimo })
        }
    }

    fn duracion_de_celda(&self, nivel: u8, factor: i64) -> i64 {
        por(self.minutos_por_celda[nivel as usize - 1] * MS_POR_MINUTO, factor).max(1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mejora {
    pub nivel: u8,
    pub avance: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recinto {
    pub id: u32,
    pub nivel: u8,
    pub celdas: Vec<CeldaMuro>,
    pub red_de_puertas: Vec<CeldaDeRed>,
    pub tras_pieza: u32,
    pub avance: i32,
    pub mejora: Option<Mejora>,
    pub siguiente_celda_en: Option<Instante>,
    pub comprometido_en: Instante,
    pub completado_en: Option<Instante>,
    pub arrasado: bool,
}

impl Recinto {
    pub fn puertas(&self) -> usize {
        trazado::aberturas(&self.celdas).len()
    }

    pub fn levantadas(&self) -> usize {
        (self.avance + 1).max(0) as usize
    }

    pub fn completo(&self) -> bool {
        !self.celdas.is_empty() && self.levantadas() == self.celdas.len()
    }

    fn en_pie(&self, c: Celda) -> Option<(ClaseCelda, u8)> {
        self.celdas[..self.levantadas()].iter().find(|x| x.celda == c).map(|x| (x.clase, self.nivel))
    }

    pub fn danado(&self) -> bool {
        self.completado_en.is_some() && !self.completo()
    }

    pub fn integridad(&self) -> i64 {
        if self.celdas.is_empty() {
            0
        } else {
            self.levantadas() as i64 * UNO / self.celdas.len() as i64
        }
    }

    fn siguiente(&self) -> Option<(u8, ClaseCelda, bool)> {
        match self.mejora {
            Some(m) => Some((m.nivel, self.celdas[(m.avance + 1) as usize].clase, true)),
            None if !self.completo() => Some((self.nivel, self.celdas[(self.avance + 1) as usize].clase, false)),
            None => None,
        }
    }

    pub fn vence(&self, t: Instante) -> bool {
        self.siguiente().is_some() && self.siguiente_celda_en.is_none_or(|s| t >= s)
    }
}

pub fn sin_repetir<'a>(anteriores: &'a [Recinto], celdas: &'a [CeldaMuro]) -> impl Iterator<Item = CeldaMuro> + 'a {
    celdas.iter().copied().filter(|c| anteriores.iter().all(|v| v.en_pie(c.celda).is_none()))
}

pub fn coste_de_recinto(r: &ReglasMuralla, recintos: &[Recinto], celdas: &[CeldaMuro], nivel: u8) -> Costo {
    let mut total = Costo::new();
    for c in celdas {
        for (rc, n) in coste_de_la_celda(r, recintos, *c, nivel) {
            sumar(&mut total, rc, n);
        }
    }
    total.sort_by_key(|&(rc, _)| rc.indice());
    total
}

fn coste_de_la_celda(r: &ReglasMuralla, anteriores: &[Recinto], c: CeldaMuro, nivel: u8) -> Costo {
    match anteriores.iter().find_map(|v| v.en_pie(c.celda)) {
        Some(vieja) => r.coste_de_sustituir(vieja, (c.clase, nivel)),
        None => r.coste_de_celda(c.clase, nivel),
    }
}

pub fn proyeccion(recintos: &[Recinto]) -> Vec<trazado::Recinto> {
    recintos.iter().map(|r| trazado::Recinto::desde_celdas(&r.celdas, &r.red_de_puertas, r.tras_pieza, r.completo())).collect()
}

pub fn de_referencia(recintos: &[Recinto]) -> Option<&Recinto> {
    recintos.iter().rev().find(|r| r.completado_en.is_some()).or(recintos.last())
}

pub fn multiplicador_defensivo(r: &ReglasMuralla, recintos: &[Recinto]) -> i64 {
    multiplicador_con_caidas(r, recintos, 0)
}

pub fn multiplicador_con_caidas(r: &ReglasMuralla, recintos: &[Recinto], caidas: usize) -> i64 {
    let Some(rec) = de_referencia(recintos) else { return UNO };
    let puertas = rec.puertas() as i128;
    if puertas == 0 || !r.existe(rec.nivel) {
        return UNO;
    }
    let extra = (r.bono_defensa[rec.nivel as usize - 1] - UNO).max(0) as i128;
    UNO + (extra * rec.levantadas().saturating_sub(caidas) as i128 / (rec.celdas.len() as i128 * puertas)) as i64
}

pub fn nivel_del_mejor_completo(recintos: &[Recinto]) -> u32 {
    recintos.iter().filter(|r| r.completo()).map(|r| r.nivel as u32).max().unwrap_or(0)
}

pub fn muralla_completa(recintos: &[Recinto]) -> bool {
    recintos.iter().any(Recinto::completo)
}

pub fn upkeep(r: &ReglasMuralla, recintos: &[Recinto]) -> Costo {
    let mut total = Costo::new();
    for (k, rec) in recintos.iter().enumerate().filter(|(_, rec)| rec.levantadas() > 0 && r.existe(rec.nivel)) {
        let celdas = sin_repetir(&recintos[..k], &rec.celdas[..rec.levantadas()]).count();
        for &(rc, n) in r.upkeep_por_celda[rec.nivel as usize - 1].iter().filter(|_| celdas > 0) {
            sumar(&mut total, rc, n * celdas as i64);
        }
    }
    total
}

pub fn danar_por_conquista(recintos: &mut [Recinto], fraccion: i64) -> bool {
    let mut cambio = false;
    for rec in recintos.iter_mut().filter(|r| r.completo() && r.mejora.is_none()) {
        let perdidas = (rec.celdas.len() as i128 * fraccion as i128 / UNO as i128) as i32;
        if perdidas > 0 {
            rec.avance = (rec.avance - perdidas).max(-1);
            rec.siguiente_celda_en = None;
            cambio = true;
        }
    }
    cambio
}

pub fn arrasar(recintos: &mut [Recinto]) {
    for rec in recintos {
        (rec.avance, rec.mejora, rec.siguiente_celda_en, rec.arrasado) = (-1, None, None, true);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorRecinto {
    NivelInexistente,
    NivelDePlaza { necesario: u32, actual: u32 },
    NivelInferior { actual: u8 },
    EnObra,
    Arrabal { extramuros: usize, minimo: usize },
    NoExiste,
    Incompleto,
    YaMejorando,
    EnElMaximo,
    YaCerrado,
}

impl Asentamiento {
    pub fn comprobar_comprometer(&self, r: &crate::datos::Reglas, nivel: u8) -> Result<Option<&Recinto>, ErrorRecinto> {
        let m = &r.muralla;
        if !m.existe(nivel) {
            return Err(ErrorRecinto::NivelInexistente);
        }
        let necesario = m.nivel_de_plaza[nivel as usize - 1];
        if self.nivel_actual() < necesario {
            return Err(ErrorRecinto::NivelDePlaza { necesario, actual: self.nivel_actual() });
        }
        if self.recintos.iter().any(|r| !r.completo() || r.mejora.is_some()) {
            return Err(ErrorRecinto::EnObra);
        }
        match self.recintos.last() {
            Some(r) if r.nivel > nivel => Err(ErrorRecinto::NivelInferior { actual: r.nivel }),
            anterior => Ok(anterior),
        }
    }

    pub fn comprometer_recinto(&mut self, t: Instante, nivel: u8, celdas: Vec<CeldaMuro>, red_de_puertas: Vec<CeldaDeRed>, tras_pieza: u32, ev: &mut Vec<Evento>) -> u32 {
        let id = self.recintos.iter().map(|r| r.id).max().unwrap_or(0) + 1;
        let (n, puertas) = (celdas.len(), trazado::aberturas(&celdas).len());
        self.recintos.push(Recinto { id, nivel, celdas, red_de_puertas, tras_pieza, avance: -1, mejora: None, siguiente_celda_en: None, comprometido_en: t, completado_en: None, arrasado: false });
        ev.push(Evento::RecintoComprometido { recinto: id, nivel, celdas: n, puertas });
        id
    }

    pub fn comprobar_mejora(&self, r: &crate::datos::Reglas, recinto: u32) -> Result<(), ErrorRecinto> {
        let rec = self.recintos.iter().find(|x| x.id == recinto).ok_or(ErrorRecinto::NoExiste)?;
        let m = &r.muralla;
        if rec.nivel >= m.nivel_maximo {
            return Err(ErrorRecinto::EnElMaximo);
        }
        let necesario = m.nivel_de_plaza[rec.nivel as usize];
        if self.nivel_actual() < necesario {
            return Err(ErrorRecinto::NivelDePlaza { necesario, actual: self.nivel_actual() });
        }
        if !rec.completo() {
            return Err(ErrorRecinto::Incompleto);
        }
        if rec.mejora.is_some() {
            return Err(ErrorRecinto::YaMejorando);
        }
        if self.recintos.iter().any(|x| !x.completo()) {
            return Err(ErrorRecinto::EnObra);
        }
        Ok(())
    }

    pub fn iniciar_mejora(&mut self, recinto: u32, ev: &mut Vec<Evento>) {
        let rec = self.recintos.iter_mut().find(|x| x.id == recinto).expect("se comprobó que existe");
        rec.mejora = Some(Mejora { nivel: rec.nivel + 1, avance: -1 });
        rec.siguiente_celda_en = None;
        ev.push(Evento::RecintoMejoraIniciada { recinto, nivel: rec.nivel + 1 });
    }

    pub fn abandonar_recinto(&mut self, recinto: u32, ev: &mut Vec<Evento>) -> Result<(), ErrorRecinto> {
        let i = self.recintos.iter().position(|x| x.id == recinto).ok_or(ErrorRecinto::NoExiste)?;
        if self.recintos[i].completado_en.is_some() {
            return Err(ErrorRecinto::YaCerrado);
        }
        self.recintos.remove(i);
        ev.push(Evento::RecintoAbandonado { recinto });
        Ok(())
    }

    fn factor_de_muralla(&self, r: &crate::datos::Reglas) -> i64 {
        por(self.factor(r, "factorTiempoMuralla"), self.factor_de_obra(r))
    }

    pub fn tiempo_de_celdas(&self, r: &crate::datos::Reglas, nivel: u8, celdas: u32) -> i64 {
        i64::from(celdas) * r.muralla.duracion_de_celda(nivel, self.factor_de_muralla(r))
    }

    pub(crate) fn fines_de_recintos(&self) -> impl Iterator<Item = Instante> + '_ {
        self.recintos.iter().filter_map(|r| r.siguiente_celda_en)
    }

    pub fn levantar_recintos(&mut self, t: Instante, x: &mut Exterior, ev: &mut Vec<Evento>) {
        if self.recintos.iter().any(|r| r.vence(t)) {
            let reserva = self.reserva(x.reglas, x, true);
            self.avanzar_recintos(t, x, &reserva, ev);
        }
    }

    pub fn avanzar_recintos(&mut self, t: Instante, x: &mut Exterior, reserva: &[Mil; N], ev: &mut Vec<Evento>) {
        let r = x.reglas;
        let factor = self.factor_de_muralla(r);
        for i in 0..self.recintos.len() {
            if !self.recintos[i].vence(t) {
                continue;
            }
            self.dar_por_levantadas(i, &r.muralla);
            let rec = &self.recintos[i];
            if let Some((pagado, clase, mejorando)) = rec.siguiente() {
                let fraccion = if rec.arrasado { r.fraccion_reconstruccion_arrasado } else { UNO };
                let coste = if mejorando { r.muralla.coste_de_mejora_de_celda(clase, pagado) } else { coste_de_la_celda(&r.muralla, &self.recintos[..i], rec.celdas[rec.levantadas()], pagado) };
                let mut coste = self.coste_de_muralla(r, coste);
                coste.iter_mut().for_each(|(_, n)| *n = (*n * fraccion + UNO - 1) / UNO);
                let cabe = coste.iter().all(|&(rc, n)| reserva[rc.indice()] <= 0 || self.almacen.cantidad(rc) - n >= reserva[rc.indice()]);
                if !cabe || !self.almacen.pagar(&coste) {
                    continue;
                }
                let rec = &mut self.recintos[i];
                let avance = rec.mejora.as_mut().map_or(&mut rec.avance, |m| &mut m.avance);
                *avance += 1;
                let levantadas = *avance as usize + 1;
                let siguiente = (levantadas < rec.celdas.len()).then(|| t + r.muralla.duracion_de_celda(pagado, por(factor, fraccion)));
                rec.siguiente_celda_en = siguiente;
                ev.push(Evento::RecintoCelda { recinto: rec.id, levantadas, siguiente_en: siguiente });
                if siguiente.is_some() {
                    continue;
                }
            }
            let rec = &mut self.recintos[i];
            (rec.siguiente_celda_en, rec.arrasado) = (None, false);
            if let Some(m) = rec.mejora.take() {
                rec.nivel = m.nivel;
                x.sitios.reclasificar_torres(&mut rec.celdas, m.nivel, &r.muralla.parametros_de_trazo());
                ev.push(Evento::RecintoMejorado { recinto: rec.id, nivel: rec.nivel, celdas: rec.celdas.len(), puertas: rec.puertas() });
            } else if rec.completado_en.is_none() {
                rec.completado_en = Some(t);
                ev.push(Evento::RecintoCompletado { recinto: rec.id, nivel: rec.nivel, celdas: rec.celdas.len(), puertas: rec.puertas() });
                self.recintos.drain(..i);
                return;
            }
        }
    }

    fn dar_por_levantadas(&mut self, i: usize, r: &ReglasMuralla) {
        let (anteriores, desde) = self.recintos.split_at_mut(i);
        let rec = &mut desde[0];
        if rec.mejora.is_none() {
            let gratis = rec.celdas[rec.levantadas()..].iter().take_while(|c| coste_de_la_celda(r, anteriores, **c, rec.nivel).is_empty()).count();
            rec.avance += gratis as i32;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::asentamiento::{Asentamiento, SitiosLibres};
    use crate::catalogo::Tipo;
    use crate::datos::Reglas;
    use trazado::Celda;

    fn reglas() -> Reglas {
        Reglas::cargar()
    }

    fn anillo(largo: i32, puertas: &[i32], torre: i32) -> Vec<CeldaMuro> {
        (0..largo)
            .map(|k| {
                let clase = if puertas.contains(&k) {
                    ClaseCelda::Puerta
                } else if torre > 0 && k % torre == torre - 1 {
                    ClaseCelda::Torre
                } else {
                    ClaseCelda::Muro
                };
                CeldaMuro { celda: Celda::new(k, 0), clase }
            })
            .collect()
    }

    fn recinto(id: u32, nivel: u8, celdas: Vec<CeldaMuro>, avance: i32, cerrado: bool) -> Recinto {
        Recinto { id, nivel, celdas, red_de_puertas: vec![], tras_pieza: 0, avance, mejora: None, siguiente_celda_en: None, comprometido_en: 0, completado_en: cerrado.then_some(1), arrasado: false }
    }

    fn plaza(r: &Reglas, nivel: u32) -> Asentamiento {
        let mut a = Asentamiento::fundar(r, 0, &[], r.viviendas_iniciales);
        for rc in crate::recurso::TODOS {
            a.almacen.ampliar(rc, 100_000_000);
            a.almacen.poner(rc, 50_000_000);
        }
        a.nivel = nivel;
        a.medidor.nivel_actual = nivel;
        a
    }

    fn exterior<'a>(r: &'a Reglas, f: &'a mut dyn crate::produccion::Fuentes, s: &'a mut dyn crate::asentamiento::Sitios) -> Exterior<'a> {
        Exterior {
            reglas: r,
            fuentes: f,
            sitios: s,
            fertilidad: UNO,
            tiene_tecnologia: &|_| false,
            factor_tecnologia: &|_| UNO,
            nivel_faccion: 1,
            maravilla_desbloqueada: false,
            estatuas_permitidas: 0,
            es_capital: true,
            sin_gobernador: false,
            vasalla: false,
            faccion_tiene_gran_fundicion: false,
            ciudadanos: 1,
            distancia_capital: 0,
            comida_guarnicion: vec![],
            nutrido: Default::default(),
            felicidad_extra: UNO,
            nobleza_extra: UNO,
            recaudacion_extra: UNO,
            ocupacion_conquista: false,
            aedas_residentes: 0,
            valor_guarnicion: 0,
            campamentos: 0,
            cupo_para_recuperar: true,
            batalla_abierta: false,
            importado_24h: &|_| 0,
        }
    }

    struct SinMundo;
    impl crate::produccion::Fuentes for SinMundo {
        fn densidad_parcela(&self, _: u32) -> i64 {
            0
        }
        fn extraer(&mut self, _: u32, _: Mil) -> Mil {
            0
        }
    }

    fn pasada(r: &Reglas, a: &mut Asentamiento, t: Instante, reserva: &[Mil; N]) -> Vec<Evento> {
        let (mut f, mut s) = (SinMundo, SitiosLibres);
        let mut x = exterior(r, &mut f, &mut s);
        let mut ev = vec![];
        a.avanzar_recintos(t, &mut x, reserva, &mut ev);
        ev
    }

    const MIN: i64 = MS_POR_MINUTO;

    #[test]
    fn el_bloque_se_lee_del_documento() {
        let m = reglas().muralla;
        assert_eq!((m.nivel_maximo, m.franja_de_ronda, m.arrabal_minimo, m.factor_puerta, m.factor_torre), (3, 1, 6, 4, 3));
        assert_eq!((m.puertas_maximas, m.puertas_normales, m.ancho_maximo_puerta, m.desplazamiento_maximo_puerta), (4, [2, 3], 2, 3));
        assert_eq!((m.nivel_de_plaza, m.paso_torres, m.minutos_por_celda, m.bono_defensa), ([2, 3, 4], [0, 8, 5], [15, 30, 60], [1_300_000, 1_800_000, 2_500_000]));
        assert_eq!(m.tarifa_por_celda[0], vec![(Recurso::Madera, 20_000), (Recurso::Piedra, 2_000), (Recurso::Oro, 4_000)]);
        assert_eq!(m.upkeep_por_celda[2], vec![(Recurso::Piedra, 40)]);
        assert_eq!(m.parametros_de_trazo(), ParametrosMuralla::default());
    }

    #[test]
    fn el_coste_es_la_tarifa_acumulada_y_mejorar_cuesta_la_diferencia() {
        let m = reglas().muralla;
        let total = |c: &Costo| c.iter().map(|&(_, n)| n).sum::<i64>();
        assert_eq!([1, 2, 3].map(|n| total(&m.coste_de_celda(ClaseCelda::Muro, n))), [26_000, 72_000, 142_000]);
        assert_eq!(m.coste_de_mejora_de_celda(ClaseCelda::Muro, 2), vec![(Recurso::Madera, 5_000), (Recurso::Piedra, 25_000), (Recurso::Oro, 16_000)]);
        assert_eq!(m.coste_de_mejora_de_celda(ClaseCelda::Muro, 3), vec![(Recurso::Madera, 10_000), (Recurso::Piedra, 20_000), (Recurso::Oro, 40_000)]);
        for clase in [ClaseCelda::Muro, ClaseCelda::Puerta, ClaseCelda::Torre] {
            let mut subiendo = m.coste_de_celda(clase, 1);
            for destino in [2, 3] {
                for (rc, n) in m.coste_de_mejora_de_celda(clase, destino) {
                    sumar(&mut subiendo, rc, n);
                }
            }
            assert_eq!(subiendo, m.coste_de_celda(clase, 3), "{clase:?}");
        }
        assert_eq!(total(&m.coste_de_celda(ClaseCelda::Puerta, 1)), 104_000);
        assert_eq!(m.coste_de_celda(ClaseCelda::Puerta, 1).last(), Some(&(Recurso::Oro, 16_000)), "la puerta de la empalizada, 16 de oro");
        assert_eq!(total(&m.coste_de_celda(ClaseCelda::Torre, 3)), 426_000);
        let trazo = anillo(10, &[0, 5], 10);
        assert_eq!(trazo.iter().filter(|c| c.clase == ClaseCelda::Torre).count(), 1);
        assert_eq!(m.coste_de_trazo(&trazo, 2), vec![(Recurso::Madera, 25_000 * 18), (Recurso::Piedra, 27_000 * 18), (Recurso::Oro, 20_000 * 18)]);
    }

    #[test]
    fn comprometer_exige_nivel_de_plaza_y_nada_en_obra_y_es_gratis() {
        let r = reglas();
        let mut a = plaza(&r, 1);
        assert_eq!(a.comprobar_comprometer(&r, 0), Err(ErrorRecinto::NivelInexistente));
        assert_eq!(a.comprobar_comprometer(&r, 4), Err(ErrorRecinto::NivelInexistente));
        assert_eq!(a.comprobar_comprometer(&r, 1), Err(ErrorRecinto::NivelDePlaza { necesario: 2, actual: 1 }));
        a = plaza(&r, 2);
        assert_eq!(a.comprobar_comprometer(&r, 2), Err(ErrorRecinto::NivelDePlaza { necesario: 3, actual: 2 }));
        assert_eq!(a.comprobar_comprometer(&r, 1), Ok(None));
        let mut ev = vec![];
        assert_eq!(a.comprometer_recinto(7, 1, anillo(20, &[3], 0), vec![], 0, &mut ev), 1);
        assert_eq!(ev, vec![Evento::RecintoComprometido { recinto: 1, nivel: 1, celdas: 20, puertas: 1 }]);
        assert_eq!(a.almacen, plaza(&r, 2).almacen, "comprometer no cobra nada");
        assert_eq!(a.comprobar_comprometer(&r, 1), Err(ErrorRecinto::EnObra));
        a.recintos[0].avance = 19;
        assert_eq!(a.comprobar_comprometer(&r, 1).map(|o| o.map(|x| x.id)), Ok(Some(1)));
        a.recintos[0].completado_en = Some(5);
        a.recintos[0].avance = 13;
        assert_eq!(a.comprobar_comprometer(&r, 1), Err(ErrorRecinto::EnObra));
        assert_eq!(r.muralla.arrabal_suficiente(5), Err(ErrorRecinto::Arrabal { extramuros: 5, minimo: 6 }));
        assert_eq!(r.muralla.arrabal_suficiente(6), Ok(()));
    }

    #[test]
    fn la_obra_levanta_una_celda_por_cita_en_orden_y_cobra_cada_una() {
        let r = reglas();
        let mut a = plaza(&r, 2);
        let celdas = anillo(4, &[0], 0);
        a.comprometer_recinto(0, 1, celdas, vec![], 0, &mut vec![]);
        let reserva = [0; N];
        let (madera, oro) = (a.almacen.cantidad(Recurso::Madera), a.almacen.cantidad(Recurso::Oro));
        let ev = pasada(&r, &mut a, 0, &reserva);
        assert_eq!(ev, vec![Evento::RecintoCelda { recinto: 1, levantadas: 1, siguiente_en: Some(15 * MIN) }]);
        assert_eq!(madera - a.almacen.cantidad(Recurso::Madera), 80_000);
        assert_eq!(oro - a.almacen.cantidad(Recurso::Oro), 16_000, "la puerta de la empalizada cobra 16 de oro");
        assert_eq!(a.recintos[0].avance, 0);
        assert!(pasada(&r, &mut a, 15 * MIN - 1, &reserva).is_empty());
        let ev = pasada(&r, &mut a, 15 * MIN + 5, &reserva);
        assert_eq!(ev, vec![Evento::RecintoCelda { recinto: 1, levantadas: 2, siguiente_en: Some(30 * MIN + 5) }]);
        pasada(&r, &mut a, 30 * MIN + 5, &reserva);
        let ev = pasada(&r, &mut a, 45 * MIN + 5, &reserva);
        assert_eq!(
            ev,
            vec![
                Evento::RecintoCelda { recinto: 1, levantadas: 4, siguiente_en: None },
                Evento::RecintoCompletado { recinto: 1, nivel: 1, celdas: 4, puertas: 1 }
            ]
        );
        let rec = &a.recintos[0];
        assert!(rec.completo() && rec.siguiente_celda_en.is_none());
        assert_eq!(rec.completado_en, Some(45 * MIN + 5));
        assert!(pasada(&r, &mut a, 99 * MIN, &reserva).is_empty(), "un recinto completo y sin mejora no tiene obra");
    }

    #[test]
    fn al_ampliar_solo_se_pagan_las_celdas_nuevas_y_al_cerrar_queda_un_solo_recinto() {
        let r = reglas();
        let mut a = plaza(&r, 3);
        a.recintos = vec![recinto(4, 1, anillo(5, &[1], 0), 4, true)];
        let nuevo = [(0, ClaseCelda::Muro), (1, ClaseCelda::Muro), (2, ClaseCelda::Puerta), (3, ClaseCelda::Muro), (9, ClaseCelda::Muro), (4, ClaseCelda::Muro)].map(|(k, clase)| CeldaMuro { celda: Celda::new(k, 0), clase }).to_vec();
        let madera = |a: &Asentamiento| a.almacen.cantidad(Recurso::Madera);
        let tarifa = r.muralla.tarifa_por_celda[0][0].1;
        assert_eq!(coste_de_recinto(&r.muralla, &a.recintos, &nuevo, 1)[0], (Recurso::Madera, 3 * tarifa + tarifa), "la puerta nueva paga lo que le falta a un muro, y la celda 9 entera");
        let antes = madera(&a);
        assert_eq!(a.comprometer_recinto(0, 1, nuevo, vec![], 0, &mut vec![]), 5, "el id no se repite");
        assert_eq!(a.comprobar_mejora(&r, 4), Err(ErrorRecinto::EnObra), "no se mejora lo que se está ampliando");
        let ev = pasada(&r, &mut a, 0, &[0; N]);
        assert_eq!(ev, vec![Evento::RecintoCelda { recinto: 5, levantadas: 3, siguiente_en: Some(15 * MIN) }], "las dos primeras ya están en pie");
        assert_eq!((antes - madera(&a), a.recintos.len()), (3 * tarifa, 2));
        let ev = pasada(&r, &mut a, 15 * MIN, &[0; N]);
        assert_eq!(ev, vec![Evento::RecintoCelda { recinto: 5, levantadas: 5, siguiente_en: Some(30 * MIN) }]);
        let ev = pasada(&r, &mut a, 30 * MIN, &[0; N]);
        assert_eq!(ev, vec![Evento::RecintoCompletado { recinto: 5, nivel: 1, celdas: 6, puertas: 1 }], "la última también estaba");
        assert_eq!((antes - madera(&a), a.recintos.iter().map(|x| x.id).collect::<Vec<_>>()), (4 * tarifa, vec![5]));
        a.recintos[0].nivel = 2;
        assert_eq!(a.comprobar_comprometer(&r, 1), Err(ErrorRecinto::NivelInferior { actual: 2 }));
        a.recintos[0].mejora = Some(Mejora { nivel: 3, avance: 0 });
        assert_eq!(a.comprobar_comprometer(&r, 2), Err(ErrorRecinto::EnObra));
    }

    #[test]
    fn sin_materiales_o_bajo_la_reserva_no_avanza_ni_se_cancela() {
        let r = reglas();
        let mut a = plaza(&r, 2);
        a.comprometer_recinto(0, 1, anillo(3, &[], 0), vec![], 0, &mut vec![]);
        a.almacen.poner(Recurso::Piedra, 1_000);
        let madera = a.almacen.cantidad(Recurso::Madera);
        assert!(pasada(&r, &mut a, 0, &[0; N]).is_empty());
        assert_eq!((a.almacen.cantidad(Recurso::Madera), a.recintos[0].avance, a.recintos[0].siguiente_celda_en), (madera, -1, None));
        a.almacen.poner(Recurso::Piedra, 50_000_000);
        let mut reserva = [0; N];
        reserva[Recurso::Madera.indice()] = madera - 19_999;
        assert!(pasada(&r, &mut a, 0, &reserva).is_empty());
        reserva[Recurso::Madera.indice()] = madera - 20_000;
        assert_eq!(pasada(&r, &mut a, 0, &reserva).len(), 1);
        assert_eq!(a.almacen.cantidad(Recurso::Madera), reserva[Recurso::Madera.indice()]);
        a.almacen.poner(Recurso::Madera, 0);
        assert!(pasada(&r, &mut a, 15 * MIN, &[0; N]).is_empty());
        assert!(a.recintos[0].vence(16 * MIN), "sigue esperando su celda");
    }

    #[test]
    fn sin_oro_la_celda_espera_y_con_oro_cobra_4() {
        let r = reglas();
        let mut a = plaza(&r, 2);
        a.comprometer_recinto(0, 1, anillo(3, &[], 0), vec![], 0, &mut vec![]);
        a.almacen.poner(Recurso::Oro, 3_000);
        let madera = a.almacen.cantidad(Recurso::Madera);
        assert!(pasada(&r, &mut a, 0, &[0; N]).is_empty());
        assert_eq!((a.almacen.cantidad(Recurso::Madera), a.almacen.cantidad(Recurso::Oro), a.recintos[0].avance), (madera, 3_000, -1), "sin los 4 de oro no cobra nada ni avanza");
        a.almacen.poner(Recurso::Oro, 4_000);
        assert_eq!(pasada(&r, &mut a, 0, &[0; N]).len(), 1);
        assert_eq!(a.almacen.cantidad(Recurso::Oro), 0, "la celda de la empalizada cobró 4 de oro");
    }

    #[test]
    fn mejorar_de_piedra_a_adarve_cobra_40_de_oro_por_celda() {
        let r = reglas();
        let mut a = plaza(&r, 4);
        a.comprometer_recinto(0, 1, anillo(3, &[], 0), vec![], 0, &mut vec![]);
        a.recintos[0] = recinto(1, 2, anillo(3, &[], 0), 2, true);
        a.iniciar_mejora(1, &mut vec![]);
        let oro = a.almacen.cantidad(Recurso::Oro);
        assert_eq!(pasada(&r, &mut a, 0, &[0; N]).len(), 1);
        assert_eq!(oro - a.almacen.cantidad(Recurso::Oro), 40_000);
    }

    #[test]
    fn el_factor_de_tiempo_de_compacta_acorta_cada_celda() {
        let r = reglas();
        let mut a = plaza(&r, 2);
        a.decisiones.insert(1, "compacta".into());
        a.comprometer_recinto(0, 1, anillo(3, &[], 0), vec![], 0, &mut vec![]);
        let ev = pasada(&r, &mut a, 0, &[0; N]);
        assert_eq!(ev, vec![Evento::RecintoCelda { recinto: 1, levantadas: 1, siguiente_en: Some(630_000) }], "15 min × 0,7 = 10,5 min exactos");
    }

    #[test]
    fn la_muralla_cuesta_un_30_menos_con_compacta_y_un_30_mas_con_caminera() {
        let r = reglas();
        let pagado = |id: Option<&str>| {
            let mut a = plaza(&r, 2);
            if let Some(id) = id {
                a.decisiones.insert(1, id.into());
            }
            a.comprometer_recinto(0, 1, anillo(3, &[], 0), vec![], 0, &mut vec![]);
            let antes = a.almacen.cantidad(Recurso::Madera);
            pasada(&r, &mut a, 0, &[0; N]);
            antes - a.almacen.cantidad(Recurso::Madera)
        };
        let base = pagado(None);
        assert!(base > 0);
        assert_eq!((pagado(Some("compacta")), pagado(Some("caminera"))), (por(base, 700_000), por(base, 1_300_000)));
    }

    #[test]
    fn la_via_rapida_tambien_acorta_la_muralla_y_se_multiplica_con_compacta() {
        let r = reglas();
        let mut a = plaza(&r, 2);
        a.via_rapida = true;
        let rapida = a.factor_de_obra(&r);
        a.comprometer_recinto(0, 1, anillo(3, &[], 0), vec![], 0, &mut vec![]);
        let ev = pasada(&r, &mut a, 0, &[0; N]);
        assert_eq!(ev, vec![Evento::RecintoCelda { recinto: 1, levantadas: 1, siguiente_en: Some(por(15 * MIN, rapida).max(1)) }], "solo la Vía Rápida");
        let mut b = plaza(&r, 2);
        b.via_rapida = true;
        b.decisiones.insert(1, "compacta".into());
        b.comprometer_recinto(0, 1, anillo(3, &[], 0), vec![], 0, &mut vec![]);
        let ev = pasada(&r, &mut b, 0, &[0; N]);
        assert_eq!(ev, vec![Evento::RecintoCelda { recinto: 1, levantadas: 1, siguiente_en: Some(por(15 * MIN, por(700_000, rapida)).max(1)) }], "las dos, multiplicadas");
    }

    #[test]
    fn mejorar_lleva_su_progreso_aparte_y_cobra_la_diferencia() {
        let r = reglas();
        let mut a = plaza(&r, 3);
        a.comprometer_recinto(0, 1, anillo(3, &[0], 0), vec![], 0, &mut vec![]);
        assert_eq!(a.comprobar_mejora(&r, 9), Err(ErrorRecinto::NoExiste));
        assert_eq!(a.comprobar_mejora(&r, 1), Err(ErrorRecinto::Incompleto));
        for k in 0..3 {
            pasada(&r, &mut a, k * 15 * MIN, &[0; N]);
        }
        assert!(a.recintos[0].completo());
        assert_eq!(a.comprobar_mejora(&r, 1), Ok(()));
        let mut ev = vec![];
        a.iniciar_mejora(1, &mut ev);
        assert_eq!(ev, vec![Evento::RecintoMejoraIniciada { recinto: 1, nivel: 2 }]);
        assert_eq!(a.comprobar_mejora(&r, 1), Err(ErrorRecinto::YaMejorando));
        let rec = &a.recintos[0];
        assert_eq!((rec.nivel, rec.avance, rec.completo(), rec.mejora), (1, 2, true, Some(Mejora { nivel: 2, avance: -1 })));
        assert_eq!(nivel_del_mejor_completo(&a.recintos), 1);
        let madera = a.almacen.cantidad(Recurso::Madera);
        let ev = pasada(&r, &mut a, 100 * MIN, &[0; N]);
        assert_eq!(ev, vec![Evento::RecintoCelda { recinto: 1, levantadas: 1, siguiente_en: Some(130 * MIN) }]);
        assert_eq!(madera - a.almacen.cantidad(Recurso::Madera), 20_000);
        pasada(&r, &mut a, 130 * MIN, &[0; N]);
        let ev = pasada(&r, &mut a, 160 * MIN, &[0; N]);
        assert_eq!(ev.last(), Some(&Evento::RecintoMejorado { recinto: 1, nivel: 2, celdas: 3, puertas: 1 }));
        let rec = &a.recintos[0];
        assert_eq!((rec.nivel, rec.mejora, rec.siguiente_celda_en), (2, None, None));
        assert_eq!(a.comprobar_mejora(&r, 1), Err(ErrorRecinto::NivelDePlaza { necesario: 4, actual: 3 }), "adarve desde el nivel 4");
        a.nivel = 4;
        a.medidor.nivel_actual = 4;
        a.recintos[0].nivel = 3;
        assert_eq!(a.comprobar_mejora(&r, 1), Err(ErrorRecinto::EnElMaximo));
    }

    #[test]
    fn el_mantenimiento_cuenta_las_celdas_en_pie_y_no_cambia_al_mejorar() {
        let r = reglas();
        let m = &r.muralla;
        assert!(upkeep(m, &[]).is_empty());
        assert!(upkeep(m, &[recinto(1, 1, anillo(10, &[], 0), -1, false)]).is_empty(), "lo que no se ha levantado no cuesta");
        let medio = recinto(1, 1, anillo(10, &[], 0), 3, false);
        assert_eq!(upkeep(m, std::slice::from_ref(&medio)), vec![(Recurso::Madera, 80)]);
        let mut piedra = recinto(2, 2, anillo(30, &[1], 0), 29, true);
        assert_eq!(upkeep(m, &[medio, piedra.clone()]), vec![(Recurso::Madera, 80), (Recurso::Piedra, 520)], "una celda que comparten dos recintos se paga una vez");
        piedra.mejora = Some(Mejora { nivel: 3, avance: 14 });
        assert_eq!(upkeep(m, &[piedra.clone()]), vec![(Recurso::Piedra, 600)]);
        piedra.mejora = None;
        piedra.nivel = 3;
        assert_eq!(upkeep(m, &[piedra]), vec![(Recurso::Piedra, 1_200)]);
        assert_eq!(upkeep(m, &[recinto(1, 2, anillo(30, &[], 0), 19, true)]), vec![(Recurso::Piedra, 400)]);
    }

    #[test]
    fn el_multiplicador_reparte_el_bono_entre_las_puertas_y_mide_la_integridad() {
        let r = reglas();
        let m = &r.muralla;
        assert_eq!(multiplicador_defensivo(m, &[]), UNO);
        let con = |puertas: &[i32], avance: i32| recinto(1, 3, anillo(40, puertas, 0), avance, true);
        assert_eq!(multiplicador_defensivo(m, &[con(&[0], 39)]), 2_500_000);
        assert_eq!(multiplicador_defensivo(m, &[con(&[0, 5, 10, 15], 39)]), 1_375_000);
        assert_eq!(multiplicador_defensivo(m, &[con(&[0, 5, 10, 15, 20, 25, 30, 35], 39)]), 1_187_500);
        assert_eq!(multiplicador_defensivo(m, &[con(&[0], 19)]), 1_750_000);
        assert_eq!(multiplicador_defensivo(m, &[con(&[0], -1)]), UNO);
        let mut anterior = i64::MAX;
        for p in 1..=10 {
            let puertas: Vec<i32> = (0..p).map(|k| k * 3).collect();
            let v = multiplicador_defensivo(m, &[con(&puertas, 39)]);
            assert!(v <= anterior && v >= UNO, "{p} puertas: {v}");
            anterior = v;
        }
        assert_eq!(multiplicador_defensivo(m, &[con(&[], 39)]), UNO);
    }

    #[test]
    fn q1_el_recinto_de_referencia_es_el_mas_exterior_de_los_que_se_cerraron() {
        let r = reglas();
        let m = &r.muralla;
        let interior = recinto(1, 2, anillo(40, &[0], 0), 39, true);
        for avance in [-1, 10] {
            let ampliacion = recinto(2, 3, anillo(80, &[0], 0), avance, false);
            assert_eq!(de_referencia(&[interior.clone(), ampliacion.clone()]).map(|x| x.id), Some(1));
            assert_eq!(multiplicador_defensivo(m, &[interior.clone(), ampliacion.clone()]), 1_800_000);
            assert_eq!(nivel_del_mejor_completo(&[interior.clone(), ampliacion]), 2, "cupo y requisito del nivel 4 también");
        }
        let exterior = recinto(2, 1, anillo(80, &[0], 0), 79, true);
        assert_eq!(de_referencia(&[interior.clone(), exterior.clone()]).map(|x| x.id), Some(2));
        assert_eq!(multiplicador_defensivo(m, &[interior.clone(), exterior]), 1_300_000);
        let mut mejorando = interior.clone();
        mejorando.mejora = Some(Mejora { nivel: 3, avance: 4 });
        assert_eq!(multiplicador_defensivo(m, &[mejorando.clone()]), 1_800_000);
        assert_eq!(nivel_del_mejor_completo(&[mejorando]), 2);
        let a = recinto(1, 1, anillo(40, &[0], 0), 9, false);
        assert_eq!(de_referencia(&[a]).map(|x| x.id), Some(1));
        let danado = recinto(2, 3, anillo(80, &[0], 0), 55, true);
        assert!(danado.danado());
        assert_eq!(multiplicador_defensivo(m, &[interior.clone(), danado.clone()]), UNO + 1_500_000 * 56 / 80);
        assert_eq!(nivel_del_mejor_completo(&[interior, danado]), 2);
    }

    #[test]
    fn la_conquista_daña_un_30_por_ciento_a_los_completos_sin_mejora_y_conserva_completado_en() {
        let mut rs = vec![
            recinto(1, 2, anillo(40, &[0], 0), 39, true),
            recinto(2, 2, anillo(40, &[0], 0), 39, true),
            recinto(3, 2, anillo(40, &[0], 0), 12, false),
        ];
        rs[1].mejora = Some(Mejora { nivel: 3, avance: 2 });
        rs[0].siguiente_celda_en = Some(99);
        assert!(danar_por_conquista(&mut rs, 300_000));
        assert_eq!((rs[0].avance, rs[1].avance, rs[2].avance), (27, 39, 12));
        assert_eq!(rs[0].siguiente_celda_en, None, "queda sin cita: la reparación la programa quien aplica el daño");
        assert!(rs[0].danado() && rs[0].completado_en.is_some() && !rs[0].completo());
        assert_eq!(nivel_del_mejor_completo(&rs[..1]), 0, "dañado no cuenta");
        assert!(!danar_por_conquista(&mut rs[..1], 300_000));
        assert_eq!(rs[0].avance, 27);
        rs[0].avance = 39;
        assert!(danar_por_conquista(&mut rs[..1], UNO));
        assert_eq!(rs[0].avance, -1);
        assert!(!danar_por_conquista(&mut rs[..1], UNO), "sin celdas no hay nada que dañar");
        let mut chico = vec![recinto(1, 1, anillo(3, &[], 0), 2, true)];
        assert!(!danar_por_conquista(&mut chico, 300_000));
    }

    #[test]
    fn muralla_completa_es_tener_un_recinto_con_integridad_uno_aunque_se_mejore_o_se_amplie() {
        assert!(!muralla_completa(&[]));
        let mut piedra = recinto(1, 2, anillo(20, &[0], 0), 19, true);
        assert!(muralla_completa(&[piedra.clone()]));
        piedra.mejora = Some(Mejora { nivel: 3, avance: 2 });
        assert!(muralla_completa(&[piedra.clone()]), "una mejora en curso no quita el anillo en pie");
        assert!(muralla_completa(&[piedra.clone(), recinto(2, 1, anillo(40, &[0], 0), 5, false)]), "ni una ampliación a medio hacer");
        assert!(!muralla_completa(&[recinto(1, 1, anillo(20, &[0], 0), 18, false)]), "a falta de una celda no está completa");
        piedra.mejora = None;
        piedra.avance = 13;
        assert!(!muralla_completa(&[piedra]), "uno dañado por una conquista deja de contar hasta repararse");
    }

    #[test]
    fn abandonar_solo_vale_para_lo_que_nunca_se_cerro() {
        let r = reglas();
        let mut a = plaza(&r, 2);
        let mut ev = vec![];
        a.comprometer_recinto(0, 1, anillo(5, &[], 0), vec![], 0, &mut ev);
        assert_eq!(a.abandonar_recinto(9, &mut ev), Err(ErrorRecinto::NoExiste));
        a.recintos[0].avance = 2;
        ev.clear();
        assert_eq!(a.abandonar_recinto(1, &mut ev), Ok(()));
        assert_eq!((a.recintos.len(), ev), (0, vec![Evento::RecintoAbandonado { recinto: 1 }]));
        assert_eq!(a.comprometer_recinto(0, 1, anillo(5, &[], 0), vec![], 0, &mut vec![]), 1);
        a.recintos[0].avance = 4;
        a.recintos[0].completado_en = Some(9);
        assert_eq!(a.abandonar_recinto(1, &mut vec![]), Err(ErrorRecinto::YaCerrado));
        a.recintos[0].avance = 0;
        assert_eq!(a.abandonar_recinto(1, &mut vec![]), Err(ErrorRecinto::YaCerrado));
        assert_eq!(a.recintos.len(), 1);
    }

    #[test]
    fn la_reparacion_de_un_recinto_danado_es_la_obra_normal_y_no_vuelve_a_anunciar_el_cierre() {
        let r = reglas();
        let mut a = plaza(&r, 2);
        a.comprometer_recinto(0, 1, anillo(4, &[], 0), vec![], 0, &mut vec![]);
        a.recintos[0].avance = 3;
        a.recintos[0].completado_en = Some(5);
        danar_por_conquista(&mut a.recintos, 500_000);
        assert_eq!(a.recintos[0].avance, 1);
        let ev = pasada(&r, &mut a, 10, &[0; N]);
        assert_eq!(ev, vec![Evento::RecintoCelda { recinto: 1, levantadas: 3, siguiente_en: Some(10 + 15 * MIN) }]);
        let ev = pasada(&r, &mut a, 10 + 15 * MIN, &[0; N]);
        assert_eq!(ev, vec![Evento::RecintoCelda { recinto: 1, levantadas: 4, siguiente_en: None }], "sin evento propio de cierre");
        assert!(a.recintos[0].completo());
        assert_eq!(a.recintos[0].completado_en, Some(5), "completado_en no se toca");
    }

    #[test]
    fn el_requisito_del_nivel_4_lee_el_mejor_completo_y_una_mejora_o_una_ampliacion_no_lo_quitan() {
        use crate::edificio::{Edificio, Estado as EstadoEdificio};
        use crate::nivel::Falta;
        let r = reglas();
        let mut sala = Edificio::nuevo(0, Tipo::SalaConsejo, EstadoEdificio::Activo);
        sala.nivel_interno = 1;
        let gate = |rs: &[Recinto]| r.nivel.gates(4, &[sala.clone()], (2_000, 1_600, 0), nivel_del_mejor_completo(rs), 0).unwrap();
        assert_eq!(gate(&[]), vec![Falta::Edificios]);
        assert_eq!(gate(&[recinto(1, 1, anillo(20, &[0], 0), 19, true)]), vec![Falta::Edificios], "la empalizada no basta");
        let mut piedra = recinto(1, 2, anillo(20, &[0], 0), 19, true);
        assert_eq!(gate(&[piedra.clone()]), vec![]);
        piedra.mejora = Some(Mejora { nivel: 3, avance: 2 });
        assert_eq!(gate(&[piedra.clone()]), vec![], "una mejora en curso cuenta con el nivel de antes");
        assert_eq!(gate(&[piedra.clone(), recinto(2, 1, anillo(40, &[0], 0), 5, false)]), vec![], "y una ampliación en obra, también");
        piedra.mejora = None;
        piedra.avance = 13;
        assert_eq!(gate(&[piedra]), vec![Falta::Edificios], "uno dañado por una conquista no vale hasta repararse");
    }

    #[test]
    fn sin_cola_de_eventos_avanzar_hasta_levanta_cada_celda_en_su_instante_y_cierra_el_anillo() {
        let r = reglas();
        let mut a = plaza(&r, 2);
        a.comprometer_recinto(0, 1, anillo(5, &[], 0), vec![], 0, &mut vec![]);
        let (mut f, mut s) = (SinMundo, SitiosLibres);
        let mut x = exterior(&r, &mut f, &mut s);
        let mut ev = vec![];
        a.levantar_recintos(0, &mut x, &mut ev);
        assert_eq!(a.recintos[0].avance, 0, "la primera celda sale en el instante de la orden");
        let mut cerrada_en = None;
        for minuto in 1..=90 {
            for e in a.avanzar_hasta(minuto * MIN, &mut x) {
                if let Evento::RecintoCompletado { .. } = e {
                    cerrada_en = Some(minuto * MIN);
                }
            }
            assert_eq!(a.recintos[0].avance, (minuto / 15).min(4) as i32, "minuto {minuto}");
        }
        assert_eq!((cerrada_en, a.recintos[0].completado_en), (Some(60 * MIN), Some(60 * MIN)));
        assert!(a.recintos[0].siguiente_celda_en.is_none() && a.fines_de_recintos().next().is_none());
    }

    #[test]
    fn la_proyeccion_para_la_ciudad_separa_muros_y_puertas_y_marca_los_completos() {
        let r = anillo(6, &[1], 3);
        let ya = recinto(1, 2, r.clone(), 5, true);
        let a = proyeccion(&[ya, recinto(2, 1, r, 2, false)]);
        assert_eq!(a.len(), 2);
        assert_eq!(a[0].puertas, vec![Celda::new(1, 0)]);
        assert_eq!(a[0].muros.len(), 5, "muro y torre ocupan suelo");
        assert_eq!((a[0].completo, a[1].completo), (true, false));
        assert_eq!(a[1].muros.len(), 5, "las celdas sin levantar también ocupan suelo");
    }

    #[test]
    fn la_muralla_arrasada_se_vuelve_a_levantar_a_mitad_de_coste_y_de_tiempo_aunque_fuera_por_piezas() {
        let r = reglas();
        let mut a = plaza(&r, 5);
        a.recintos = vec![recinto(1, 1, anillo(4, &[], 0), 3, true), recinto(2, 1, anillo(4, &[], 0), 1, false)];
        arrasar(&mut a.recintos);
        assert!(a.recintos.iter().all(|x| x.levantadas() == 0 && x.arrasado));
        let entera = r.muralla.coste_de_celda(ClaseCelda::Muro, 1);
        let antes: Vec<_> = entera.iter().map(|&(rc, _)| a.almacen.cantidad(rc)).collect();
        pasada(&r, &mut a, 0, &[0; N]);
        for (&(rc, n), antes) in entera.iter().zip(antes) {
            assert_eq!(antes - a.almacen.cantidad(rc), 2 * ((n + 1) / 2), "una celda a la mitad en cada recinto");
        }
        let siguiente = a.recintos[0].siguiente_celda_en.unwrap();
        assert_eq!(siguiente, a.tiempo_de_celdas(&r, 1, 1) / 2);
        for k in 1..4 {
            pasada(&r, &mut a, k * siguiente, &[0; N]);
        }
        assert!(a.recintos.iter().all(|x| x.completo() && !x.arrasado));
    }

    #[test]
    fn arrasada_no_se_le_cobra_mantenimiento_durante_el_plazo() {
        let r = reglas();
        let mut a = Asentamiento::fundar(&r, 0, &[], 0);
        for rc in crate::recurso::TODOS {
            a.almacen.poner(rc, 0);
        }
        let t = r.mantenimiento.gracia_minutos * base::MS_POR_MINUTO;
        let lleno = a.medidor.valor;
        a.sin_cobro_hasta = t + 1;
        let (mut f, mut s) = (SinMundo, SitiosLibres);
        a.avanzar_minuto(t, &mut exterior(&r, &mut f, &mut s));
        assert_eq!(a.medidor.valor, lleno);
        a.avanzar_minuto(t + base::MS_POR_MINUTO, &mut exterior(&r, &mut f, &mut s));
        assert!(a.medidor.valor < lleno);
    }
}

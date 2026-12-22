use crate::almacen::Almacen;
use crate::datos::{por, razon, BandaNutricion, BienDeConsumo, Categoria, ReglasAlimentarias, ReglasPoblacion, UNO};
use crate::recurso::Recurso;
use base::Mil;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Poblacion {
    pub pesants: i64,
    pub artesanos: i64,
    pub nobleza: i64,
    pub restos: [Mil; 3],
    pub nutricion: Mil,
    pub recuperando: bool,
    pub historial: Vec<(Mil, Mil)>,
    pub cesta: Vec<(Recurso, Mil, i64)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PoliticaAlimentaria {
    Bonanza,
    #[default]
    Normal,
    Austeridad,
    Racionamiento,
}

impl PoliticaAlimentaria {
    pub const TODAS: [Self; 4] = [Self::Bonanza, Self::Normal, Self::Austeridad, Self::Racionamiento];

    pub fn nombre(self) -> &'static str {
        ["bonanza", "normal", "austeridad", "racionamiento"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstadoAlimentario {
    Bien,
    Leve,
    Moderada,
    Grave,
    Hambruna,
}

impl EstadoAlimentario {
    pub const TODOS: [Self; 5] = [Self::Bien, Self::Leve, Self::Moderada, Self::Grave, Self::Hambruna];

    pub fn nombre(self) -> &'static str {
        ["bien", "leve", "moderada", "grave", "hambruna"][self as usize]
    }
}

fn llega(a: &ReglasAlimentarias, valor: i64, umbral: i64) -> bool {
    valor + a.tolerancia >= umbral
}

fn por_arriba(a: i64, b: i64) -> i64 {
    ((a as i128 * b as i128 + UNO as i128 - 1) / UNO as i128) as i64
}

#[derive(Clone, Debug)]
pub struct Entorno {
    pub capacidad_pesants: Mil,
    pub capacidad_artesanos: Mil,
    pub capacidad_nobles: Mil,
    pub techo: Mil,
    pub hay_transformacion: bool,
    pub hay_palacio: bool,
    pub ciudadanos: u32,
    pub politica: PoliticaAlimentaria,
    pub felicidad: i64,
    pub orden: i64,
    pub factor_nobleza: i64,
    pub factor_recaudacion: i64,
    pub cesta: i64,
    pub suelo: i64,
    pub empuje: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Suceso {
    PrimerosArtesanos,
    PrimerosNobles,
    Hambruna { pesants: i64, artesanos: i64, nobleza: i64 },
}

fn acumular(resto: &mut Mil, delta: Mil) -> i64 {
    if *resto * delta < 0 {
        *resto = 0;
    }
    *resto += delta;
    let personas = *resto / 1000;
    *resto -= personas * 1000;
    personas
}

fn mueren(clase: &mut i64, resto: &mut Mil, fraccion: i64, margen: &mut i64) -> i64 {
    let muertos = (-acumular(resto, -por(*clase * 1000, fraccion))).min(*margen);
    *margen -= muertos;
    *clase -= muertos;
    muertos
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Nutrido {
    pub modificadores: [Mil; 3],
    pub saciedad: i64,
    pub necesidad: Mil,
    pub comido: Vec<(Recurso, Mil)>,
}

const ITERACIONES_DE_SACIEDAD: usize = 8;

struct Toma<'a> {
    bien: &'a BienDeConsumo,
    comido: Mil,
    cobertura: i64,
}

struct Comida<'a> {
    saciedad: i64,
    necesidad: Mil,
    tomas: Vec<Toma<'a>>,
}

fn cobertura(comido: Mil, parte: Mil) -> i64 {
    if parte > 0 { razon(comido, parte).min(UNO) } else { 0 }
}

pub fn repartir_entre_basicos<'a>(basicos: impl Iterator<Item = &'a BienDeConsumo>, almacen: &Almacen, cantidad: Mil) -> Vec<(&'a BienDeConsumo, Mil)> {
    let mut tomas: Vec<(&BienDeConsumo, Mil)> = basicos.map(|b| (b, 0)).collect();
    let mut orden: Vec<usize> = (0..tomas.len()).collect();
    orden.sort_by_key(|&i| (almacen.disponible(tomas[i].0.recurso), i));
    let mut queda = cantidad;
    for (puestos, &i) in (1..=orden.len()).rev().zip(&orden) {
        tomas[i].1 = (queda / puestos as i64).min(almacen.disponible(tomas[i].0.recurso).max(0));
        queda -= tomas[i].1;
    }
    tomas
}

impl Poblacion {
    pub fn nueva(r: &ReglasPoblacion) -> Self {
        Self { pesants: r.pesants_inicial / 1000, artesanos: 0, nobleza: 0, restos: [0; 3], nutricion: r.hambre.nutricion_inicial, recuperando: false, historial: vec![], cesta: vec![] }
    }

    pub fn cobertura_de(&self, recurso: Recurso) -> i64 {
        self.cesta.iter().find(|c| c.0 == recurso).map_or(0, |c| c.2)
    }

    // shortcut: lo que come en 24 h es lo del último minuto × los minutos de la ventana, afinarlo si la comida cambia mucho dentro del día.
    pub fn cesta_de_impuestos(&self, r: &ReglasPoblacion, importado_24h: &dyn Fn(Recurso) -> Mil) -> i64 {
        let suma: i64 = self
            .cesta
            .iter()
            .map(|&(recurso, comido, cobertura)| {
                let aporte = r.bienes.iter().find(|b| b.recurso == recurso).map_or(0, |b| b.aporte);
                let importada = razon(importado_24h(recurso), comido * r.minutos_de_cesta).min(UNO);
                por(por(aporte, cobertura), r.rinde_propio + por(UNO - r.rinde_propio, importada))
            })
            .sum();
        razon(suma, r.bienes.iter().map(|b| b.aporte).sum())
    }

    pub fn total(&self) -> i64 {
        self.pesants + self.artesanos + self.nobleza
    }

    pub fn enteros(&self) -> (i64, i64, i64) {
        (self.pesants, self.artesanos, self.nobleza)
    }

    pub fn comida_prevista(&self, r: &ReglasPoblacion, politica: PoliticaAlimentaria, pausados: &[Recurso], almacen: &Almacen) -> Vec<(Recurso, Mil)> {
        self.comida(r, politica, pausados, almacen).tomas.iter().filter(|t| t.comido > 0).map(|t| (t.bien.recurso, t.comido)).collect()
    }

    pub fn saciedad(&self, r: &ReglasPoblacion, politica: PoliticaAlimentaria, pausados: &[Recurso], almacen: &Almacen) -> i64 {
        self.comida(r, politica, pausados, almacen).saciedad
    }

    fn comida<'a>(&self, r: &'a ReglasPoblacion, politica: PoliticaAlimentaria, pausados: &[Recurso], almacen: &Almacen) -> Comida<'a> {
        let racion = r.alimentaria.raciones[politica as usize];
        let base = por(self.total() * 1000, r.consumo_por_habitante);
        let acompanamiento = por(por(self.total() * 1000, r.acompanamiento_por_cabeza), racion);
        let candidatos: Vec<&BienDeConsumo> = r.bienes.iter().filter(|b| !pausados.contains(&b.recurso) && almacen.disponible(b.recurso) > 0).collect();
        let con = |saciedad: i64| {
            let necesidad = razon(base, saciedad);
            let objetivo = por_arriba(necesidad, racion);
            let parte = razon(acompanamiento, saciedad);
            let mut tomas: Vec<Toma> = candidatos
                .iter()
                .filter(|b| b.categoria != Categoria::Basico)
                .map(|&bien| {
                    let comido = parte.min(almacen.disponible(bien.recurso));
                    Toma { bien, comido, cobertura: cobertura(comido, parte) }
                })
                .collect();
            let grueso = (objetivo - tomas.iter().map(|t| t.comido).sum::<Mil>()).max(0);
            let basicos = repartir_entre_basicos(candidatos.iter().copied().filter(|b| b.categoria == Categoria::Basico), almacen, grueso);
            let parte_basico = grueso / basicos.len().max(1) as i64;
            tomas.extend(basicos.into_iter().map(|(bien, comido)| Toma { bien, comido, cobertura: cobertura(comido, parte_basico) }));
            (necesidad, tomas)
        };
        let mut saciedad = UNO;
        let (mut necesidad, mut tomas) = con(saciedad);
        for _ in 0..ITERACIONES_DE_SACIEDAD {
            let nueva = UNO + tomas.iter().map(|t| por(t.bien.aporte, t.cobertura)).sum::<i64>();
            if nueva == saciedad {
                break;
            }
            saciedad = nueva;
            (necesidad, tomas) = con(saciedad);
        }
        Comida { saciedad, necesidad, tomas }
    }

    pub fn nutrir(&mut self, r: &ReglasPoblacion, e: &Entorno, pausados: &[Recurso], almacen: &mut Almacen, sucesos: &mut Vec<Suceso>) -> Nutrido {
        let (h, a) = (&r.hambre, &r.alimentaria);
        let comida = self.comida(r, e.politica, pausados, almacen);
        let mut modificadores = [UNO; 3];
        let mut comido = 0;
        let mut por_bien = vec![];
        for toma in &comida.tomas {
            let n = almacen.consumir(toma.bien.recurso, toma.comido);
            if n > 0 {
                por_bien.push((toma.bien.recurso, n));
            }
            comido += n;
            for clase in (0..3).filter(|&c| toma.bien.clases[c]) {
                modificadores[clase] = por(modificadores[clase], UNO + por(toma.bien.modificador - UNO, toma.cobertura));
            }
        }
        self.cesta = comida.tomas.iter().filter(|t| t.bien.aporte > 0 && t.comido > 0).map(|t| (t.bien.recurso, t.comido, t.cobertura)).collect();
        if self.total() == 0 {
            self.historial.clear();
        } else {
            match self.historial.len() {
                0 => self.historial = vec![(comida.necesidad, comida.necesidad); a.ventana - 1],
                n if n >= a.ventana => drop(self.historial.remove(0)),
                _ => {}
            }
            self.historial.push((comido, comida.necesidad));
            self.nutricion = (self.nutricion + a.estados[self.estado(a) as usize].nutricion_por_minuto).clamp(0, 100_000);
            if self.nutricion <= h.umbral_muerte {
                self.recuperando = true;
            } else if self.nutricion >= h.umbral_recuperacion {
                self.recuperando = false;
            }
            if self.mortalidad_activa(r) {
                let mut margen = (self.total() - e.suelo).max(0);
                let mp = mueren(&mut self.pesants, &mut self.restos[0], h.muerte_por_minuto, &mut margen);
                let ma = mueren(&mut self.artesanos, &mut self.restos[1], h.muerte_por_minuto, &mut margen);
                let mn = mueren(&mut self.nobleza, &mut self.restos[2], h.muerte_nobleza_por_minuto, &mut margen);
                if mp + ma + mn > 0 {
                    sucesos.push(Suceso::Hambruna { pesants: mp, artesanos: ma, nobleza: mn });
                }
            }
        }
        let del_estado = por(self.factor_crecimiento_estado(a), self.bonus_bonanza(a, e.politica));
        modificadores.iter_mut().for_each(|m| *m = por(*m, del_estado));
        Nutrido { modificadores, saciedad: comida.saciedad, necesidad: comida.necesidad, comido: por_bien }
    }

    pub fn cobertura_media(&self) -> i64 {
        let (consumido, necesidad) = self.historial.iter().fold((0, 0), |(c, n), &(x, y)| (c + x, n + y));
        if necesidad > 0 { razon(consumido, necesidad) } else { UNO }
    }

    pub fn cobertura_instantanea(&self, a: &ReglasAlimentarias) -> i64 {
        match self.historial.last() {
            Some(&(consumido, necesidad)) if necesidad > 0 => razon(consumido, necesidad).clamp(0, a.cobertura_maxima),
            _ => UNO,
        }
    }

    pub fn estado(&self, a: &ReglasAlimentarias) -> EstadoAlimentario {
        let media = self.cobertura_media();
        EstadoAlimentario::TODOS.into_iter().find(|&e| llega(a, media, a.estados[e as usize].cobertura_desde)).unwrap_or(EstadoAlimentario::Hambruna)
    }

    pub fn mortalidad_activa(&self, r: &ReglasPoblacion) -> bool {
        let a = &r.alimentaria;
        self.nutricion <= r.hambre.umbral_muerte && self.estado(a) == EstadoAlimentario::Hambruna && !llega(a, self.cobertura_instantanea(a), r.hambre.umbral_cobertura_mortalidad)
    }

    pub fn factor_crecimiento_estado(&self, a: &ReglasAlimentarias) -> i64 {
        a.estados[self.estado(a) as usize].factor_crecimiento
    }

    pub fn bonanza_cumplida(&self, a: &ReglasAlimentarias, politica: PoliticaAlimentaria) -> bool {
        let minima = a.bonanza_cobertura_minima;
        politica == PoliticaAlimentaria::Bonanza && llega(a, self.cobertura_instantanea(a), minima) && llega(a, self.cobertura_media(), minima)
    }

    pub fn bonus_bonanza(&self, a: &ReglasAlimentarias, politica: PoliticaAlimentaria) -> i64 {
        if self.bonanza_cumplida(a, politica) { a.bonanza_factor } else { UNO }
    }

    pub fn banda<'a>(&self, a: &'a ReglasAlimentarias) -> &'a BandaNutricion {
        a.bandas.iter().find(|b| self.nutricion >= b.nutricion_desde).expect("bandasNutricion cubre la nutrición desde 0")
    }

    pub fn factor_recaudacion(&self, a: &ReglasAlimentarias, politica: PoliticaAlimentaria) -> i64 {
        por(self.banda(a).factor_recaudacion, a.factores_recaudacion[politica as usize])
    }

    pub fn crecer(&mut self, r: &ReglasPoblacion, e: &Entorno, modificadores: [Mil; 3], sucesos: &mut Vec<Suceso>) {
        let h = &r.hambre;
        if self.recuperando || self.nutricion <= h.umbral_muerte {
            return;
        }
        let comida = h.factor_crecimiento_minimo + por(UNO - h.factor_crecimiento_minimo, razon(self.nutricion, 100_000));
        let espacio = |p: Mil, cap: Mil| if cap <= 0 { 0 } else { razon(cap - p, cap).clamp(0, UNO) };
        let tasa = |base: i64, esp: i64, clase: usize| por(por(por(por(por(base, comida), esp), e.felicidad), modificadores[clase]), e.orden);
        let con_resto = |personas: i64, resto: Mil| personas * 1000 + resto.max(0);

        let (pes, art, nob) = (con_resto(self.pesants, self.restos[0]), con_resto(self.artesanos, self.restos[1]), con_resto(self.nobleza, self.restos[2]));
        let (esp_p, esp_a, esp_n) = (espacio(pes, e.capacidad_pesants), espacio(art, e.capacidad_artesanos), espacio(nob, e.capacidad_nobles));
        let mut inc_p = por(pes, tasa(if e.empuje { r.tasa_pesants_empuje } else { r.tasa_pesants }, esp_p, 0));
        let (mut inc_a, mut inc_n) = (0, 0);

        if e.hay_transformacion && esp_a > 0 && modificadores[1] > 0 {
            if self.artesanos == 0 {
                self.artesanos = 1;
                sucesos.push(Suceso::PrimerosArtesanos);
            } else {
                inc_a = por(art, tasa(r.tasa_artesanos, esp_a, 1));
            }
        }
        if e.ciudadanos >= r.min_ciudadanos_nobleza && e.hay_palacio && esp_n > 0 && modificadores[2] > 0 {
            if self.nobleza == 0 {
                self.nobleza = 1;
                sucesos.push(Suceso::PrimerosNobles);
            } else {
                inc_n = por(por(nob, tasa(r.tasa_nobleza, esp_n, 2)), e.factor_nobleza);
            }
        }

        let bruto = inc_p + inc_a + inc_n;
        let total = con_resto(self.pesants, self.restos[0]) + con_resto(self.artesanos, self.restos[1]) + con_resto(self.nobleza, self.restos[2]);
        let libre = (e.techo - total).max(0);
        let factor = if bruto > libre && bruto > 0 { razon(libre, bruto) } else { UNO };
        inc_p = por(inc_p, factor);
        self.pesants += acumular(&mut self.restos[0], inc_p);
        self.artesanos += acumular(&mut self.restos[1], por(inc_a, factor));
        self.nobleza += acumular(&mut self.restos[2], por(inc_n, factor));
    }

    pub fn recaudacion_por_minuto(&self, r: &ReglasPoblacion, e: &Entorno) -> Mil {
        let base = por(self.pesants * 1000, r.impuesto_pesants) + por(self.artesanos * 1000, r.impuesto_artesanos) + por(self.nobleza * 1000, r.impuesto_nobleza);
        let impuestos = if e.empuje { UNO } else { r.impuesto_minimo + por(UNO - r.impuesto_minimo, e.cesta) };
        por(por(por(base, e.factor_recaudacion), self.factor_recaudacion(&r.alimentaria, e.politica)), impuestos)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::Reglas;

    const SIN_BIENES: [Mil; 3] = [UNO; 3];

    fn trigo(n: Mil) -> Almacen {
        con_bienes(&[(Recurso::Trigo, n)])
    }

    fn con_bienes(cantidades: &[(Recurso, Mil)]) -> Almacen {
        let mut a = Almacen::nuevo(10_000_000);
        cantidades.iter().for_each(|&(recurso, n)| a.poner(recurso, n));
        a
    }

    fn entorno() -> Entorno {
        Entorno {
            capacidad_pesants: 150_000,
            capacidad_artesanos: 100_000,
            capacidad_nobles: 0,
            techo: 300_000,
            hay_transformacion: false,
            hay_palacio: false,
            ciudadanos: 0,
            politica: PoliticaAlimentaria::Normal,
            felicidad: UNO,
            orden: UNO,
            factor_nobleza: UNO,
            factor_recaudacion: UNO,
            suelo: 0,
            cesta: UNO,
            empuje: false,
        }
    }

    fn continua(p: &Poblacion) -> Mil {
        p.pesants * 1000 + p.restos[0]
    }

    fn con(pesants: i64, artesanos: i64, nobleza: i64, nutricion: Mil) -> Poblacion {
        Poblacion { pesants, artesanos, nobleza, restos: [0; 3], nutricion, recuperando: false, historial: vec![], cesta: vec![] }
    }

    #[test]
    fn nace_con_sesenta_pesants_enteros_y_nutricion_llena() {
        let r = Reglas::cargar().poblacion;
        let p = Poblacion::nueva(&r);
        assert_eq!((p.enteros(), p.restos, p.nutricion, p.recuperando, p.historial.len()), ((60, 0, 0), [0; 3], 100_000, false, 0));
    }

    #[test]
    fn la_comida_prevista_y_la_saciedad_son_las_que_luego_usa_nutrir_y_lo_pausado_no_se_come() {
        let r = Reglas::cargar().poblacion;
        let p = con(200, 60, 10, 100_000);
        let todo: Vec<(Recurso, Mil)> = r.bienes.iter().map(|b| (b.recurso, 30_000)).collect();
        for pausados in [vec![], vec![Recurso::Carne], vec![Recurso::Trigo, Recurso::Vino]] {
            let mut almacen = con_bienes(&todo);
            let antes = almacen.clone();
            let prevista = p.comida_prevista(&r, PoliticaAlimentaria::Normal, &pausados, &almacen);
            let saciedad = p.saciedad(&r, PoliticaAlimentaria::Normal, &pausados, &almacen);
            let n = p.clone().nutrir(&r, &entorno(), &pausados, &mut almacen, &mut vec![]);
            let s = n.saciedad;
            let mut comido: Vec<(Recurso, Mil)> = r.bienes.iter().map(|b| (b.recurso, antes.disponible(b.recurso) - almacen.disponible(b.recurso))).filter(|&(_, n)| n > 0).collect();
            let mut a = prevista.clone();
            a.sort();
            comido.sort();
            assert_eq!(a, comido, "con {pausados:?} pausados");
            let mut dicho = n.comido.clone();
            dicho.sort();
            assert_eq!(dicho, comido, "lo comido que devuelve es lo que salió del almacén");
            assert!(n.necesidad > 0 && n.necesidad <= comido.iter().map(|&(_, x)| x).sum::<Mil>(), "con todo de sobra come su necesidad entera");
            assert_eq!(saciedad, s);
            assert!(pausados.iter().all(|x| prevista.iter().all(|(y, _)| y != x)), "lo pausado no se come");
        }
        assert!(p.comida_prevista(&r, PoliticaAlimentaria::Normal, &[], &con_bienes(&[])).is_empty());
    }

    #[test]
    fn el_consumo_es_el_de_la_regla_por_habitante_y_la_politica_lo_escala() {
        let r = Reglas::cargar().poblacion;
        let p = Poblacion::nueva(&r);
        let n = por(60_000, r.consumo_por_habitante);
        assert_eq!(p.comida_prevista(&r, PoliticaAlimentaria::Normal, &[], &trigo(1_000_000)), vec![(Recurso::Trigo, n)], "60 habitantes, solo de trigo");
        assert_eq!(p.comida_prevista(&r, PoliticaAlimentaria::Racionamiento, &[], &trigo(1_000_000)), vec![(Recurso::Trigo, por_arriba(n, 650_000))]);
    }

    #[test]
    fn crece_en_logistica_en_personas_enteras_y_se_para_en_el_cupo() {
        let r = Reglas::cargar().poblacion;
        let (mut p, e, mut s) = (Poblacion::nueva(&r), entorno(), vec![]);
        let mut antes = p.pesants;
        for _ in 0..600 {
            p.nutrir(&r, &e, &[], &mut trigo(1_000_000), &mut s);
            p.crecer(&r, &e, SIN_BIENES, &mut s);
            assert!(p.pesants >= antes, "nunca baja con comida");
            assert!(continua(&p) <= e.capacidad_pesants, "nunca pasa del cupo de Viviendas");
            assert!((0..1000).contains(&p.restos[0]), "el resto es una fracción de persona: {}", p.restos[0]);
            antes = p.pesants;
        }
        assert!(p.pesants >= 149, "tras 10 h llena las Viviendas: {}", p.pesants);
        assert!(s.is_empty());
    }

    #[test]
    fn el_primer_ritmo_es_el_de_siempre_y_el_resto_guarda_lo_que_no_llega_a_persona() {
        let r = Reglas::cargar().poblacion;
        let (mut p, e) = (con(20, 0, 0, 100_000), entorno());
        p.crecer(&r, &e, SIN_BIENES, &mut vec![]);
        assert_eq!((p.pesants, p.restos[0]), (20, 416));
        p.crecer(&r, &e, SIN_BIENES, &mut vec![]);
        assert_eq!((p.pesants, p.restos[0]), (20, 839));
    }

    #[test]
    fn sin_comida_la_hambruna_gasta_la_nutricion_en_715_minutos_mas_la_transicion_del_promedio() {
        let r = reglas_de_diseno();
        let (mut p, e, mut s) = (con(1600, 0, 0, 100_000), entorno(), vec![]);
        let mut minutos = 0;
        while p.nutricion > 0 {
            p.nutrir(&r, &e, &[], &mut trigo(0), &mut s);
            minutos += 1;
            assert!(s.is_empty(), "con nutrición positiva no muere nadie (minuto {minutos})");
        }
        assert_eq!(minutos, 9 + 713);
        assert!((715..730).contains(&minutos) && p.recuperando);
    }

    #[test]
    fn la_muerte_es_simetrica_al_crecimiento_con_diez_habitantes_muere_uno_cada_dos_minutos() {
        let mut r = Reglas::cargar().poblacion;
        (r.hambre.muerte_por_minuto, r.hambre.muerte_nobleza_por_minuto) = (50_000, 10_000);
        let (mut p, e, mut s) = (en_hambruna(con(10, 0, 0, 0)), entorno(), vec![]);
        let mut vivos = vec![];
        for _ in 0..4 {
            p.nutrir(&r, &e, &[], &mut trigo(0), &mut s);
            vivos.push((p.pesants, p.restos[0]));
        }
        assert_eq!(vivos, vec![(10, -500), (9, 0), (9, -450), (9, -900)], "la mitad cada minuto y, con 9, el 5 % de 9 es 0,45");
        let mut q = en_hambruna(con(100, 0, 100, 0));
        for _ in 0..10 {
            q.nutrir(&r, &e, &[], &mut trigo(0), &mut vec![]);
        }
        assert_eq!(q.nobleza, 91);
        assert!((58..=62).contains(&q.pesants), "0,95^10 de 100 es 59,9: {}", q.pesants);
    }

    #[test]
    fn veinticuatro_horas_de_mortalidad_dejan_el_48_7_por_ciento_y_solo_la_hambruna_con_cobertura_baja_mata() {
        let r = reglas_de_diseno();
        let (mut p, e, mut s) = (en_hambruna(con(1000, 1000, 1000, 0)), entorno(), vec![]);
        for _ in 0..1440 {
            p.nutrir(&r, &e, &[], &mut trigo(0), &mut s);
        }
        assert!((486..=488).contains(&p.pesants) && (486..=488).contains(&p.artesanos), "0,9995^1440 = 48,67 %: {}", p.pesants);
        assert!((865..=867).contains(&p.nobleza), "0,9999^1440 = 86,6 %: {}", p.nobleza);
        let (mut q, mut s) = (con(1000, 0, 0, 0), vec![]);
        for _ in 0..40 {
            q.nutrir(&r, &e, &[], &mut trigo(5_000), &mut s);
        }
        assert_eq!((q.estado(&r.alimentaria), q.nutricion, q.pesants, s.is_empty()), (EstadoAlimentario::Grave, 0, 1000, true));
        let mut z = en_hambruna(con(1000, 0, 0, 0));
        z.nutrir(&r, &e, &[], &mut trigo(1_000_000), &mut s);
        assert_eq!((z.estado(&r.alimentaria), z.pesants, s.is_empty()), (EstadoAlimentario::Hambruna, 1000, true));
    }

    #[test]
    fn d7_con_nutricion_cero_nadie_crece_solo_hay_mortalidad() {
        let r = Reglas::cargar().poblacion;
        let mut e = entorno();
        e.hay_transformacion = true;
        e.hay_palacio = true;
        e.ciudadanos = 3;
        e.capacidad_nobles = 80_000;
        let mut p = con(20, 5, 5, 0);
        p.crecer(&r, &e, SIN_BIENES, &mut vec![]);
        assert_eq!((p.enteros(), p.restos), ((20, 5, 5), [0; 3]));
        let mut q = con(20, 0, 0, 0);
        let mut s = vec![];
        q.crecer(&r, &e, SIN_BIENES, &mut s);
        assert!((q.enteros(), s.is_empty()) == ((20, 0, 0), true), "ni siquiera los primeros artesanos o nobles");
    }

    #[test]
    fn tras_tocar_cero_no_crece_nadie_hasta_40_y_entonces_el_factor_es_052_y_si_vuelve_a_cero_se_bloquea_otra_vez() {
        let r = reglas_de_diseno();
        let mut e = entorno();
        e.hay_transformacion = true;
        let mut p = bien_alimentada(con(100, 0, 0, 0));
        p.recuperando = true;
        let mut s = vec![];
        let mut antes = p.nutricion;
        while p.nutricion < 40_000 {
            let modificadores = p.nutrir(&r, &e, &[], &mut trigo(1_000_000), &mut s).modificadores;
            assert!(p.nutricion > antes, "sube con el suministro completo");
            antes = p.nutricion;
            if p.nutricion < 40_000 {
                p.crecer(&r, &e, modificadores, &mut s);
                assert_eq!((p.enteros(), p.recuperando, s.is_empty()), ((100, 0, 0), true, true), "nutrición {}", p.nutricion);
            }
        }
        assert_eq!((p.nutricion, p.recuperando), (40_000, false), "160 minutos desde 0: se libera al llegar a 40");
        let crecimiento = |nutricion: Mil| {
            let mut q = con(20, 0, 0, nutricion);
            q.crecer(&r, &entorno(), SIN_BIENES, &mut vec![]);
            continua(&q) - 20_000
        };
        assert!((crecimiento(40_000) - por(crecimiento(100_000), 520_000)).abs() <= 1, "0,2 + 0,8 × 0,4 = 0,52");
        p.crecer(&r, &e, SIN_BIENES, &mut s);
        assert_eq!((p.artesanos, s.clone()), (1, vec![Suceso::PrimerosArtesanos]), "ya entra el primer artesano");
        p.nutricion = 39_000;
        p.nutrir(&r, &e, &[], &mut trigo(0), &mut s);
        assert!(!p.recuperando);
        p.nutricion = 0;
        p.nutrir(&r, &e, &[], &mut trigo(0), &mut s);
        assert!(p.recuperando);
    }

    fn con_de_sobra(bienes: &[Recurso]) -> Almacen {
        con_bienes(&bienes.iter().map(|&b| (b, 10_000_000)).collect::<Vec<_>>())
    }

    use Recurso::{Aceite, AceiteSesamo, Carne, Cerveza, Pan, Queso, Trigo, Vino};

    #[test]
    fn la_saciedad_de_los_ejemplos_del_diseno_con_cada_bien_a_su_parte_entera() {
        let r = Reglas::cargar().poblacion;
        let p = con(10_000, 0, 0, 100_000);
        let filas: [(&[Recurso], i64); 5] = [
            (&[Trigo], UNO),
            (&[Trigo, Carne], 1_150_000),
            (&[Trigo, Carne, Pan, Queso], 1_450_000),
            (&[Trigo, Carne, Pan, Queso, Vino, Cerveza], 2_050_000),
            (&[Trigo, Carne, Pan, Queso, Vino, Cerveza, Aceite, AceiteSesamo], 3_050_000),
        ];
        for (bienes, saciedad) in filas {
            let mut a = con_de_sobra(bienes);
            let s = p.clone().nutrir(&r, &entorno(), &[], &mut a, &mut vec![]).saciedad;
            assert_eq!(s, saciedad, "con {bienes:?}");
            let comido: Mil = bienes.iter().map(|&b| 10_000_000 - a.disponible(b)).sum();
            assert_eq!(comido, razon(100_000, saciedad), "come la necesidad base entre la saciedad con {bienes:?}");
        }
    }

    #[test]
    fn el_acompanamiento_come_su_parte_y_el_grueso_se_reparte_a_partes_iguales_entre_los_basicos() {
        let r = Reglas::cargar().poblacion;
        let p = con(10_000, 0, 0, 100_000);
        let mut a = con_de_sobra(&[Trigo, Carne, Pan, Vino]);
        let s = p.clone().nutrir(&r, &entorno(), &[], &mut a, &mut vec![]).saciedad;
        assert_eq!(s, 1_600_000);
        let comido = |x| 10_000_000 - a.disponible(x);
        assert_eq!(comido(Vino), razon(4_000, s));
        let grueso = razon(100_000, s) - comido(Vino);
        assert!([Trigo, Carne, Pan].iter().all(|&b| (comido(b) - grueso / 3).abs() <= 2), "un tercio del grueso cada uno: {grueso}");
    }

    #[test]
    fn el_vino_la_cerveza_y_los_dos_aceites_se_comen_a_doble_en_plaza_llena() {
        let r = Reglas::cargar().poblacion;
        for (habitantes, bienes, saciedad, por_minuto) in [(24_000, [Trigo, Carne, Pan, Queso, Vino, Cerveza].as_slice(), 2_050_000, 4_683), (40_000, &[Trigo, Carne, Pan, Queso, Vino, Cerveza, Aceite, AceiteSesamo], 3_050_000, 5_246)] {
            let mut a = con_de_sobra(bienes);
            let n = con(habitantes, 0, 0, 100_000).nutrir(&r, &entorno(), &[], &mut a, &mut vec![]);
            assert_eq!(n.saciedad, saciedad);
            let comido = |b| n.comido.iter().find(|c| c.0 == b).unwrap().1;
            assert_eq!(comido(Vino), por_minuto, "{habitantes} habitantes");
            assert!([Vino, Cerveza, Aceite, AceiteSesamo].iter().filter(|b| bienes.contains(b)).all(|&b| comido(b) == razon(por(habitantes * 1000, 400), saciedad)), "el doble de 0,0002 por cabeza y minuto");
        }
    }

    #[test]
    fn la_tabla_de_impuestos_del_diseno_sale_de_la_cesta_importada_o_propia_y_el_empuje_cobra_entero() {
        let r = Reglas::cargar().poblacion;
        let escalon = [&[][..], &[Carne, Pan, Queso], &[Vino, Cerveza], &[Aceite, AceiteSesamo]];
        let mut cesta = vec![];
        let (mut importados, mut propios) = (vec![], vec![]);
        for bienes in escalon {
            cesta.extend(bienes.iter().map(|&b| (b, 1_000, UNO)));
            let p = Poblacion { cesta: cesta.clone(), ..con(1_000, 0, 0, 100_000) };
            let pct = |importado: i64, empuje: bool| {
                let e = Entorno { cesta: p.cesta_de_impuestos(&r, &|_| importado), empuje, ..entorno() };
                let entera = p.recaudacion_por_minuto(&r, &Entorno { cesta: UNO, ..entorno() });
                (p.recaudacion_por_minuto(&r, &e) * 200 + entera) / (2 * entera)
            };
            importados.push(pct(1_000 * r.minutos_de_cesta, false));
            propios.push(pct(0, false));
            assert_eq!(pct(0, true), 100, "en el empuje de fundación se cobra entero");
        }
        assert_eq!((importados, propios), (vec![20, 38, 61, 100], vec![20, 29, 41, 60]));
    }

    #[test]
    fn un_basico_que_no_llega_a_su_parte_lo_ponen_los_demas() {
        let r = Reglas::cargar().poblacion;
        let p = con(10_000, 0, 0, 100_000);
        let mut a = con_bienes(&[(Trigo, 10_000), (Carne, 10_000_000), (Pan, 10_000_000)]);
        let prevista = p.comida_prevista(&r, PoliticaAlimentaria::Normal, &[], &a);
        let s = p.clone().nutrir(&r, &entorno(), &[], &mut a, &mut vec![]).saciedad;
        assert_eq!(s, 1_300_000);
        let toma = |x| prevista.iter().find(|t| t.0 == x).map_or(0, |t| t.1);
        assert_eq!(toma(Trigo), 10_000, "se lleva todo lo que tiene");
        assert_eq!(toma(Carne) + toma(Pan), 76_923 - 10_000, "lo que falta hasta la necesidad");
        assert!((toma(Carne) - toma(Pan)).abs() <= 1, "a partes iguales entre los dos que tienen");
        assert_eq!(a.disponible(Trigo), 0);
    }

    #[test]
    fn una_cobertura_a_medias_da_medio_aporte_y_medio_salto_de_crecimiento() {
        let r = Reglas::cargar().poblacion;
        let mut p = con(0, 0, 10_000, 100_000);
        let mut a = con_bienes(&[(Trigo, 10_000_000), (Vino, 2_000)]);
        let Nutrido { modificadores: m, saciedad: s, .. } = p.nutrir(&r, &entorno(), &[], &mut a, &mut vec![]);
        let cobertura = razon(2_000, razon(4_000, s));
        assert!((500_000..700_000).contains(&cobertura), "algo más de la mitad, porque la saciedad baja la parte: {cobertura}");
        assert!((s - (UNO + por(300_000, cobertura))).abs() <= 2, "la saciedad es el punto fijo: {s}");
        assert!((m[2] - (UNO + por(500_000, cobertura))).abs() <= 2, "vino ×1,5 con su cobertura: {}", m[2]);
        assert_eq!(a.disponible(Vino), 0, "se come lo que hay");
    }

    #[test]
    fn los_modificadores_con_cada_bien_a_su_parte_entera_van_a_las_clases_de_siempre() {
        let r = Reglas::cargar().poblacion;
        let mut p = con(100, 100, 100, 100_000);
        let mut a = con_de_sobra(&[Trigo, Carne, Pan, Queso, Vino, Cerveza, Aceite, AceiteSesamo]);
        let m = p.nutrir(&r, &entorno(), &[], &mut a, &mut vec![]).modificadores;
        assert_eq!(m, [2_400_000, 1_800_000, 4_218_750], "pesants pan ×2 y carne ×1,2; artesanos queso ×1,5 y carne; nobleza carne, vino, cerveza y los dos aceites");
        let mut b = con_de_sobra(&[Trigo, Carne, Aceite, AceiteSesamo]);
        let m = con(0, 0, 100, 100_000).nutrir(&r, &entorno(), &[AceiteSesamo], &mut b, &mut vec![]).modificadores;
        assert_eq!(m, [1_200_000, 1_200_000, 1_800_000], "carne ×1,2 para las tres clases; la nobleza, además, aceite ×1,5");
        assert_eq!(b.disponible(AceiteSesamo), 10_000_000);
    }

    #[test]
    fn con_el_trigo_pausado_y_nada_mas_la_plaza_pasa_hambre_y_con_otros_basicos_no() {
        let r = Reglas::cargar().poblacion;
        let (mut p, mut a) = (con(4_000, 0, 0, 100_000), con_de_sobra(&[Trigo]));
        let Nutrido { saciedad: s, .. } = p.nutrir(&r, &entorno(), &[Trigo], &mut a, &mut vec![]);
        assert_eq!((s, a.disponible(Trigo), p.cobertura_instantanea(&r.alimentaria)), (UNO, 10_000_000, 0), "no se come el trigo pausado: sin red, cobertura 0");
        let (mut q, mut b) = (con(4_000, 0, 0, 90_000), con_de_sobra(&[Trigo, Pan, Carne]));
        q.nutrir(&r, &entorno(), &[Trigo], &mut b, &mut vec![]);
        assert_eq!((q.nutricion, q.cobertura_instantanea(&r.alimentaria)), (90_000 + r.alimentaria.estados[0].nutricion_por_minuto, UNO));
        let (mut t, mut c) = (con(4_000, 0, 0, 100_000), con_bienes(&[(Carne, 20_000)]));
        let n = t.nutrir(&r, &entorno(), &[Trigo], &mut c, &mut vec![]);
        assert_eq!(c.disponible(Carne), 0);
        assert_eq!(t.cobertura_instantanea(&r.alimentaria), razon(20_000, n.necesidad));
    }

    #[test]
    fn los_modificadores_multiplican_la_tasa_de_su_clase_y_sin_ellos_es_la_de_siempre() {
        let r = Reglas::cargar().poblacion;
        let e = entorno();
        let crecimiento = |m: Mil| {
            let mut p = con(20, 0, 0, 100_000);
            p.crecer(&r, &e, [m, UNO, UNO], &mut vec![]);
            continua(&p) - 20_000
        };
        assert_eq!(crecimiento(UNO), 416);
        assert_eq!(crecimiento(1_800_000), 749, "0,416 × 1,8");
    }

    #[test]
    fn sin_pasar_hambre_crece_con_nutricion_intermedia_como_siempre() {
        let r = Reglas::cargar().poblacion;
        let e = entorno();
        let crecimiento = |nutricion: Mil| {
            let mut p = con(20, 0, 0, nutricion);
            p.crecer(&r, &e, SIN_BIENES, &mut vec![]);
            continua(&p) - 20_000
        };
        assert_eq!(crecimiento(100_000), 416);
        assert_eq!(crecimiento(1), 83, "con la nutrición apenas por encima de 0 el factor es 0,2");
        assert!(crecimiento(50_000) > crecimiento(1) && crecimiento(50_000) < crecimiento(100_000));
    }

    #[test]
    fn los_artesanos_y_la_nobleza_aparecen_cuando_se_cumple_su_condicion() {
        let r = Reglas::cargar().poblacion;
        let (mut p, mut e, mut s) = (Poblacion::nueva(&r), entorno(), vec![]);
        p.crecer(&r, &e, SIN_BIENES, &mut s);
        assert_eq!((p.artesanos, p.nobleza), (0, 0), "sin taller ni Palacio no hay clases nuevas");
        e.hay_transformacion = true;
        p.crecer(&r, &e, SIN_BIENES, &mut s);
        assert_eq!(p.artesanos, 1, "el primero llega sin tirada");
        assert_eq!(s, vec![Suceso::PrimerosArtesanos]);
        e.hay_palacio = true;
        e.capacidad_nobles = 80_000;
        p.crecer(&r, &e, SIN_BIENES, &mut s);
        assert_eq!(p.nobleza, 0, "la nobleza pide un mínimo de ciudadanos");
        e.ciudadanos = 3;
        p.crecer(&r, &e, SIN_BIENES, &mut s);
        assert_eq!(p.nobleza, 1);
        assert_eq!(s.last(), Some(&Suceso::PrimerosNobles));
    }

    #[test]
    fn el_empuje_de_fundacion_crece_a_0_06_y_sin_el_a_0_024() {
        let r = Reglas::cargar().poblacion;
        let (mut con_empuje, mut sin_empuje) = (con(20, 0, 0, 100_000), con(20, 0, 0, 100_000));
        con_empuje.crecer(&r, &Entorno { empuje: true, ..entorno() }, SIN_BIENES, &mut vec![]);
        sin_empuje.crecer(&r, &entorno(), SIN_BIENES, &mut vec![]);
        assert_eq!((con_empuje.pesants, con_empuje.restos[0]), (21, 40));
        assert_eq!((sin_empuje.pesants, sin_empuje.restos[0]), (20, 416));
    }

    #[test]
    fn el_techo_recorta_lo_que_se_anade_pero_no_purga() {
        let r = Reglas::cargar().poblacion;
        let (mut p, mut e) = (con(20, 0, 0, 100_000), entorno());
        e.techo = 21_000;
        p.restos[0] = 900;
        p.crecer(&r, &e, SIN_BIENES, &mut vec![]);
        assert_eq!(continua(&p), 21_000, "el bruto de 0,416 sobre 20,9 se recorta a lo que cabe bajo el techo");
        assert_eq!((p.pesants, p.restos[0]), (21, 0), "y la persona entera entra");
        e.techo = 10_000;
        p.crecer(&r, &e, SIN_BIENES, &mut vec![]);
        assert_eq!(p.total(), 21, "ya por encima del techo no crece, pero tampoco se purga");
    }

    #[test]
    fn la_recaudacion_es_el_espejo_del_consumo_y_la_presion_fiscal_la_sube() {
        let r = Reglas::cargar().poblacion;
        let mut e = entorno();
        let p = con(100, 50, 10, 100_000);
        assert_eq!(p.recaudacion_por_minuto(&r, &e), 1_750);
        e.factor_recaudacion = 1_600_000;
        assert_eq!(p.recaudacion_por_minuto(&r, &e), 2_800);
    }

    fn reglas_de_diseno() -> ReglasPoblacion {
        let mut r = Reglas::cargar().poblacion;
        (r.consumo_por_habitante, r.acompanamiento_por_cabeza) = (10_000, 200);
        (r.hambre.muerte_por_minuto, r.hambre.muerte_nobleza_por_minuto) = (500, 100);
        r
    }

    #[test]
    fn con_suelo_la_hambruna_no_baja_la_poblacion_de_el_y_con_el_suelo_en_cero_mata_como_siempre() {
        let r = reglas_de_diseno();
        let (mut s, mut e) = (vec![], entorno());
        e.suelo = 100;
        let mut p = en_hambruna(con(600, 300, 100, 0));
        for _ in 0..10_000 {
            p.nutrir(&r, &e, &[], &mut trigo(0), &mut s);
            assert!(p.total() >= 100, "nunca por debajo del suelo: {}", p.total());
        }
        assert_eq!(p.total(), 100, "llega al suelo exacto y se queda");
        let mut q = en_hambruna(con(600, 300, 100, 0));
        for _ in 0..10_000 {
            q.nutrir(&r, &entorno(), &[], &mut trigo(0), &mut s);
        }
        assert!(q.total() < 100, "sin suelo sigue muriendo: {}", q.total());
    }

    fn en_hambruna(mut p: Poblacion) -> Poblacion {
        p.historial = vec![(0, 1_000_000); 15];
        p
    }

    fn bien_alimentada(mut p: Poblacion) -> Poblacion {
        p.historial = vec![(1_000, 1_000); 15];
        p
    }

    fn con_cobertura(ppm: i64) -> Poblacion {
        Poblacion { historial: vec![(ppm, UNO); 15], ..con(1000, 0, 0, 100_000) }
    }

    fn entorno_con(politica: PoliticaAlimentaria) -> Entorno {
        Entorno { politica, ..entorno() }
    }

    #[test]
    fn las_cuatro_politicas_con_1600_habitantes_de_solo_trigo_comen_su_racion_y_la_cobertura_es_contra_n() {
        let r = reglas_de_diseno();
        let filas = [
            (PoliticaAlimentaria::Bonanza, 17_600, 1_100_000),
            (PoliticaAlimentaria::Normal, 16_000, UNO),
            (PoliticaAlimentaria::Austeridad, 13_600, 850_000),
            (PoliticaAlimentaria::Racionamiento, 10_400, 650_000),
        ];
        for (politica, comido, cobertura) in filas {
            let (mut p, mut a) = (con(1600, 0, 0, 100_000), trigo(1_000_000));
            let n = p.nutrir(&r, &entorno_con(politica), &[], &mut a, &mut vec![]);
            assert_eq!((1_000_000 - a.disponible(Trigo), n.necesidad, p.cobertura_instantanea(&r.alimentaria)), (comido, 16_000, cobertura), "{politica:?}");
            assert_eq!(n.comido, vec![(Trigo, comido)]);
        }
    }

    #[test]
    fn la_saciedad_no_depende_de_la_politica_y_la_comida_es_la_racion_de_la_necesidad_sin_ventajas_por_reducirla() {
        let r = reglas_de_diseno();
        let p = con(1600, 0, 0, 100_000);
        let cuatro: &[Recurso] = &[Trigo, Carne, Pan, Queso];
        let todos: &[Recurso] = &[Trigo, Carne, Pan, Queso, Vino, Cerveza, Aceite, AceiteSesamo];
        for (bienes, saciedad) in [(cuatro, 1_450_000), (todos, 3_050_000)] {
            for politica in PoliticaAlimentaria::TODAS {
                let mut a = con_de_sobra(bienes);
                let n = p.clone().nutrir(&r, &entorno_con(politica), &[], &mut a, &mut vec![]);
                let comido: Mil = bienes.iter().map(|&b| 10_000_000 - a.disponible(b)).sum();
                let racion = r.alimentaria.raciones[politica as usize];
                assert_eq!(n.saciedad, saciedad, "{politica:?}: la ración no cambia la saciedad");
                assert_eq!(n.necesidad, razon(16_000, saciedad));
                assert_eq!(comido, por_arriba(n.necesidad, racion), "{politica:?}: come T = N × ración");
                assert_eq!(n.comido.iter().map(|&(_, x)| x).sum::<Mil>(), comido, "lo que dice que comió es lo que salió");
            }
        }
    }

    #[test]
    fn el_estado_y_el_bonus_cambian_justo_en_las_fronteras_con_la_tolerancia_de_una_milesima() {
        let a = Reglas::cargar().poblacion.alimentaria;
        use EstadoAlimentario::*;
        let filas = [
            (1_100_000, Bien), (UNO, Bien), (999_800, Bien), (999_000, Bien), (998_999, Leve), (850_000, Leve), (849_000, Leve), (848_999, Moderada),
            (650_000, Moderada), (649_000, Moderada), (648_999, Grave), (350_000, Grave), (349_000, Grave), (348_999, Hambruna), (0, Hambruna),
        ];
        for (cobertura, estado) in filas {
            assert_eq!(con_cobertura(cobertura).estado(&a), estado, "cobertura {cobertura}");
        }
        let bonus = |c: i64, politica| con_cobertura(c).bonus_bonanza(&a, politica);
        assert_eq!((bonus(1_100_000, PoliticaAlimentaria::Bonanza), bonus(1_099_000, PoliticaAlimentaria::Bonanza)), (1_250_000, 1_250_000));
        assert_eq!((bonus(1_098_999, PoliticaAlimentaria::Bonanza), bonus(UNO, PoliticaAlimentaria::Bonanza), bonus(1_100_000, PoliticaAlimentaria::Normal)), (UNO, UNO, UNO));
        let mut p = con_cobertura(UNO);
        p.historial[14] = (2_000_000, UNO);
        assert_eq!((p.cobertura_instantanea(&a), p.bonus_bonanza(&a, PoliticaAlimentaria::Bonanza)), (1_100_000, UNO), "la instantánea se acota a 1,10 y la media es 1,07");
    }

    #[test]
    fn bonanza_da_su_bonus_solo_con_el_excedente_completo_y_lo_pierde_al_cambiar_de_politica() {
        let r = reglas_de_diseno();
        let (mut p, mut e) = (con(1600, 0, 0, 100_000), entorno_con(PoliticaAlimentaria::Bonanza));
        for _ in 0..30 {
            assert_eq!(p.nutrir(&r, &e, &[], &mut trigo(16_000), &mut vec![]).modificadores, [UNO; 3]);
        }
        let mut q = con(1600, 0, 0, 100_000);
        for minuto in 1..=15 {
            let m = q.nutrir(&r, &e, &[], &mut trigo(1_000_000), &mut vec![]).modificadores[0];
            assert_eq!(m, if minuto < 15 { UNO } else { 1_250_000 }, "minuto {minuto}");
        }
        e.politica = PoliticaAlimentaria::Normal;
        assert_eq!(q.nutrir(&r, &e, &[], &mut trigo(1_000_000), &mut vec![]).modificadores, [UNO; 3], "al cambiar de política se retira al instante");
    }

    #[test]
    fn la_plaza_nueva_y_la_repoblada_empiezan_con_la_ventana_neutra_y_sin_poblacion_no_se_come_ni_se_toca_la_nutricion() {
        let r = reglas_de_diseno();
        let a = &r.alimentaria;
        let mut p = Poblacion::nueva(&r);
        assert_eq!((p.historial.len(), p.cobertura_media(), p.cobertura_instantanea(a), p.estado(a)), (0, UNO, UNO, EstadoAlimentario::Bien));
        p.nutrir(&r, &entorno(), &[], &mut trigo(0), &mut vec![]);
        assert_eq!((p.historial.len(), p.cobertura_media()), (15, razon(14, 15)), "14 minutos neutros y el de hambre");
        let (mut vacia, mut almacen) = (Poblacion { pesants: 0, nutricion: 50_000, recuperando: true, ..p }, trigo(1_000_000));
        let n = vacia.nutrir(&r, &entorno(), &[], &mut almacen, &mut vec![]);
        assert_eq!((vacia.historial.len(), vacia.nutricion, vacia.recuperando, almacen.disponible(Trigo), n.saciedad), (0, 50_000, true, 1_000_000, UNO));
        vacia.pesants = 10;
        vacia.nutrir(&r, &entorno(), &[], &mut trigo(0), &mut vec![]);
        assert_eq!(vacia.cobertura_media(), razon(14, 15), "al repoblar vuelve a neutro, no arrastra el hambre de antes");
    }

    #[test]
    fn con_cobertura_exacta_23_37_y_151_habitantes_se_quedan_en_leve_con_austeridad_y_en_moderada_con_racionamiento() {
        let r = reglas_de_diseno();
        for habitantes in [23, 37, 151] {
            for (politica, esperado) in [(PoliticaAlimentaria::Austeridad, EstadoAlimentario::Leve), (PoliticaAlimentaria::Racionamiento, EstadoAlimentario::Moderada)] {
                let (mut p, e) = (con(habitantes, 0, 0, 100_000), entorno_con(politica));
                let mut estados = vec![];
                for _ in 0..60 {
                    p.nutrir(&r, &e, &[], &mut trigo(1_000_000), &mut vec![]);
                    estados.push(p.estado(&r.alimentaria));
                }
                assert!(estados[14..].iter().all(|&s| s == esperado), "{habitantes} con {politica:?}: {estados:?}");
                assert!(estados.windows(2).all(|w| w[0] as usize <= w[1] as usize), "{habitantes} con {politica:?} no parpadea: {estados:?}");
            }
        }
    }

    #[test]
    fn racionamiento_permanente_desde_100_deja_71_2_42_4_13_6_y_0_cada_24_horas() {
        let r = reglas_de_diseno();
        let (mut p, e) = (con(1000, 0, 0, 100_000), entorno_con(PoliticaAlimentaria::Racionamiento));
        let mut cada_dia = vec![];
        for minuto in 1..=4 * 1440 {
            p.nutrir(&r, &e, &[], &mut trigo(1_000_000), &mut vec![]);
            if minuto % 1440 == 0 {
                cada_dia.push(p.nutricion);
            }
        }
        let esperado = [71_200, 42_400, 13_600, 0];
        assert!(cada_dia.iter().zip(esperado).all(|(&x, e)| (x - e).abs() <= 200), "{cada_dia:?}");
        assert!(!p.mortalidad_activa(&r), "moderada no mata aunque la nutrición llegue a 0");
    }

    #[test]
    fn los_factores_de_nutricion_y_la_austeridad_multiplican_la_recaudacion_una_sola_vez() {
        let r = Reglas::cargar().poblacion;
        let a = &r.alimentaria;
        let filas = [(100_000, UNO, UNO), (80_000, UNO, UNO), (79_999, 950_000, 950_000), (60_000, 950_000, 950_000), (59_999, 900_000, 900_000), (40_000, 900_000, 900_000), (39_999, 850_000, 800_000), (20_000, 850_000, 800_000), (19_999, 750_000, 650_000), (0, 750_000, 650_000)];
        for (nutricion, produccion, recaudacion) in filas {
            let b = con(0, 0, 0, nutricion);
            assert_eq!((b.banda(a).factor_produccion, b.banda(a).factor_recaudacion), (produccion, recaudacion), "nutrición {nutricion}");
        }
        let p = con(100, 50, 10, 100_000);
        let en = |politica| p.recaudacion_por_minuto(&r, &entorno_con(politica));
        assert_eq!((en(PoliticaAlimentaria::Normal), en(PoliticaAlimentaria::Austeridad)), (1_750, 1_575), "Austeridad con nutrición 100: 90 %");
        let hambrienta = con(100, 50, 10, 10_000);
        assert_eq!(hambrienta.recaudacion_por_minuto(&r, &entorno_con(PoliticaAlimentaria::Austeridad)), por(1_750, 585_000), "nutrición 10 en Austeridad: 0,65 × 0,9 = 58,5 %");
    }

    #[test]
    fn es_determinista() {
        let r = Reglas::cargar().poblacion;
        let correr = || {
            let (mut p, e, mut s) = (Poblacion::nueva(&r), entorno(), vec![]);
            for i in 0..2000 {
                p.nutrir(&r, &e, &[], &mut trigo(if i % 7 == 0 { 0 } else { 5_000 }), &mut s);
                p.crecer(&r, &e, SIN_BIENES, &mut s);
            }
            (p, s)
        };
        assert_eq!(correr(), correr());
    }

    #[test]
    fn el_factor_demografico_del_orden_multiplica_la_tasa_y_no_hace_crecer_a_quien_no_crece() {
        let r = Reglas::cargar().poblacion;
        let paso = |orden: i64, p: &mut Poblacion| p.crecer(&r, &Entorno { orden, ..entorno() }, SIN_BIENES, &mut vec![]);
        let (mut normal, mut rebelion, mut sin_nutricion) = (con(20, 0, 0, 100_000), con(20, 0, 0, 100_000), con(20, 0, 0, 0));
        paso(UNO, &mut normal);
        paso(500_000, &mut rebelion);
        paso(1_150_000, &mut sin_nutricion);
        assert_eq!(rebelion.restos[0] + rebelion.pesants * 1000 - 20_000, (normal.restos[0] + normal.pesants * 1000 - 20_000) / 2, "Rebelión: ×0,5");
        assert!(normal.restos[0] > 0);
        assert_eq!((sin_nutricion.pesants, sin_nutricion.restos[0]), (20, 0), "con la tasa en 0 el orden no hace crecer");
    }
}

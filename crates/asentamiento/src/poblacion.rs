//! Población, comida y recaudación de un asentamiento (Doc 4.1, Economia_Construccion §9). Tres clases que crecen con la misma
//! fórmula logística y difieren en la tasa; la nutrición mide el hambre; la recaudación es el espejo del consumo.
//!
//! **Siempre entera** (decidido el 2026-10-22): cada clase guarda habitantes enteros y un **resto oculto** en milésimas de habitante. El
//! crecimiento de cada minuto se suma al resto y entra una persona cuando llega a 1; las muertes por hambre usan el mismo resto con el signo
//! cambiado, así que con 10 habitantes y un 5 % por minuto muere una persona cada dos minutos. Cada paso es de **un minuto de mundo** y solo
//! usa enteros, así que dos máquinas dan el mismo resultado sin tirada.
//!
//! **Hambre** (D7 y D8, Economia_Construccion §9.2): con la nutrición en 0 no crece ninguna clase y solo hay mortalidad. Al tocar 0 la plaza
//! entra en **recuperación** y no vuelve a crecer hasta recuperar la nutrición 100; durante la recuperación con nutrición positiva la
//! población queda quieta, y si la nutrición vuelve a 0 vuelve la mortalidad.

use crate::almacen::Almacen;
use crate::datos::{por, razon, BienDeConsumo, Categoria, ReglasPoblacion, UNO};
use crate::recurso::Recurso;
use base::Mil;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Poblacion {
    /// Habitantes enteros por clase.
    pub pesants: i64,
    pub artesanos: i64,
    pub nobleza: i64,
    /// Resto oculto de cada clase (pesants, artesanos, nobleza) en milésimas de habitante, siempre en `(−1000, 1000)`: positivo es
    /// crecimiento a medias, negativo son muertes a medias. Nunca lo leen los demás sistemas.
    pub restos: [Mil; 3],
    /// 0..100 en milésimas.
    pub nutricion: Mil,
    /// La plaza tocó nutrición 0 y no ha vuelto a 100: no crece (D8).
    pub recuperando: bool,
}

/// Lo que condiciona el paso de un minuto y que sale de otros sistemas (viviendas, edificios, políticas, nivel).
#[derive(Clone, Debug)]
pub struct Entorno {
    /// Cupos en habitantes (milésimas): Viviendas activas × 15 y × 10, y los nobles del Palacio.
    pub capacidad_pesants: Mil,
    pub capacidad_artesanos: Mil,
    pub capacidad_nobles: Mil,
    /// Techo de población total del nivel alcanzado (milésimas).
    pub techo: Mil,
    /// Hay algún taller de transformación activo (aparecen los artesanos).
    pub hay_transformacion: bool,
    /// Hay Palacio activo.
    pub hay_palacio: bool,
    /// Ciudadanos (héroes con casa) en el asentamiento: la nobleza pide un mínimo.
    pub ciudadanos: u32,
    /// `factorConsumoComida` de las políticas (ppm).
    pub factor_consumo: i64,
    /// Felicidad (ppm): `factorCrecimientoPoblacion` × ocupación × Aedas. La estabilidad vale 1.
    pub felicidad: i64,
    /// `factorCrecimientoNobleza` × (1 + bono de Aedas) (ppm).
    pub factor_nobleza: i64,
    /// `factorRecaudacion` de las políticas × ocupación (ppm).
    pub factor_recaudacion: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Suceso {
    PrimerosArtesanos,
    PrimerosNobles,
    /// Personas que murieron de hambre este minuto, por clase.
    Hambruna { pesants: i64, artesanos: i64, nobleza: i64 },
}

/// Suma `delta` milésimas al resto y devuelve las personas enteras que entran (+) o salen (−); el resto queda con lo que sobra. Un resto
/// del signo contrario (de antes de que cambiara el régimen: de la mortalidad al crecimiento o al revés) se descarta.
fn acumular(resto: &mut Mil, delta: Mil) -> i64 {
    if *resto * delta < 0 {
        *resto = 0;
    }
    *resto += delta;
    let personas = *resto / 1000;
    *resto -= personas * 1000;
    personas
}

/// Las muertes de un minuto en una clase: la `fraccion` de sus habitantes enteros va al resto, y salen las personas que se completan.
fn mueren(clase: &mut i64, resto: &mut Mil, fraccion: i64) -> i64 {
    let muertos = -acumular(resto, -por(*clase * 1000, fraccion));
    *clase -= muertos;
    muertos
}

/// Lo que dejó un minuto de [`Poblacion::nutrir`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Nutrido {
    /// El modificador de crecimiento de cada clase (ppm) para [`Poblacion::crecer`].
    pub modificadores: [Mil; 3],
    /// La saciedad con la que comió (ppm, `UNO` o más), que la guarnición de la plaza necesita.
    pub saciedad: i64,
    /// Lo que necesitaba comer, ya dividido por la saciedad, y lo que comió de verdad de cada bien (solo los que tuvieron algo), 2026-12-02: el cliente enseña cifras reales.
    pub necesidad: Mil,
    pub comido: Vec<(Recurso, Mil)>,
}

/// Tope de iteraciones del punto fijo de la saciedad (la sucesión crece y está acotada: en la práctica converge en menos de cinco).
const ITERACIONES_DE_SACIEDAD: usize = 8;

/// Lo que se come de un bien en un minuto y cuánto de su parte nominal es (ppm, de 0 a `UNO`).
struct Toma<'a> {
    bien: &'a BienDeConsumo,
    comido: Mil,
    cobertura: i64,
}

/// La comida de un minuto: su saciedad, la necesidad ya dividida por ella (`N`) y lo que se toma de cada bien con algo en el almacén.
struct Comida<'a> {
    saciedad: i64,
    necesidad: Mil,
    tomas: Vec<Toma<'a>>,
}

/// `min(1, comido / parte)`; sin parte, nada cubierto.
fn cobertura(comido: Mil, parte: Mil) -> i64 {
    if parte > 0 { razon(comido, parte).min(UNO) } else { 0 }
}

/// Reparte `cantidad` a partes iguales entre estos bienes básicos, tomándolos de `almacen`; lo que uno no tiene lo ponen los demás (relleno por agua: de menor a mayor
/// disponible, cada uno toma `min(disponible, lo que queda / los que quedan)`). Devuelve lo que toma cada uno, en el orden dado.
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
        Self { pesants: r.pesants_inicial / 1000, artesanos: 0, nobleza: 0, restos: [0; 3], nutricion: r.hambre.nutricion_inicial, recuperando: false }
    }

    /// Total de habitantes.
    pub fn total(&self) -> i64 {
        self.pesants + self.artesanos + self.nobleza
    }

    /// Habitantes por clase (pesants, artesanos, nobleza): lo que ven los demás sistemas.
    pub fn enteros(&self) -> (i64, i64, i64) {
        (self.pesants, self.artesanos, self.nobleza)
    }

    /// Lo que la población comería en el próximo minuto (milésimas por recurso), con las reglas de [`Poblacion::nutrir`] y sin tocar nada: de cada bien de consumo que no esté en
    /// `pausados`, lo que tomaría con lo que hay en `almacen`. `factor_consumo` es el de las políticas (ppm). Solo los recursos con algo.
    pub fn comida_prevista(&self, r: &ReglasPoblacion, factor_consumo: i64, pausados: &[Recurso], almacen: &Almacen) -> Vec<(Recurso, Mil)> {
        self.comida(r, factor_consumo, pausados, almacen).tomas.iter().filter(|t| t.comido > 0).map(|t| (t.bien.recurso, t.comido)).collect()
    }

    /// La saciedad (ppm, `UNO` o más) con la que comería la población el próximo minuto: la que [`Poblacion::nutrir`] usará con este almacén.
    pub fn saciedad(&self, r: &ReglasPoblacion, factor_consumo: i64, pausados: &[Recurso], almacen: &Almacen) -> i64 {
        self.comida(r, factor_consumo, pausados, almacen).saciedad
    }

    /// La comida de un minuto con el almacén tal cual está (Consumo_Y_Saciedad §3): la saciedad por punto fijo y lo que se come con ella.
    fn comida<'a>(&self, r: &'a ReglasPoblacion, factor_consumo: i64, pausados: &[Recurso], almacen: &Almacen) -> Comida<'a> {
        let base = por(por(self.total() * 1000, r.consumo_por_habitante), factor_consumo);
        let acompanamiento = por(por(self.total() * 1000, r.acompanamiento_por_cabeza), factor_consumo);
        let candidatos: Vec<&BienDeConsumo> = r.bienes.iter().filter(|b| !pausados.contains(&b.recurso) && almacen.disponible(b.recurso) > 0).collect();
        let con = |saciedad: i64| {
            let necesidad = razon(base, saciedad);
            let parte = razon(acompanamiento, saciedad);
            let mut tomas: Vec<Toma> = candidatos
                .iter()
                .filter(|b| b.categoria != Categoria::Basico)
                .map(|&bien| {
                    let comido = parte.min(almacen.disponible(bien.recurso));
                    Toma { bien, comido, cobertura: cobertura(comido, parte) }
                })
                .collect();
            let grueso = (necesidad - tomas.iter().map(|t| t.comido).sum::<Mil>()).max(0);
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

    /// Un minuto de comida y hambre (`avanzarNutricionPoblacion`). La población come del `almacen` con las reglas de [`Poblacion::comida`] (saciedad, acompañamiento y básicos a
    /// partes iguales), salvo los `pausados` (2026-11-10: no se comen, como si no quedaran); sin trigo no hay red: lo que no cubra el resto es hambre.
    /// Devuelve el modificador de crecimiento de cada clase (ppm) para [`Poblacion::crecer`]: de cada bien, `1 + (M − 1) × cobertura` para las clases que lo reciben, y todos
    /// multiplicados; sin bienes, `UNO`; la saciedad del minuto, que la guarnición de la plaza necesita; y la necesidad y lo comido ([`Nutrido`]). Con la nutrición en el umbral (0)
    /// la plaza entra en recuperación y muere la fracción de cada clase; al llegar a 100 la recuperación termina.
    pub fn nutrir(&mut self, r: &ReglasPoblacion, e: &Entorno, pausados: &[Recurso], almacen: &mut Almacen, sucesos: &mut Vec<Suceso>) -> Nutrido {
        let h = &r.hambre;
        let comida = self.comida(r, e.factor_consumo, pausados, almacen);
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
        let suministro = if comida.necesidad > 0 { razon(comido, comida.necesidad).min(UNO) } else { UNO };
        self.nutricion = if suministro >= UNO {
            (self.nutricion + h.regeneracion_por_minuto).min(100_000)
        } else {
            (self.nutricion - por(h.degradacion_sin_comida, UNO - suministro)).max(0)
        };
        if self.nutricion <= h.umbral_muerte {
            self.recuperando = true;
            let mp = mueren(&mut self.pesants, &mut self.restos[0], h.muerte_por_minuto);
            let ma = mueren(&mut self.artesanos, &mut self.restos[1], h.muerte_por_minuto);
            let mn = mueren(&mut self.nobleza, &mut self.restos[2], h.muerte_nobleza_por_minuto);
            if mp + ma + mn > 0 {
                sucesos.push(Suceso::Hambruna { pesants: mp, artesanos: ma, nobleza: mn });
            }
        } else if self.nutricion >= 100_000 {
            self.recuperando = false;
        }
        Nutrido { modificadores, saciedad: comida.saciedad, necesidad: comida.necesidad, comido: por_bien }
    }

    /// Un minuto de crecimiento (`crecerPoblacion`): las tres clases a la vez, con el techo del nivel repartido en proporción. La tasa se
    /// aplica a los habitantes **con su resto** (la población continua de siempre); solo entran personas enteras. En recuperación o con la
    /// nutrición en 0 no crece nadie. `modificadores` son los de [`Poblacion::nutrir`] de este minuto (uno por clase, ppm): multiplican la tasa de su clase.
    pub fn crecer(&mut self, r: &ReglasPoblacion, e: &Entorno, modificadores: [Mil; 3], sucesos: &mut Vec<Suceso>) {
        let h = &r.hambre;
        if self.recuperando || self.nutricion <= h.umbral_muerte {
            return;
        }
        let comida = h.factor_crecimiento_minimo + por(UNO - h.factor_crecimiento_minimo, razon(self.nutricion, 100_000));
        let espacio = |p: Mil, cap: Mil| if cap <= 0 { 0 } else { razon(cap - p, cap).clamp(0, UNO) };
        let tasa = |base: i64, esp: i64, clase: usize| por(por(por(por(base, comida), esp), e.felicidad), modificadores[clase]);
        let con_resto = |personas: i64, resto: Mil| personas * 1000 + resto.max(0);

        let (pes, art, nob) = (con_resto(self.pesants, self.restos[0]), con_resto(self.artesanos, self.restos[1]), con_resto(self.nobleza, self.restos[2]));
        let (esp_p, esp_a, esp_n) = (espacio(pes, e.capacidad_pesants), espacio(art, e.capacidad_artesanos), espacio(nob, e.capacidad_nobles));
        let mut inc_p = por(pes, tasa(r.tasa_pesants, esp_p, 0));
        let (mut inc_a, mut inc_n) = (0, 0);

        if e.hay_transformacion && esp_a > 0 {
            if self.artesanos == 0 {
                self.artesanos = 1;
                sucesos.push(Suceso::PrimerosArtesanos);
            } else {
                inc_a = por(art, tasa(r.tasa_artesanos, esp_a, 1));
            }
        }
        if e.ciudadanos >= r.min_ciudadanos_nobleza && e.hay_palacio && esp_n > 0 {
            if self.nobleza == 0 {
                self.nobleza = 1;
                sucesos.push(Suceso::PrimerosNobles);
            } else {
                inc_n = por(por(nob, tasa(r.tasa_nobleza, esp_n, 2)), e.factor_nobleza);
            }
        }

        // El techo nunca purga población ya asentada: solo recorta lo que se iba a añadir.
        let bruto = inc_p + inc_a + inc_n;
        let total = con_resto(self.pesants, self.restos[0]) + con_resto(self.artesanos, self.restos[1]) + con_resto(self.nobleza, self.restos[2]);
        let libre = (e.techo - total).max(0);
        let factor = if bruto > libre && bruto > 0 { razon(libre, bruto) } else { UNO };
        inc_p = por(inc_p, factor);
        self.pesants += acumular(&mut self.restos[0], inc_p);
        self.artesanos += acumular(&mut self.restos[1], por(inc_a, factor));
        self.nobleza += acumular(&mut self.restos[2], por(inc_n, factor));
    }

    /// Oro que recauda en un minuto (`recaudacionOro`): Σ habitantes de la clase × tasa de la clase × factor.
    pub fn recaudacion_por_minuto(&self, r: &ReglasPoblacion, e: &Entorno) -> Mil {
        let base = por(self.pesants * 1000, r.impuesto_pesants) + por(self.artesanos * 1000, r.impuesto_artesanos) + por(self.nobleza * 1000, r.impuesto_nobleza);
        por(base, e.factor_recaudacion)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::Reglas;

    /// Los modificadores de una plaza que no come ningún bien: la que crece como siempre.
    const SIN_BIENES: [Mil; 3] = [UNO; 3];

    /// Un almacén con `n` de trigo (milésimas) y sitio de sobra.
    fn trigo(n: Mil) -> Almacen {
        con_bienes(&[(Recurso::Trigo, n)])
    }

    /// Un almacén con esas cantidades (milésimas) y sitio de sobra.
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
            factor_consumo: UNO,
            felicidad: UNO,
            factor_nobleza: UNO,
            factor_recaudacion: UNO,
        }
    }

    /// Pesants con su resto, en milésimas: la población continua de siempre.
    fn continua(p: &Poblacion) -> Mil {
        p.pesants * 1000 + p.restos[0]
    }

    fn con(pesants: i64, artesanos: i64, nobleza: i64, nutricion: Mil) -> Poblacion {
        Poblacion { pesants, artesanos, nobleza, restos: [0; 3], nutricion, recuperando: false }
    }

    #[test]
    fn nace_con_veinte_pesants_enteros_y_nutricion_llena() {
        let r = Reglas::cargar().poblacion;
        let p = Poblacion::nueva(&r);
        assert_eq!((p.enteros(), p.restos, p.nutricion, p.recuperando), ((20, 0, 0), [0; 3], 100_000, false));
    }

    #[test]
    fn la_comida_prevista_y_la_saciedad_son_las_que_luego_usa_nutrir_y_lo_pausado_no_se_come() {
        let r = Reglas::cargar().poblacion;
        let p = con(200, 60, 10, 100_000);
        let todo: Vec<(Recurso, Mil)> = r.bienes.iter().map(|b| (b.recurso, 30_000)).collect();
        for pausados in [vec![], vec![Recurso::Carne], vec![Recurso::Trigo, Recurso::Vino]] {
            let mut almacen = con_bienes(&todo);
            let antes = almacen.clone();
            let prevista = p.comida_prevista(&r, UNO, &pausados, &almacen);
            let saciedad = p.saciedad(&r, UNO, &pausados, &almacen);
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
        // Sin nada en el almacén no se come nada: ya no hay trigo que rellene lo que falta.
        assert!(p.comida_prevista(&r, UNO, &[], &con_bienes(&[])).is_empty());
    }

    #[test]
    fn el_consumo_es_una_centesima_por_habitante_y_el_racionamiento_lo_baja() {
        let r = Reglas::cargar().poblacion;
        let p = Poblacion::nueva(&r);
        assert_eq!(p.comida_prevista(&r, UNO, &[], &trigo(1_000_000)), vec![(Recurso::Trigo, 200)], "20 habitantes × 0,01, solo de trigo");
        assert_eq!(p.comida_prevista(&r, 800_000, &[], &trigo(1_000_000)), vec![(Recurso::Trigo, 160)]);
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
        // 20 pesants, tasa 0,024 × comida 1 × espacio (1 − 20/150) = 0,0208 → +0,416 por minuto: no entra nadie y queda 0,416 de resto.
        let r = Reglas::cargar().poblacion;
        let (mut p, e) = (Poblacion::nueva(&r), entorno());
        p.crecer(&r, &e, SIN_BIENES, &mut vec![]);
        assert_eq!((p.pesants, p.restos[0]), (20, 416));
        // El segundo minuto crece sobre 20,416 (con su resto), no sobre 20: +0,423 y el resto pasa a 0,839.
        p.crecer(&r, &e, SIN_BIENES, &mut vec![]);
        assert_eq!((p.pesants, p.restos[0]), (20, 839));
    }

    #[test]
    fn sin_trigo_la_nutricion_cae_a_cero_en_cinco_minutos_y_luego_muere_la_gente() {
        let r = Reglas::cargar().poblacion;
        let (mut p, e, mut s) = (Poblacion::nueva(&r), entorno(), vec![]);
        for _ in 0..4 {
            assert_eq!(p.nutrir(&r, &e, &[], &mut trigo(0), &mut s).modificadores, SIN_BIENES);
        }
        assert!(s.is_empty() && !p.recuperando, "con nutrición 20 todavía no muere nadie ni hay recuperación");
        p.nutrir(&r, &e, &[], &mut trigo(0), &mut s);
        assert_eq!(p.nutricion, 0, "de 100 a 0 en 5 minutos (20 por minuto)");
        assert!(p.recuperando, "al tocar 0 entra en recuperación");
        assert_eq!((p.pesants, p.restos[0], s.clone()), (19, 0, vec![Suceso::Hambruna { pesants: 1, artesanos: 0, nobleza: 0 }]), "en el quinto minuto el 5 % de 20 es una persona entera");
    }

    #[test]
    fn la_muerte_es_simetrica_al_crecimiento_con_diez_habitantes_muere_uno_cada_dos_minutos() {
        let r = Reglas::cargar().poblacion;
        let (mut p, e, mut s) = (con(10, 0, 0, 0), entorno(), vec![]);
        let mut vivos = vec![];
        for _ in 0..4 {
            p.nutrir(&r, &e, &[], &mut trigo(0), &mut s);
            vivos.push((p.pesants, p.restos[0]));
        }
        assert_eq!(vivos, vec![(10, -500), (9, 0), (9, -450), (9, -900)], "la mitad cada minuto y, con 9, el 5 % de 9 es 0,45");
        // El decaimiento sigue la fracción de lo que queda, sin redondear hacia arriba: 100 nobles al 1 % durante 10 minutos son 91.
        let mut q = con(100, 0, 100, 0);
        for _ in 0..10 {
            q.nutrir(&r, &e, &[], &mut trigo(0), &mut vec![]);
        }
        assert_eq!(q.nobleza, 91);
        assert!((58..=62).contains(&q.pesants), "0,95^10 de 100 es 59,9: {}", q.pesants);
    }

    #[test]
    fn d7_con_nutricion_cero_nadie_crece_solo_hay_mortalidad() {
        let r = Reglas::cargar().poblacion;
        let mut e = entorno();
        e.hay_transformacion = true;
        e.hay_palacio = true;
        e.ciudadanos = 3;
        e.capacidad_nobles = 80_000;
        // Aunque no haya pasado por `nutrir` (sin marca de recuperación), con nutrición 0 no crece ninguna clase ni aparece una nueva.
        let mut p = con(20, 5, 5, 0);
        p.crecer(&r, &e, SIN_BIENES, &mut vec![]);
        assert_eq!((p.enteros(), p.restos), ((20, 5, 5), [0; 3]));
        let mut q = con(20, 0, 0, 0);
        let mut s = vec![];
        q.crecer(&r, &e, SIN_BIENES, &mut s);
        assert!((q.enteros(), s.is_empty()) == ((20, 0, 0), true), "ni siquiera los primeros artesanos o nobles");
    }

    #[test]
    fn d8_tras_el_hambre_no_crece_hasta_recuperar_cien_y_si_vuelve_a_cero_vuelve_la_mortalidad() {
        let r = Reglas::cargar().poblacion;
        let (mut p, e, mut s) = (con(30, 0, 0, 20_000), entorno(), vec![]);
        // Toca 0: entra en recuperación y muere el 5 %: 1,5 personas por minuto.
        p.nutrir(&r, &e, &[], &mut trigo(0), &mut s);
        assert!(p.recuperando && p.nutricion == 0);
        assert_eq!((p.pesants, p.restos[0]), (29, -500));
        // Con comida la nutrición sube 5 por minuto: en recuperación con nutrición positiva la población queda quieta (y el resto no cambia).
        for minuto in 1..=19 {
            p.nutrir(&r, &e, &[], &mut trigo(1_000_000), &mut s);
            p.crecer(&r, &e, SIN_BIENES, &mut s);
            assert_eq!((p.enteros(), p.restos[0], p.recuperando), ((29, 0, 0), -500, true), "minuto {minuto}, nutrición {}", p.nutricion);
        }
        // Una hambruna a medias: vuelve a 0 y vuelve la mortalidad, y sigue pendiente llegar a 100.
        p.nutricion = 5_000;
        p.nutrir(&r, &e, &[], &mut trigo(0), &mut s);
        assert_eq!((p.nutricion, p.pesants), (0, 28), "el resto de muertes de antes se aprovecha: −0,5 −1,45 = −1,95 → una muerte");
        for _ in 0..19 {
            p.nutrir(&r, &e, &[], &mut trigo(1_000_000), &mut s);
        }
        assert!(p.recuperando && p.nutricion == 95_000);
        // Con 100 vuelve a crecer en ese mismo minuto.
        p.nutrir(&r, &e, &[], &mut trigo(1_000_000), &mut s);
        assert_eq!((p.nutricion, p.recuperando), (100_000, false));
        let antes = continua(&p);
        p.crecer(&r, &e, SIN_BIENES, &mut s);
        assert!(continua(&p) > antes);
    }

    /// Un almacén con 10.000 unidades de cada uno de estos bienes: de sobra para cualquier ejemplo.
    fn con_de_sobra(bienes: &[Recurso]) -> Almacen {
        con_bienes(&bienes.iter().map(|&b| (b, 10_000_000)).collect::<Vec<_>>())
    }

    use Recurso::{Aceite, AceiteSesamo, Carne, Cerveza, Pan, Queso, Trigo, Vino};

    #[test]
    fn la_saciedad_de_los_ejemplos_del_diseno_con_cada_bien_a_su_parte_entera() {
        // 10.000 pesants necesitan 100 por minuto sin saciedad (100_000 milésimas). Cada fila: lo que hay en el almacén, la saciedad y el % de la necesidad base que se come.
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
        // Con vino (2 por cada 10.000 habitantes y minuto, entre la saciedad 1,3) y 3 básicos de sobra: S = 1 + 0,3 (vino) + 0,15 (carne) + 0,15 (pan).
        let p = con(10_000, 0, 0, 100_000);
        let mut a = con_de_sobra(&[Trigo, Carne, Pan, Vino]);
        let s = p.clone().nutrir(&r, &entorno(), &[], &mut a, &mut vec![]).saciedad;
        assert_eq!(s, 1_600_000);
        let comido = |x| 10_000_000 - a.disponible(x);
        assert_eq!(comido(Vino), razon(2_000, s));
        let grueso = razon(100_000, s) - comido(Vino);
        assert!([Trigo, Carne, Pan].iter().all(|&b| (comido(b) - grueso / 3).abs() <= 2), "un tercio del grueso cada uno: {grueso}");
    }

    #[test]
    fn un_basico_que_no_llega_a_su_parte_lo_ponen_los_demas() {
        let r = Reglas::cargar().poblacion;
        let p = con(10_000, 0, 0, 100_000);
        // El trigo tiene 10 de los 25,6 de su parte: carne y pan ponen cada uno la mitad de lo que falta. Con carne y pan, S = 1,3 y la necesidad, 76.923.
        let mut a = con_bienes(&[(Trigo, 10_000), (Carne, 10_000_000), (Pan, 10_000_000)]);
        let prevista = p.comida_prevista(&r, UNO, &[], &a);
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
        // La nobleza pide vino a 2 por 10.000 habitantes y minuto entre la saciedad; hay solo 1 de vino en el almacén: cobertura = 1 / (2 / S), y S = 1 + 0,3 × cobertura (punto fijo).
        let mut p = con(0, 0, 10_000, 100_000);
        let mut a = con_bienes(&[(Trigo, 10_000_000), (Vino, 1_000)]);
        let Nutrido { modificadores: m, saciedad: s, .. } = p.nutrir(&r, &entorno(), &[], &mut a, &mut vec![]);
        let cobertura = razon(1_000, razon(2_000, s));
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
        // Pausado el sésamo, la nobleza no recibe su ×1,25 y el bien se queda entero.
        let mut b = con_de_sobra(&[Trigo, Carne, Aceite, AceiteSesamo]);
        let m = con(0, 0, 100, 100_000).nutrir(&r, &entorno(), &[AceiteSesamo], &mut b, &mut vec![]).modificadores;
        assert_eq!(m, [1_200_000, 1_200_000, 1_800_000], "carne ×1,2 para las tres clases; la nobleza, además, aceite ×1,5");
        assert_eq!(b.disponible(AceiteSesamo), 10_000_000);
    }

    #[test]
    fn con_el_trigo_pausado_y_nada_mas_la_plaza_pasa_hambre_y_con_otros_basicos_no() {
        let r = Reglas::cargar().poblacion;
        let (mut p, mut a) = (con(4_000, 0, 0, 100_000), con_de_sobra(&[Trigo]));
        let Nutrido { modificadores: m, saciedad: s, .. } = p.nutrir(&r, &entorno(), &[Trigo], &mut a, &mut vec![]);
        assert_eq!((m, s, a.disponible(Trigo)), (SIN_BIENES, UNO, 10_000_000), "no se come el trigo pausado");
        assert_eq!(p.nutricion, 100_000 - r.hambre.degradacion_sin_comida, "sin red: suministro 0");
        // Con pan y carne el grueso se reparte entre los dos y no pasa hambre.
        let (mut q, mut b) = (con(4_000, 0, 0, 90_000), con_de_sobra(&[Trigo, Pan, Carne]));
        q.nutrir(&r, &entorno(), &[Trigo], &mut b, &mut vec![]);
        assert_eq!(q.nutricion, 90_000 + r.hambre.regeneracion_por_minuto);
        // Con solo carne y a medias de lo que necesita, la nutrición baja en proporción a lo que falta: 20 de los 40 · 1/1,15 (S: la carne cubre toda su parte, 0,15) = 34,8.
        let (mut t, mut c) = (con(4_000, 0, 0, 100_000), con_bienes(&[(Carne, 20_000)]));
        let s = t.nutrir(&r, &entorno(), &[Trigo], &mut c, &mut vec![]).saciedad;
        assert_eq!(c.disponible(Carne), 0);
        assert_eq!(t.nutricion, 100_000 - por(r.hambre.degradacion_sin_comida, UNO - razon(20_000, razon(40_000, s))));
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
    fn el_techo_recorta_lo_que_se_anade_pero_no_purga() {
        let r = Reglas::cargar().poblacion;
        let (mut p, mut e) = (Poblacion::nueva(&r), entorno());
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
        // 100 × 0,004 + 50 × 0,015 + 10 × 0,06 = 0,4 + 0,75 + 0,6 = 1,75
        assert_eq!(p.recaudacion_por_minuto(&r, &e), 1_750);
        e.factor_recaudacion = 1_600_000;
        assert_eq!(p.recaudacion_por_minuto(&r, &e), 2_800);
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
}

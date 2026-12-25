use crate::agua::Agua;
use crate::avenidas::Tramo;
use crate::ciudad::{alrededor, borde, celda_de, idx, inundar, vecinos_i, Ciudad, CALLE, CAMINO, CELDAS};
use crate::geom::{Celda, Rect};
use crate::tipos::{Categoria, CeldaDeRed, Recinto};

const MAX_ITERACIONES_CONFLICTO: u32 = 60;
const ITERACIONES_CON_HOLGURA: u32 = 40;
const FRANJA_EXTRA_MAXIMA: i32 = 6;
const SUAVIZADO: i32 = 4;
const MARGEN_DE_CALLE_MAYOR: i32 = 4;
const ALCANCE_AL_AGUA: i32 = 6;
const CABEZA_DE_PUENTE: i32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClaseCelda {
    Muro,
    Puerta,
    Torre,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CeldaMuro {
    pub celda: Celda,
    pub clase: ClaseCelda,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParametrosMuralla {
    pub franja_de_ronda: i32,
    pub paso_torres: [i32; 3],
    pub puertas_maximas: usize,
    pub ancho_maximo_puerta: usize,
    pub desplazamiento_maximo_puerta: usize,
    pub separacion_de_puertas: i32,
}

impl Default for ParametrosMuralla {
    fn default() -> Self {
        Self { franja_de_ronda: 1, paso_torres: [0, 8, 5], puertas_maximas: 4, ancho_maximo_puerta: 2, desplazamiento_maximo_puerta: 3, separacion_de_puertas: 7 }
    }
}

impl ParametrosMuralla {
    fn paso_de(&self, nivel: u8) -> i32 {
        (nivel as usize).checked_sub(1).and_then(|k| self.paso_torres.get(k)).copied().unwrap_or(0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorMuralla {
    SinCentroUrbano,
    NoSePuedeCerrar,
    FueraDeVentana,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trazo {
    pub celdas: Vec<CeldaMuro>,
    pub red_de_puertas: Vec<CeldaDeRed>,
    pub tras_pieza: u32,
    pub area_encerrada: usize,
    pub dentro: Vec<u32>,
    pub fuera: Vec<u32>,
    pub afueras_dentro: Vec<u32>,
}

impl Trazo {
    fn contar(&self, clase: ClaseCelda) -> usize {
        self.celdas.iter().filter(|c| c.clase == clase).count()
    }
    pub fn puertas(&self) -> usize {
        aberturas(&self.celdas).len()
    }
    pub fn torres(&self) -> usize {
        self.contar(ClaseCelda::Torre)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interior(Vec<bool>);

impl Interior {
    pub fn contiene(&self, c: Celda) -> bool {
        idx(c).is_some_and(|i| self.0[i])
    }
    pub fn area(&self) -> usize {
        self.0.iter().filter(|&&d| d).count()
    }
}

impl Recinto {
    pub fn desde_celdas(celdas: &[CeldaMuro], red_de_puertas: &[CeldaDeRed], tras_pieza: u32, completo: bool) -> Recinto {
        let de = |clase: fn(ClaseCelda) -> bool| celdas.iter().filter(|c| clase(c.clase)).map(|c| c.celda).collect::<Vec<_>>();
        let (mut muros, mut puertas) = (de(|k| k != ClaseCelda::Puerta), de(|k| k == ClaseCelda::Puerta));
        muros.sort();
        puertas.sort();
        Recinto { muros, puertas, red_de_puertas: red_de_puertas.to_vec(), tras_pieza, completo }
    }
}

fn vacio() -> Vec<bool> {
    vec![false; CELDAS]
}

fn cuenta(m: &[bool]) -> usize {
    m.iter().filter(|&&b| b).count()
}

fn dilatar(conj: &[bool], pasos: i32) -> Vec<bool> {
    let mut actual = conj.to_vec();
    for _ in 0..pasos {
        let mut siguiente = actual.clone();
        for i in (0..CELDAS).filter(|&i| actual[i]) {
            for n in vecinos_i(i).into_iter().flatten() {
                siguiente[n] = true;
            }
        }
        actual = siguiente;
    }
    actual
}

fn dilatar_en_cuadro(conj: &[bool], pasos: i32) -> Vec<bool> {
    let mut actual = conj.to_vec();
    for _ in 0..pasos {
        let mut siguiente = actual.clone();
        (0..CELDAS).filter(|&i| actual[i]).flat_map(|i| alrededor(celda_de(i), 1)).for_each(|n| siguiente[n] = true);
        actual = siguiente;
    }
    actual
}

fn sin_entrantes(conj: &[bool], radio: i32) -> Vec<bool> {
    let dilatar_en_octogono = |m: &[bool]| (0..radio).fold(m.to_vec(), |a, k| if k % 2 == 0 { dilatar(&a, 1) } else { dilatar_en_cuadro(&a, 1) });
    let lejos: Vec<bool> = dilatar_en_octogono(conj).iter().map(|b| !b).collect();
    dilatar_en_octogono(&lejos).iter().zip(conj).map(|(fuera, dentro)| !fuera || *dentro).collect()
}

fn rellenar_agujeros(region: &[bool]) -> Vec<bool> {
    let exterior = inundar(borde(), |i| !region[i]);
    exterior.iter().map(|&e| !e).collect()
}

fn anillo(region: &[bool]) -> Option<Vec<bool>> {
    let mut muro = vacio();
    for i in (0..CELDAS).filter(|&i| region[i]) {
        for n in vecinos_i(i) {
            let n = n?;
            if !region[n] {
                muro[n] = true;
            }
        }
    }
    Some(muro)
}

fn indices_de(r: &Rect) -> Vec<usize> {
    r.celdas().filter_map(idx).collect()
}

fn se_llega_desde_fuera(muro: &[bool], objetivo: &[usize]) -> bool {
    let alcanzadas = inundar(borde(), |i| !muro[i]);
    objetivo.iter().any(|&i| alcanzadas[i])
}

pub fn trazar_recinto(ciudad: &Ciudad, p: &ParametrosMuralla, nivel: u8) -> Result<Trazo, ErrorMuralla> {
    let previo = ciudad.recintos().last().and_then(|r| ciudad.encerrado_por(r.muros.iter().chain(&r.puertas).copied()));
    let mut sin_muro = ciudad.clone();
    sin_muro.set_recintos(Vec::new());
    let con_franja = |extra: i32| trazar_con_franja(&sin_muro, previo.as_deref(), p, p.franja_de_ronda + extra, nivel);
    let primero = con_franja(0);
    if primero.is_ok() {
        return primero;
    }
    (1..=FRANJA_EXTRA_MAXIMA).map(con_franja).find(Result::is_ok).unwrap_or(primero)
}

struct Terreno<'a> {
    base: &'a Ciudad,
    previo: Option<&'a [bool]>,
    centro: Vec<usize>,
    piezas: Vec<Vec<usize>>,
    vetadas: Vec<bool>,
    franja: i32,
}

impl<'a> Terreno<'a> {
    fn nuevo(base: &'a Ciudad, previo: Option<&'a [bool]>, franja: i32) -> Option<Self> {
        let piezas = base.piezas().iter().map(|q| indices_de(&q.rect)).collect();
        let mut granjas = vacio();
        base.piezas().iter().filter(|q| q.categoria == Categoria::Afueras).flat_map(|q| indices_de(&q.rect)).for_each(|i| granjas[i] = true);
        Some(Self { base, previo, centro: indices_de(&base.centro()?.rect), piezas, vetadas: dilatar_en_cuadro(&granjas, 2), franja })
    }

    fn agua(&self) -> Option<&'a Agua> {
        self.base.agua()
    }

    fn unida_al_centro(&self, m: &[bool]) -> Vec<bool> {
        inundar(self.centro.iter().copied(), |i| m[i])
    }

    fn lo_que_hay_que_encerrar(&self) -> Vec<bool> {
        let red = &self.base.suelo.red;
        let edificios = || self.base.piezas().iter().filter(|q| q.categoria != Categoria::Afueras).map(|q| q.rect);
        let mut m = vacio();
        edificios().flat_map(|r| indices_de(&r)).filter(|&i| !self.vetadas[i]).for_each(|i| m[i] = true);
        let junto_a_edificios = dilatar_en_cuadro(&m, 2);
        (0..CELDAS).filter(|&i| red[i] == CALLE && junto_a_edificios[i]).for_each(|i| m[i] = true);
        let calle_mayor: Vec<usize> = self.base.calle_mayor().celdas.into_iter().filter_map(idx).collect();
        let mut cerca = vacio();
        edificios().flat_map(|r| indices_de(&r.ensanchado(MARGEN_DE_CALLE_MAYOR))).for_each(|i| cerca[i] = true);
        calle_mayor.iter().filter(|&&i| cerca[i] && red[i] != 0).for_each(|&i| m[i] = true);
        self.base.suelo_reservado_a_otros(Categoria::Afueras).iter().flat_map(indices_de).filter(|&i| !self.agua().is_some_and(|a| a.celdas()[i])).for_each(|i| m[i] = true);
        (0..CELDAS).filter(|&i| self.vetadas[i]).for_each(|i| m[i] = false);
        if let Some(a) = self.agua() {
            let mut puente = vacio();
            a.puente().iter().for_each(|&i| puente[i] = true);
            let cabeza = dilatar(&puente, CABEZA_DE_PUENTE);
            calle_mayor.iter().filter(|&&i| a.otra_orilla[i] && cabeza[i] && !self.vetadas[i]).for_each(|&i| m[i] = true);
            let cerca = dilatar(&m, ALCANCE_AL_AGUA);
            (0..CELDAS).filter(|&i| a.celdas()[i] && cerca[i]).for_each(|i| m[i] = true);
            let junto = dilatar(&m, 1);
            (0..CELDAS).filter(|&i| a.ribera[i] && !a.otra_orilla[i] && junto[i] && cerca[i] && !self.vetadas[i]).for_each(|i| m[i] = true);
        }
        (0..CELDAS).filter(|&i| self.previo.is_some_and(|d| d[i])).for_each(|i| m[i] = true);
        m
    }

    fn con_ronda(&self, m: &[bool]) -> Vec<bool> {
        sin_entrantes(&dilatar_en_cuadro(m, self.franja), SUAVIZADO - 2 * (self.franja - 1))
    }

    fn region_de(&self, m: &[bool]) -> Vec<bool> {
        let ancha = match self.previo {
            Some(d) => {
                let nueva: Vec<bool> = (0..CELDAS).map(|i| m[i] && !d[i]).collect();
                let crecida: Vec<bool> = dilatar_en_cuadro(&nueva, self.franja).iter().zip(d).map(|(&n, &d)| n || d).collect();
                sin_entrantes(&crecida, SUAVIZADO - 2 * (self.franja - 1))
            }
            None => self.con_ronda(m),
        };
        let mut region = rellenar_agujeros(&inundar(self.centro.iter().copied(), |i| ancha[i] && !self.vetadas[i]));
        if let Some(a) = self.agua() {
            let mut enfrente: Vec<bool> = (0..CELDAS).map(|i| m[i] && a.otra_orilla[i]).collect();
            enfrente = self.con_ronda(&enfrente);
            let recorta = |r: &mut Vec<bool>| (0..CELDAS).filter(|&i| a.otra_orilla[i] && !enfrente[i]).for_each(|i| r[i] = false);
            recorta(&mut region);
            region = rellenar_agujeros(&self.unida_al_centro(&region));
            recorta(&mut region);
        }
        region
    }

    fn cerrar(&self) -> Result<(Vec<bool>, Vec<bool>), ErrorMuralla> {
        let mut encierra = self.lo_que_hay_que_encerrar();
        for vuelta in 0..MAX_ITERACIONES_CONFLICTO {
            if cuenta(&encierra) == 0 {
                break;
            }
            let region = self.region_de(&encierra);
            let muro = anillo(&region).ok_or(ErrorMuralla::FueraDeVentana)?;
            let con_holgura = if vuelta < ITERACIONES_CON_HOLGURA { dilatar_en_cuadro(&muro, 1) } else { muro.clone() };
            let pisados: Vec<&Vec<usize>> = self.piezas.iter().filter(|cs| cs.iter().any(|&i| con_holgura[i])).collect();
            if pisados.is_empty() {
                return if se_llega_desde_fuera(&muro, &self.centro) { Err(ErrorMuralla::NoSePuedeCerrar) } else { Ok(self.sin_muescas(region, muro)) };
            }
            let mut crecida = encierra.clone();
            pisados.iter().filter(|cs| cs.iter().all(|&i| !self.vetadas[i])).for_each(|cs| cs.iter().for_each(|&i| crecida[i] = true));
            if crecida == encierra {
                let mut quita = vacio();
                pisados.iter().for_each(|cs| cs.iter().for_each(|&i| quita[i] = true));
                let zona = dilatar(&quita, self.franja + 1);
                let recortada: Vec<bool> = (0..CELDAS).map(|i| encierra[i] && !zona[i]).collect();
                if recortada == encierra {
                    break;
                }
                crecida = self.unida_al_centro(&recortada);
            }
            encierra = crecida;
        }
        Err(ErrorMuralla::NoSePuedeCerrar)
    }

    fn sin_muescas(&self, mut region: Vec<bool>, mut muro: Vec<bool>) -> (Vec<bool>, Vec<bool>) {
        let junto_a_piezas = self.junto_a_piezas(&muro);
        let entre_dos = |region: &[bool], i: usize| {
            let [arriba, der, abajo, izq] = vecinos_i(i).map(|v| v.is_some_and(|v| region[v]));
            izq && der || arriba && abajo
        };
        let rellenar = |region: &[bool], i: usize| {
            let mut r = region.to_vec();
            r[i] = true;
            let r = rellenar_agujeros(&r);
            let m = anillo(&r)?;
            (!m.iter().zip(&junto_a_piezas).any(|(&m, &e)| m && e)).then_some((r, m))
        };
        while let Some(rellena) = (0..CELDAS).filter(|&i| muro[i] && !self.vetadas[i] && !self.agua().is_some_and(|a| a.celdas()[i]) && entre_dos(&region, i)).find_map(|i| rellenar(&region, i)) {
            (region, muro) = rellena;
        }
        (region, muro)
    }

    fn junto_a_piezas(&self, menos: &[bool]) -> Vec<bool> {
        let mut m = vacio();
        self.piezas.iter().flatten().for_each(|&i| m[i] = true);
        dilatar_en_cuadro(&m, 1).iter().zip(menos).map(|(&e, &q)| e && !q).collect()
    }
}

fn trazar_con_franja(base: &Ciudad, previo: Option<&[bool]>, p: &ParametrosMuralla, franja: i32, nivel: u8) -> Result<Trazo, ErrorMuralla> {
    let terreno = Terreno::nuevo(base, previo, franja).ok_or(ErrorMuralla::SinCentroUrbano)?;
    let (region, muro) = terreno.cerrar()?;
    let en_red: Vec<bool> = base.suelo.red.iter().map(|&r| r != 0).collect();
    let por_celda = (0..CELDAS)
        .filter(|&i| muro[i])
        .map(|i| CeldaMuro { celda: celda_de(i), clase: if en_red[i] { ClaseCelda::Puerta } else { ClaseCelda::Muro } });
    let mut celdas = ordenar_anillo(por_celda.collect());
    colapsar_puertas(&mut celdas, &region, &muro, &en_red);
    reabrir_cortes(&mut celdas, &en_red, base);
    let tras_pieza = base.piezas().iter().map(|q| q.id).max().unwrap_or(0);
    let ocupado = terreno.junto_a_piezas(&muro);
    let valida = |celdas: &[CeldaMuro], cortados: &[usize], region: &[bool], muro: &[bool]| {
        let pisa = muro.iter().zip(&ocupado).any(|(&m, &o)| m && o);
        !pisa && !se_llega_desde_fuera(muro, &terreno.centro) && sigue_conectada(base, celdas, &red_de_puertas(base, celdas, cortados, region, muro), tras_pieza)
    };
    let mut estrechadas = estrechar_puertas(&mut celdas, &region, &muro, &en_red, p.ancho_maximo_puerta);
    if !estrechadas.is_empty() && !valida(&celdas, &estrechadas, &region, &muro) {
        return Err(ErrorMuralla::NoSePuedeCerrar);
    }
    let calle_mayor = base.calle_mayor();
    cerrar_puertas_menores(&mut celdas, &peso_de_las_calles(base, &calle_mayor.celdas), &region, &muro, p.separacion_de_puertas, &mut estrechadas, |c, k| valida(c, k, &region, &muro));
    let cortados = limitar_puertas(&mut celdas, &base.suelo.red, &region, &muro, p.puertas_maximas, estrechadas, |c, k| valida(c, k, &region, &muro)).ok_or(ErrorMuralla::NoSePuedeCerrar)?;
    let encerrados: Vec<&Vec<usize>> = terreno.piezas.iter().filter(|cs| cs.iter().all(|&i| region[i])).collect();
    let valida_al_enderezar = |c: &[CeldaMuro], k: &[usize], r: &[bool], m: &[bool]| valida(c, k, r, m) && encerrados.iter().all(|cs| cs.iter().all(|&i| r[i]));
    let mut recto = Anillo::nuevo(celdas, region.clone(), muro, cortados);
    recto.enderezar_puertas(&en_red, p.desplazamiento_maximo_puerta, &calle_mayor.tramos, &valida_al_enderezar);
    let Anillo { mut celdas, mut region, muro, cortados, .. } = recto;
    let red_de_puertas = red_de_puertas(base, &celdas, &cortados, &region, &muro);
    if let Some(a) = base.agua() {
        let puertas: Vec<Celda> = celdas.iter().filter(|c| c.clase == ClaseCelda::Puerta).map(|c| c.celda).collect();
        let flanquea = |c: Celda| puertas.iter().any(|q| (q.col - c.col).abs().max((q.row - c.row).abs()) <= 2);
        let defiende = |c: Celda| flanquea(c) || alrededor(c, 1).any(|n| region[n] && !a.celdas()[n]);
        celdas.retain(|c| idx(c.celda).is_some_and(|i| !a.moja(i)) && defiende(c.celda));
        (0..CELDAS).filter(|&i| a.moja(i)).for_each(|i| region[i] = false);
    }
    let interior = Interior(region);
    marcar_torres(&mut celdas, &interior, p, nivel);
    let encerrada = |r: &Rect| r.celdas().all(|c| interior.contiene(c));
    let ids = |afueras: bool, dentro: bool| base.piezas().iter().filter(|q| (q.categoria == Categoria::Afueras) == afueras && encerrada(&q.rect) == dentro).map(|q| q.id).collect();
    Ok(Trazo { area_encerrada: interior.area(), red_de_puertas, tras_pieza, dentro: ids(false, true), fuera: ids(false, false), afueras_dentro: ids(true, true), celdas })
}

fn red_de_puertas(base: &Ciudad, celdas: &[CeldaMuro], cortados: &[usize], region: &[bool], muro: &[bool]) -> Vec<CeldaDeRed> {
    let red = &base.suelo.red;
    let mut conserva = vacio();
    let puertas = celdas.iter().filter(|c| c.clase == ClaseCelda::Puerta).filter_map(|c| idx(c.celda));
    for (d, abierta) in puertas.map(|d| (d, true)).chain(cortados.iter().map(|&d| (d, false))) {
        conserva[d] = abierta;
        for lado in [false, true] {
            let tramo = inundar(vecinos_i(d).into_iter().flatten(), |i| red[i] != 0 && region[i] == lado && !muro[i]);
            (0..CELDAS).filter(|&i| tramo[i]).for_each(|i| conserva[i] = true);
        }
    }
    if !cortados.is_empty() {
        quitar_calles_muertas_de_fuera(base, &mut conserva, region, muro);
    }
    (0..CELDAS).filter(|&i| conserva[i]).map(|i| CeldaDeRed { celda: celda_de(i), camino: red[i] == CAMINO }).collect()
}

fn quitar_calles_muertas_de_fuera(base: &Ciudad, conserva: &mut [bool], region: &[bool], muro: &[bool]) {
    let mut frente = vacio();
    base.piezas().iter().flat_map(|q| q.rect.adyacentes()).filter_map(idx).for_each(|i| frente[i] = true);
    let vecinas = |i: usize| vecinos_i(i).into_iter().flatten();
    let es_punta = |c: &[bool], i: usize| c[i] && !region[i] && !muro[i] && !frente[i] && vecinas(i).filter(|&v| c[v]).count() <= 1;
    let muere_en_el_muro = |c: &[bool], i: usize| es_punta(c, i) && vecinas(i).any(|v| muro[v] && !c[v]);
    while let Some(muerta) = (0..CELDAS).find(|&i| muere_en_el_muro(conserva, i)) {
        let mut punta = Some(muerta);
        while let Some(i) = punta {
            conserva[i] = false;
            punta = vecinas(i).find(|&v| es_punta(conserva, v));
        }
    }
}

fn ordenar_anillo(celdas: Vec<CeldaMuro>) -> Vec<CeldaMuro> {
    if celdas.is_empty() {
        return celdas;
    }
    let mut pos = vec![usize::MAX; CELDAS];
    for (k, c) in celdas.iter().enumerate() {
        pos[idx(c.celda).expect("el anillo está en la ventana")] = k;
    }
    let mut visitada = vec![false; celdas.len()];
    let mut orden = Vec::with_capacity(celdas.len());
    let mut actual = celdas.iter().position(|c| c.clase == ClaseCelda::Puerta).unwrap_or(0);
    loop {
        visitada[actual] = true;
        orden.push(celdas[actual]);
        let Celda { col, row } = celdas[actual].celda;
        let vecina = (-1..=1)
            .flat_map(|dr| (-1..=1).map(move |dc| (dc, dr)))
            .filter(|&d| d != (0, 0))
            .filter_map(|(dc, dr)| idx(Celda::new(col + dc, row + dr)).map(|i| pos[i]))
            .find(|&q| q != usize::MAX && !visitada[q]);
        let distancia = |k: usize| (celdas[k].celda.col - col).abs().max((celdas[k].celda.row - row).abs());
        match vecina.or_else(|| (0..celdas.len()).filter(|&k| !visitada[k]).min_by_key(|&k| distancia(k))) {
            Some(k) => actual = k,
            None => return orden,
        }
    }
}

fn colapsar_puertas(anillo: &mut [CeldaMuro], region: &[bool], muro: &[bool], en_red: &[bool]) {
    let n = anillo.len();
    let atraviesa = |c: &CeldaMuro| atraviesa(c.celda, region, muro, en_red);
    let mut visto = vec![false; n];
    for i in 0..n {
        if anillo[i].clase != ClaseCelda::Puerta || visto[i] {
            continue;
        }
        let mut inicio = i;
        loop {
            let previo = (inicio + n - 1) % n;
            if anillo[previo].clase == ClaseCelda::Puerta && previo != i {
                inicio = previo;
            } else {
                break;
            }
        }
        let mut tirada = Vec::new();
        let mut j = inicio;
        while anillo[j].clase == ClaseCelda::Puerta && tirada.len() < n && !visto[j] {
            visto[j] = true;
            tirada.push(j);
            j = (j + 1) % n;
        }
        if tirada.len() <= 1 {
            continue;
        }
        let elegida = tirada.iter().copied().find(|&k| atraviesa(&anillo[k])).unwrap_or(tirada[tirada.len() / 2]);
        for k in tirada.into_iter().filter(|&k| k != elegida) {
            anillo[k].clase = ClaseCelda::Muro;
        }
    }
}

fn atraviesa(c: Celda, region: &[bool], muro: &[bool], en_red: &[bool]) -> bool {
    let (mut dentro, mut fuera) = (false, false);
    for v in vecinos_i(idx(c).expect("el anillo está en la ventana")).into_iter().flatten().filter(|&v| en_red[v]) {
        dentro |= region[v];
        fuera |= !region[v] && !muro[v];
    }
    dentro && fuera
}

fn estrechar_puertas(anillo: &mut [CeldaMuro], region: &[bool], muro: &[bool], en_red: &[bool], ancho: usize) -> Vec<usize> {
    let mut cerradas = Vec::new();
    for grupo in aberturas(anillo).into_iter().filter(|g| g.len() > ancho) {
        let medio = grupo.len() / 2;
        let cruce = grupo.iter().position(|&k| atraviesa(anillo[k].celda, region, muro, en_red)).unwrap_or(medio);
        let desde = medio.saturating_sub(ancho / 2).clamp((cruce + 1).saturating_sub(ancho), cruce).min(grupo.len() - ancho);
        for &k in grupo.iter().enumerate().filter(|&(j, _)| j < desde || j >= desde + ancho).map(|(_, k)| k) {
            anillo[k].clase = ClaseCelda::Muro;
            cerradas.push(idx(anillo[k].celda).expect("el anillo está en la ventana"));
        }
    }
    cerradas
}

fn reabrir_cortes(anillo: &mut [CeldaMuro], en_red: &[bool], base: &Ciudad) {
    let Some(cu) = base.centro() else { return };
    let desde: Vec<usize> = cu.rect.anillo(base.params().ancho_calle).into_iter().filter_map(idx).filter(|&i| en_red[i]).collect();
    let mut pos = vec![usize::MAX; CELDAS];
    for (k, c) in anillo.iter().enumerate() {
        pos[idx(c.celda).expect("el anillo está en la ventana")] = k;
    }
    loop {
        let cerrada = |i: usize| pos[i] != usize::MAX && anillo[pos[i]].clase != ClaseCelda::Puerta && en_red[i];
        let llega = inundar(desde.iter().copied(), |i| en_red[i] && !cerrada(i));
        let mut previa = vec![usize::MAX; CELDAS];
        let mut cola: std::collections::VecDeque<usize> = anillo
            .iter()
            .filter_map(|c| idx(c.celda))
            .filter(|&i| cerrada(i) && vecinos_i(i).into_iter().flatten().any(|v| llega[v]))
            .inspect(|&i| previa[i] = i)
            .collect();
        let mut paso = None;
        while let Some(i) = cola.pop_front() {
            if vecinos_i(i).into_iter().flatten().any(|v| en_red[v] && !cerrada(v) && !llega[v]) {
                paso = Some(i);
                break;
            }
            for n in vecinos_i(i).into_iter().flatten() {
                if cerrada(n) && previa[n] == usize::MAX {
                    previa[n] = i;
                    cola.push_back(n);
                }
            }
        }
        let Some(mut i) = paso else { break };
        loop {
            anillo[pos[i]].clase = ClaseCelda::Puerta;
            if previa[i] == i {
                break;
            }
            i = previa[i];
        }
    }
    for q in base.piezas().iter().filter(|q| q.rol != crate::tipos::Rol::Centro) {
        let frente: Vec<usize> = q.rect.adyacentes().into_iter().filter_map(idx).filter(|&i| en_red[i]).collect();
        let cerrada = |i: usize| pos[i] != usize::MAX && anillo[pos[i]].clase != ClaseCelda::Puerta;
        if !frente.is_empty() && frente.iter().all(|&i| cerrada(i)) {
            anillo[pos[frente[0]]].clase = ClaseCelda::Puerta;
        }
    }
}

pub fn aberturas(celdas: &[CeldaMuro]) -> Vec<Vec<usize>> {
    let mut pos = std::collections::BTreeMap::new();
    for (k, c) in celdas.iter().enumerate().filter(|(_, c)| c.clase == ClaseCelda::Puerta) {
        pos.insert(c.celda, k);
    }
    let mut vista = vec![false; celdas.len()];
    let mut grupos = Vec::new();
    for k in (0..celdas.len()).filter(|&k| celdas[k].clase == ClaseCelda::Puerta) {
        if std::mem::replace(&mut vista[k], true) {
            continue;
        }
        let (mut grupo, mut pila) = (vec![], vec![k]);
        while let Some(j) = pila.pop() {
            grupo.push(j);
            let Celda { col, row } = celdas[j].celda;
            for v in [(0, -1), (1, 0), (0, 1), (-1, 0)].into_iter().filter_map(|(dc, dr)| pos.get(&Celda::new(col + dc, row + dr)).copied()) {
                if !std::mem::replace(&mut vista[v], true) {
                    pila.push(v);
                }
            }
        }
        grupo.sort_unstable();
        let n = celdas.len();
        let hueco = |i: usize| if i + 1 < grupo.len() { grupo[i + 1] - grupo[i] } else { grupo[0] + n - grupo[i] };
        let giro = (0..grupo.len()).max_by_key(|&i| (hueco(i), std::cmp::Reverse(i))).map_or(0, |i| (i + 1) % grupo.len());
        grupo.rotate_left(giro);
        grupos.push(grupo);
    }
    grupos
}

fn limitar_puertas(anillo: &mut [CeldaMuro], red: &[u8], region: &[bool], muro: &[bool], maximas: usize, ya_cerradas: Vec<usize>, valida: impl Fn(&[CeldaMuro], &[usize]) -> bool) -> Option<Vec<usize>> {
    let puertas = aberturas(anillo);
    if puertas.len() <= maximas {
        return Some(ya_cerradas);
    }
    let indices: Vec<usize> = anillo.iter().map(|c| idx(c.celda).expect("el anillo está en la ventana")).collect();
    let en = |k: usize| indices[k];
    let servida: Vec<Vec<usize>> = puertas
        .iter()
        .map(|grupo| {
            let fuera = inundar(grupo.iter().flat_map(|&k| vecinos_i(en(k))).flatten(), |i| red[i] != 0 && !region[i] && !muro[i]);
            (0..CELDAS).filter(|&i| fuera[i]).collect()
        })
        .collect();
    let (mut cubierta, mut libres, mut orden) = (vacio(), (0..puertas.len()).collect::<Vec<_>>(), Vec::new());
    while !libres.is_empty() {
        let valor = |j: usize| {
            let nuevas = || servida[j].iter().filter(|&&i| !cubierta[i]);
            (nuevas().any(|&i| red[i] == CAMINO), nuevas().count(), std::cmp::Reverse(j))
        };
        let mejor = libres.iter().copied().max_by_key(|&j| valor(j)).expect("quedan");
        servida[mejor].iter().for_each(|&i| cubierta[i] = true);
        libres.retain(|&j| j != mejor);
        orden.push(mejor);
    }
    let (mut cortadas, mut quedan) = (ya_cerradas, puertas.len());
    for &j in orden.iter().rev() {
        if quedan <= maximas {
            break;
        }
        puertas[j].iter().for_each(|&k| anillo[k].clase = ClaseCelda::Muro);
        let con: Vec<usize> = cortadas.iter().copied().chain(puertas[j].iter().map(|&k| en(k))).collect();
        if valida(anillo, &con) {
            cortadas = con;
            quedan -= 1;
        } else {
            puertas[j].iter().for_each(|&k| anillo[k].clase = ClaseCelda::Puerta);
        }
    }
    (quedan <= maximas).then_some(cortadas)
}

const PESO_DE_LA_CALLE_MAYOR: usize = 100_000;

fn peso_de_las_calles(base: &Ciudad, calle_mayor: &[Celda]) -> Vec<usize> {
    let mut peso: Vec<usize> = base.suelo.red.iter().map(|&r| (r == CAMINO) as usize).collect();
    calle_mayor.iter().filter_map(|&c| idx(c)).for_each(|i| peso[i] = PESO_DE_LA_CALLE_MAYOR);
    peso
}

fn cerrar_puertas_menores(anillo: &mut [CeldaMuro], peso: &[usize], region: &[bool], muro: &[bool], separacion: i32, cortadas: &mut Vec<usize>, valida: impl Fn(&[CeldaMuro], &[usize]) -> bool) {
    let grupos = aberturas(anillo);
    let en = |k: usize, a: &[CeldaMuro]| idx(a[k].celda).expect("el anillo está en la ventana");
    let importancia = |g: &Vec<usize>, a: &[CeldaMuro]| {
        let propia: usize = g.iter().map(|&k| peso[en(k, a)]).sum();
        if propia >= PESO_DE_LA_CALLE_MAYOR {
            return propia;
        }
        cuenta(&inundar(g.iter().map(|&k| en(k, a)).filter(|&i| peso[i] > 0).flat_map(vecinos_i).flatten(), |i| peso[i] > 0 && !region[i] && !muro[i]))
    };
    let mut orden: Vec<(usize, usize)> = grupos.iter().enumerate().map(|(j, g)| (importancia(g, anillo), j)).collect();
    orden.sort_unstable();
    let mut abiertas: Vec<usize> = (0..grupos.len()).collect();
    for (importancia, j) in orden {
        if abiertas.len() <= 1 {
            break;
        }
        let distancia = |a: usize, b: usize| (anillo[a].celda.col - anillo[b].celda.col).abs().max((anillo[a].celda.row - anillo[b].celda.row).abs());
        let junto_a_otra = abiertas.iter().any(|&o| o != j && grupos[o].iter().any(|&a| grupos[j].iter().any(|&b| distancia(a, b) < separacion)));
        if !junto_a_otra && (importancia >= PESO_DE_LA_CALLE_MAYOR || abiertas.len() <= 2) {
            continue;
        }
        grupos[j].iter().for_each(|&k| anillo[k].clase = ClaseCelda::Muro);
        let con: Vec<usize> = cortadas.iter().copied().chain(grupos[j].iter().map(|&k| en(k, anillo))).collect();
        if valida(anillo, &con) {
            *cortadas = con;
            abiertas.retain(|&o| o != j);
        } else {
            grupos[j].iter().for_each(|&k| anillo[k].clase = ClaseCelda::Puerta);
        }
    }
}

type Eje = ((i32, i32), (i32, i32));

fn mover(c: Celda, d: (i32, i32), k: i32) -> Celda {
    Celda::new(c.col + d.0 * k, c.row + d.1 * k)
}

fn lados(c: Celda, dentro: (i32, i32)) -> Option<(usize, usize)> {
    Some((idx(mover(c, dentro, 1))?, idx(mover(c, dentro, -1))?))
}

fn ejes_de_la_puerta(grupo: &[Celda], region: &[bool], en_red: &[bool]) -> Vec<Eje> {
    let mut ejes = Vec::new();
    for a_lo_largo in [(1, 0), (0, 1)] {
        let perp = (a_lo_largo.1, a_lo_largo.0);
        let linea = |c: &Celda| c.col * perp.0 + c.row * perp.1;
        if grupo.iter().any(|c| linea(c) != linea(&grupo[0])) {
            continue;
        }
        for signo in [1, -1] {
            let dentro = (perp.0 * signo, perp.1 * signo);
            if grupo.iter().all(|&c| lados(c, dentro).is_some_and(|(d, _)| region[d])) {
                ejes.push((a_lo_largo, dentro));
            }
        }
    }
    let cruza = |&(_, dentro): &Eje| grupo.iter().all(|&c| lados(c, dentro).is_some_and(|(d, f)| en_red[d] && en_red[f]));
    if ejes.iter().any(cruza) {
        ejes.retain(cruza);
    }
    ejes
}

fn tramo_recto(grupo: &[Celda], a_lo_largo: (i32, i32)) -> Vec<Celda> {
    let primera = *grupo.iter().min_by_key(|c| c.col * a_lo_largo.0 + c.row * a_lo_largo.1).expect("una abertura tiene celdas");
    (-2..grupo.len() as i32 + 2).map(|k| mover(primera, a_lo_largo, k)).collect()
}

fn es_recta(grupo: &[Celda], a_lo_largo: (i32, i32), dentro: (i32, i32), region: &[bool], puertas: &[bool]) -> bool {
    tramo_recto(grupo, a_lo_largo).iter().all(|&c| match (idx(c), lados(c, dentro)) {
        (Some(i), Some((d, f))) => !region[i] && region[d] && !region[f] && (grupo.contains(&c) || !puertas[i]),
        _ => false,
    })
}

fn region_enderezada(region: &[bool], grupo: &[Celda], (a_lo_largo, dentro): Eje, puertas: &[bool], rectas: &[(Vec<Celda>, Eje)]) -> Option<(Vec<bool>, Vec<bool>)> {
    let mut nueva = region.to_vec();
    for c in tramo_recto(grupo, a_lo_largo) {
        let (d, f) = lados(c, dentro)?;
        nueva[idx(c)?] = false;
        nueva[d] = true;
        nueva[f] = false;
    }
    let (dentro_de_la_puerta, _) = lados(grupo[0], dentro)?;
    let nueva = rellenar_agujeros(&inundar([dentro_de_la_puerta], |i| nueva[i]));
    let muro = anillo(&nueva)?;
    let conserva_puertas = (0..CELDAS).all(|i| !puertas[i] || muro[i]);
    let conserva_rectas = rectas.iter().chain([&(grupo.to_vec(), (a_lo_largo, dentro))]).all(|(g, (a, d))| es_recta(g, *a, *d, &nueva, puertas));
    (conserva_puertas && conserva_rectas).then_some((nueva, muro))
}

fn puerta_corrida(grupo: &[Celda], (a_lo_largo, dentro): Eje, k: i32, region: &[bool], en_red: &[bool]) -> Option<(Vec<Celda>, Vec<bool>)> {
    let recorrido = if k > 0 { 1..=k } else { k..=-1 };
    for &c in grupo {
        if !recorrido.clone().all(|j| idx(mover(c, dentro, j)).is_some_and(|i| en_red[i])) {
            return None;
        }
    }
    let mut nueva = region.to_vec();
    let franja = if k > 0 { 1..k } else { k + 1..1 };
    for c in tramo_recto(grupo, a_lo_largo) {
        for j in franja.clone() {
            nueva[idx(mover(c, dentro, j))?] = k < 0;
        }
    }
    Some((grupo.iter().map(|&c| mover(c, dentro, k)).collect(), nueva))
}

type Valida<'a> = &'a dyn Fn(&[CeldaMuro], &[usize], &[bool], &[bool]) -> bool;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Anillo {
    celdas: Vec<CeldaMuro>,
    region: Vec<bool>,
    muro: Vec<bool>,
    cortados: Vec<usize>,
    puertas: Vec<bool>,
    rectas: Vec<(Vec<Celda>, Eje)>,
}

impl Anillo {
    fn nuevo(celdas: Vec<CeldaMuro>, region: Vec<bool>, muro: Vec<bool>, cortados: Vec<usize>) -> Self {
        let mut puertas = vacio();
        celdas.iter().filter(|c| c.clase == ClaseCelda::Puerta).filter_map(|c| idx(c.celda)).for_each(|i| puertas[i] = true);
        Self { celdas, region, muro, cortados, puertas, rectas: Vec::new() }
    }

    fn llevar_puerta(&mut self, grupo: &[Celda], a: Vec<Celda>, eje: Eje, base: &[bool], en_red: &[bool], valida: Valida) -> bool {
        let mut puertas = self.puertas.clone();
        grupo.iter().filter_map(|&c| idx(c)).for_each(|i| puertas[i] = false);
        a.iter().filter_map(|&c| idx(c)).for_each(|i| puertas[i] = true);
        let Some((region, muro)) = region_enderezada(base, &a, eje, &puertas, &self.rectas) else { return false };
        let celdas = ordenar_anillo((0..CELDAS).filter(|&i| muro[i]).map(|i| CeldaMuro { celda: celda_de(i), clase: if puertas[i] { ClaseCelda::Puerta } else { ClaseCelda::Muro } }).collect());
        let cortados: Vec<usize> = (0..CELDAS).filter(|&i| muro[i] && en_red[i] && !puertas[i]).collect();
        if !valida(&celdas, &cortados, &region, &muro) {
            return false;
        }
        self.rectas.push((a, eje));
        *self = Self { celdas, region, muro, cortados, puertas, rectas: std::mem::take(&mut self.rectas) };
        true
    }

    fn cuadrar_con_la_calle_mayor(&mut self, grupo: &[Celda], t: &Tramo, en_red: &[bool], valida: Valida) -> bool {
        let a_lo_largo = (t.hacia.1.abs(), t.hacia.0.abs());
        let avance = |c: Celda| c.col * t.hacia.0 + c.row * t.hacia.1;
        let lateral = |c: Celda| c.col * a_lo_largo.0 + c.row * a_lo_largo.1;
        let ultimo = i32::try_from(t.pares.len()).expect("la calle mayor cabe en la ventana") - 1;
        let par = |k: i32| t.pares[k.unsigned_abs() as usize];
        let cruza = |k: i32| {
            let (a, b) = (par(k - 1), par(k));
            grupo.iter().any(|&c| avance(c) == avance(b[0]) && (lateral(a[0]).min(lateral(b[0]))..=lateral(a[1]).max(lateral(b[1]))).contains(&lateral(c)))
        };
        let Some(cruce) = (1..ultimo - 2).find(|&k| cruza(k)) else { return false };
        let recta = |k: i32| (k - 1..=k + 2).all(|q| lateral(par(q)[0]) == lateral(par(k)[0]) && par(q).iter().all(|&c| idx(c).is_some_and(|i| en_red[i])));
        [0, 1, -1, 2, -2, 3, -3, 4, 5, 6].into_iter().map(|d| cruce + d).filter(|&k| k >= 3 && k + 2 <= ultimo && recta(k)).any(|k| {
            let mut base = self.region.to_vec();
            for c in tramo_recto(&par(k), a_lo_largo) {
                (1..=(k - cruce).max(0) + 1).filter_map(|j| idx(mover(c, t.hacia, -j))).for_each(|i| base[i] = true);
                (0..=(cruce - k).max(0) + 2).filter_map(|j| idx(mover(c, t.hacia, j))).for_each(|i| base[i] = false);
            }
            self.llevar_puerta(grupo, par(k).to_vec(), (a_lo_largo, (-t.hacia.0, -t.hacia.1)), &base, en_red, valida)
        })
    }

    fn enderezar_puertas(&mut self, en_red: &[bool], desplazamiento_maximo: usize, calle_mayor: &[Tramo], valida: Valida) {
        let grupos: Vec<Vec<Celda>> = aberturas(&self.celdas).iter().map(|g| g.iter().map(|&k| self.celdas[k].celda).collect()).collect();
        let intentos: Vec<i32> = std::iter::once(0).chain((1..=desplazamiento_maximo as i32).flat_map(|d| [d, -d])).collect();
        for grupo in grupos {
            if calle_mayor.iter().any(|t| self.cuadrar_con_la_calle_mayor(&grupo, t, en_red, valida)) {
                continue;
            }
            let ejes = ejes_de_la_puerta(&grupo, &self.region, en_red);
            if let Some(&eje) = ejes.iter().find(|&&(a, d)| es_recta(&grupo, a, d, &self.region, &self.puertas)) {
                self.rectas.push((grupo, eje));
                continue;
            }
            intentos.iter().flat_map(|&k| ejes.iter().map(move |&eje| (k, eje))).any(|(k, eje)| {
                puerta_corrida(&grupo, eje, k, &self.region, en_red).is_some_and(|(corrida, base)| self.llevar_puerta(&grupo, corrida, eje, &base, en_red, valida))
            });
        }
    }
}

fn sigue_conectada(base: &Ciudad, celdas: &[CeldaMuro], red_de_puertas: &[CeldaDeRed], tras_pieza: u32) -> bool {
    let mut c = base.clone();
    c.set_recintos(vec![Recinto::desde_celdas(celdas, red_de_puertas, tras_pieza, false)]);
    let red = &c.suelo.red;
    let total = red.iter().filter(|&&r| r != 0).count();
    let una_pieza = red.iter().position(|&r| r != 0).is_none_or(|i| cuenta(&inundar([i], |n| red[n] != 0)) == total);
    una_pieza && base.piezas().iter().all(|q| q.rol == crate::tipos::Rol::Centro || !base.suelo.tiene_frente(&q.rect) || c.suelo.tiene_frente(&q.rect))
}

pub fn marcar_torres(celdas: &mut [CeldaMuro], interior: &Interior, p: &ParametrosMuralla, nivel: u8) {
    for c in celdas.iter_mut().filter(|c| c.clase == ClaseCelda::Torre) {
        c.clase = ClaseCelda::Muro;
    }
    let paso = p.paso_de(nivel);
    if paso <= 0 {
        return;
    }
    let dentro = |col, row| interior.contiene(Celda::new(col, row));
    let mut desde_la_ultima = paso;
    for c in celdas.iter_mut() {
        desde_la_ultima += 1;
        if c.clase == ClaseCelda::Puerta {
            continue;
        }
        let Celda { col, row } = c.celda;
        let esquina_convexa = (dentro(col, row - 1) || dentro(col, row + 1)) && (dentro(col - 1, row) || dentro(col + 1, row));
        if desde_la_ultima >= paso && (esquina_convexa || desde_la_ultima >= 2 * paso) {
            desde_la_ultima = 0;
            c.clase = ClaseCelda::Torre;
        }
    }
}

pub fn interior_de(ciudad: &Ciudad, celdas: &[CeldaMuro]) -> Option<Interior> {
    ciudad.encerrado_por(celdas.iter().map(|c| c.celda)).map(Interior)
}

pub fn edificios_extramuros(ciudad: &Ciudad, interior: &Interior) -> usize {
    ciudad.piezas().iter().filter(|q| q.categoria != Categoria::Afueras && !q.rect.celdas().all(|c| interior.contiene(c))).count()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn region_de(cols: std::ops::RangeInclusive<i32>, filas: std::ops::RangeInclusive<i32>, quita: impl Fn(i32, i32) -> bool) -> Vec<bool> {
        let mut r = vacio();
        for row in filas {
            for col in cols.clone().filter(|&c| !quita(c, row)) {
                r[idx(Celda::new(col, row)).unwrap()] = true;
            }
        }
        r
    }

    fn puertas_en(celdas: &[Celda]) -> Vec<bool> {
        let mut p = vacio();
        celdas.iter().for_each(|&c| p[idx(c).unwrap()] = true);
        p
    }

    fn fila(region: &[bool], muro: &[bool], puertas: &[bool], row: i32, cols: std::ops::RangeInclusive<i32>) -> String {
        cols.map(|col| idx(Celda::new(col, row)).unwrap()).map(|i| if puertas[i] { 'p' } else if muro[i] { 'x' } else if region[i] { '.' } else { '-' }).collect()
    }

    const HORIZONTAL: Eje = ((1, 0), (0, 1));

    #[test]
    fn una_abertura_que_pasa_por_el_inicio_del_anillo_va_en_el_orden_del_recorrido() {
        let c = |col: i32, clase| CeldaMuro { celda: Celda::new(col, 0), clase };
        let mut anillo = vec![c(0, ClaseCelda::Puerta)];
        anillo.extend((0..5).map(|k| CeldaMuro { celda: Celda::new(9, k), clase: ClaseCelda::Muro }));
        anillo.extend([c(2, ClaseCelda::Puerta), c(1, ClaseCelda::Puerta)]);
        let n = anillo.len();
        assert_eq!(aberturas(&anillo), vec![vec![n - 2, n - 1, 0]]);
    }

    #[test]
    fn el_quiebro_junto_a_la_puerta_se_endereza_en_xxpxx() {
        let region = region_de(-8..=8, -5..=3, |c, r| c >= 0 && r == -5);
        let puerta = [Celda::new(0, -5)];
        let puertas = puertas_en(&puerta);
        assert_eq!(fila(&region, &anillo(&region).unwrap(), &puertas, -5, -4..=4), "....pxxxx");
        assert!(!es_recta(&puerta, HORIZONTAL.0, HORIZONTAL.1, &region, &puertas));
        let (nueva, muro) = region_enderezada(&region, &puerta, HORIZONTAL, &puertas, &[]).expect("se puede enderezar");
        assert_eq!(fila(&nueva, &muro, &puertas, -5, -4..=4), "..xxpxxxx");
        assert!(es_recta(&puerta, HORIZONTAL.0, HORIZONTAL.1, &nueva, &puertas));
    }

    #[test]
    fn una_puerta_de_dos_celdas_queda_en_un_tramo_recto_de_seis() {
        let region = region_de(-8..=8, -5..=3, |c, r| c >= 0 && r == -5);
        let puerta = [Celda::new(0, -5), Celda::new(1, -5)];
        let puertas = puertas_en(&puerta);
        assert_eq!(tramo_recto(&puerta, HORIZONTAL.0).len(), 6);
        let (nueva, muro) = region_enderezada(&region, &puerta, HORIZONTAL, &puertas, &[]).expect("se puede enderezar");
        assert_eq!(fila(&nueva, &muro, &puertas, -5, -4..=5), "..xxppxxxx");
        assert!(es_recta(&puerta, HORIZONTAL.0, HORIZONTAL.1, &nueva, &puertas));
    }

    #[test]
    fn una_esquina_pegada_a_la_puerta_se_endereza_ensanchando_la_region() {
        let region = region_de(-5..=4, -5..=3, |_, _| false);
        let puerta = [Celda::new(4, -6)];
        let puertas = puertas_en(&puerta);
        let muro = anillo(&region).unwrap();
        assert_eq!(fila(&region, &muro, &puertas, -6, 1..=7), "xxxp---");
        assert!(!es_recta(&puerta, HORIZONTAL.0, HORIZONTAL.1, &region, &puertas));
        let (nueva, muro) = region_enderezada(&region, &puerta, HORIZONTAL, &puertas, &[]).expect("se puede enderezar");
        assert_eq!(fila(&nueva, &muro, &puertas, -6, 1..=7), "xxxpxx-");
        assert!(es_recta(&puerta, HORIZONTAL.0, HORIZONTAL.1, &nueva, &puertas));
        assert!(!se_llega_desde_fuera(&muro, &(0..CELDAS).filter(|&i| nueva[i]).collect::<Vec<_>>()));
    }

    fn escena_con_calle() -> (Anillo, Vec<bool>) {
        let region = region_de(-8..=8, -5..=3, |c, r| c >= 0 && r == -5);
        let muro = anillo(&region).unwrap();
        let celdas = ordenar_anillo((0..CELDAS).filter(|&i| muro[i]).map(|i| CeldaMuro { celda: celda_de(i), clase: if celda_de(i) == Celda::new(0, -5) { ClaseCelda::Puerta } else { ClaseCelda::Muro } }).collect());
        let calle = puertas_en(&(-9..=0).map(|row| Celda::new(0, row)).collect::<Vec<_>>());
        (Anillo::nuevo(celdas, region, muro, Vec::new()), calle)
    }

    fn puertas_del(celdas: &[CeldaMuro]) -> Vec<Celda> {
        celdas.iter().filter(|c| c.clase == ClaseCelda::Puerta).map(|c| c.celda).collect()
    }

    #[test]
    fn una_puerta_que_no_se_endereza_en_su_sitio_se_corre_por_su_calle() {
        let (mut a, calle) = escena_con_calle();
        let edificio = idx(Celda::new(-2, -5)).unwrap();
        let sin_pisar = |_: &[CeldaMuro], _: &[usize], _: &[bool], muro: &[bool]| !muro[edificio];
        a.enderezar_puertas(&calle, 0, &[], &sin_pisar);
        assert_eq!(puertas_del(&a.celdas), [Celda::new(0, -5)], "sin poder correrla se queda como estaba");
        a.enderezar_puertas(&calle, 3, &[], &sin_pisar);
        let puerta = puertas_del(&a.celdas);
        assert_eq!(puerta, [Celda::new(0, -6)], "la misma calle, una celda más afuera");
        assert!(es_recta(&puerta, HORIZONTAL.0, HORIZONTAL.1, &a.region, &puertas_en(&puerta)));
        assert!(!a.muro[edificio] && a.region[edificio]);
    }

    #[test]
    fn una_puerta_que_no_cabe_ni_corrida_se_queda_como_estaba() {
        let (mut a, calle) = escena_con_calle();
        let antes = a.clone();
        let edificio: Vec<usize> = (-9..=-1).map(|row| idx(Celda::new(-2, row)).unwrap()).collect();
        a.enderezar_puertas(&calle, 3, &[], &|_, _, _, muro| edificio.iter().all(|&i| !muro[i]));
        assert_eq!(a, antes);
    }

    #[test]
    fn el_tramo_recto_que_cruza_una_calle_vecina_la_corta() {
        let (mut a, mut calle) = escena_con_calle();
        (-5..=0).for_each(|row| calle[idx(Celda::new(-2, row)).unwrap()] = true);
        a.enderezar_puertas(&calle, 0, &[], &|_, _, _, _| true);
        let puerta = puertas_del(&a.celdas);
        assert_eq!(puerta, [Celda::new(0, -5)]);
        assert!(es_recta(&puerta, HORIZONTAL.0, HORIZONTAL.1, &a.region, &puertas_en(&puerta)));
        assert_eq!(a.cortados, [idx(Celda::new(-2, -5)).unwrap()]);
        assert!(a.muro[a.cortados[0]] && a.celdas.iter().any(|c| c.celda == Celda::new(-2, -5) && c.clase == ClaseCelda::Muro));
    }

    #[test]
    fn un_enderezado_cuyo_corte_partiria_la_red_no_se_hace() {
        let (mut a, mut calle) = escena_con_calle();
        (-9..=0).for_each(|row| calle[idx(Celda::new(-2, row)).unwrap()] = true);
        let antes = a.clone();
        a.enderezar_puertas(&calle, 3, &[], &|_, cortes, _, _| cortes.is_empty());
        assert_eq!(a, antes);
    }

    #[test]
    fn una_puerta_con_otra_a_dos_celdas_no_se_endereza() {
        let region = region_de(-8..=8, -5..=3, |_, _| false);
        let puerta = [Celda::new(0, -6)];
        let puertas = puertas_en(&[puerta[0], Celda::new(2, -6)]);
        assert!(region_enderezada(&region, &puerta, HORIZONTAL, &puertas, &[]).is_none());
    }
}

use crate::ciudad::{celda_de, idx, inundar, vecinos_i, Ciudad, CALLE, CAMINO, CELDAS, LADO};
use crate::geom::Celda;
use crate::tipos::{Categoria, CeldaDeRed, Recinto};

const MAX_ITERACIONES_CONFLICTO: u32 = 24;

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
}

impl Default for ParametrosMuralla {
    fn default() -> Self {
        Self { franja_de_ronda: 1, paso_torres: [0, 8, 5], puertas_maximas: 4, ancho_maximo_puerta: 2, desplazamiento_maximo_puerta: 3 }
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

fn borde() -> impl Iterator<Item = usize> {
    let l = LADO as usize;
    (0..CELDAS).filter(move |&i| i < l || i >= CELDAS - l || i % l == 0 || i % l == l - 1)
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

fn celdas_de_pieza(r: &crate::geom::Rect) -> Vec<usize> {
    r.celdas().filter_map(idx).collect()
}

fn se_llega_desde_fuera(muro: &[bool], objetivo: &[usize]) -> bool {
    let alcanzadas = inundar(borde(), |i| !muro[i]);
    objetivo.iter().any(|&i| alcanzadas[i])
}

pub fn trazar_recinto(ciudad: &Ciudad, p: &ParametrosMuralla, nivel: u8) -> Result<Trazo, ErrorMuralla> {
    let centro: Vec<usize> = celdas_de_pieza(&ciudad.centro().ok_or(ErrorMuralla::SinCentroUrbano)?.rect);
    let sin_recintos;
    let base = if ciudad.recintos().is_empty() {
        ciudad
    } else {
        sin_recintos = {
            let mut c = ciudad.clone();
            c.set_recintos(Vec::new());
            c
        };
        &sin_recintos
    };
    let piezas = ciudad.piezas();
    let por_pieza: Vec<Vec<usize>> = piezas.iter().map(|q| celdas_de_pieza(&q.rect)).collect();
    let afueras = |k: usize| piezas[k].categoria == Categoria::Afueras;

    let mut vetadas = vacio();
    for k in (0..piezas.len()).filter(|&k| afueras(k)) {
        por_pieza[k].iter().for_each(|&i| vetadas[i] = true);
    }
    let vetadas = dilatar(&vetadas, 1);

    let mut bruto = vacio();
    for k in (0..piezas.len()).filter(|&k| !afueras(k)) {
        por_pieza[k].iter().filter(|&&i| !vetadas[i]).for_each(|&i| bruto[i] = true);
    }
    for i in (0..CELDAS).filter(|&i| base.suelo.red[i] == CALLE && !vetadas[i]) {
        bruto[i] = true;
    }
    let mut semilla = inundar(centro.iter().copied(), |i| bruto[i]);
    if cuenta(&semilla) == 0 {
        return Err(ErrorMuralla::NoSePuedeCerrar);
    }

    let mut resuelto = None;
    for _ in 0..MAX_ITERACIONES_CONFLICTO {
        let dilatada = dilatar(&semilla, p.franja_de_ronda);
        let conexa = inundar(centro.iter().copied(), |i| dilatada[i] && !vetadas[i]);
        if cuenta(&conexa) == 0 {
            return Err(ErrorMuralla::NoSePuedeCerrar);
        }
        let region = rellenar_agujeros(&conexa);
        let muro = anillo(&region).ok_or(ErrorMuralla::FueraDeVentana)?;
        let mut a_quitar = vacio();
        let mut hay_conflicto = false;
        for cs in por_pieza.iter().filter(|cs| cs.iter().any(|&i| muro[i])) {
            hay_conflicto = true;
            cs.iter().for_each(|&i| a_quitar[i] = true);
        }
        if !hay_conflicto {
            resuelto = Some((region, muro));
            break;
        }
        let zona = dilatar(&a_quitar, p.franja_de_ronda + 1);
        let recortada: Vec<bool> = (0..CELDAS).map(|i| semilla[i] && !zona[i]).collect();
        if cuenta(&recortada) == cuenta(&semilla) {
            return Err(ErrorMuralla::NoSePuedeCerrar);
        }
        semilla = inundar(centro.iter().copied(), |i| recortada[i]);
        if cuenta(&semilla) == 0 {
            return Err(ErrorMuralla::NoSePuedeCerrar);
        }
    }
    let (mut region, mut muro) = resuelto.ok_or(ErrorMuralla::NoSePuedeCerrar)?;

    if se_llega_desde_fuera(&muro, &centro) {
        return Err(ErrorMuralla::NoSePuedeCerrar);
    }

    let en_red: Vec<bool> = base.suelo.red.iter().map(|&r| r != 0).collect();
    let por_celda = (0..CELDAS)
        .filter(|&i| muro[i])
        .map(|i| CeldaMuro { celda: celda_de(i), clase: if en_red[i] { ClaseCelda::Puerta } else { ClaseCelda::Muro } });
    let mut celdas = ordenar_anillo(por_celda.collect());
    colapsar_puertas(&mut celdas, &region, &muro, &en_red);
    reabrir_cortes(&mut celdas, &en_red, base);
    let piezas_hasta = piezas.iter().map(|q| q.id).max().unwrap_or(0);
    let mut ocupado = vacio();
    por_pieza.iter().flatten().for_each(|&i| ocupado[i] = true);
    let valida = |celdas: &[CeldaMuro], cortados: &[usize], region: &[bool], muro: &[bool]| {
        let pisa = muro.iter().zip(&ocupado).any(|(&m, &o)| m && o);
        !pisa && !se_llega_desde_fuera(muro, &centro) && sigue_conectada(base, celdas, &red_de_puertas(base, celdas, cortados, region, muro), piezas_hasta)
    };
    let estrechadas = estrechar_puertas(&mut celdas, &region, &muro, &en_red, p.ancho_maximo_puerta);
    if !estrechadas.is_empty() && !valida(&celdas, &estrechadas, &region, &muro) {
        return Err(ErrorMuralla::NoSePuedeCerrar);
    }
    let mut cortados = limitar_puertas(&mut celdas, &base.suelo.red, &region, &muro, p.puertas_maximas, estrechadas, |c, k| valida(c, k, &region, &muro)).ok_or(ErrorMuralla::NoSePuedeCerrar)?;
    let encerradas: Vec<&Vec<usize>> = por_pieza.iter().filter(|cs| cs.iter().all(|&i| region[i])).collect();
    let valida_al_enderezar = |c: &[CeldaMuro], k: &[usize], r: &[bool], m: &[bool]| valida(c, k, r, m) && encerradas.iter().all(|cs| cs.iter().all(|&i| r[i]));
    enderezar_puertas(&mut celdas, &mut region, &mut muro, &mut cortados, &en_red, p.desplazamiento_maximo_puerta, valida_al_enderezar);
    let red_de_puertas = red_de_puertas(base, &celdas, &cortados, &region, &muro);
    let interior = Interior(region);
    marcar_torres(&mut celdas, &interior, p, nivel);

    let (mut dentro, mut fuera, mut afueras_dentro) = (Vec::new(), Vec::new(), Vec::new());
    for (k, q) in piezas.iter().enumerate() {
        let encerrada = por_pieza[k].iter().all(|&i| interior.0[i]);
        match (afueras(k), encerrada) {
            (false, true) => dentro.push(q.id),
            (false, false) => fuera.push(q.id),
            (true, true) => afueras_dentro.push(q.id),
            (true, false) => {}
        }
    }
    let tras_pieza = piezas_hasta;
    Ok(Trazo { area_encerrada: interior.area(), celdas, red_de_puertas, tras_pieza, dentro, fuera, afueras_dentro })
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
    (0..CELDAS).filter(|&i| conserva[i]).map(|i| CeldaDeRed { celda: celda_de(i), camino: red[i] == CAMINO }).collect()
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

fn enderezar_puertas(celdas: &mut Vec<CeldaMuro>, region: &mut Vec<bool>, muro: &mut Vec<bool>, cortados: &mut Vec<usize>, en_red: &[bool], desplazamiento_maximo: usize, valida: impl Fn(&[CeldaMuro], &[usize], &[bool], &[bool]) -> bool) {
    let mut puertas = vacio();
    celdas.iter().filter(|c| c.clase == ClaseCelda::Puerta).filter_map(|c| idx(c.celda)).for_each(|i| puertas[i] = true);
    let grupos: Vec<Vec<Celda>> = aberturas(celdas).iter().map(|g| g.iter().map(|&k| celdas[k].celda).collect()).collect();
    let mut rectas: Vec<(Vec<Celda>, Eje)> = Vec::new();
    let intentos: Vec<i32> = std::iter::once(0).chain((1..=desplazamiento_maximo as i32).flat_map(|d| [d, -d])).collect();
    for grupo in grupos {
        let ejes = ejes_de_la_puerta(&grupo, region, en_red);
        if let Some(&eje) = ejes.iter().find(|&&(a, d)| es_recta(&grupo, a, d, region, &puertas)) {
            rectas.push((grupo, eje));
            continue;
        }
        'intentos: for &k in &intentos {
            for &eje in &ejes {
                let Some((corrida, base)) = puerta_corrida(&grupo, eje, k, region, en_red) else { continue };
                let mut nuevas_puertas = puertas.clone();
                grupo.iter().filter_map(|&c| idx(c)).for_each(|i| nuevas_puertas[i] = false);
                corrida.iter().filter_map(|&c| idx(c)).for_each(|i| nuevas_puertas[i] = true);
                let Some((nueva, nuevo_muro)) = region_enderezada(&base, &corrida, eje, &nuevas_puertas, &rectas) else { continue };
                let nuevas = ordenar_anillo((0..CELDAS).filter(|&i| nuevo_muro[i]).map(|i| CeldaMuro { celda: celda_de(i), clase: if nuevas_puertas[i] { ClaseCelda::Puerta } else { ClaseCelda::Muro } }).collect());
                let siguen: Vec<usize> = (0..CELDAS).filter(|&i| nuevo_muro[i] && en_red[i] && !nuevas_puertas[i]).collect();
                if valida(&nuevas, &siguen, &nueva, &nuevo_muro) {
                    (*celdas, *region, *muro, *cortados, puertas) = (nuevas, nueva, nuevo_muro, siguen, nuevas_puertas);
                    rectas.push((corrida, eje));
                    break 'intentos;
                }
            }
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
    let cu = ciudad.centro()?.rect;
    let mut anillo = vacio();
    celdas.iter().filter_map(|c| idx(c.celda)).for_each(|i| anillo[i] = true);
    let inicio = idx(Celda::new(cu.col, cu.row))?;
    (!anillo[inicio]).then(|| Interior(inundar([inicio], |i| !anillo[i])))
}

pub fn contiene_a(nuevo: &[CeldaMuro], anterior: &[CeldaMuro]) -> bool {
    let mut muro = vacio();
    nuevo.iter().filter_map(|c| idx(c.celda)).for_each(|i| muro[i] = true);
    let objetivo: Vec<usize> = anterior.iter().filter_map(|c| idx(c.celda)).collect();
    !objetivo.iter().any(|&i| muro[i]) && !se_llega_desde_fuera(&muro, &objetivo)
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

    fn escena_con_calle() -> (Vec<CeldaMuro>, Vec<bool>, Vec<bool>, Vec<bool>) {
        let region = region_de(-8..=8, -5..=3, |c, r| c >= 0 && r == -5);
        let muro = anillo(&region).unwrap();
        let celdas = ordenar_anillo((0..CELDAS).filter(|&i| muro[i]).map(|i| CeldaMuro { celda: celda_de(i), clase: if celda_de(i) == Celda::new(0, -5) { ClaseCelda::Puerta } else { ClaseCelda::Muro } }).collect());
        let calle = puertas_en(&(-9..=0).map(|row| Celda::new(0, row)).collect::<Vec<_>>());
        (celdas, region, muro, calle)
    }

    fn puertas_del(celdas: &[CeldaMuro]) -> Vec<Celda> {
        celdas.iter().filter(|c| c.clase == ClaseCelda::Puerta).map(|c| c.celda).collect()
    }

    #[test]
    fn una_puerta_que_no_se_endereza_en_su_sitio_se_corre_por_su_calle() {
        let (mut celdas, mut region, mut muro, calle) = escena_con_calle();
        let edificio = idx(Celda::new(-2, -5)).unwrap();
        let sin_pisar = |_: &[CeldaMuro], _: &[usize], _: &[bool], muro: &[bool]| !muro[edificio];
        enderezar_puertas(&mut celdas, &mut region, &mut muro, &mut Vec::new(), &calle, 0, sin_pisar);
        assert_eq!(puertas_del(&celdas), [Celda::new(0, -5)], "sin poder correrla se queda como estaba");
        enderezar_puertas(&mut celdas, &mut region, &mut muro, &mut Vec::new(), &calle, 3, sin_pisar);
        let puerta = puertas_del(&celdas);
        assert_eq!(puerta, [Celda::new(0, -6)], "la misma calle, una celda más afuera");
        assert!(es_recta(&puerta, HORIZONTAL.0, HORIZONTAL.1, &region, &puertas_en(&puerta)));
        assert!(!muro[edificio] && region[edificio]);
    }

    #[test]
    fn una_puerta_que_no_cabe_ni_corrida_se_queda_como_estaba() {
        let (mut celdas, mut region, mut muro, calle) = escena_con_calle();
        let (celdas_antes, region_antes, muro_antes) = (celdas.clone(), region.clone(), muro.clone());
        let edificio: Vec<usize> = (-9..=-1).map(|row| idx(Celda::new(-2, row)).unwrap()).collect();
        enderezar_puertas(&mut celdas, &mut region, &mut muro, &mut Vec::new(), &calle, 3, |_, _, _, muro| edificio.iter().all(|&i| !muro[i]));
        assert_eq!((celdas, region, muro), (celdas_antes, region_antes, muro_antes));
    }

    #[test]
    fn el_tramo_recto_que_cruza_una_calle_vecina_la_corta() {
        let (mut celdas, mut region, mut muro, mut calle) = escena_con_calle();
        (-5..=0).for_each(|row| calle[idx(Celda::new(-2, row)).unwrap()] = true);
        let mut cortados = Vec::new();
        enderezar_puertas(&mut celdas, &mut region, &mut muro, &mut cortados, &calle, 0, |_, _, _, _| true);
        let puerta = puertas_del(&celdas);
        assert_eq!(puerta, [Celda::new(0, -5)]);
        assert!(es_recta(&puerta, HORIZONTAL.0, HORIZONTAL.1, &region, &puertas_en(&puerta)));
        assert_eq!(cortados, [idx(Celda::new(-2, -5)).unwrap()]);
        assert!(muro[cortados[0]] && celdas.iter().any(|c| c.celda == Celda::new(-2, -5) && c.clase == ClaseCelda::Muro));
    }

    #[test]
    fn un_enderezado_cuyo_corte_partiria_la_red_no_se_hace() {
        let (mut celdas, mut region, mut muro, mut calle) = escena_con_calle();
        (-9..=0).for_each(|row| calle[idx(Celda::new(-2, row)).unwrap()] = true);
        let (celdas_antes, region_antes, muro_antes) = (celdas.clone(), region.clone(), muro.clone());
        let mut cortados = Vec::new();
        enderezar_puertas(&mut celdas, &mut region, &mut muro, &mut cortados, &calle, 3, |_, cortes, _, _| cortes.is_empty());
        assert_eq!((celdas, region, muro), (celdas_antes, region_antes, muro_antes));
    }

    #[test]
    fn una_puerta_con_otra_a_dos_celdas_no_se_endereza() {
        let region = region_de(-8..=8, -5..=3, |_, _| false);
        let puerta = [Celda::new(0, -6)];
        let puertas = puertas_en(&[puerta[0], Celda::new(2, -6)]);
        assert!(region_enderezada(&region, &puerta, HORIZONTAL, &puertas, &[]).is_none());
    }
}

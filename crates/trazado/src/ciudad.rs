use crate::agua::{Agua, AguaDelSitio};
use crate::azar::{hash, sorteo};
use crate::geom::{es_borde_de_manzana, Celda, Lado, Rect};
use crate::relieve::{pena, Relieve};
use crate::tipos::*;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet, VecDeque};
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::Arc;

pub const MITAD: i32 = 96;
pub(crate) const LADO: i32 = 2 * MITAD + 1;
pub(crate) const CELDAS: usize = (LADO * LADO) as usize;

pub(crate) const CALLE: u8 = 1;
pub(crate) const CAMINO: u8 = 2;

#[derive(Default, Clone, Copy)]
pub(crate) struct Fx(u64);

impl Hasher for Fx {
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0.rotate_left(5) ^ b as u64).wrapping_mul(0x517cc1b727220a95);
        }
    }
    fn write_u32(&mut self, n: u32) {
        self.0 = (self.0.rotate_left(5) ^ n as u64).wrapping_mul(0x517cc1b727220a95);
    }
    fn write_usize(&mut self, n: usize) {
        self.write_u32(n as u32);
    }
    fn finish(&self) -> u64 {
        self.0
    }
}
pub(crate) type Conj = HashSet<usize, BuildHasherDefault<Fx>>;

pub(crate) fn idx(c: Celda) -> Option<usize> {
    if c.col.abs() > MITAD || c.row.abs() > MITAD {
        None
    } else {
        Some(((c.row + MITAD) * LADO + c.col + MITAD) as usize)
    }
}

pub fn celdas_de_la_ventana() -> impl Iterator<Item = Celda> {
    (0..CELDAS).map(celda_de)
}

pub(crate) fn celda_de(i: usize) -> Celda {
    Celda { col: i as i32 % LADO - MITAD, row: i as i32 / LADO - MITAD }
}

pub(crate) fn vecinos_i(i: usize) -> [Option<usize>; 4] {
    let (col, row) = (i as i32 % LADO, i as i32 / LADO);
    [
        (row > 0).then(|| i - LADO as usize),
        (col < LADO - 1).then(|| i + 1),
        (row < LADO - 1).then(|| i + LADO as usize),
        (col > 0).then(|| i - 1),
    ]
}

pub(crate) fn alrededor(c: Celda, n: i32) -> impl Iterator<Item = usize> {
    (-n..=n).flat_map(move |dr| (-n..=n).map(move |dc| Celda::new(c.col + dc, c.row + dr))).filter_map(idx)
}

pub(crate) fn en_ventana(r: &Rect, margen: i32) -> bool {
    r.col - margen >= -MITAD && r.row - margen >= -MITAD && r.fin_col() - 1 + margen <= MITAD && r.fin_row() - 1 + margen <= MITAD
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Suelo {
    pub ocup: Vec<bool>,
    pub reservado: Vec<bool>,
    pub red: Vec<u8>,
    pub red_celdas: Vec<u32>,
    relieve: Option<Arc<Relieve>>,
}

impl Suelo {
    fn nuevo() -> Self {
        Self { ocup: vec![false; CELDAS], reservado: vec![false; CELDAS], red: vec![0; CELDAS], red_celdas: Vec::new(), relieve: None }
    }
    pub fn libre_i(&self, i: usize) -> bool {
        !self.ocup[i] && self.red[i] == 0
    }
    pub fn libre(&self, c: Celda) -> bool {
        idx(c).is_some_and(|i| self.libre_i(i))
    }
    pub fn rect_libre(&self, r: &Rect) -> bool {
        en_ventana(r, 0) && r.celdas().filter_map(idx).all(|i| self.libre_i(i) && !self.reservado[i])
    }
    pub fn es_red(&self, c: Celda) -> bool {
        idx(c).is_some_and(|i| self.red[i] != 0)
    }
    pub fn tiene_frente(&self, r: &Rect) -> bool {
        r.fachadas().into_iter().any(|c| self.es_red(c))
    }
    fn vecina_red_i(&self, i: usize) -> bool {
        vecinos_i(i).into_iter().flatten().any(|n| self.red[n] != 0)
    }
    fn poner(&mut self, i: usize, clase: u8) {
        self.red[i] = clase;
        self.red_celdas.push(i as u32);
    }

    pub fn corredor(&self, r: &Rect, cap: u16) -> Option<Vec<Celda>> {
        self.corredor_desde(r, r.fachadas(), cap)
    }

    fn corredor_en_cuesta(&self, r: &Rect, salidas: &[Celda], cap: u16, relieve: &Relieve) -> Option<Vec<Celda>> {
        let mut coste = vec![u32::MAX; CELDAS];
        let mut desde: Vec<Option<usize>> = vec![None; CELDAS];
        let mut pasos = vec![0u16; CELDAS];
        let mut hecha = vec![false; CELDAS];
        let mut cola = BinaryHeap::new();
        let mut turno = 0u32;
        for i in salidas.iter().filter_map(|&c| idx(c)).filter(|&i| self.libre_i(i)) {
            if coste[i] == u32::MAX {
                (coste[i], pasos[i]) = (10, 1);
                cola.push(Reverse((10, turno, i)));
                turno += 1;
            }
        }
        while let Some(Reverse((c, _, i))) = cola.pop() {
            if hecha[i] || c > coste[i] {
                continue;
            }
            hecha[i] = true;
            if self.vecina_red_i(i) {
                return Some(std::iter::successors(Some(i), |&k| desde[k]).map(celda_de).collect());
            }
            if pasos[i] >= cap {
                continue;
            }
            for v in vecinos_i(i).into_iter().flatten().filter(|&v| !hecha[v] && self.libre_i(v) && !r.contiene(celda_de(v))) {
                let d = c + 10 + pena(relieve.cuesta(i, v)).unsigned_abs();
                if d < coste[v] {
                    (coste[v], desde[v], pasos[v]) = (d, Some(i), pasos[i] + 1);
                    cola.push(Reverse((d, turno, v)));
                    turno += 1;
                }
            }
        }
        None
    }

    fn corredor_desde(&self, r: &Rect, salidas: Vec<Celda>, cap: u16) -> Option<Vec<Celda>> {
        if let Some(c) = self.relieve.as_ref().and_then(|t| self.corredor_en_cuesta(r, &salidas, cap, t)) {
            return Some(c);
        }
        let mut prev = vec![-2i32; CELDAS];
        let mut dist = vec![0u16; CELDAS];
        let mut cola: Vec<usize> = Vec::new();
        for c in salidas {
            if let Some(i) = idx(c) {
                if self.libre_i(i) && prev[i] == -2 {
                    prev[i] = -1;
                    dist[i] = 1;
                    cola.push(i);
                }
            }
        }
        let mut cabeza = 0;
        while cabeza < cola.len() {
            let i = cola[cabeza];
            cabeza += 1;
            if self.vecina_red_i(i) {
                let mut camino = Vec::new();
                let mut k = i as i32;
                while k >= 0 {
                    camino.push(celda_de(k as usize));
                    k = prev[k as usize];
                }
                return Some(camino);
            }
            if dist[i] < cap {
                for n in vecinos_i(i).into_iter().flatten() {
                    if prev[n] == -2 && self.libre_i(n) && !r.contiene(celda_de(n)) {
                        prev[n] = i as i32;
                        dist[n] = dist[i] + 1;
                        cola.push(n);
                    }
                }
            }
        }
        None
    }

    pub fn campo(&self, cap: u16) -> Vec<u16> {
        let mut dist = vec![0u16; CELDAS];
        let mut cola: VecDeque<usize> = VecDeque::new();
        for &r in &self.red_celdas {
            for n in vecinos_i(r as usize).into_iter().flatten() {
                if dist[n] == 0 && self.libre_i(n) {
                    dist[n] = 1;
                    cola.push_back(n);
                }
            }
        }
        while let Some(i) = cola.pop_front() {
            if dist[i] < cap {
                for n in vecinos_i(i).into_iter().flatten() {
                    if dist[n] == 0 && self.libre_i(n) {
                        dist[n] = dist[i] + 1;
                        cola.push_back(n);
                    }
                }
            }
        }
        dist
    }
}

struct Siembra {
    tras: u32,
    celdas: Vec<(Celda, u8)>,
    ronda: Vec<Celda>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ciudad {
    semilla: u64,
    params: Parametros,
    piezas: Vec<Pieza>,
    recintos: Vec<Recinto>,
    agua: Option<Arc<Agua>>,
    relieve: Option<Arc<Relieve>>,
    pub(crate) suelo: Suelo,
    max_fila: i32,
    desfase: i32,
}

impl Ciudad {
    pub fn vacia(semilla: u64, params: Parametros) -> Self {
        let rango = (params.largo_fila_max - params.largo_fila_min + 1) as u64;
        let max_fila = params.largo_fila_min + sorteo(semilla, "largo-fila", &[], rango) as i32;
        let desfase = sorteo(semilla, "desfase-manzana", &[], max_fila as u64) as i32;
        Self { semilla, params, piezas: Vec::new(), recintos: Vec::new(), agua: None, relieve: None, suelo: Suelo::nuevo(), max_fila, desfase }
    }

    pub fn desde_partes(
        semilla: u64,
        params: Parametros,
        layout_version: u32,
        piezas: Vec<Pieza>,
        recintos: Vec<Recinto>,
        agua: Option<AguaDelSitio>,
    ) -> Result<Self, ErrorTrazado> {
        if layout_version != LAYOUT_VERSION {
            return Err(ErrorTrazado::VersionDeGeometria(layout_version));
        }
        let mut c = Self::vacia(semilla, params);
        c.recintos = recintos;
        for (k, p) in piezas.iter().enumerate() {
            if piezas[..k].iter().any(|q| q.id == p.id) {
                return Err(ErrorTrazado::IdRepetido(p.id));
            }
            if !en_ventana(&p.rect, 1) {
                return Err(ErrorTrazado::FueraDeVentana);
            }
            if let Some(o) = piezas[..k].iter().find(|q| q.rect.solapa(&p.rect)) {
                return Err(ErrorTrazado::Ocupada(Celda::new(o.rect.col.max(p.rect.col), o.rect.row.max(p.rect.row))));
            }
        }
        c.piezas = piezas;
        match agua {
            Some(a) => c.poner_agua(a),
            None => c.reconstruir(),
        }
        Ok(c)
    }

    pub fn semilla(&self) -> u64 {
        self.semilla
    }
    pub fn params(&self) -> &Parametros {
        &self.params
    }
    pub fn piezas(&self) -> &[Pieza] {
        &self.piezas
    }
    pub fn pieza(&self, id: u32) -> Option<&Pieza> {
        self.piezas.iter().find(|p| p.id == id)
    }
    pub fn recintos(&self) -> &[Recinto] {
        &self.recintos
    }
    pub fn agua(&self) -> Option<&Agua> {
        self.agua.as_deref()
    }
    pub fn relieve(&self) -> Option<&Relieve> {
        self.relieve.as_deref()
    }
    pub fn poner_relieve(&mut self, r: Relieve) {
        self.relieve = Some(Arc::new(r));
        self.reconstruir();
    }
    pub(crate) fn poner_agua(&mut self, sitio: AguaDelSitio) {
        let mut agua = Agua::nueva(sitio);
        self.agua = Some(Arc::new(agua.clone()));
        if let Some(t) = self.calle_mayor().tramos.iter().find(|t| t.hacia == agua.lado.hacia()) {
            agua.prever_puente(t, self.params.largo_maximo_de_puente);
        }
        self.agua = Some(Arc::new(agua));
        self.reconstruir();
    }
    pub fn abrir_puente(&mut self) {
        if let Some(a) = &mut self.agua {
            Arc::make_mut(a).abrir_puente();
            self.reconstruir();
        }
    }
    pub fn radio(&self, edificios_completados: u32, nivel: u8) -> i32 {
        let seco = radio_ciudad(&self.params, edificios_completados, nivel);
        self.agua().map_or(seco, |a| a.radio_con_la_misma_tierra(seco))
    }
    pub fn perfil_por_tradicion(&self) -> Perfil {
        Perfil::por_tradicion(self.semilla)
    }
    pub fn set_recintos(&mut self, recintos: Vec<Recinto>) {
        self.recintos = recintos;
        self.reconstruir();
    }
    pub fn es_calle(&self, c: Celda) -> bool {
        idx(c).is_some_and(|i| self.suelo.red[i] == CALLE)
    }
    pub fn es_camino(&self, c: Celda) -> bool {
        idx(c).is_some_and(|i| self.suelo.red[i] == CAMINO)
    }
    pub fn esta_ocupada(&self, c: Celda) -> bool {
        idx(c).is_none_or(|i| !self.suelo.libre_i(i))
    }
    pub fn calles(&self) -> Vec<Celda> {
        self.celdas_de_red(CALLE)
    }
    pub fn caminos(&self) -> Vec<Celda> {
        self.celdas_de_red(CAMINO)
    }
    fn celdas_de_red(&self, clase: u8) -> Vec<Celda> {
        self.suelo.red.iter().enumerate().filter(|(_, &c)| c == clase).map(|(i, _)| celda_de(i)).collect()
    }

    pub fn colocar(&mut self, pedido: &Pedido, sitio: Colocacion) -> Result<(), ErrorTrazado> {
        if self.piezas.iter().any(|p| p.id == pedido.id) {
            return Err(ErrorTrazado::IdRepetido(pedido.id));
        }
        if !en_ventana(&sitio.rect, 1) {
            return Err(ErrorTrazado::FueraDeVentana);
        }
        if let Some(c) = sitio.rect.celdas().find(|&c| !self.suelo.libre(c)) {
            return Err(ErrorTrazado::Ocupada(c));
        }
        self.piezas.push(Pieza {
            id: pedido.id,
            tipo: pedido.tipo,
            categoria: pedido.categoria,
            rol: pedido.rol,
            rect: sitio.rect,
            rotado: sitio.rotado,
            frente: sitio.rect.lados_largos()[0],
        });
        for c in sitio.rect.celdas() {
            self.suelo.ocup[idx(c).unwrap()] = true;
        }
        if pedido.rol == Rol::Centro {
            self.reconstruir();
        } else if self.centro().is_some() {
            self.procesar(sitio.rect, pedido.categoria == Categoria::Afueras, pedido.rol.es_ancla());
        }
        let k = self.piezas.len() - 1;
        self.piezas[k].frente = self.mejor_frente(&self.piezas[k]);
        Ok(())
    }

    pub(crate) fn centro(&self) -> Option<&Pieza> {
        self.piezas.iter().find(|p| p.rol == Rol::Centro)
    }

    pub(crate) fn mover(&mut self, id: u32, sitio: Colocacion) {
        if let Some(p) = self.piezas.iter_mut().find(|p| p.id == id) {
            p.rect = sitio.rect;
            p.rotado = sitio.rotado;
        }
        self.reconstruir();
    }

    pub fn quitar(&mut self, id: u32) -> bool {
        let Some(k) = self.piezas.iter().position(|p| p.id == id) else { return false };
        self.piezas.remove(k);
        self.reconstruir();
        true
    }

    fn calle_al(&self, r: &Rect, lado: Lado) -> usize {
        r.junto_a(lado).filter(|&c| self.suelo.es_red(c)).count()
    }

    fn mejor_frente(&self, p: &Pieza) -> Lado {
        if p.rol == Rol::Centro && self.es_ciudad() {
            return self.lado_civico();
        }
        let por_calle = |l: &Lado| (self.calle_al(&p.rect, *l), hash(self.semilla, "frente", &[p.id as i64, *l as i64]));
        p.rect.lados_largos().iter().copied().max_by_key(por_calle).expect("todo edificio tiene lados")
    }

    fn orientar(&mut self) {
        let sin_calle = |p: &Pieza| p.rol == Rol::Centro || !p.rect.lados_largos().contains(&p.frente) || self.calle_al(&p.rect, p.frente) == 0;
        let nuevos: Vec<(usize, Lado)> = self.piezas.iter().enumerate().filter(|(_, p)| sin_calle(p)).map(|(k, p)| (k, self.mejor_frente(p))).collect();
        nuevos.into_iter().for_each(|(k, frente)| self.piezas[k].frente = frente);
    }

    pub(crate) fn sin_pieza(&self, id: u32) -> Ciudad {
        let mut c = self.clone();
        c.piezas.retain(|p| p.id != id);
        if let Some(p) = self.pieza(id) {
            for i in p.rect.celdas().filter_map(idx) {
                c.suelo.ocup[i] = false;
            }
        }
        c
    }

    fn reconstruir(&mut self) {
        self.suelo = Suelo::nuevo();
        self.suelo.relieve = self.relieve.clone();
        if let Some(a) = &self.agua {
            for i in 0..CELDAS {
                self.suelo.ocup[i] = a.moja(i);
                self.suelo.reservado[i] = a.celdas()[i] || a.ribera[i] || a.playa[i];
            }
        }
        for i in self.suelo_reservado_de_murallas() {
            self.suelo.reservado[i] = true;
        }
        for r in &self.recintos {
            for c in &r.muros {
                if let Some(i) = idx(*c) {
                    self.suelo.ocup[i] = true;
                }
            }
        }
        for p in &self.piezas {
            for c in p.rect.celdas() {
                if let Some(i) = idx(c) {
                    self.suelo.ocup[i] = true;
                }
            }
        }
        let Some(cu) = self.centro().map(|p| p.rect) else { return };
        self.anadir_conectadas(cu.anillo(self.params.ancho_calle), CALLE);
        if self.es_ciudad() {
            self.anadir_conectadas(self.plaza_mayor().map_or(Vec::new(), |r| r.celdas().collect()), CALLE);
            self.anadir_conectadas(self.calle_mayor().celdas, CAMINO);
        }
        let pendientes: Vec<(u32, Rect, bool, bool)> = self
            .piezas
            .iter()
            .filter(|p| p.rol != Rol::Centro)
            .map(|p| (p.id, p.rect, p.categoria == Categoria::Afueras, p.rol.es_ancla()))
            .collect();
        let mut siembras: Vec<Siembra> = self
            .recintos
            .iter()
            .map(|r| Siembra { tras: r.tras_pieza, celdas: r.red_de_puertas.iter().map(|c| (c.celda, if c.camino { CAMINO } else { CALLE })).collect(), ronda: self.calle_de_ronda(r) })
            .collect();
        for (id, rect, afueras, ancla) in pendientes {
            self.sembrar_antes_de(&mut siembras, id);
            self.procesar(rect, afueras, ancla);
        }
        self.sembrar_antes_de(&mut siembras, u32::MAX);
        self.orientar();
    }

    fn calle_de_ronda(&self, r: &Recinto) -> Vec<Celda> {
        let Some(dentro) = self.interior_de(r) else { return Vec::new() };
        r.muros.iter().chain(&r.puertas).flat_map(|&m| alrededor(m, 1)).filter(|&i| dentro[i]).map(celda_de).collect()
    }

    fn suelo_reservado_de_murallas(&self) -> Vec<usize> {
        let (largo, medio) = (self.params.explanada_de_puerta, self.params.explanada_de_puerta / 2);
        let mut celdas = Vec::new();
        for r in &self.recintos {
            let Some(dentro) = self.interior_de(r) else { continue };
            celdas.extend(r.muros.iter().chain(&r.puertas).flat_map(|&m| alrededor(m, 1)));
            let fuera = |c: Celda| idx(c).filter(|&i| !dentro[i] && !r.muros.contains(&c) && !r.puertas.contains(&c));
            for p in &r.puertas {
                for (dc, dr) in Lado::TODOS.map(Lado::hacia).into_iter().filter(|(dc, dr)| fuera(Celda::new(p.col + dc, p.row + dr)).is_some()) {
                    let banda = (1..=largo).flat_map(|k| (-medio..=medio).map(move |l| Celda::new(p.col + dc * k + dr * l, p.row + dr * k + dc * l)));
                    celdas.extend(banda.filter_map(fuera));
                }
            }
        }
        celdas
    }

    fn sembrar_antes_de(&mut self, siembras: &mut [Siembra], id: u32) {
        for siembra in siembras.iter_mut().filter(|s| id > s.tras) {
            siembra.tras = u32::MAX;
            let mut celdas = std::mem::take(&mut siembra.celdas);
            let puertas: Vec<Celda> = self.recintos.iter().flat_map(|r| r.puertas.iter().copied()).collect();
            for &(p, clase) in celdas.clone().iter().filter(|(c, _)| puertas.contains(c)) {
                if let Some(corredor) = self.suelo.corredor(&Rect::new(p.col, p.row, 1, 1), u16::MAX) {
                    celdas.extend(corredor.into_iter().map(|c| (c, clase)));
                }
            }
            self.anadir_conectadas_de(celdas.clone());
            while let Some(&(c, clase)) = celdas.iter().find(|(c, _)| self.suelo.libre(*c)) {
                match self.suelo.corredor(&Rect::new(c.col, c.row, 1, 1), u16::MAX) {
                    Some(corredor) => self.anadir_conectadas_de(corredor.into_iter().map(|x| (x, clase)).chain(celdas.iter().copied()).collect()),
                    None => celdas.retain(|&(x, _)| x != c),
                }
            }
            self.anadir_conectadas(std::mem::take(&mut siembra.ronda), CALLE);
        }
    }

    fn procesar(&mut self, rect: Rect, afueras: bool, ancla: bool) {
        let p = self.params;
        let destino = if afueras { CAMINO } else { CALLE };
        if !self.suelo.tiene_frente(&rect) {
            if let Some(camino) = self.suelo.corredor(&rect, u16::MAX).or_else(|| self.suelo.corredor_desde(&rect, rect.adyacentes(), u16::MAX)) {
                for c in camino {
                    if let Some(i) = idx(c) {
                        self.suelo.poner(i, destino);
                    }
                }
            }
        }
        if ancla {
            self.anadir_conectadas(rect.anillo(p.ancho_calle), CALLE);
        }
        if afueras {
            return;
        }
        let (paso_col, paso_fila) = (self.max_fila + p.ancho_calle, p.fondo_manzana + p.ancho_calle);
        let mut franja = Vec::new();
        for g in 0..p.ancho_calle {
            let (izq, der, arr, aba) = (rect.col - 1 - g, rect.fin_col() + g, rect.row - 1 - g, rect.fin_row() + g);
            if es_borde_de_manzana(izq, paso_col, self.desfase) {
                franja.extend((rect.row..rect.fin_row()).map(|row| Celda::new(izq, row)));
            }
            if es_borde_de_manzana(der, paso_col, self.desfase) {
                franja.extend((rect.row..rect.fin_row()).map(|row| Celda::new(der, row)));
            }
            if es_borde_de_manzana(arr, paso_fila, self.desfase) {
                franja.extend((rect.col..rect.fin_col()).map(|col| Celda::new(col, arr)));
            }
            if es_borde_de_manzana(aba, paso_fila, self.desfase) {
                franja.extend((rect.col..rect.fin_col()).map(|col| Celda::new(col, aba)));
            }
        }
        self.anadir_conectadas(franja, CALLE);
    }

    fn anadir_conectadas(&mut self, candidatas: Vec<Celda>, clase: u8) {
        self.anadir_conectadas_de(candidatas.into_iter().map(|c| (c, clase)).collect());
    }

    fn anadir_conectadas_de(&mut self, candidatas: Vec<(Celda, u8)>) {
        let mut libres: std::collections::HashMap<usize, u8, BuildHasherDefault<Fx>> = Default::default();
        let mut orden = Vec::new();
        for (c, clase) in candidatas {
            if let Some(i) = idx(c) {
                if self.suelo.libre_i(i) && !libres.contains_key(&i) {
                    libres.insert(i, clase);
                    orden.push(i);
                }
            }
        }
        let vacia = self.suelo.red_celdas.is_empty();
        let mut vistas = Conj::default();
        let mut pila: Vec<usize> = Vec::new();
        for &i in &orden {
            if (vacia || self.suelo.vecina_red_i(i)) && vistas.insert(i) {
                pila.push(i);
            }
        }
        let mut aceptadas = Vec::new();
        while let Some(i) = pila.pop() {
            aceptadas.push(i);
            for n in vecinos_i(i).into_iter().flatten() {
                if libres.contains_key(&n) && vistas.insert(n) {
                    pila.push(n);
                }
            }
        }
        for i in aceptadas {
            self.suelo.poner(i, libres[&i]);
        }
    }

    pub(crate) fn interior_de_recinto(&self) -> Option<Vec<bool>> {
        self.interior_de(self.recintos.iter().rev().find(|r| r.completo)?)
    }

    fn interior_de(&self, r: &Recinto) -> Option<Vec<bool>> {
        self.encerrado_por(r.muros.iter().chain(&r.puertas).copied())
    }

    pub(crate) fn encerrado_por(&self, anillo: impl Iterator<Item = Celda>) -> Option<Vec<bool>> {
        let cu = self.centro()?.rect;
        let mut cierra: Vec<bool> = (0..CELDAS).map(|i| self.agua().is_some_and(|a| a.moja(i))).collect();
        anillo.filter_map(idx).for_each(|i| cierra[i] = true);
        let inicio = idx(Celda::new(cu.col, cu.row)).filter(|&i| !cierra[i])?;
        let dentro = inundar([inicio], |i| !cierra[i]);
        match self.agua() {
            Some(a) if borde().any(|i| dentro[i]) => Some(inundar([inicio], |i| !cierra[i] && !a.celdas()[i])),
            _ => Some(dentro),
        }
    }
}

pub(crate) fn borde() -> impl Iterator<Item = usize> {
    let l = LADO as usize;
    (0..CELDAS).filter(move |&i| i < l || i >= CELDAS - l || i % l == 0 || i % l == l - 1)
}

pub(crate) fn inundar(semillas: impl IntoIterator<Item = usize>, pasa: impl Fn(usize) -> bool) -> Vec<bool> {
    let mut vistas = vec![false; CELDAS];
    let mut pila = Vec::new();
    for s in semillas {
        if pasa(s) && !vistas[s] {
            vistas[s] = true;
            pila.push(s);
        }
    }
    while let Some(i) = pila.pop() {
        for n in vecinos_i(i).into_iter().flatten() {
            if !vistas[n] && pasa(n) {
                vistas[n] = true;
                pila.push(n);
            }
        }
    }
    vistas
}

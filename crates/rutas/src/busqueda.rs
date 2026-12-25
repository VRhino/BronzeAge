use super::*;

pub(super) fn tramo_en_disco(a: Punto, b: Punto, c: Punto, r: Mil) -> bool {
    if c.x + r < a.x.min(b.x) || c.x - r > a.x.max(b.x) || c.y + r < a.y.min(b.y) || c.y - r > a.y.max(b.y) {
        return false;
    }
    let lim = (r - HOLGURA_ESTORBO).max(0) as i128;
    let (dx, dy) = ((b.x - a.x) as i128, (b.y - a.y) as i128);
    let l2 = dx * dx + dy * dy;
    let t = if l2 == 0 { 0 } else { ((c.x - a.x) as i128 * dx + (c.y - a.y) as i128 * dy).clamp(0, l2) };
    let (qx, qy) = if l2 == 0 { (a.x as i128, a.y as i128) } else { (a.x as i128 + dx * t / l2, a.y as i128 + dy * t / l2) };
    let (ex, ey) = (qx - c.x as i128, qy - c.y as i128);
    ex * ex + ey * ey < lim * lim
}

pub struct Escritorio {
    g: Vec<i64>,
    padre: Vec<u32>,
    padre_arista: Vec<u32>,
    visto: Vec<u32>,
    bloqueado: Vec<u32>,
    cerca: Vec<u32>,
    disco: Vec<u32>,
    marca: u32,
    cola: BinaryHeap<Reverse<(i64, i64, u32, bool)>>,
}

impl Escritorio {
    pub fn nuevo(nodos: usize) -> Self {
        Self {
            g: vec![0; nodos],
            padre: vec![SIN_PADRE; nodos],
            padre_arista: vec![0; nodos],
            visto: vec![0; nodos],
            bloqueado: vec![0; nodos],
            cerca: vec![0; nodos],
            disco: vec![0; nodos],
            marca: 0,
            cola: BinaryHeap::new(),
        }
    }

    fn marcar(&mut self, nodos: usize) -> u32 {
        if self.g.len() < nodos {
            self.g.resize(nodos, 0);
            for v in [&mut self.padre, &mut self.padre_arista, &mut self.visto, &mut self.bloqueado, &mut self.cerca, &mut self.disco] {
                v.resize(nodos, 0);
            }
        }
        self.marca = self.marca.wrapping_add(1);
        if self.marca == 0 {
            self.visto.fill(0);
            self.bloqueado.fill(0);
            self.cerca.fill(0);
            self.marca = 1;
        }
        self.marca
    }
}

impl Rutas {
    pub fn ruta(&self, origen: Punto, destino: Punto, opciones: &Opciones) -> Option<Camino> {
        self.ruta_con(&mut Escritorio::nuevo(self.nodos()), origen, destino, opciones)
    }

    pub fn rutas_en_paralelo(&self, peticiones: &[Peticion]) -> Vec<Option<Camino>> {
        peticiones
            .par_iter()
            .map_init(|| Escritorio::nuevo(self.nodos()), |e, p| self.ruta_con(e, p.origen, p.destino, &p.opciones))
            .collect()
    }

    pub(super) fn coste_recto(&self, a: Punto, b: Punto) -> i64 {
        self.transitable.as_ref().and_then(|t| t.coste_recto(a, b, self.espaciado)).unwrap_or_else(|| self.coste_llano(a, b))
    }

    fn coste_llano(&self, a: Punto, b: Punto) -> i64 {
        (a.dist(b) * 1000 + self.espaciado / 2) / self.espaciado
    }

    fn pos_de(&self, puentes: &[Puente], i: u32) -> Punto {
        self.pos.get(i as usize).copied().unwrap_or_else(|| {
            let k = i as usize - self.pos.len();
            puentes[k / 2].cabezas[k % 2].en
        })
    }

    fn primera_cabeza(&self) -> u32 {
        u32::try_from(self.pos.len()).expect("el grafo cabe en 32 bits")
    }

    fn pasos_de_puente(&self, puentes: &[Puente]) -> Vec<(u32, u32)> {
        let n = self.primera_cabeza();
        let mut pasos: Vec<(u32, u32)> = puentes
            .iter()
            .zip((n..).step_by(2))
            .flat_map(|(p, v)| {
                let orillas = p.cabezas.iter().zip([v, v + 1]).flat_map(|(c, v)| c.nodos.iter().map(move |&u| (v, u)));
                std::iter::once((v, v + 1)).chain(orillas)
            })
            .flat_map(|(a, b)| [(a, b), (b, a)])
            .collect();
        pasos.sort_unstable();
        pasos
    }

    pub(super) fn h(&self, desde: Punto, destino: Punto, factor: i64) -> i64 {
        ((desde.dist(destino) as i128 * self.ratio_min as i128 * factor as i128 / UNO as i128) >> DESPLAZ) as i64
    }

    pub fn ruta_con(&self, e: &mut Escritorio, origen: Punto, destino: Punto, opciones: &Opciones) -> Option<Camino> {
        let estorban = opciones.estorbos.as_deref().is_some_and(|x| x.factor > 1);
        self.buscar(e, origen, destino, opciones, estorban).or_else(|| if estorban { self.buscar(e, origen, destino, opciones, false) } else { None })
    }

    fn buscar(&self, e: &mut Escritorio, origen: Punto, destino: Punto, opciones: &Opciones, cerrado: bool) -> Option<Camino> {
        let puentes = &opciones.puentes[..];
        let cabezas = || puentes.iter().flat_map(|p| &p.cabezas).zip(self.primera_cabeza()..);
        if let Some(t) = &self.transitable {
            if !(t.en(origen) || cabezas().any(|(c, _)| c.origen)) || !(t.en(destino) || cabezas().any(|(c, _)| c.destino)) {
                return None;
            }
        }
        let recta = |costes: Vec<i64>, puntos: Vec<Punto>| Camino { puntos, costes, nodos: Vec::new(), espaciado: self.espaciado };
        if origen == destino {
            return Some(recta(Vec::new(), vec![origen]));
        }
        let factor = opciones.estorbos.as_deref().map_or(1, |x| x.factor);
        let fuera = |p: Punto, c: Punto, r: Mil| p.dist2(c) >= ((r - HOLGURA_ESTORBO).max(0) as i128).pow(2);
        let discos: Vec<(Punto, Mil)> = match opciones.estorbos.as_deref() {
            Some(x) if factor > 1 => x.discos.iter().copied().filter(|&(c, r)| fuera(origen, c, r) && fuera(destino, c, r)).collect(),
            _ => Vec::new(),
        };
        let cruza = |a: Punto, b: Punto| discos.iter().any(|&(c, r)| tramo_en_disco(a, b, c, r));
        let caro = |a: Punto, b: Punto, coste: i64| if !discos.is_empty() && cruza(a, b) { if cerrado { i64::MAX / 4 } else { coste * factor } } else { coste };
        let directo = origen.dist(destino) <= self.espaciado && self.transitable.as_ref().is_none_or(|t| t.libre(origen, destino)) && !cruza(origen, destino);
        if directo {
            return Some(recta(vec![self.coste_recto(origen, destino)], vec![origen, destino]));
        }

        let pasos = self.pasos_de_puente(puentes);
        let pos = |i: u32| self.pos_de(puentes, i);
        let marca = e.marcar(self.pos.len() + 2 * puentes.len());
        for id in &opciones.bloqueados {
            if let Some(&i) = self.indice_de.get(id) {
                e.bloqueado[i as usize] = marca;
            }
        }
        for (k, &(c, r)) in discos.iter().enumerate() {
            self.para_nodos_a(c, r + self.arista_max, |i| (e.cerca[i as usize], e.disco[i as usize]) = (marca, k as u32));
        }
        let cruza_arista = |e: &Escritorio, u: usize, v: usize| {
            [u, v].iter().filter(|&&n| e.cerca[n] == marca).any(|&n| {
                let (c, r) = discos[e.disco[n] as usize];
                tramo_en_disco(self.pos[u], self.pos[v], c, r)
            })
        };
        let esta_bloqueado = |i: u32| e.bloqueado[i as usize] == marca;
        let atraccion = opciones.atraccion.as_deref().filter(|a| !a.pesos.is_empty());
        let fh = atraccion.map_or(UNO, Atraccion::factor_minimo);
        let sin_cruzar = |a: Punto, b: Punto| !cerrado || !cruza(a, b);
        let mut salidas = self.enganches(origen, &esta_bloqueado);
        salidas.retain(|&(s, _)| sin_cruzar(origen, self.pos[s as usize]));
        let mut llegadas = self.enganches(destino, &esta_bloqueado);
        llegadas.retain(|&(s, _)| sin_cruzar(self.pos[s as usize], destino));
        salidas.extend(cabezas().filter(|(c, _)| c.origen).map(|(c, i)| (i, self.coste_llano(origen, c.en))));
        llegadas.extend(cabezas().filter(|(c, _)| c.destino).map(|(c, i)| (i, self.coste_llano(c.en, destino))));
        if salidas.is_empty() || llegadas.is_empty() {
            return None;
        }

        e.cola.clear();
        for &(s, c) in &salidas {
            let c = caro(origen, pos(s), c);
            let (s_, h) = (s as usize, self.h(pos(s), destino, fh));
            if e.visto[s_] != marca || c < e.g[s_] {
                (e.visto[s_], e.g[s_], e.padre[s_]) = (marca, c, SIN_PADRE);
                e.cola.push(Reverse((c + h, h, s, false)));
            }
        }

        let mut final_desde: Option<u32> = None;
        while let Some(Reverse((f, hu, u, meta))) = e.cola.pop() {
            if meta {
                final_desde = Some(u);
                break;
            }
            let gu = e.g[u as usize];
            if f > gu + hu {
                continue;
            }
            if let Some(&(_, c)) = llegadas.iter().find(|&&(n, _)| n == u) {
                e.cola.push(Reverse((gu + caro(pos(u), destino, c), 0, u, true)));
            }
            for &(_, v) in &pasos[pasos.partition_point(|&(a, _)| a < u)..pasos.partition_point(|&(a, _)| a <= u)] {
                let (g2, vi) = (gu + self.coste_llano(pos(u), pos(v)), v as usize);
                if !esta_bloqueado(v) && (e.visto[vi] != marca || g2 < e.g[vi]) {
                    (e.visto[vi], e.g[vi], e.padre[vi], e.padre_arista[vi]) = (marca, g2, u, POR_PUENTE);
                    let h = self.h(pos(v), destino, fh);
                    e.cola.push(Reverse((g2 + h, h, v, false)));
                }
            }
            if u as usize >= self.pos.len() {
                continue;
            }
            for k in self.inicio[u as usize] as usize..self.inicio[u as usize + 1] as usize {
                let v = self.destino[k];
                if esta_bloqueado(v) || (cerrado && cruza_arista(e, u as usize, v as usize)) {
                    continue;
                }
                let mut coste = self.coste[k] as i64;
                if let Some(a) = atraccion {
                    if let Some(&peso) = a.pesos.get(&clave_arista(self.pos[u as usize], self.pos[v as usize])) {
                        coste = a.descontar(coste, peso);
                    }
                }
                let mut paso = coste + if self.vado[k] { opciones.penalizacion_vado } else { 0 };
                if !discos.is_empty() && cruza_arista(e, u as usize, v as usize) {
                    paso += coste * (factor - 1);
                }
                let g2 = gu + paso;
                let vi = v as usize;
                if e.visto[vi] != marca || g2 < e.g[vi] {
                    (e.visto[vi], e.g[vi], e.padre[vi], e.padre_arista[vi]) = (marca, g2, u, k as u32);
                    let h = self.h(self.pos[vi], destino, fh);
                    e.cola.push(Reverse((g2 + h, h, v, false)));
                }
            }
        }
        let (mut camino, vados) = self.reconstruir(e, puentes, (origen, &salidas), (destino, &llegadas), final_desde?);
        if opciones.suavizar {
            if let Some(t) = self.transitable.as_ref().filter(|t| t.tiene_coste()) {
                let fijos: Vec<bool> = vados.iter().zip(camino.puntos.windows(2)).map(|(&v, w)| v || atraccion.is_some_and(|a| a.pesos.contains_key(&clave_arista(w[0], w[1])))).collect();
                self.estirar(t, &mut camino, &fijos, &caro);
            }
        }
        Some(camino)
    }

    fn reconstruir(&self, e: &Escritorio, puentes: &[Puente], (origen, salidas): (Punto, &[(u32, i64)]), (destino, llegadas): (Punto, &[(u32, i64)]), ultimo: u32) -> (Camino, Vec<bool>) {
        let mut rev: Vec<(u32, i64, bool)> = Vec::new();
        let mut n = ultimo;
        loop {
            let p = e.padre[n as usize];
            if p == SIN_PADRE {
                rev.push((n, 0, false));
                break;
            }
            let k = e.padre_arista[n as usize];
            let por_puente = || (n, self.coste_llano(self.pos_de(puentes, p), self.pos_de(puentes, n)), true);
            rev.push(if k == POR_PUENTE { por_puente() } else { (n, self.coste[k as usize] as i64, self.vado[k as usize]) });
            n = p;
        }
        rev.reverse();
        let primero = rev[0].0;
        let c_ini = salidas.iter().find(|&&(s, _)| s == primero).expect("el origen del camino es un enganche").1;
        let c_fin = llegadas.iter().find(|&&(s, _)| s == ultimo).expect("el final del camino es un enganche").1;

        let mut puntos = vec![origen];
        let mut costes: Vec<i64> = Vec::new();
        let mut vados: Vec<bool> = Vec::new();
        let mut pendiente = 0i64;
        let mut nodos = Vec::with_capacity(rev.len());
        let mut empujar = |p: Punto, c: i64, v: bool, puntos: &mut Vec<Punto>, vados: &mut Vec<bool>| {
            if puntos.last() == Some(&p) {
                pendiente += c;
            } else {
                puntos.push(p);
                costes.push(c + std::mem::take(&mut pendiente));
                vados.push(v);
            }
        };
        for (i, &(nodo, c, v)) in rev.iter().enumerate() {
            nodos.extend(self.ids.get(nodo as usize));
            empujar(self.pos_de(puentes, nodo), if i == 0 { c_ini } else { c }, v, &mut puntos, &mut vados);
        }
        empujar(destino, c_fin, false, &mut puntos, &mut vados);
        if pendiente != 0 {
            *costes.last_mut().expect("hay al menos un tramo") += pendiente;
        }
        (Camino { puntos, costes, nodos, espaciado: self.espaciado }, vados)
    }

    fn estirar(&self, t: &Transitable, camino: &mut Camino, vados: &[bool], caro: &dyn Fn(Punto, Punto, i64) -> i64) {
        let p = &camino.puntos;
        let n = p.len();
        if n < 3 {
            return;
        }
        let tramo: Vec<i64> = (0..n - 1).map(|k| t.coste_recto(p[k], p[k + 1], self.espaciado).map_or(i64::MAX / 4, |c| caro(p[k], p[k + 1], c))).collect();
        let (mut puntos, mut costes) = (vec![p[0]], Vec::with_capacity(n - 1));
        let mut i = 0;
        while i + 1 < n {
            let tope = (i + MAX_SALTO).min(n - 1).min(vados[i..].iter().position(|&v| v).map_or(usize::MAX, |k| i + k));
            let mut salto = (i + 1, camino.costes[i]);
            for j in (i + 2..=tope).rev() {
                if !t.libre(p[i], p[j]) {
                    continue;
                }
                let sustituye = tramo[i..j].iter().fold(0i64, |s, &c| s.saturating_add(c));
                if let Some(c) = t.coste_recto(p[i], p[j], self.espaciado).filter(|&c| caro(p[i], p[j], c) <= sustituye) {
                    salto = (j, c);
                    break;
                }
            }
            puntos.push(p[salto.0]);
            costes.push(salto.1);
            i = salto.0;
        }
        if puntos.len() == n {
            return;
        }
        camino.nodos.retain(|id| self.indice_de.get(id).is_some_and(|&k| puntos.contains(&self.pos[k as usize])));
        (camino.puntos, camino.costes) = (puntos, costes);
    }
}

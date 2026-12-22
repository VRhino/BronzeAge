use super::*;

pub(super) struct Transitable {
    pub(super) rejilla: Arc<Rejilla>,
}

impl Transitable {
    pub(super) fn de(m: &Mundo) -> Self {
        Self { rejilla: m.rejilla_de_paso() }
    }

    #[cfg(test)]
    pub(super) fn de_celdas(cols: i64, filas: i64, coste: impl Fn(i64, i64) -> u16, vados: Vec<Punto>) -> Self {
        let n = (cols * filas) as usize;
        let (mut bits, mut c) = (vec![0u8; n.div_ceil(8)], vec![0u16; n]);
        for i in 0..n {
            c[i] = coste(i as i64 % cols, i as i64 / cols);
            if c[i] > 0 {
                bits[i >> 3] |= 1 << (i & 7);
            }
        }
        let t = TAMANO_CELDA as i64;
        Self { rejilla: Arc::new(Rejilla::nueva(cols * t, filas * t, bits, c, vados.iter().map(|v| (v.x, v.y)))) }
    }

    pub(super) fn tiene_coste(&self) -> bool {
        !self.rejilla.costes().is_empty()
    }

    pub(super) fn coste_en(&self, p: Punto) -> u16 {
        self.rejilla.coste(p.x, p.y).unwrap_or(0)
    }

    pub(super) fn coste_recto(&self, a: Punto, b: Punto, espaciado: i64) -> Option<i64> {
        let largo = a.dist(b);
        let n = largo / (TAMANO_CELDA as i64 / 2) + 1;
        let mut suma: i64 = 0;
        for k in 0..n {
            let q = Punto::new(a.x + (b.x - a.x) * (2 * k + 1) / (2 * n), a.y + (b.y - a.y) * (2 * k + 1) / (2 * n));
            match self.coste_en(q) {
                0 => return None,
                c => suma += c as i64,
            }
        }
        let den = n as i128 * espaciado as i128;
        Some(((suma as i128 * largo as i128 + den / 2) / den) as i64)
    }
    pub(super) fn en(&self, p: Punto) -> bool {
        self.rejilla.pisable(p.x, p.y)
    }
    pub(super) fn libre(&self, a: Punto, b: Punto) -> bool {
        let (dx, dy) = ((b.x - a.x) as i128, (b.y - a.y) as i128);
        let en_t = |(num, den): (i128, i128)| Punto::new(a.x + (dx * num / den) as i64, a.y + (dy * num / den) as i64);
        let tramo = |p: (i128, i128), q: (i128, i128)| {
            let medio = en_t((p.0 * q.1 + q.0 * p.1, 2 * p.1 * q.1));
            if !self.rejilla.dentro(medio.x, medio.y) {
                return false;
            }
            self.rejilla.transitable(medio.x, medio.y) || {
                let r2 = (mundo::RADIO_VADO as i128).pow(2);
                let (p, q) = (en_t(p), en_t(q));
                self.rejilla.vados_cerca(medio.x, medio.y).map(|(x, y)| Punto::new(x, y)).any(|v| v.dist2(p) <= r2 && v.dist2(q) <= r2 && v.dist2(medio) <= r2)
            }
        };
        let (mut xs, mut ys) = (cruces(a.x, b.x).peekable(), cruces(a.y, b.y).peekable());
        let mut previo = (0, 1);
        loop {
            let siguiente = match (xs.peek().copied(), ys.peek().copied()) {
                (None, None) => return tramo(previo, (1, 1)),
                (Some(p), None) => {
                    xs.next();
                    p
                }
                (None, Some(q)) => {
                    ys.next();
                    q
                }
                (Some(p), Some(q)) => {
                    let orden = (p.0 * q.1).cmp(&(q.0 * p.1));
                    if orden.is_le() {
                        xs.next();
                    }
                    if orden.is_ge() {
                        ys.next();
                    }
                    if orden.is_le() { p } else { q }
                }
            };
            if !tramo(previo, siguiente) {
                return false;
            }
            previo = siguiente;
        }
    }
}

fn cruces(desde: i64, hasta: i64) -> impl Iterator<Item = (i128, i128)> {
    let t = TAMANO_CELDA as i64;
    let (lo, hi) = (desde.min(hasta).div_euclid(t) + 1, (desde.max(hasta) - 1).div_euclid(t));
    let den = (hasta - desde).unsigned_abs() as i128;
    (lo..=hi).map(move |k| if hasta > desde { k } else { hi + lo - k }).map(move |k| ((k * t - desde).unsigned_abs() as i128, den))
}

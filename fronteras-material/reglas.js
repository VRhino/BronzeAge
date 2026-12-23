// Reglas de Docs/Disenos_Por_Implementar/Fronteras_Y_Vision.md sobre una rejilla de 1 u. Copia de ../fronteras.js que añade cuánto frena cada cosa (`friccion`) y la ciudad abandonada o tomada (`plaza.ok === false`): guarda sus 15 u, no empuja ni ve.
const CIUDAD = { nucleo: 15, ve: 20, radio: [0, 30, 50, 70, 80, 90] };
const TIPOS = {
  cantera: { empuja: 8, ve: 12 }, aldea: { empuja: 10, ve: 12 },
  atalaya: { empuja: 12, ve: 24 }, fuerte: { empuja: 18, ve: 30 }, ciudadela: { empuja: 24, ve: 36 },
};
const SITIO = 4, BOLSA = 160;
// Cuánto frena cada cosa, de nada a mucho; la segunda columna es la del diseño (§1.1): coste³ + 1,2 × bosque, más 30 en el río.
const FRENO = { relieve: [0, 3, 4, 5], rio: [0, 30, 80, 200], bosque: [0, 1.2, 4, 8] };
function friccion(m, [a, b, c]) {
  const e = FRENO.relieve[a], r = FRENO.rio[b], q = FRENO.bosque[c], f = new Uint16Array(m.ancho * m.alto), bit = (v, k) => (v[k >> 3] >> (k & 7)) & 1;
  for (let k = 0; k < f.length; k++) f[k] = bit(m.agua, k) ? 65535 : Math.min(65534, Math.max(1, Math.round(((m.coste[k] / 1000) ** e + q * m.bosque[k] / 255 + r * bit(m.rio, k)) * 100)));
  return f;
}

// mundo = { ancho, alto, friccion: Uint16Array (coste × 100; 65535 = agua) }
// Proporción coste/alcance en una ventana alrededor de (x, y): <= 1 es lo que tendría sin rivales con `radio`.
function campo(mundo, x, y, radio, margen) {
  const { ancho, alto, friccion } = mundo; x = Math.floor(x); y = Math.floor(y);
  const x0 = Math.max(0, x - margen), x1 = Math.min(ancho, x + margen + 1), y0 = Math.max(0, y - margen), y1 = Math.min(alto, y + margen + 1);
  const w = x1 - x0, h = y1 - y0, d = new Float64Array(w * h).fill(Infinity), hecho = new Uint8Array(w * h), orden = [];
  const mk = [], mv = [];
  const mete = (k, v) => { let i = mk.length; mk.push(k); mv.push(v); while (i) { const p = (i - 1) >> 1; if (mv[p] <= v) break; mk[i] = mk[p]; mv[i] = mv[p]; i = p; } mk[i] = k; mv[i] = v; };
  const saca = () => { const k = mk[0], uk = mk.pop(), uv = mv.pop(), n = mk.length; if (n) { let i = 0; for (;;) { let c = 2 * i + 1; if (c >= n) break; if (c + 1 < n && mv[c + 1] < mv[c]) c++; if (mv[c] >= uv) break; mk[i] = mk[c]; mv[i] = mv[c]; i = c; } mk[i] = uk; mv[i] = uv; } return k; };
  const c = (i, j) => friccion[(j + y0) * ancho + i + x0], ini = (y - y0) * w + x - x0;
  d[ini] = 0; mete(ini, 0);
  while (mk.length) {
    const k = saca(); if (hecho[k]) continue; hecho[k] = 1; orden.push(d[k]);
    const i = k % w, j = (k - i) / w, a = c(i, j);
    for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) {
      if (!dx && !dy) continue; const p = i + dx, q = j + dy; if (p < 0 || q < 0 || p >= w || q >= h) continue;
      const b = c(p, q); if (b === 65535) continue;
      const m = q * w + p, v = d[k] + (a + b) / 200 * (dx && dy ? Math.SQRT2 : 1); if (v < d[m]) { d[m] = v; mete(m, v); }
    }
  }
  const alcance = orden[Math.min(Math.floor(Math.PI * radio * radio), orden.length - 1)] || 1;
  for (let k = 0; k < d.length; k++) d[k] /= alcance;
  // hasta dónde llegaría con el tope de cada nivel, en la misma proporción: los anillos de las aldeas
  const topes = CIUDAD.radio.map((r) => (orden[Math.min(Math.floor(Math.PI * r * r), orden.length - 1)] || 1) / alcance);
  return { x0, y0, w, h, d: Float32Array.from(d), topes };
}
const campoDePlaza = (m, p) => campo(m, p.x, p.y, p.r, 135);
const campoDeElemento = (m, e) => campo(m, e.x, e.y, TIPOS[e.t].empuja, 60);
const lee = (c, x, y) => { const i = x - c.x0, j = y - c.y0; return i < 0 || j < 0 || i >= c.w || j >= c.h ? Infinity : c.d[j * c.w + i]; };

function etiqueta(ancho, alto, dentro) {
  const l = new Int32Array(ancho * alto), pila = []; let n = 0;
  for (let s = 0; s < l.length; s++) {
    if (l[s] || !dentro(s)) continue; l[s] = ++n; pila.push(s);
    while (pila.length) { const k = pila.pop(), x = k % ancho; for (const q of [x ? k - 1 : -1, x < ancho - 1 ? k + 1 : -1, k - ancho, k + ancho]) if (q >= 0 && q < l.length && !l[q] && dentro(q)) { l[q] = n; pila.push(q); } }
  }
  return [l, n];
}

// plazas: { x, y, r, f, campo }; elementos: { t, x, y, plaza, ok, campo }. Devuelve la plaza dueña de cada celda, o -1.
function reparto(mundo, plazas, elementos) {
  const { ancho, alto, friccion } = mundo, N = ancho * alto, agua = (k) => friccion[k] === 65535;
  const mejor = new Float64Array(N).fill(Infinity), fac = new Int16Array(N).fill(-1), prov = new Int16Array(N).fill(-1);
  const porFaccion = new Map();
  const pon = (f, c) => { let u = porFaccion.get(f); if (!u) porFaccion.set(f, u = { todo: new Float64Array(N).fill(Infinity), ciudad: new Float64Array(N).fill(Infinity), quien: new Int16Array(N).fill(-1) }); for (let j = 0; j < c.h; j++) for (let i = 0; i < c.w; i++) { const k = (j + c.y0) * ancho + i + c.x0, v = c.d[j * c.w + i]; if (v < u.todo[k]) u.todo[k] = v; } return u; };
  plazas.forEach((p, n) => { if (p.ok === false) return; const c = p.campo ??= campoDePlaza(mundo, p), u = pon(p.f, c); for (let j = 0; j < c.h; j++) for (let i = 0; i < c.w; i++) { const k = (j + c.y0) * ancho + i + c.x0, v = c.d[j * c.w + i]; if (v < u.ciudad[k]) { u.ciudad[k] = v; u.quien[k] = n; } } });
  for (const e of elementos) if (e.ok) pon(plazas[e.plaza].f, e.campo ??= campoDeElemento(mundo, e));
  for (const f of [...porFaccion.keys()].sort((a, b) => a - b)) { const u = porFaccion.get(f).todo; for (let k = 0; k < N; k++) if (u[k] <= 1 && u[k] < mejor[k]) { mejor[k] = u[k]; fac[k] = f; } }
  const fijo = new Int16Array(N).fill(-1), cerca = new Float64Array(N).fill(1e9);
  const clava = (x, y, r, n) => { for (let j = Math.max(0, Math.floor(y - r)); j <= Math.min(alto - 1, y + r); j++) for (let i = Math.max(0, Math.floor(x - r)); i <= Math.min(ancho - 1, x + r); i++) { const d = Math.hypot(i - x, j - y), k = j * ancho + i; if (d <= r && d < cerca[k]) { cerca[k] = d; fijo[k] = n; } } };
  plazas.forEach((p, n) => clava(p.x, p.y, CIUDAD.nucleo, n)); elementos.forEach((e) => clava(e.x, e.y, SITIO, e.plaza));
  for (let k = 0; k < N; k++) { if (fijo[k] >= 0) fac[k] = plazas[fijo[k]].f; if (agua(k)) fac[k] = -1; }
  for (const [f, u] of porFaccion) {
    const [l] = etiqueta(ancho, alto, (k) => fac[k] === f), en = (o) => l[Math.floor(o.y) * ancho + Math.floor(o.x)];
    const vale = new Set([...plazas.filter((p) => p.f === f), ...elementos.filter((e) => plazas[e.plaza].f === f)].map(en));
    const ultima = plazas.findIndex((p) => p.f === f);
    for (let k = 0; k < N; k++) if (l[k] && vale.has(l[k])) prov[k] = u.quien[k] < 0 ? ultima : u.quien[k];
  }
  for (let k = 0; k < N; k++) if (fijo[k] >= 0 && !agua(k)) prov[k] = fijo[k];
  const [l, n] = etiqueta(ancho, alto, (k) => prov[k] < 0 && !agua(k)), trozos = Array.from({ length: n + 1 }, () => []);
  for (let k = 0; k < N; k++) if (l[k]) trozos[l[k]].push(k);
  const antes = prov.slice(), votos = new Map(), visto = new Int32Array(N);
  trozos.forEach((t, id) => {
    if (!t.length || t.length > BOLSA) return; votos.clear(); let borde = t; t.forEach((k) => visto[k] = id);
    for (let paso = 0; paso < 2; paso++) { const sig = []; for (const k of borde) { const x = k % ancho; for (const q of [x ? k - 1 : -1, x < ancho - 1 ? k + 1 : -1, k - ancho, k + ancho]) if (q >= 0 && q < N && visto[q] !== id) { visto[q] = id; sig.push(q); if (antes[q] >= 0) votos.set(antes[q], (votos.get(antes[q]) || 0) + 1); } } borde = sig; }
    const g = [...votos].sort((a, b) => b[1] - a[1] || a[0] - b[0])[0]; if (g) t.forEach((k) => prov[k] = g[0]);
  });
  return prov;
}

// Celdas que ve la Facción f (1/0). Lo que no funciona no ve.
function vision(mundo, plazas, elementos, f) {
  const s = new Uint8Array(mundo.ancho * mundo.alto);
  const mira = (x, y, r) => { for (let j = Math.max(0, Math.ceil(y - r)); j <= Math.min(mundo.alto - 1, y + r); j++) for (let i = Math.max(0, Math.ceil(x - r)); i <= Math.min(mundo.ancho - 1, x + r); i++) if ((i - x) ** 2 + (j - y) ** 2 <= r * r) s[j * mundo.ancho + i] = 1; };
  for (const p of plazas) if (p.f === f && p.ok !== false) mira(p.x, p.y, CIUDAD.ve);
  for (const e of elementos) if (e.ok && plazas[e.plaza].f === f) mira(e.x, e.y, TIPOS[e.t].ve);
  return s;
}
const API = { CIUDAD, TIPOS, SITIO, FRENO, friccion, campo, campoDePlaza, campoDeElemento, lee, reparto, vision };
if (typeof module !== 'undefined') module.exports = API; else globalThis.Fronteras = API;

// Mide el tráfico que el motor manda a los clientes con el modo tráfico (`Docs/Arquitectura/Medida_De_Carga.md`): lee `GET /v1/admin/trafico` cada segundo durante N segundos
// (lo enciende si estaba apagado) y escribe un JSON con las medias por segundo de todo, el reparto por bot y la serie de cada segundo, para comparar antes y después de un cambio.
//
//   BRONZEAGE_NICK=medidor BRONZEAGE_CLAVE=... node scripts/medir-trafico.mjs [servidor=http://localhost:7878] [segundos=120] [salida=medida.json]
//
// La cuenta ha de ser administradora. La clave va por el entorno, nunca en este fichero.
import { writeFileSync } from 'node:fs';

const [base = 'http://localhost:7878', N = '120', salida = 'medida.json'] = process.argv.slice(2);
const { BRONZEAGE_NICK: nick, BRONZEAGE_CLAVE: clave } = process.env;
if (!nick || !clave) throw new Error('faltan BRONZEAGE_NICK y BRONZEAGE_CLAVE');
const sesion = await (await fetch(`${base}/v1/sesiones`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ nick, clave }) })).json();
if (!sesion.token) throw new Error(`no se pudo entrar: ${JSON.stringify(sesion)}`);
const h = { authorization: `sesion ${sesion.token}`, 'content-type': 'application/json' };
const leer = async () => {
  const r = await fetch(`${base}/v1/admin/trafico`, { headers: h });
  if (!r.ok) throw new Error(`GET /v1/admin/trafico: ${r.status} (¿la cuenta es administradora?)`);
  return r.json();
};

let t = await leer();
if (!t.activo) t = await (await fetch(`${base}/v1/admin/trafico`, { method: 'POST', headers: h, body: '{"activo":true}' })).json();
const lecturas = [t];
for (let i = 0; i < Number(N); i++) {
  await new Promise((r) => setTimeout(r, 1000));
  lecturas.push(await leer());
}

// Las medias por segundo entre la primera lectura y la última.
const a = lecturas[0], b = lecturas.at(-1), dt = (b.ahora_ms - a.ahora_ms) / 1000;
const por = (xs, k) => Object.fromEntries(xs.map((x) => [k(x), x]));
const ritmo = (x, y) => Object.fromEntries(['mensajes', 'crudo', 'enviado', 'n', 'quitas'].filter((f) => x[f] !== undefined).map((f) => [f, +((x[f] - (y?.[f] ?? 0)) / dt).toFixed(3)]));
const grupo = (campo, k) => {
  const antes = por(a[campo], k);
  return Object.fromEntries(b[campo].map((x) => [k(x), ritmo(x, antes[k(x)])]).sort((p, q) => q[1].enviado - p[1].enviado));
};
const jugadoresAntes = por(a.jugadores, (j) => j.cuenta);
const jugadores = b.jugadores.map((j) => ({
  cuenta: j.cuenta, rol: j.rol, heroe: j.heroe_id, conectada: j.conectada, ...ritmo(j, jugadoresAntes[j.cuenta]),
  por_ambito: Object.fromEntries(Object.entries(j.por_ambito).map(([k, c]) => [k, ritmo(c, jugadoresAntes[j.cuenta]?.por_ambito?.[k])])),
}));
const bots = jugadores.filter((j) => j.rol === 'bot' && j.conectada).sort((x, y) => y.enviado - x.enviado);
const s = bots.map((j) => j.enviado).sort((x, y) => x - y), q = (p) => s[Math.min(s.length - 1, Math.floor(p * s.length))] ?? 0;
const serie = lecturas.slice(1).map((l, i) => {
  const p = lecturas[i], d = (l.ahora_ms - p.ahora_ms) / 1000;
  return { kbs_enviados: +((l.total.enviado - p.total.enviado) / d / 1024).toFixed(2), kbs_crudo: +((l.total.crudo - p.total.crudo) / d / 1024).toFixed(2), mensajes_s: +((l.total.mensajes - p.total.mensajes) / d).toFixed(1) };
});
const r = {
  segundos: dt, por_segundo: true, sesiones: { humanas: jugadores.filter((j) => j.rol === 'humano' && j.conectada).length, bots: bots.length },
  total: ritmo(b.total, a.total), por_mensaje: grupo('por_mensaje', (x) => x.tipo), por_ambito: grupo('por_ambito', (x) => `${x.ambito} ${x.forma}`),
  por_entidad: grupo('por_entidad', (x) => `${x.ambito} ${x.forma} ${x.entidad}`), extras: grupo('extras', (x) => (x.ambito ? `${x.ambito} ${x.forma} ${x.parte}` : x.parte)),
  // los 60 campos que más pesan (de un motor sin el desglose por campo, nada)
  por_campo: Object.fromEntries(Object.entries(b.por_campo ? grupo('por_campo', (x) => `${x.ambito} ${x.forma} ${x.entidad}.${x.campo}`) : {}).slice(0, 60)),
  humanos: jugadores.filter((j) => j.rol === 'humano'),
  bots: { media: s.reduce((x, y) => x + y, 0) / (s.length || 1), mediana: q(0.5), p95: q(0.95), max: s.at(-1) ?? 0, los_3_que_mas: bots.slice(0, 3) },
  serie,
};
writeFileSync(salida, JSON.stringify(r, null, 2));
console.log(`${salida}: ${dt.toFixed(0)} s, ${(r.total.enviado / 1024).toFixed(1)} KB/s enviados (${(r.total.crudo / 1024).toFixed(1)} en crudo), ${r.sesiones.humanas} humanos y ${r.sesiones.bots} bots`);

import { readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const MIN = 60_000;
const HORA = 60 * MIN;
const DIA = 24 * HORA;
const RECARGA = 5 * MIN;
const SILENCIO = 2 * HORA;
const FINALES = ['se retiran', 'se levanta sin castigo', 'hambre', 'asalto perdido', 'no se presentan', 'se la quedan', 'la saquean', 'la hacen vasalla', 'la arrasan'];
const CAPITULOS = ['primera batalla', 'no vayas solo', 'elige casa', 'tu ciudad come', 'primer encargo', 'hay gente'];

const pct = (n, de) => `${n} de ${de} (${Math.round((100 * n) / de)} %)`;
const media = (xs) => xs.reduce((a, b) => a + b, 0) / xs.length;
const mediana = (xs) => { const o = [...xs].sort((a, b) => a - b), m = o.length >> 1; return o.length % 2 ? o[m] : (o[m - 1] + o[m]) / 2; };
const num = (x) => x.toLocaleString('es-ES', { maximumFractionDigits: 1 });
const rato = (ms) => (ms < HORA ? `${Math.round(ms / MIN)} min` : `${num(ms / HORA)} h`);
const cerrar = (o) => o.nombre === 'Desconectarse' || o.nombre === 'CerrarSesion';

export function leer(texto) {
  const lineas = [];
  let ilegibles = 0;
  for (const l of texto.split('\n').filter(Boolean)) {
    let x;
    try { x = JSON.parse(l); } catch { ilegibles++; continue; }
    while (lineas.length && lineas.at(-1).v >= x.v) lineas.pop();
    lineas.push(x);
  }
  return { lineas, ilegibles };
}

export function sesiones(ordenes) {
  const todas = [];
  let abierta = null;
  for (const o of ordenes) {
    if (o.nombre === 'Conectarse' || (abierta && o.t - abierta.fin > SILENCIO)) abierta = null;
    if (!abierta && !cerrar(o)) {
      const ultima = todas.at(-1);
      if (ultima && o.t - ultima.fin < RECARGA) abierta = ultima;
      else todas.push(abierta = { inicio: o.t, fin: o.t });
    }
    if (abierta) abierta.fin = o.t;
    if (cerrar(o)) abierta = null;
  }
  return todas;
}

export function medir(lineas) {
  const fin = lineas.at(-1)?.t ?? 0;
  const hechos = lineas.flatMap((l) => l.hechos.map((h) => ({ ...h, t: l.t, orden: l.orden })));
  const de = (codigo) => hechos.filter((h) => h.codigo === codigo);
  const jugadores = new Map();
  for (const { t, orden } of lineas) {
    if (!orden) continue;
    if (!jugadores.has(orden.heroe)) jugadores.set(orden.heroe, { ordenes: [], alta: t });
    jugadores.get(orden.heroe).ordenes.push({ ...orden, t });
  }
  for (const h of de('heroe.creado')) if (jugadores.has(h.datos.heroe)) jugadores.get(h.datos.heroe).alta = h.t;
  for (const j of jugadores.values()) {
    j.sesiones = sesiones(j.ordenes);
    j.jugando = (desde, hasta = Infinity) => j.sesiones.some((s) => s.fin >= desde && s.inicio <= hasta);
  }
  const todos = [...jugadores.values()];

  function ayudaEnElCerco() {
    let ayudan = 0, conectados = 0;
    const cercos = de('cerco.plantado');
    for (const { t, orden, datos: c } of cercos) {
      const delCerco = hechos.filter((h) => h.datos.cerco === c.cerco);
      const hasta = Math.min(fin, ...delCerco.filter((h) => h.codigo === 'cerco.asalto_convocado').map((h) => h.datos.empiezaEn), ...delCerco.filter((h) => h.codigo === 'cerco.acabado').map((h) => h.t));
      for (const [id, j] of jugadores) {
        const ayuda = id === orden?.heroe || j.ordenes.some((o) => o.t >= t && o.t <= hasta
          && (o.cerco === c.cerco || (o.faccion !== c.faccionAtacante && (o.enPlaza === c.plaza || (o.nombre === 'AsignarGuarnicion' && o.plaza === c.plaza)))));
        const suya = [c.faccionAtacante, c.faccionDefensora].includes(j.ordenes.findLast((o) => o.t <= hasta)?.faccion);
        ayudan += ayuda;
        conectados += ayuda || (suya && j.jugando(t, hasta));
      }
    }
    return conectados && { texto: `ayudan ${pct(ayudan, conectados)} conectados, en ${cercos.length} cercos`, alarma: ayudan / conectados < 0.5 };
  }

  function jugadoresPorBando() {
    const asaltos = lineas.filter((l) => l.hechos.some((h) => h.codigo.startsWith('combate.asedio_') || (h.codigo === 'batalla.aplicada' && h.datos.contexto === 0))).flatMap((l) => l.batallas);
    if (!asaltos.length) return null;
    const [a, d] = ['atacantes', 'defensores'].map((b) => media(asaltos.map((x) => x[b].filter((h) => jugadores.has(h)).length)));
    return { texto: `${num(a)} atacantes y ${num(d)} defensores de media, en ${asaltos.length} asaltos`, alarma: Math.min(a, d) < 5 };
  }

  function finales() {
    const n = FINALES.map((_, i) => de('cerco.acabado').filter((h) => h.datos.motivo === i).length);
    const texto = FINALES.map((f, i) => [f, n[i]]).filter(([, x]) => x).map(([f, x]) => `${f} ${x}`).join(', ');
    return texto && { texto, alarma: n[5] > 0 && n[6] + n[7] + n[8] === 0 };
  }

  function derrotados() {
    const primera = new Map();
    for (const { t, batallas } of lineas) {
      for (const b of batallas.filter((x) => !x.empate && x.atacantes.length && x.defensores.length)) {
        for (const h of b.ganaAtacante ? b.defensores : b.atacantes) if (jugadores.has(h) && !primera.has(h)) primera.set(h, t);
      }
    }
    const vistos = [...primera].filter(([, t]) => t + 4 * DIA <= fin);
    const siguen = vistos.filter(([h, t]) => jugadores.get(h).jugando(t + 3 * DIA)).length;
    return vistos.length && { texto: `siguen ${pct(siguen, vistos.length)} jugadores que perdieron contra otro`, alarma: siguen / vistos.length < 0.5 };
  }

  function sinCargo() {
    const grupos = { con: [], sin: [] };
    for (const j of todos) {
      const entra = j.ordenes.find((o) => o.faccion != null)?.t;
      if (entra === undefined || entra + 8 * DIA > fin) continue;
      grupos[j.ordenes.findLast((o) => o.t <= entra + DIA).cargo ? 'con' : 'sin'].push(j.jugando(entra + 7 * DIA));
    }
    const { con, sin } = grupos;
    if (!con.length || !sin.length) return null;
    const siguen = (g) => g.filter(Boolean).length;
    const seVan = (g) => 1 - siguen(g) / g.length;
    return { texto: `siguen ${pct(siguen(sin), sin.length)} sin cargo y ${pct(siguen(con), con.length)} con cargo`, alarma: seVan(sin) > 0 && seVan(sin) >= 2 * seVan(con) };
  }

  function hastaTenerPlaza() {
    const ratos = [];
    let sin = 0;
    for (const j of todos) {
      const llega = j.ordenes.find((o) => o.plaza != null)?.t;
      const jugado = j.sesiones.reduce((s, x) => s + Math.max(0, Math.min(x.fin, llega ?? Infinity) - x.inicio), 0);
      if (llega === undefined) sin++;
      if (llega !== undefined || jugado > 2 * HORA) ratos.push(jugado);
    }
    return ratos.length && { texto: `${rato(mediana(ratos))} de juego (mediana); ${sin} aún sin plaza`, alarma: mediana(ratos) > 2 * HORA };
  }

  function tutorial() {
    const pasados = [
      ...de('mision.cumplida').map((h) => [Number(/^C(\d)/.exec(h.datos.mision)?.[1] ?? 0), h.heroes]),
      ...de('mision.saltada').map((h) => [h.datos.capitulo, h.heroes]),
    ];
    const vistos = [...jugadores].filter(([, j]) => j.alta + DIA <= fin).map(([id, j]) => ({
      paso: Math.max(0, ...pasados.filter(([, heroes]) => heroes.includes(id)).map(([n]) => n)),
      seFue: !j.jugando(fin - DIA),
    }));
    const pasos = CAPITULOS.map((nombre, i) => ({ nombre, llegan: vistos.filter((x) => x.paso >= i).length, seVan: vistos.filter((x) => x.paso === i && x.seFue).length }));
    return vistos.length && { texto: pasos.filter((p) => p.llegan).map((p) => `${p.nombre}: se van ${pct(p.seVan, p.llegan)}`).join('; '), alarma: pasos.some((p) => p.seVan > p.llegan / 4) };
  }

  function vuelven() {
    const vistos = todos.filter((j) => j.alta + 2 * DIA <= fin);
    const si = vistos.filter((j) => j.sesiones.some((s) => s.inicio >= j.alta + 12 * HORA && s.inicio <= j.alta + 2 * DIA)).length;
    return vistos.length && { texto: `vuelven ${pct(si, vistos.length)} jugadores`, alarma: si / vistos.length < 0.15 };
  }

  function duracion() {
    const ratos = todos.flatMap((j) => j.sesiones.map((s) => s.fin - s.inicio));
    return ratos.length && { texto: `${rato(mediana(ratos))} de mediana, en ${ratos.length} sesiones`, alarma: mediana(ratos) < 18 * MIN };
  }

  function mercado() {
    const ids = (codigo) => new Set(de(codigo).map((h) => h.datos.orden));
    const puestas = de('mercado.orden_colocada').filter((h) => h.orden).map((h) => h.datos.orden);
    const [tratos, caducas] = [ids('mercado.comercio_en_plaza'), ids('mercado.orden_expirada')];
    const caducan = puestas.filter((o) => caducas.has(o)).length;
    const conTrato = puestas.filter((o) => !caducas.has(o) && tratos.has(o)).length;
    const texto = `${puestas.length} puestas: ${conTrato} con trato, ${caducan} caducadas, ${puestas.length - conTrato - caducan} sin trato todavía o retiradas`;
    return caducan + conTrato && { texto, alarma: caducan > conTrato };
  }

  return [
    ['Ayuda en cada cerco antes del asalto', ayudaEnElCerco()],
    ['Jugadores por bando en cada asalto', jugadoresPorBando()],
    ['Cómo acaban los cercos', finales()],
    ['Derrotados que siguen a los tres días', derrotados()],
    ['Ciudadanos sin cargo que siguen a la semana', sinCargo()],
    ['Tiempo hasta tener plaza', hastaTenerPlaza()],
    ['Quién se va en cada paso del tutorial', tutorial()],
    ['Vuelven al día siguiente', vuelven()],
    ['Duración de la sesión', duracion()],
    ['Órdenes del Mercado', mercado()],
  ].map(([titulo, r]) => ({ titulo, texto: r ? r.texto : 'faltan datos', alarma: r ? r.alarma : null }));
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const ruta = process.argv[2];
  if (!ruta) {
    console.error('uso: node scripts/medidas.mjs <carpeta mundo/ de la partida o su medidas.jsonl>');
    process.exit(2);
  }
  const { lineas, ilegibles } = leer(readFileSync(statSync(ruta).isDirectory() ? join(ruta, 'medidas.jsonl') : ruta, 'utf8'));
  const jugadores = new Set(lineas.filter((l) => l.orden).map((l) => l.orden.heroe)).size;
  console.log(`${num((lineas.at(-1)?.t ?? 0) / DIA)} días de partida, ${jugadores} jugadores${ilegibles ? `, ${ilegibles} líneas ilegibles` : ''}\n`);
  medir(lineas).forEach(({ titulo, texto, alarma }, i) => console.log(`${String(i + 1).padStart(2)}. ${alarma ? 'OJO' : '   '} ${titulo}: ${texto}`));
}

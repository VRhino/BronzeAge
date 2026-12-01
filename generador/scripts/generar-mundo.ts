// Genera el mundo completo y escribe el artefacto (`mundo-<hash>.bin`) y su paquete de relieve (`relieve-<hash>.bin`) en la carpeta dada.
// Uso: npx tsx scripts/generar-mundo.ts [seed] [carpeta]    (unos dos minutos con 4 hilos)
import { generarRelieve } from '../src/relieve';
import { escribirPaqueteRelieve } from '../src/relieveFino';
import { generarMundoEstrategico } from '../src/mundoEstrategico';
import { metalesARecursos, generarRecursosNoMetalicos } from '../src/recursos';
import { colocarBandidosYAlijos } from '../src/contenidoVivo';
import { componentes, construirGrafo, estadisticasGrafo, nodoMasCercano } from '../src/navegacion';
import { bloquearRios, colocarVados, enlazarVados } from '../src/vados';
import { escribirArtefacto } from '../src/artefacto';
import { costeEnPunto, esTransitable } from '../src/costeMovimiento';
import { evaluarElevacion, evaluarTerreno } from '../src/elevacion';
import { densidadForestal } from '../src/forestacionRegional';
import { fertilidadSuelo } from '../src/suelosRegional';
import { distanciaCostaRegional, humedadRegionalEn, regionEn } from '../src/regional';
import { fertilidadCebada, fertilidadOliva, fertilidadSesamo, fertilidadVid } from '../src/cultivos';
import { muestrearRelieve, type MuestraRelieve } from '../src/muestras';
import { ESTRATEGICAS, FACTOR, anilloEn } from '../src/campamentos';
import type { MundoGenerado, RioMundo } from '../src/mundoTipos';
import type { Point } from '../src/tipos';
import { readFileSync } from 'node:fs';

const seed = Number(process.argv[2] ?? 42), carpeta = process.argv[3] ?? 'salida';
const ancho = 2667 * FACTOR, alto = 2000 * FACTOR;
const medir = <T>(nombre: string, f: () => T): T => { const t = Date.now(); const r = f(); console.log(`${nombre}: ${((Date.now() - t) / 1000).toFixed(1)} s`); return r; };

// La transitabilidad del artefacto es el raster de celdas de 4 unidades estratégicas (se muestrea el centro). Todo lo demás
// —grafo, recursos, campamentos— se comprueba contra esa misma rejilla para que el servidor lo valide sin discrepancias.
const lado = 4 * FACTOR, nx = Math.ceil(ancho / lado), ny = Math.ceil(alto / lado);
const r = medir('relieve', () => generarRelieve(seed, ancho, alto));
// La celda sale del punto ya redondeado a milésimas, como la mira el validador de Rust: sin redondear, un punto a 0,004 u del borde cambiaba de celda (hallazgo 54).
const celdaMil = (u: number): number => Math.floor(Math.round((u * 1000) / FACTOR) / 4000);
const transitableCelda = (p: Point): boolean => {
  const cx = celdaMil(p.x), cy = celdaMil(p.y);
  if (cx < 0 || cy < 0 || cx >= nx || cy >= ny) return false;
  const i = cy * nx + cx;
  return bloqueoRios[i] === 0 && celdas.transitable[i] === 1;
};
/** Si la celda de `p` no es transitable, lo lleva al centro de la celda transitable más cercana (hasta 6 celdas). */
const aCeldaTransitable = (p: Point, vale: (q: Point) => boolean = () => true): Point => {
  if (transitableCelda(p) && vale(p)) return p;
  const cx = Math.floor(p.x / lado), cy = Math.floor(p.y / lado);
  let mejor: Point | undefined, d = Infinity;
  for (let dy = -6; dy <= 6; dy++) for (let dx = -6; dx <= 6; dx++) {
    const q = { x: (cx + dx + 0.5) * lado, y: (cy + dy + 0.5) * lado };
    const dd = Math.hypot(q.x - p.x, q.y - p.y);
    if (dd < d && transitableCelda(q) && vale(q)) { d = dd; mejor = q; }
  }
  if (!mejor) throw new Error(`Sin celda transitable cerca de (${p.x}, ${p.y})`);
  return mejor;
};
// Los ríos cortan el paso salvo en los vados: el cauce entero va como barrera en la misma rejilla, y cada vado es un nodo del grafo en
// su punto, enlazado con las dos orillas (2026-11-18).
const vadosPorRio = colocarVados(r.rios);
const bloqueoRios = bloquearRios({ ancho, alto }, r.rios, lado);
// Parcelas, transitabilidad y artefacto muestrean el relieve en los mismos centros de celda de 48 unidades: los evaluó el
// relieve una sola vez (también mide con ellos la conexión).
const celdas = r.celdas;
if (celdas.lado !== lado || celdas.columnas !== nx || celdas.filas !== ny) throw new Error('la rejilla de celdas del relieve no es la del artefacto');
const densidadEn = (p: Point): number => { const i = celdas.indice(p); return i >= 0 ? celdas.densidad[i]! : densidadForestal(r.forestacion, r.elevacion, p); };
const e = medir('campamentos, metales y parcelas', () => generarMundoEstrategico(r, densidadEn));
// Desde el 2026-10-27 el mundo no tiene nodos de ganado: el ganado sale de los rebaños de las aldeas agrícolas (mecánicas 50 y 51).
const recursos = medir('recursos', () => [...metalesARecursos(e.nodos), ...generarRecursosNoMetalicos(r, e.campamentos, e.nodos.map(n => n.posicion))]
  .map(x => ({ ...x, posicion: aCeldaTransitable(x.posicion) })));
// Al moverlos al centro de una celda no pueden quedar a menos de la separación mínima (más 1 u por el redondeo): con la semilla 42 del 2026-11-29 dos quedaban
// a 597 u y el validador rechazaba el mundo.
const separacion = (ESTRATEGICAS.separacionCampamentos + 1) * FACTOR;
for (const c of e.campamentos) c.posicion = aCeldaTransitable(c.posicion, q => e.campamentos.every(o => o === c || Math.hypot(o.posicion.x - q.x, o.posicion.y - q.y) >= separacion));
// Dónde puede quedar un nodo, mirado con los campamentos ya movidos:
//  - el anillo de un metal se decidió antes de mover campamentos y nodos al centro de su celda, y el validador lo mira en el ráster, que se calcula en el centro de la
//    celda (hallazgo 55);
//  - ningún nodo en la orilla: a menos de `ORILLA_NODO` del trazo de un río no se levanta su pueblo (ORILLA_RIO: media anchura del cauce, 1,5 u si es navegable, más el
//    radio del pueblo de TAMANOS_MAPA, 1,27 u; 3 u con holgura). Antes el motor los dejaba sin explotar y el aviso de viabilidad los contaba (2026-11-29).
// El que no cumple va a la celda transitable más cercana que cumple, hasta 6 celdas; el validador de Rust exige lo mismo.
const ORILLA_NODO = 3 * FACTOR;
const centroDeCelda = (p: Point): Point => ({ x: (celdaMil(p.x) + 0.5) * lado, y: (celdaMil(p.y) + 0.5) * lado });
const tramosPorCelda = new Map<string, [Point, Point][]>();
for (const rio of r.rios) for (let i = 1; i < rio.puntos.length; i++) {
  const a = rio.puntos[i - 1]!, b = rio.puntos[i]!;
  for (let y = Math.floor((Math.min(a.y, b.y) - ORILLA_NODO) / lado); y <= Math.floor((Math.max(a.y, b.y) + ORILLA_NODO) / lado); y++)
    for (let x = Math.floor((Math.min(a.x, b.x) - ORILLA_NODO) / lado); x <= Math.floor((Math.max(a.x, b.x) + ORILLA_NODO) / lado); x++) {
      const k = `${x},${y}`;
      if (!tramosPorCelda.has(k)) tramosPorCelda.set(k, []);
      tramosPorCelda.get(k)!.push([a, b]);
    }
}
const enLaOrilla = (q: Point): boolean => (tramosPorCelda.get(`${Math.floor(q.x / lado)},${Math.floor(q.y / lado)}`) ?? []).some(([a, b]) => {
  const dx = b.x - a.x, dy = b.y - a.y, l = dx * dx + dy * dy, t = l ? Math.max(0, Math.min(1, ((q.x - a.x) * dx + (q.y - a.y) * dy) / l)) : 0;
  return Math.hypot(q.x - a.x - t * dx, q.y - a.y - t * dy) < ORILLA_NODO;
});
const movidos = { anillo: 0, orilla: 0 };
for (const x of recursos) {
  const suyo = (q: Point) => !x.anillo || anilloEn(e.campamentos, centroDeCelda(q)).anillo === x.anillo;
  const vale = (q: Point) => suyo(q) && !enLaOrilla(q);
  if (vale(x.posicion)) continue;
  movidos[suyo(x.posicion) ? 'orilla' : 'anillo']++;
  const cx = celdaMil(x.posicion.x), cy = celdaMil(x.posicion.y);
  let mejor: Point | undefined, d = Infinity;
  for (let dy = -6; dy <= 6; dy++) for (let dx = -6; dx <= 6; dx++) {
    const q = { x: (cx + dx + 0.5) * lado, y: (cy + dy + 0.5) * lado }, dd = Math.hypot(q.x - x.posicion.x, q.y - x.posicion.y);
    if (dd < d && transitableCelda(q) && vale(q)) { d = dd; mejor = q; }
  }
  if (!mejor) throw new Error(`el nodo ${x.id} no tiene ninguna celda transitable de su anillo (${x.anillo ?? '—'}) y fuera de la orilla a 6 celdas`);
  x.posicion = mejor;
}
console.log(`nodos movidos: ${movidos.anillo} por el anillo y ${movidos.orilla} por la orilla de un río (de ${recursos.length})`);
const apto = (p: Point) => evaluarTerreno(r.elevacion, p) !== 'agua' && esTransitable(r.elevacion, p) && r.conexion.tieneAcceso(p);
const colocados = medir('bandidos y alijos', () => colocarBandidosYAlijos(seed, { ancho, alto }, e.campamentos, e.vetas, apto));
const bandidos = colocados.bandidos.map(b => ({ ...b, posicion: aCeldaTransitable(b.posicion) }));
const alijos = colocados.alijos.map(a => ({ ...a, posicion: aCeldaTransitable(a.posicion) }));

const rios: RioMundo[] = r.rios.map(rio => ({ id: rio.id, puntos: rio.puntos, terminaEnLago: rio.terminaEnLago, navegable: rio.navegable, vados: vadosPorRio.get(rio.id) ?? [],
  caudal: rio.caudal, anchos: rio.anchos, orden: rio.orden }));
// Coste de movimiento por celda, una sola vez: lo usan el grafo (sus nodos son los centros de las celdas) y la capa `coste`.
const costeCelda = medir('coste por celda', () => {
  const c = new Float64Array(nx * ny);
  for (let i = 0; i < c.length; i++) {
    const p = { x: ((i % nx) + 0.5) * lado, y: (Math.floor(i / nx) + 0.5) * lado };
    if (transitableCelda(p)) c[i] = costeEnPunto(r.elevacion, p, celdas.altura[i]);
  }
  return c;
});
const costeEn = (p: Point): number => { const i = celdas.indice(p); return i >= 0 ? costeCelda[i]! : transitableCelda(p) ? costeEnPunto(r.elevacion, p) : 0; };
const grafo = medir('grafo de navegación', () => {
  const g = construirGrafo({ ancho, alto }, transitableCelda, costeEn, [], { espaciado: lado, costePorExtremos: true });
  // Los nodos de la retícula, por celda (los ids van en orden fila-mayor sobre las celdas transitables).
  const nodoDeCelda = new Int32Array(nx * ny).fill(-1);
  for (const n of g.nodos) nodoDeCelda[Math.floor(n.y / lado) * nx + Math.floor(n.x / lado)] = n.id;
  const celdaDe = (p: Point) => { const cx = Math.floor(p.x / lado), cy = Math.floor(p.y / lado); return cx < 0 || cy < 0 || cx >= nx || cy >= ny ? -1 : cy * nx + cx; };
  const cojos = enlazarVados(g, rios.flatMap(x => x.vados.map(punto => ({ rio: x.id, punto }))), r.rios, {
    pisableSinRios: p => { const i = celdaDe(p); return i >= 0 && celdas.transitable[i] === 1; },
    coste: p => { const i = celdaDe(p); return i >= 0 && costeCelda[i]! > 0 ? costeCelda[i]! : costeEnPunto(r.elevacion, p); },
    nodoEn: (cx, cy) => (cx < 0 || cy < 0 || cx >= nx || cy >= ny ? -1 : nodoDeCelda[cy * nx + cx]!),
  });
  if (cojos > 0) console.log(`vados sin alguna de sus dos orillas: ${cojos}`);
  return g;
});

const comp = componentes(grafo), est = estadisticasGrafo(grafo, comp);
const fuera = (puntos: Point[]) => puntos.filter(p => { const n = nodoMasCercano(grafo, p); return !n || comp.componenteDe[n.id] !== est.mayor; }).length;
console.log(`grafo: ${est.nodos} nodos, ${est.aristas} aristas (${est.aristasVado} de vado), ${est.componentes} componentes, mayor ${(100 * est.fraccionMayor).toFixed(2)} %; ` +
  `fuera de la mayor: campamentos ${fuera(e.campamentos.map(c => c.posicion))}/${e.campamentos.length}, recursos ${fuera(recursos.map(x => x.posicion))}/${recursos.length}, vados ${[...vadosPorRio.values()].flat().length}`);

// Altura, pendiente y humedad de `p`: las del raster de celdas si `p` es un centro, y si no, las evaluadas.
const muestraEn = (p: Point): MuestraRelieve => {
  const i = celdas.indice(p);
  return i >= 0 ? { altura: celdas.altura[i]!, pendiente: celdas.pendiente[i]!, humedad: celdas.humedad[i]! } : muestrearRelieve(r.elevacion, p);
};
// La fertilidad del trigo en `p` (la capa `fertilidad`); la cebada y el sésamo parten de ella.
const trigoEn = (p: Point): number => {
  const i = celdas.indice(p);
  if (i < 0) return fertilidadSuelo(r.suelos, r.elevacion, p);
  return fertilidadSuelo(r.suelos, r.elevacion, p,
    { altura: celdas.altura[i]!, pendiente: celdas.pendiente[i]!, humedad: celdas.humedad[i]! });
};
const mundo: MundoGenerado = {
  seed, ancho, alto, generador: 'regional-20-costas-2+estrategico-3+cauce-2+rios-rejilla-10',
  campamentos: e.campamentos, recursos, vetas: e.vetas, masas: e.masas, parcelas: e.parcelas, bandidos, alijos, rios, grafo,
  regiones: r.elevacion.regional.areas.map(a => ({ id: a.id, nombre: a.nombre })),
  muestras: {
    altura: p => { const i = celdas.indice(p); return i >= 0 ? celdas.altura[i]! : evaluarElevacion(r.elevacion, p); },
    terreno: p => { const i = celdas.indice(p); return evaluarTerreno(r.elevacion, p, i >= 0 ? celdas.altura[i]! : undefined); },
    fertilidad: trigoEn,
    fertilidadVid: p => { const m = muestraEn(p); return fertilidadVid(m, evaluarTerreno(r.elevacion, p, m.altura)); },
    fertilidadOliva: p => {
      const m = muestraEn(p);
      return fertilidadOliva(m, evaluarTerreno(r.elevacion, p, m.altura), distanciaCostaRegional(r.elevacion.regional, p));
    },
    fertilidadCebada: p => { const m = muestraEn(p); return fertilidadCebada(trigoEn(p), m, evaluarTerreno(r.elevacion, p, m.altura)); },
    fertilidadSesamo: p => { const m = muestraEn(p); return fertilidadSesamo(trigoEn(p), m, evaluarTerreno(r.elevacion, p, m.altura)); },
    region: p => regionEn(r.elevacion.regional, p),
    humedad: p => { const i = celdas.indice(p); return i >= 0 ? celdas.humedad[i]! : humedadRegionalEn(r.elevacion.regional, p); },
    densidadBosque: densidadEn,
    transitable: transitableCelda,
    coste: costeEn,
  },
};
const salida = medir('artefacto', () => escribirArtefacto(mundo, carpeta));
console.log(`escrito ${salida.ruta}\nhash ${salida.hash}`);
// El mundo acordado (2026-11-26): con la misma semilla ha de salir el mismo mundo en cualquier máquina y con cualquier Node. Si sale otro, o el
// generador cambió a propósito (y el hash nuevo va a `mundo-acordado.json` en el mismo commit) o esta máquina no da el mismo mundo: hay que avisar.
const acordado = JSON.parse(readFileSync(new URL('../mundo-acordado.json', import.meta.url), 'utf8')) as { semilla: number; hash: string };
if (seed === acordado.semilla && salida.hash !== acordado.hash) {
  console.error(`\nEL MUNDO NO ES EL ACORDADO: con la semilla ${seed} sale ${salida.hash.slice(0, 8)} y el acordado es ${acordado.hash.slice(0, 8)} (generador/mundo-acordado.json).`);
  console.error('Si cambiaste el generador a propósito, pon el hash nuevo en mundo-acordado.json en el mismo commit. Si no, esta máquina (o este Node) no da el mismo mundo: no lo uses y avisa.');
  process.exitCode = 1;
}
// El paquete de relieve de los clientes 3D (altura cada 0,5 u, contrato 06 §8), junto al artefacto y con su hash en el nombre.
const t0 = Date.now();
const relieve = await escribirPaqueteRelieve(r.elevacion, ancho / FACTOR, alto / FACTOR, salida.hash, carpeta);
console.log(`relieve fino: ${((Date.now() - t0) / 1000).toFixed(1)} s\nescrito ${relieve.ruta} (${(relieve.bytes / 1e6).toFixed(1)} MB)\nhash del relieve ${relieve.hash}`);

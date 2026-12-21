// El lint propio del motor (pedido del autor, 2026-12-21): las reglas de la casa y las de Clippy que evitan repetir lo que encontró la auditoría.
// Funciona como un trinquete: lo que ya había está en lint-base.json y solo falla lo que aparece nuevo o crece; la base solo baja.
//
//   node scripts/lint.mjs                comprueba (sale con 1 si algo empeora); lo lanza también la suite
//   node scripts/lint.mjs --bajar-base   apunta en la base lo que ya se arregló (falla si algo sube)
//   node scripts/lint.mjs --rehacer-base reescribe la base entera con lo de ahora (solo tras revisarlo: cambio de Clippy o regla nueva)
//
// Las reglas están en Docs/Coordinacion/09_Lint_Propio.md.
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const RAIZ = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const BASE = path.join(RAIZ, 'lint-base.json');
const modo = process.argv[2] ?? '';
if (!['', '--bajar-base', '--rehacer-base'].includes(modo)) {
  console.error(`argumento desconocido: ${modo}`);
  process.exit(2);
}

const sinEstado = new Set(['acceso', 'servidor', 'servicio', 'lanzador', 'batch', 'informe', 'contrato']);
const motivoDeIgnore = /^#\[ignore = "(mide|medición)/;

const git = (...a) => {
  const r = spawnSync('git', a, { cwd: RAIZ, encoding: 'utf8', maxBuffer: 1 << 28 });
  return r.status === 0 ? r.stdout.replaceAll('\r\n', '\n') : null;
};
const leer = (f) => readFileSync(path.join(RAIZ, f), 'utf8').replaceAll('\r\n', '\n');
const crateDe = (f) => f.split('/')[1];
const esComentario = (l) => l.trimStart().startsWith('//');
const esShortcut = (l) => /\/\/.*\bshortcut:/.test(l);

const ficheros = (git('ls-files', '--cached', '--others', '--exclude-standard', 'crates') ?? '')
  .split('\n')
  .filter((f) => f.endsWith('.rs') && existsSync(path.join(RAIZ, f)));

function partes(f, texto) {
  const lineas = texto.split('\n');
  if (/\/(tests|benches|examples)\/|\/pruebas(\.rs|\/)/.test(f)) return { lineas, corte: 0 };
  const i = lineas.findIndex((l) => l.trim() === '#[cfg(test)]');
  return { lineas, corte: i < 0 ? lineas.length : i };
}

const cuentas = {};
const anotar = (regla, clave, n = 1) => {
  cuentas[regla] ??= {};
  cuentas[regla][clave] = (cuentas[regla][clave] ?? 0) + n;
};
const avisos = [];
const errores = [];

const fuentes = new Map(ficheros.map((f) => [f, partes(f, leer(f))]));
const libresPorNombre = new Map();
const cuerpos = new Map();
const macros = new Map();

for (const [f, { lineas, corte }] of fuentes) {
  lineas.forEach((l, i) => {
    const prod = i < corte;
    if (esComentario(l)) {
      if (esShortcut(l) && !/shortcut: [^,]+, \S/.test(l)) anotar('2-shortcut', f);
      if (/\bBAN\d{2,}\b/.test(l)) anotar('3-historial', f);
    }
    if (/b"BAN\d+"/.test(l) && f !== 'crates/nucleo/src/estado.rs') anotar('4-formato-a-mano', f);
    if (!prod && /\breturn\b/.test(l) && /mundo|artefacto/.test(l) && !l.includes('se omite')) anotar('8-salto-silencioso', f);
    if (/#\[ignore\b/.test(l) && !motivoDeIgnore.test(l.trim())) anotar('9-ignore', f);
    if (prod && /\bself\.\w+\.remove\(0\)/.test(l)) anotar('10-cola-con-vec', f);
    const m = /^macro_rules!\s+(\w+)/.exec(l.trim());
    if (m) macros.set(m[1], (macros.get(m[1]) ?? new Set()).add(f));
    if (!prod) return;
    const libre = /^(?:pub(?:\([^)]*\))?\s+)?fn\s+(\w+)/.exec(l);
    if (libre) libresPorNombre.set(libre[1], (libresPorNombre.get(libre[1]) ?? new Set()).add(crateDe(f)));
    const firma = /^(\s*)(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?fn\s+(\w+).*\{\s*$/.exec(l);
    if (firma) {
      const cierre = lineas.findIndex((x, j) => j > i && j < corte && x === `${firma[1]}}`);
      if (cierre > 0) {
        const cuerpo = lineas.slice(i + 1, cierre).filter((x) => !esComentario(x)).join('').replace(/\s+/g, '');
        if (cuerpo.length >= 45 && cuerpo.length <= 5000) cuerpos.set(cuerpo, [...(cuerpos.get(cuerpo) ?? []), `${firma[2]} (${f})`]);
      }
    }
  });
}
for (const [nombre, crates] of libresPorNombre) if (crates.size > 1 && nombre !== 'main') anotar('6-copias', `fn ${nombre} en varios crates`, crates.size);
for (const [, sitios] of cuerpos) if (sitios.length > 1) anotar('6-copias', `mismo cuerpo: ${sitios.map((s) => s.split(' ')[0]).sort()[0]}`, sitios.length);
for (const [nombre, fs] of macros) if (fs.size > 1) anotar('6-copias', `macro ${nombre}`, fs.size);

const base = git('merge-base', 'HEAD', 'origin/main')?.trim();
const tocados = base
  ? [...new Set([...(git('diff', '--name-only', base) ?? '').split('\n'), ...(git('ls-files', '--others', '--exclude-standard') ?? '').split('\n')])].filter(Boolean)
  : [];
if (!base) avisos.push('sin origin/main: no se comprueban los comentarios nuevos ni las versiones');

const comentarios = (texto) => texto.split('\n').filter((l) => esComentario(l) && !esShortcut(l)).length;
for (const f of tocados.filter((f) => f.endsWith('.rs') && existsSync(path.join(RAIZ, f)))) {
  const antes = git('show', `${base}:${f}`);
  const mas = comentarios(leer(f)) - (antes === null ? 0 : comentarios(antes));
  if (mas > 0) errores.push(`1-comentarios: ${f} añade ${mas} línea(s) de comentario (solo valen los shortcut:)`);
}

function cambiaCodigo(f) {
  if (!existsSync(path.join(RAIZ, f))) return true;
  if (/\/(tests|benches|examples)\/|\.md$/.test(f)) return false;
  const { corte } = partes(f, leer(f));
  if (corte === 0) return false;
  const diff = git('diff', '-U0', base, '--', f);
  if (diff === null || diff === '') return git('show', `${base}:${f}`) === null;
  let n = 0;
  for (const l of diff.split('\n')) {
    const h = /^@@ -\d+(?:,\d+)? \+(\d+)(?:,(\d+))? @@/.exec(l);
    if (h) {
      n = Number(h[1]) - 1;
      continue;
    }
    if (l.startsWith('+') && !l.startsWith('+++')) {
      n++;
      if (n - 1 < corte && l.slice(1).trim() !== '' && !esComentario(l.slice(1))) return true;
    } else if (l.startsWith('-') && !l.startsWith('---') && l.slice(1).trim() !== '' && !esComentario(l.slice(1)) && n < corte) return true;
  }
  return false;
}
const version = (texto) => /^version\s*=\s*"([^"]+)"/m.exec(texto ?? '')?.[1];
const conCambio = new Set();
for (const f of tocados) {
  if (f.startsWith('crates/') && f.split('/')[2] !== 'Cargo.toml' && cambiaCodigo(f)) conCambio.add(crateDe(f));
  if (f.startsWith('proto/')) conCambio.add('contrato');
}
for (const c of conCambio) {
  const toml = `crates/${c}/Cargo.toml`;
  const antes = git('show', `${base}:${toml}`);
  if (antes !== null && existsSync(path.join(RAIZ, toml)) && version(antes) === version(leer(toml))) errores.push(`5-version: ${c} cambia y sigue en ${version(antes)}`);
}

const prodDe = (crates) => [...fuentes].filter(([f]) => crates(crateDe(f))).map(([f, { lineas, corte }]) => [f, lineas.slice(0, corte).join('\n')]);
const deProd = prodDe(() => true);
const dePrueba = [...fuentes].map(([, { lineas, corte }]) => lineas.slice(corte).join('\n')).join('\n');
for (const f of tocados.filter((f) => fuentes.has(f))) {
  const { lineas, corte } = fuentes.get(f);
  for (const l of lineas.slice(0, corte)) {
    const m = /^\s*pub\s+fn\s+(\w+)/.exec(l);
    if (!m) continue;
    const palabra = new RegExp(`\\b${m[1]}\\b`, 'g');
    const usos = deProd.reduce((s, [, t]) => s + (t.match(palabra)?.length ?? 0), 0);
    if (usos <= 1 && palabra.test(dePrueba)) avisos.push(`7-solo-pruebas: ${m[1]} (${f}) solo se usa en pruebas`);
  }
}
{
  const codigo = deProd.map(([, t]) => t).join('\n');
  const nombres = new Set([...codigo.matchAll(/\b(?:fn|struct|enum|trait|const|type|mod|static)\s+(\w+)|^\s*(?:pub(?:\([^)]*\))?\s+)?(\w+)\s*[:({,]/gm)].map((m) => m[1] ?? m[2]));
  for (const f of tocados.filter((f) => /^Docs\/(Mechanics|Coordinacion)\/.*\.md$/.test(f) && existsSync(path.join(RAIZ, f)))) {
    for (const m of leer(f).matchAll(/`([a-z_]+|[A-Z]\w+)::(\w+)(?:::(\w+))?`/g)) {
      if ((nombres.has(m[1]) || existsSync(path.join(RAIZ, 'crates', m[1]))) && !nombres.has(m[3] ?? m[2])) avisos.push(`11-docs: ${f} cita ${m[0]}, que no está en el código`);
    }
  }
}

const clippy = spawnSync('cargo', ['clippy', '--workspace', '--all-targets', '--message-format=json', '--quiet', '--',
  '-W', 'clippy::let_underscore_must_use', '-W', 'clippy::cast_possible_truncation', '-W', 'clippy::cast_sign_loss',
  '-W', 'clippy::disallowed_methods', '-W', 'clippy::disallowed_types'], { cwd: RAIZ, encoding: 'utf8', maxBuffer: 1 << 28 });
if (clippy.status !== 0) {
  console.error(clippy.stderr);
  console.error('— clippy no termina: el código no compila');
  process.exit(1);
}
const vistos = new Set();
for (const linea of clippy.stdout.split('\n')) {
  if (!linea.startsWith('{')) continue;
  const m = JSON.parse(linea);
  if (m.reason !== 'compiler-message' || m.message.level !== 'warning') continue;
  const s = m.message.spans.find((x) => x.is_primary);
  if (!s) continue;
  const f = s.file_name.replaceAll('\\', '/');
  const codigo = m.message.code?.code ?? 'rustc';
  const id = `${codigo}|${f}|${s.line_start}|${s.column_start}|${m.message.message}`;
  if (!f.startsWith('crates/') || vistos.has(id)) continue;
  vistos.add(id);
  const prod = s.line_start - 1 < (fuentes.get(f)?.corte ?? 0);
  if (codigo === 'clippy::let_underscore_must_use') anotar('13-resultado-tirado', f);
  else if (codigo === 'clippy::cast_possible_truncation' || codigo === 'clippy::cast_sign_loss') prod && anotar('14-conversion', f);
  else if (codigo === 'clippy::disallowed_methods') anotar('15-determinismo', f);
  else if (codigo === 'clippy::disallowed_types') prod && !sinEstado.has(crateDe(f)) && anotar('15-determinismo', f);
  else anotar('12-clippy', f);
}
const versionClippy = spawnSync('cargo', ['clippy', '--version'], { cwd: RAIZ, encoding: 'utf8' }).stdout.trim();
const plataforma = process.platform;
const deClippy = (regla) => /^1[2-5]-/.test(regla);
const solo = (c, f) => Object.fromEntries(Object.entries(c).filter(([r]) => f(r)));
const anterior = existsSync(BASE) ? JSON.parse(readFileSync(BASE, 'utf8')) : { cuentas: {}, clippy: {} };
const guardar = (clippyPropio) =>
  writeFileSync(BASE, `${JSON.stringify({ cuentas: ordenar(solo(cuentas, (r) => !deClippy(r))), clippy: ordenar({ ...anterior.clippy, ...clippyPropio }) }, null, 1)}\n`);

if (modo === '--rehacer-base') {
  guardar({ [plataforma]: { version: versionClippy, cuentas: solo(cuentas, deClippy) } });
  console.log(`— base rehecha (${plataforma}, ${versionClippy})`);
  process.exit(0);
}
const baseClippy = anterior.clippy[plataforma];
const clippyValido = baseClippy?.version === versionClippy;
if (!clippyValido) avisos.push(baseClippy ? `clippy es ${versionClippy} y la base de ${plataforma} es de ${baseClippy.version}: las reglas 12 a 15 solo avisan (revisa y lanza --rehacer-base)` : `no hay base de clippy para ${plataforma}: las reglas 12 a 15 solo avisan (lanza --rehacer-base en esta máquina)`);
const antesDe = { ...anterior.cuentas, ...(baseClippy?.cuentas ?? {}) };
let bajan = 0;
for (const regla of new Set([...Object.keys(cuentas), ...Object.keys(antesDe)])) {
  const ahora = cuentas[regla] ?? {};
  const antes = antesDe[regla] ?? {};
  for (const clave of new Set([...Object.keys(ahora), ...Object.keys(antes)])) {
    const [a, b] = [ahora[clave] ?? 0, antes[clave] ?? 0];
    if (a > b) (deClippy(regla) && !clippyValido ? avisos : errores).push(`${regla}: ${clave} pasa de ${b} a ${a}`);
    else if (a < b) bajan++;
  }
}
for (const a of avisos) console.warn(`— aviso: ${a}`);
for (const e of errores) console.error(`✗ ${e}`);
if (errores.length) {
  console.error(`— lint: ${errores.length} problema(s) (reglas en Docs/Coordinacion/09_Lint_Propio.md)`);
  process.exit(1);
}
if (modo === '--bajar-base') {
  guardar(clippyValido ? { [plataforma]: { version: versionClippy, cuentas: solo(cuentas, deClippy) } } : {});
  console.log(`— base bajada (${bajan} cuenta(s) menos)`);
} else console.log(`— lint: bien${bajan ? ` (${bajan} cuenta(s) por debajo de la base: node scripts/lint.mjs --bajar-base)` : ''}`);

function ordenar(c) {
  return Object.fromEntries(Object.keys(c).sort().map((r) => [r, Object.fromEntries(Object.keys(c[r]).sort().map((k) => [k, c[r][k]]))]));
}

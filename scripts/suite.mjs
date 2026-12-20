// La suite completa del motor, optimizada y en paralelo (pedido del autor, 2026-11-04). Compila todas las pruebas del workspace con el perfil
// `suite` (opt-level 2 con debug_assert y desbordamientos, ver Cargo.toml) y lanza los binarios de prueba a la vez, de N en N, los más lentos
// primero. `cargo test` a secas sigue igual: una prueba suelta o un crate se lanzan como siempre.
//
//   node scripts/suite.mjs                 la suite entera
//   node scripts/suite.mjs --hilos 8       cuántos binarios a la vez (por defecto, los núcleos de la máquina)
//   node scripts/suite.mjs -p nucleo       solo los binarios de ese paquete (se puede repetir)
//   node scripts/suite.mjs -- <filtro>     lo que vaya detrás de `--` se pasa a cada binario (un filtro de nombre, --ignored...)
//
// Cada binario escribe su salida en target/suite-registros/<paquete>--<binario>.log; al final sale un resumen con las que fallaron y los más
// lentos, y los tiempos se guardan en target/suite-tiempos.json para ordenar la vez siguiente. Sale con código 1 si algo falla.
import { spawn } from 'node:child_process';
import { createWriteStream, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { availableParallelism } from 'node:os';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const RAIZ = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const TARGET = path.join(RAIZ, 'target');
const REGISTROS = path.join(TARGET, 'suite-registros');
const TIEMPOS = path.join(TARGET, 'suite-tiempos.json');

// Argumentos.
let hilos = availableParallelism();
const paquetes = [];
let paraBinarios = [];
{
  const a = process.argv.slice(2);
  for (let i = 0; i < a.length; i++) {
    if (a[i] === '--') { paraBinarios = a.slice(i + 1); break; }
    if (a[i] === '--hilos' || a[i] === '-j') hilos = Math.max(1, parseInt(a[++i], 10) || 1);
    else if (a[i] === '-p' || a[i] === '--paquete') paquetes.push(a[++i]);
    else { console.error(`argumento desconocido: ${a[i]}`); process.exit(2); }
  }
}

const seg = (ms) => `${(ms / 1000).toFixed(1).replace('.', ',')} s`;
const min = (ms) => (ms < 90_000 ? seg(ms) : `${Math.floor(ms / 60_000)} min ${Math.round((ms % 60_000) / 1000)} s`);

// 0. El artefacto de mundo (pedido del autor, 2026-11-22). Sin `generador/salida/mundo/mundo-*.bin` las pruebas sobre el mundo real se omiten
// en silencio y cuentan como bien: así pasaron 9 pruebas rotas por los PR #33, #34 y #37 con «0 mal». Sin él, la suite no arranca.
{
  const carpeta = path.join(RAIZ, 'generador', 'salida', 'mundo');
  const mundos = existsSync(carpeta) ? readdirSync(carpeta).filter((f) => /^mundo-[0-9a-f]+\.bin$/.test(f)) : [];
  if (mundos.length === 0) {
    console.error(`— falta el artefacto de mundo en ${path.relative(RAIZ, carpeta)}: sin él las pruebas sobre el mundo real se omiten y la suite miente.`);
    console.error('  Genéralo con:  cd generador && npm ci && npm run generar && npx tsx scripts/generar-mundo.ts 42 salida/mundo   (unos 3 min)');
    process.exit(2);
  }
  // Y ha de ser el acordado (2026-11-26): las pruebas sobre el mundo real solo prueban algo si todas las máquinas usan el mismo.
  const acordado = JSON.parse(readFileSync(path.join(RAIZ, 'generador', 'mundo-acordado.json'), 'utf8'));
  const bueno = `mundo-${acordado.hash}.bin`;
  if (!mundos.includes(bueno)) {
    console.error(`— el artefacto de mundo no es el acordado (${acordado.hash.slice(0, 8)}, generador/mundo-acordado.json): hay ${mundos.join(', ')}.`);
    console.error('  Regenéralo (ver arriba). Si con la semilla acordada sale otro hash, tu máquina no da el mismo mundo: avisa en vez de cambiar el acordado.');
    process.exit(2);
  }
  if (mundos.length > 1) console.warn(`— aviso: hay ${mundos.length} artefactos de mundo en ${path.relative(RAIZ, carpeta)}; deja solo el acordado: ${bueno}`);
  else console.log(`— mundo: ${mundos[0]} (el acordado)`);
}

// 1. Compilar y recoger los binarios de prueba.
function compilar() {
  return new Promise((resolve) => {
    const args = ['test', '--profile', 'suite', '--no-run', '--message-format=json-render-diagnostics'];
    if (paquetes.length) for (const p of paquetes) args.push('-p', p);
    else args.push('--workspace');
    console.log(`— compilando: cargo ${args.join(' ')}`);
    const t0 = Date.now();
    const cargo = spawn('cargo', args, { cwd: RAIZ, stdio: ['ignore', 'pipe', 'inherit'], env: { ...process.env, CARGO_INCREMENTAL: '0' } });
    const binarios = [];
    let resto = '';
    cargo.stdout.on('data', (d) => {
      const lineas = (resto + d).split('\n');
      resto = lineas.pop();
      for (const l of lineas) {
        if (!l.startsWith('{')) continue;
        const m = JSON.parse(l);
        if (m.reason === 'compiler-artifact' && m.profile?.test && m.executable) {
          const dir = path.dirname(m.manifest_path);
          const paquete = path.basename(dir);
          const tipo = m.target.kind[0];
          // nucleo--asentamientos para una prueba de tests/, nucleo--lib-nucleo para las de src/.
          const clave = `${paquete}--${tipo === 'test' ? '' : `${tipo}-`}${m.target.name}`;
          binarios.push({ paquete, clave, exe: m.executable, dir });
        }
      }
    });
    cargo.on('close', (codigo) => {
      if (codigo !== 0) { console.error(`— no compila (código ${codigo})`); process.exit(codigo ?? 1); }
      console.log(`— compilado en ${min(Date.now() - t0)}: ${binarios.length} binarios de prueba`);
      resolve(binarios);
    });
  });
}

// Las opciones de presentación o concurrencia no solicitan filtrar pruebas.
function pideFiltro(args) {
  for (let i = 0; i < args.length; i++) {
    const arg = args[i];
    if (arg === '--ignored' || arg === '--bench' || arg === '--skip' || arg.startsWith('--skip=')) return true;
    if (['--test-threads', '--color', '--format', '--logfile', '--shuffle-seed', '-Z'].includes(arg)) i++;
    else if (!arg.startsWith('-')) return true;
  }
  return false;
}
const filtradoSolicitado = pideFiltro(paraBinarios);

// 2. Lanzar un binario y contar lo que dice.
function lanzar(b) {
  return new Promise((resolve) => {
    const log = path.join(REGISTROS, `${b.clave}.log`);
    const salida = createWriteStream(log);
    const t0 = Date.now();
    const p = spawn(b.exe, paraBinarios, { cwd: b.dir, env: { ...process.env, CARGO_MANIFEST_DIR: b.dir, CARGO_PKG_NAME: b.paquete } });
    let texto = '';
    const tomar = (d) => { salida.write(d); texto += d; };
    p.stdout.on('data', tomar);
    p.stderr.on('data', tomar);
    p.on('close', (codigo, senal) => {
      salida.end();
      const ms = Date.now() - t0;
      let pasan = 0, fallan = 0, ignoradas = 0, medidas = 0, filtradas = 0, resumenes = 0;
      for (const m of texto.matchAll(/^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out/gm)) {
        pasan += +m[1]; fallan += +m[2]; ignoradas += +m[3];
        medidas += +m[4]; filtradas += +m[5]; resumenes++;
      }
      const fallidas = [...texto.matchAll(/^test (\S+) \.\.\. FAILED$/gm)].map((m) => m[1]);
      // Un binario vacío es válido. Si había pruebas, exigir evidencia de ejecución o un filtro explícito.
      let error = '';
      if (!resumenes) error = 'sin resumen de libtest';
      else if (codigo !== 0 && !fallan) error = 'terminación anómala';
      else if (!filtradoSolicitado && filtradas && !pasan && !fallan && !ignoradas && !medidas)
        error = 'todas las pruebas filtradas sin solicitarlo';
      // La suite ya exige el mundo acordado: una prueba que dice que se omite por falta de mundo no lo encontró, y eso es un fallo (revisión del
      // 2026-11-29: con dos artefactos en la carpeta, las de `batch` se omitían y contaban como bien).
      const omitidas = (texto.match(/sin artefacto de mundo real: se omite/g) ?? []).length;
      // shortcut: solo detectamos omisiones visibles. Sustituir el aviso al migrar esos retornos a fallos de libtest.
      pasan = Math.max(0, pasan - omitidas);
      fallan += omitidas;
      if (error && !fallan) fallan = 1;
      resolve({ clave: b.clave, log, ms, pasan, fallan, ignoradas, fallidas, error, omitidas, codigo: codigo ?? senal });
    });
  });
}

const binarios = await compilar();
if (!binarios.length) {
  console.error('— Cargo no produjo binarios de prueba. Se conservan los registros anteriores.');
  process.exit(1);
}
let tiempos = {};
try { tiempos = JSON.parse(readFileSync(TIEMPOS, 'utf8')); } catch { /* primera vez */ }
// Los más lentos primero, y los que no tienen tiempo aún antes que todos (pueden ser lentos).
binarios.sort((x, y) => (tiempos[y.clave] ?? 1e9) - (tiempos[x.clave] ?? 1e9));

rmSync(REGISTROS, { recursive: true, force: true });
mkdirSync(REGISTROS, { recursive: true });
console.log(`— lanzando ${binarios.length} binarios, ${hilos} a la vez`);
const t0 = Date.now();
const resultados = [];
let siguiente = 0;
async function obrero() {
  while (siguiente < binarios.length) {
    const r = await lanzar(binarios[siguiente++]);
    resultados.push(r);
    const marca = r.fallan ? '✗' : '✓';
    console.log(`${marca} [${resultados.length}/${binarios.length}] ${r.clave}: ${r.pasan} bien${r.fallan ? `, ${r.fallan} mal` : ''} (${seg(r.ms)})`);
  }
}
await Promise.all(Array.from({ length: Math.min(hilos, binarios.length) }, obrero));
const total = Date.now() - t0;

// 3. Resumen.
const suma = (k) => resultados.reduce((s, r) => s + r[k], 0);
for (const r of resultados) tiempos[r.clave] = r.ms;
writeFileSync(TIEMPOS, JSON.stringify(tiempos, null, 1));
console.log('');
console.log(`— lentos: ${[...resultados].sort((a, b) => b.ms - a.ms).slice(0, 5).map((r) => `${r.clave} ${seg(r.ms)}`).join(' · ')}`);
const malos = resultados.filter((r) => r.fallan);
for (const r of malos) {
  console.log(`✗ ${r.clave}${r.error ? ` ${r.error} (salida ${r.codigo})` : ''}${r.omitidas ? ` ${r.omitidas} pruebas no encontraron el mundo` : ''} → ${path.relative(RAIZ, r.log)}`);
  for (const f of r.fallidas) console.log(`    ${f}`);
}
console.log(`FIN: ${suma('pasan')} bien, ${suma('fallan')} mal, ${suma('ignoradas')} ignoradas; ${binarios.length} binarios en ${min(total)}`);
process.exit(malos.length ? 1 : 0);

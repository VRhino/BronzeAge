import test from 'node:test';
import assert from 'node:assert/strict';
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';

// La copia de suite.mjs sólo puede limpiar registros en el directorio temporal.
// Sustituimos Cargo y el binario en el proceso hijo, manteniendo el lanzador original.
const simulador = `
import cp from 'node:child_process';
import { syncBuiltinESMExports } from 'node:module';
import { join } from 'node:path';
const { spawn } = cp;
cp.spawnSync = () => ({ status: 0 });
const caso = JSON.parse(process.env.CASO);
cp.spawn = (cmd, args, opts) => {
  const cargo = cmd === 'cargo';
  if (!cargo && cmd !== 'libtest') throw Error(cmd);
  const artefacto = { reason: 'compiler-artifact', profile: { test: true }, executable: 'libtest',
    manifest_path: join(process.cwd(), 'Cargo.toml'), target: { name: 'control', kind: ['test'] } };
  const texto = cargo ? (caso.vacio ? '' : JSON.stringify(artefacto)) : caso.salida;
  const codigo = cargo ? 0 : caso.codigo;
  // Como libtest: lo que escribe una prueba que pasa solo sale con --show-output.
  const visto = cargo || args.includes('--show-output') ? texto : texto.replace(/.*se omite.*\\n/g, '');
  return spawn(process.execPath, ['-e', 'console.log(' + JSON.stringify(visto) + ');process.exitCode=' + codigo], opts);
};
syncBuiltinESMExports();
`;

const bien = 'test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out';
const vacio = bien.replace('1 passed', '0 passed');
const omision = 'sin artefacto de mundo real: se omite\n';
const casos = [
  ['QA-01 falta mundo', { sinMundo: true }, 2, /falta el artefacto/],
  ['QA-02 cero binarios', { vacio: true }, 1, /no produjo binarios/],
  ['QA-03 binario sin resumen', { salida: 'sin resumen' }, 1, /sin resumen de libtest/],
  ['QA-05 aprobado', { salida: bien }, 0, /FIN: 1 bien, 0 mal/],
  ['QA-06 omisión contada una sola vez', { salida: omision + bien }, 1, /FIN: 0 bien, 1 mal/],
  ['QA-06 omisión con la carpeta en el aviso', { salida: 'sin artefacto en "x": se omite\n' + bien }, 1, /FIN: 0 bien, 1 mal/],
  ['QA-07 caída sin resumen', { salida: '', codigo: 1 }, 1, /FIN: 0 bien, 1 mal/],
  ['QA-08 fallo declarado', { salida: 'test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out', codigo: 1 }, 1, /FIN: 0 bien, 1 mal/],
  ['QA-03 resumen incompleto', { salida: 'test result: ok. 1 passed; 0 failed; 0 ignored' }, 1, /sin resumen de libtest/],
  ['QA-04 binario sin pruebas', { salida: vacio }, 0, /FIN: 0 bien, 0 mal/],
  ['QA-04 solo ignoradas', { salida: vacio.replace('0 ignored', '1 ignored') }, 0, /0 mal, 1 ignoradas/],
  ['QA-06 dos omisiones y un fallo real', {
    salida: omision.repeat(2) + 'test result: FAILED. 3 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out',
    codigo: 1,
  }, 1, /FIN: 1 bien, 3 mal/],
];

for (const [nombre, caso, esperado, patron] of casos) {
  test(nombre, (t) => {
    const dir = mkdtempSync(join(tmpdir(), 'bronzeage-qa-'));
    t.after(() => rmSync(dir, { recursive: true, force: true }));
    mkdirSync(join(dir, 'scripts'));
    copyFileSync(new URL('./suite.mjs', import.meta.url), join(dir, 'scripts/suite.mjs'));
    writeFileSync(join(dir, 'simular.mjs'), simulador);
    if (!caso.sinMundo) {
      mkdirSync(join(dir, 'generador/salida/mundo'), { recursive: true });
      writeFileSync(join(dir, 'generador/mundo-acordado.json'), JSON.stringify({ hash: 'abc' }));
      writeFileSync(join(dir, 'generador/salida/mundo/mundo-abc.bin'), '');
    }
    const r = spawnSync(process.execPath, ['--import', './simular.mjs', 'scripts/suite.mjs'], {
      cwd: dir, encoding: 'utf8', env: { ...process.env, CASO: JSON.stringify({ codigo: 0, ...caso }) },
    });
    assert.ifError(r.error);
    const salida = r.stdout + r.stderr;
    assert.equal(r.status, esperado, salida);
    if (patron) assert.match(salida, patron);
  });
}

import test from 'node:test';
import assert from 'node:assert/strict';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';

const simulador = `
import cp from 'node:child_process';
import { syncBuiltinESMExports } from 'node:module';
const original = cp.spawnSync;
cp.spawnSync = (cmd, args, opts) => {
  if (cmd !== 'cargo') return original(cmd, args, opts);
  if (args.includes('--version')) return { status: 0, stdout: 'clippy de prueba\\n', stderr: '' };
  const avisos = JSON.parse(process.env.AVISOS ?? '[]').map(([codigo, fichero, linea]) => JSON.stringify({ reason: 'compiler-message',
    message: { level: 'warning', message: codigo + linea, code: { code: codigo }, spans: [{ is_primary: true, file_name: fichero, line_start: linea, column_start: 1 }] } }));
  return { status: 0, stdout: avisos.join('\\n'), stderr: '' };
};
syncBuiltinESMExports();
`;

const lib = (cuerpo) => `pub fn doble(x: i64) -> i64 {\n    ${cuerpo}\n}\n\n#[cfg(test)]\nmod pruebas {\n    #[test]\n    fn dobla() {\n        assert_eq!(super::doble(2), 4);\n    }\n}\n`;
const toml = (v) => `[package]\nname = "x"\nversion = "${v}"\n`;

function repo() {
  const dir = mkdtempSync(join(tmpdir(), 'lint-'));
  const g = (...a) => assert.equal(spawnSync('git', a, { cwd: dir }).status, 0, a.join(' '));
  mkdirSync(join(dir, 'scripts'));
  mkdirSync(join(dir, 'crates/x/src'), { recursive: true });
  copyFileSync(new URL('./lint.mjs', import.meta.url), join(dir, 'scripts/lint.mjs'));
  writeFileSync(join(dir, 'scripts/simulador.mjs'), simulador);
  writeFileSync(join(dir, 'crates/x/Cargo.toml'), toml('0.1.0'));
  writeFileSync(join(dir, 'crates/x/src/lib.rs'), lib('x * 2'));
  g('init', '-q');
  g('add', '.');
  g('-c', 'user.name=p', '-c', 'user.email=p@p', 'commit', '-qm', 'base');
  g('update-ref', 'refs/remotes/origin/main', 'HEAD');
  const lint = (avisos = [], ...a) => {
    const r = spawnSync(process.execPath, ['--import', './scripts/simulador.mjs', 'scripts/lint.mjs', ...a], { cwd: dir, encoding: 'utf8', env: { ...process.env, AVISOS: JSON.stringify(avisos) } });
    return { codigo: r.status, salida: r.stdout + r.stderr };
  };
  return { dir, lint, escribir: (f, t) => writeFileSync(join(dir, f), t), fin: () => rmSync(dir, { recursive: true, force: true }) };
}

test('el trinquete: falla lo que crece y la base solo baja', () => {
  const r = repo();
  try {
    const uno = [['clippy::needless_return', 'crates/x/src/lib.rs', 2]];
    assert.equal(r.lint(uno, '--rehacer-base').codigo, 0);
    assert.equal(r.lint(uno).codigo, 0);
    const mas = r.lint([...uno, ['clippy::needless_return', 'crates/x/src/lib.rs', 1]]);
    assert.equal(mas.codigo, 1);
    assert.match(mas.salida, /12-clippy: crates\/x\/src\/lib.rs pasa de 1 a 2/);
    assert.match(r.lint([]).salida, /por debajo de la base/);
    assert.equal(r.lint([], '--bajar-base').codigo, 0);
    assert.deepEqual(JSON.parse(readFileSync(join(r.dir, 'lint-base.json'), 'utf8')).clippy[process.platform].cuentas, {});
    assert.equal(r.lint(uno).codigo, 1, 'lo arreglado no vuelve');
  } finally {
    r.fin();
  }
});

test('la versión sube con el código, no con las pruebas', () => {
  const r = repo();
  try {
    r.lint([], '--rehacer-base');
    r.escribir('crates/x/src/lib.rs', lib('x * 2').replace('super::doble(2), 4', 'super::doble(3), 6'));
    assert.equal(r.lint().codigo, 0);
    r.escribir('crates/x/src/lib.rs', lib('x + x'));
    assert.match(r.lint().salida, /5-version: x cambia y sigue en 0.1.0/);
    r.escribir('crates/x/Cargo.toml', toml('0.1.1'));
    assert.equal(r.lint().codigo, 0);
  } finally {
    r.fin();
  }
});

test('sin comentarios nuevos salvo un shortcut bien escrito', () => {
  const r = repo();
  try {
    r.lint([], '--rehacer-base');
    r.escribir('crates/x/Cargo.toml', toml('0.1.1'));
    r.escribir('crates/x/src/lib.rs', `// el doble\n${lib('x + x')}`);
    assert.match(r.lint().salida, /1-comentarios: crates\/x\/src\/lib.rs añade 1/);
    r.escribir('crates/x/src/lib.rs', `// shortcut: sin desbordamiento\n${lib('x + x')}`);
    assert.match(r.lint().salida, /2-shortcut: crates\/x\/src\/lib.rs pasa de 0 a 1/);
    r.escribir('crates/x/src/lib.rs', `// shortcut: sin desbordamiento, al pasar de i32\n${lib('x + x')}`);
    assert.equal(r.lint().codigo, 0);
  } finally {
    r.fin();
  }
});

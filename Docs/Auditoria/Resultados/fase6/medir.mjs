// Ejecutar con node desde la raíz de la copia de auditoría. Solo lee objetos Git.
import { execFileSync } from 'node:child_process';
const git = (args, input) => execFileSync('git', args, { input, maxBuffer: 128 * 1024 * 1024 });
const ref = process.argv[2];
if (!ref || ref.startsWith('-')) throw Error('Indicar una revisión Git');
const sha = git(['rev-parse', '--verify', ref + '^{commit}']).toString().trim();
const paths = git(['ls-tree', '-r', '--name-only', sha, '--', 'crates', 'scripts/suite.mjs'])
  .toString().split('\n').filter(f => /^crates\/[^/]+\/.*\.rs$/.test(f) || f === 'scripts/suite.mjs');
if (!paths.length) throw Error('Sin archivos');
const data = git(['cat-file', '--batch'], paths.map(f => sha + ':' + f + '\n').join(''));
const counts = new Map(), marks = [], groups = new Map();
let pos = 0;
for (const f of paths) {
  const end = data.indexOf(10, pos);
  const [, type, len] = data.toString('ascii', pos, end).split(' ');
  if (type !== 'blob') throw Error(f);
  pos = end + 1;
  const lines = data.toString('utf8', pos, pos + Number(len)).split(/\r?\n/);
  pos += Number(len) + 1;
  if (lines.at(-1) === '') lines.pop();
  const [, crate, folder] = f.split('/');
  if (folder === 'src') {
    // Solo funciones con firma de una línea y cierre a la misma sangría.
    const re = /^([ \t]*)(?:pub(?:\([^)]*\))? )?(?:async )?fn (\w+)[^\n{]*\{\s*\n([\s\S]*?)^\1\}\s*$/gm;
    const source = lines.join('\n');
    for (const m of source.matchAll(re)) {
      const body = m[3].trim();
      if (body.length < 45 || body.length > 5000 || /^\s*fn /m.test(body)) continue;
      const keyFn = m[2] + '\n' + body;
      if (!groups.has(keyFn)) groups.set(keyFn, []);
      groups.get(keyFn).push(f + ':' + source.slice(0, m.index).split('\n').length);
    }
  }
  const key = crate + ';' + (folder === 'src' || folder === 'tests' ? folder : 'otros');
  const row = counts.get(key) || [0, 0, 0, 0, 0, 0];
  row[0]++;
  row[1] += lines.length;
  for (const [i, line] of lines.entries()) {
    if (/^\s*\/\//.test(line)) {
      row[2]++;
      if (/^\s*\/\/(?:!|\/(?!\/))/.test(line)) row[3]++;
      if (/^\s*\/\/[/!]\s*```/.test(line)) row[4]++;
    }
    if (/\/\/.*shortcut:/i.test(line)) {
      if (f.endsWith('.rs')) row[5]++;
      marks.push([f, i + 1, line.trim()]);
    }
  }
  if (f.endsWith('.rs')) counts.set(key, row);
}
if (pos !== data.length) throw Error('Lectura incompleta');
if (process.argv[3] === '--coincidencias') {
  console.log('revision;funcion;crates;ubicaciones');
  for (const [body, files] of groups) {
    const crates = new Set(files.map(x => x.split('/')[1]));
    if (crates.size > 1) console.log([sha, body.split('\n')[0], crates.size, files.join(' | ')].join(';'));
  }
} else if (process.argv[3] === '--atajos') {
  console.log('revision;archivo;linea;marca');
  for (const [f, i, l] of marks) console.log([sha, f, i, '"' + l.replaceAll('"', '""') + '"'].join(';'));
} else {
  console.log('revision;crate;carpeta;archivos;lineas;comentarios;rustdoc;cercas_rustdoc;atajos');
  for (const [k, row] of [...counts].sort()) console.log([sha, k, ...row].join(';'));
}

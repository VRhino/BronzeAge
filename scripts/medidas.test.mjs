import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { leer, medir, sesiones } from './medidas.mjs';

const MIN = 60_000;
const HORA = 60 * MIN;
const DIA = 24 * HORA;

function partida() {
  const lineas = [];
  const apunta = (t, orden, hechos = [], batallas = []) => lineas.push({ t, orden, batallas, hechos: hechos.map(([codigo, datos, heroes = []]) => ({ codigo, datos, heroes, plazas: [] })) });
  const orden = (t, heroe, nombre, extra = {}, ...resto) => apunta(t, { nombre, heroe, cerco: null, enPlaza: null, plaza: null, faccion: null, cargo: false, ...extra }, ...resto);
  const crear = (t, heroe) => orden(t, heroe, 'CrearHeroe', {}, [['heroe.creado', { heroe }]]);
  const juega = (t, heroe, rato, extra) => { orden(t, heroe, 'Conectarse', extra); orden(t + rato, heroe, 'Desconectarse', extra); };
  const fin = (t) => { apunta(t, null); return lineas.sort((a, b) => a.t - b.t).map((l, v) => ({ v, ...l })); };
  return { apunta, orden, crear, juega, fin };
}

const de = (lineas, titulo) => { const { texto, alarma } = medir(lineas).find((m) => m.titulo === titulo); return [texto, alarma]; };

test('lo repetido tras un corte se queda con la última copia y lo ilegible se cuenta', () => {
  const { lineas, ilegibles } = leer(['{"v":1}', '{"v":2,"x":"vieja"}', '{"v":3}', '{"v":4,"bat', '{"v":2,"x":"nueva"}', '{"v":5}', ''].join('\n'));
  assert.deepEqual(lineas, [{ v: 1 }, { v: 2, x: 'nueva' }, { v: 5 }]);
  assert.equal(ilegibles, 1);
});

test('una recarga no parte la sesión; un cierre, una vuelta o dos horas de silencio, sí', () => {
  const s = (...os) => sesiones(os.map(([m, nombre]) => ({ t: m * MIN, nombre }))).map((x) => [x.inicio / MIN, x.fin / MIN]);
  assert.deepEqual(s([0, 'CrearHeroe'], [10, 'Desconectarse'], [12, 'Conectarse'], [30, 'CerrarSesion']), [[0, 30]]);
  assert.deepEqual(s([0, 'Conectarse'], [10, 'Desconectarse'], [40, 'Conectarse'], [50, 'Desconectarse']), [[0, 10], [40, 50]]);
  assert.deepEqual(s([0, 'Conectarse'], [15, 'MarcharA'], [90, 'Conectarse'], [95, 'MarcharA']), [[0, 15], [90, 95]]);
  assert.deepEqual(s([0, 'Conectarse'], [15, 'MarcharA'], [600, 'MarcharA'], [900, 'Desconectarse']), [[0, 15], [600, 600]]);
});

test('sin nada apuntado, faltan datos en las diez', () => {
  assert.deepEqual(medir([]).map((m) => [m.texto, m.alarma]), Array(10).fill(['faltan datos', null]));
});

test('el cerco: quién ayuda en cada bando antes del asalto, cuántos pelean y cómo acaba', () => {
  const p = partida();
  const cerco = { cerco: 9, plaza: 50, faccionAtacante: 1, faccionDefensora: 2 };
  p.orden(HORA, 1, 'PlantarCerco', { faccion: 1 }, [['cerco.plantado', cerco]]);
  p.orden(2 * HORA, 2, 'EntrarEnCerco', { faccion: 1, cerco: 9 });
  p.orden(2 * HORA, 3, 'MarcharA', { faccion: 1 });
  p.orden(2 * HORA, 4, 'AsignarGuarnicion', { faccion: 2, plaza: 50 });
  p.orden(2 * HORA, 5, 'DejarEnPlaza', { faccion: 2, plaza: 51, enPlaza: 50 });
  p.orden(2 * HORA, 6, 'MarcharA', { faccion: 2, plaza: 50 });
  p.orden(2 * HORA, 7, 'MarcharA', { faccion: 3 });
  p.apunta(3 * HORA, null, [['cerco.asalto_convocado', { ...cerco, empiezaEn: 4 * HORA }]]);
  p.orden(5 * HORA, 6, 'DejarEnPlaza', { faccion: 2, enPlaza: 50 });
  p.apunta(5 * HORA, null, [['combate.asedio_resistido', {}], ['cerco.acabado', { ...cerco, motivo: 3 }]], [{ atacantes: [1, 2, 3], defensores: [4, 5, 6, 90, 91, 92], ganaAtacante: false, empate: false }]);
  p.apunta(5 * HORA, null, [['batalla.aplicada', { contexto: 1 }]], [{ atacantes: [1], defensores: [4], ganaAtacante: true, empate: false }]);
  const l = p.fin(6 * HORA);
  assert.deepEqual(de(l, 'Ayuda en cada cerco antes del asalto'), ['ayudan 4 de 6 (67 %) conectados, en 1 cercos', false]);
  assert.deepEqual(de(l, 'Jugadores por bando en cada asalto'), ['3 atacantes y 3 defensores de media, en 1 asaltos', true]);
  assert.deepEqual(de(l, 'Cómo acaban los cercos'), ['asalto perdido 1', false]);
});

test('quién sigue: tras perder, sin cargo, al día siguiente y en el tutorial', () => {
  const p = partida();
  for (const h of [1, 2, 3, 4]) p.crear(0, h);
  p.orden(10 * MIN, 1, 'Fundar', { faccion: 1, plaza: 50, cargo: true }, [['mision.cumplida', { mision: 'C1' }, [1]], ['mision.cumplida', { mision: 'C6' }, [1]]]);
  p.orden(20 * MIN, 2, 'CambiarResidencia', { faccion: 1, plaza: 50 }, [['mision.cumplida', { mision: 'C1' }, [2]]]);
  p.orden(20 * MIN, 3, 'SolicitarIngreso', { faccion: 1 }, [['mision.saltada', { capitulo: 1 }, [3]], ['mision.cumplida', { mision: 'T1' }, [3]]]);
  for (const h of [1, 2, 3, 4]) p.orden(30 * MIN, h, 'Desconectarse', h < 4 ? { faccion: 1, cargo: h === 1 } : {});
  p.apunta(DIA, null, [], [{ atacantes: [1, 2], defensores: [90], ganaAtacante: false, empate: false }, { atacantes: [3], defensores: [], ganaAtacante: false, empate: false }]);
  p.juega(DIA, 1, 20 * MIN, { faccion: 1, plaza: 50, cargo: true });
  p.juega(9 * DIA, 1, 20 * MIN, { faccion: 1, plaza: 50, cargo: true });
  const l = p.fin(10 * DIA);
  assert.deepEqual(de(l, 'Derrotados que siguen a los tres días'), ['siguen 1 de 2 (50 %) jugadores que perdieron contra otro', false]);
  assert.deepEqual(de(l, 'Ciudadanos sin cargo que siguen a la semana'), ['siguen 0 de 2 (0 %) sin cargo y 1 de 1 (100 %) con cargo', true]);
  assert.deepEqual(de(l, 'Tiempo hasta tener plaza'), ['15 min de juego (mediana); 2 aún sin plaza', false]);
  assert.deepEqual(de(l, 'Vuelven al día siguiente'), ['vuelven 1 de 4 (25 %) jugadores', false]);
  assert.deepEqual(de(l, 'Duración de la sesión'), ['30 min de mediana, en 6 sesiones', false]);
  assert.deepEqual(de(l, 'Quién se va en cada paso del tutorial'), [
    'primera batalla: se van 1 de 4 (25 %); no vayas solo: se van 2 de 3 (67 %); elige casa: se van 0 de 1 (0 %); tu ciudad come: se van 0 de 1 (0 %); primer encargo: se van 0 de 1 (0 %); hay gente: se van 0 de 1 (0 %)', true]);
});

test('el Mercado cuenta solo las órdenes que pone un jugador', () => {
  const p = partida();
  for (const o of [1, 2, 3, 4]) p.orden(HORA, 1, 'ColocarOrdenMercado', {}, [['mercado.orden_colocada', { orden: o }]]);
  p.apunta(HORA, null, [['mercado.orden_colocada', { orden: 5 }], ['mercado.orden_expirada', { orden: 5 }]]);
  p.apunta(2 * HORA, null, [['mercado.comercio_en_plaza', { orden: 1 }], ['mercado.comercio_en_plaza', { orden: 2 }]]);
  p.apunta(3 * HORA, null, [['mercado.orden_expirada', { orden: 2 }], ['mercado.orden_expirada', { orden: 3 }]]);
  assert.deepEqual(de(p.fin(4 * HORA), 'Órdenes del Mercado'), ['4 puestas: 1 con trato, 2 caducadas, 1 sin trato todavía o retiradas', true]);
});

test('se lanza sobre la carpeta de la partida', () => {
  const dir = mkdtempSync(join(tmpdir(), 'medidas-'));
  const p = partida();
  p.crear(0, 1);
  writeFileSync(join(dir, 'medidas.jsonl'), p.fin(DIA).map((l) => `${JSON.stringify(l)}\n`).join(''));
  const r = spawnSync(process.execPath, [fileURLToPath(new URL('./medidas.mjs', import.meta.url)), dir], { encoding: 'utf8' });
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /^1 días de partida, 1 jugadores\n/);
  assert.equal(r.stdout.trim().split('\n').length, 12);
});

test('arrasar cuenta como final: con uno, quedársela ya no es el único', () => {
  const p = partida();
  p.apunta(HORA, null, [['cerco.acabado', { motivo: 5 }]]);
  p.apunta(2 * HORA, null, [['cerco.acabado', { motivo: 8 }]]);
  assert.deepEqual(de(p.fin(3 * HORA), 'Cómo acaban los cercos'), ['se la quedan 1, la arrasan 1', false]);
});

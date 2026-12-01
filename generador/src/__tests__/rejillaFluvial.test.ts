import { describe, expect, it } from 'vitest';
import { erosionarCorriente } from '../rejillaFluvial';

describe('erosionarCorriente', () => {
  it('no sube el fondo de una hoya hacia su desagüe (revisión del motor, 2026-11-29)', () => {
    // Una rampa que baja hacia la columna 0 (el borde fijo) con una hoya en medio: la celda (5, 5) a 0,3 rodeada de celdas a 0,4 o más.
    const columnas = 11, filas = 11, h = new Float64Array(columnas * filas), fijo = new Uint8Array(columnas * filas);
    for (let y = 0; y < filas; y++) for (let x = 0; x < columnas; x++) {
      const k = y * columnas + x;
      h[k] = 0.4 + 0.01 * x;
      if (x === 0 || y === 0 || x === columnas - 1 || y === filas - 1) fijo[k] = 1;
    }
    const hoya = 5 * columnas + 5;
    h[hoya] = 0.3;
    erosionarCorriente(h, columnas, filas, 40, fijo, { celda: 40, vueltas: 40, K: 0.5, difusion: 0, rehacerDesague: 4 });
    expect(h[hoya]).toBeLessThanOrEqual(0.3);
  });
});
